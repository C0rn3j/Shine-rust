use shinemap::{
    map::{Entity, parse_map},
    slv::{BspOptions, Format, compile_bsp, compile_with_options},
    spck::ResourceArchive,
};
use std::{env, path::PathBuf};

fn room(flags: &[u8; 6]) -> Vec<Entity<'static>> {
    let mut entities = parse_map(include_bytes!("fixtures/room.map")).unwrap();
    let mut sides = parse_map(include_bytes!("fixtures/door.inc")).unwrap()[0]
        .brushes
        .remove(0);
    // The top rises from z=80 to z=112. Adding its axial bevel leaves
    // the real top in slot six, after the generated plane.
    sides[5].points = [[48., 48., 80.], [48., 112., 80.], [112., 48., 112.]];
    for (side, flag) in sides.iter_mut().zip(flags) {
        let surface = match flag {
            b'a' => 0x2000,
            b'b' => 0x4000,
            b'c' => 0x8000,
            b'd' => 0x40000,
            b'0' => 0,
            _ => unreachable!(),
        };
        side.overrides = Some([256, surface, 0]);
    }
    entities[0].brushes.push(sides);
    entities
}

#[test]
fn bend_uses_individual_edge_heights_and_arc_lengths() {
    let entities = room(b"a0a000");
    let bytes = compile_bsp(&entities, None).unwrap();
    let archive = ResourceArchive::parse(&bytes).unwrap();
    let vertices = archive.read(b"SVertexes", 1 << 20).unwrap().unwrap();
    let control = |i: usize| -> [f32; 5] {
        std::array::from_fn(|k| {
            let start = 44 * i + 4 * k;
            f32::from_le_bytes(vertices[start..start + 4].try_into().unwrap())
        })
    };
    assert_eq!(control(0), [48., 112., 48., 0., 0.]);
    assert_eq!(control(5), [112., 48., 80., 1. + 68f32.sqrt() / 8., 0.5]);
    let [x, y, z, u, v] = control(8);
    assert_eq!([x, y, z, v], [112., 48., 112., 1.]);
    assert!((u - (1. + 1.25f32.sqrt())).abs() < 0.00001);
    assert_eq!(
        archive.read(b"SBrushes", 1 << 20).unwrap().unwrap().len(),
        6 * 12
    );
}

#[test]
fn parallel_sloped_ends_keep_their_own_rims() {
    let mut entities = room(b"a0a0cc");
    entities[0].brushes.last_mut().unwrap()[4].points =
        [[48., 48., 32.], [112., 48., 64.], [48., 112., 32.]];
    let bytes = compile_bsp(&entities, None).unwrap();
    let archive = ResourceArchive::parse(&bytes).unwrap();
    let vertices = archive.read(b"SVertexes", 1 << 20).unwrap().unwrap();
    for (cap, base) in vertices.as_chunks::<{ 9 * 44 }>().0.iter().zip([80., 32.]) {
        for vertex in cap.as_chunks::<44>().0 {
            let x = f32::from_le_bytes(vertex[..4].try_into().unwrap());
            let z = f32::from_le_bytes(vertex[8..12].try_into().unwrap());
            assert!((z - (base + (x - 48.) * 0.5)).abs() < 0.001);
        }
    }
}

#[test]
fn mixed_curve_flags_select_one_role_per_side() {
    for format in [Format::V50, Format::V51] {
        let vertices = |flags, side: usize, extra, legacy_bugs| {
            let mut entities = room(flags);
            entities[0].brushes.last_mut().unwrap()[side]
                .overrides
                .as_mut()
                .unwrap()[1] |= extra;
            let bytes = compile_with_options(
                &entities,
                None,
                Default::default(),
                BspOptions {
                    format,
                    legacy_bugs,
                    ..Default::default()
                },
            )?;
            Ok::<_, String>(
                ResourceArchive::parse(&bytes)
                    .unwrap()
                    .read(b"SVertexes", 1 << 20)
                    .unwrap()
                    .unwrap(),
            )
        };
        let bend = vertices(b"a0a000", 0, 0, false).unwrap();
        assert_eq!(vertices(b"a0a000", 0, 0x4000, false).unwrap(), bend);
        assert_eq!(vertices(b"a0a000", 2, 0x8000, false).unwrap(), bend);
        for flags in [b"a0a00c", b"bbbb0c"] {
            assert_eq!(
                vertices(flags, 5, 0x40000, false).unwrap(),
                vertices(flags, 5, 0, false).unwrap()
            );
        }
        assert!(
            vertices(b"a0a000", 0, 0x8000, false)
                .unwrap_err()
                .contains("cap flags")
        );
        assert_eq!(vertices(b"a0a000", 0, 0x8000, true).unwrap().len(), 24 * 44);
    }
}

#[test]
fn invalid_curve_is_skipped_only_in_legacy_mode() {
    let mut crossed = room(b"a0a000");
    crossed[0].brushes.last_mut().unwrap()[1].points =
        [[80., 48., 48.], [112., 48., 112.], [80., 112., 48.]];
    for entities in [crossed, room(b"a0000c"), room(b"000000")] {
        assert!(
            compile_bsp(&entities, None)
                .unwrap_err()
                .contains("curved brush")
        );
        let bytes = compile_with_options(
            &entities,
            None,
            Default::default(),
            BspOptions {
                legacy_bugs: true,
                ..Default::default()
            },
        )
        .unwrap();
        let archive = ResourceArchive::parse(&bytes).unwrap();
        assert_eq!(
            archive.read(b"SVertexes", 1 << 20).unwrap().unwrap().len(),
            24 * 44
        );
    }
}

#[test]
fn v51_alternate_bend_cap_checks_the_last_horizontal_midpoint() {
    // Wine v51 +bsp: last horizontal midpoint has Y=52. The vertical
    // error is sqrt((48-z)^2 + 4^2), with a split threshold of 8.
    for (z, height, middle) in [(41., 11, 6.), (42., 9, 4.), (54., 9, 4.), (55., 11, 6.)] {
        let mut entities = room(b"a0a0d0");
        for p in &mut entities[0].brushes.last_mut().unwrap()[4].points {
            p[2] = z;
        }
        let bytes = compile_with_options(
            &entities,
            None,
            Default::default(),
            BspOptions {
                format: Format::V51,
                legacy_bugs: true,
                ..Default::default()
            },
        )
        .unwrap();
        let archive = ResourceArchive::parse(&bytes).unwrap();
        let surfaces = archive.read(b"SSurfaces", 1 << 20).unwrap().unwrap();
        let vertices = archive.read(b"SVertexes", 1 << 20).unwrap().unwrap();
        let word = |data: &[u8], i| u32::from_le_bytes(data[i..i + 4].try_into().unwrap());
        assert_eq!(
            [word(&surfaces, 56), word(&surfaces, 60)],
            [6, height],
            "z={z}"
        );
        let y = word(&surfaces, 52) as f32;
        for (row, offset) in [0., middle, (height - 1) as f32].into_iter().enumerate() {
            for col in 0..3 {
                let uv = f32::from_bits(word(&vertices, (row * 3 + col) * 44 + 24));
                assert_eq!(uv, (y + offset + 0.5) / 128., "z={z} row={row}");
            }
        }
    }
}

#[test]
fn alternate_cap_lighting_matches_standalone_wine() {
    use shinemap::{
        light::{LightOptions, VolumeOptions},
        slv::{Stages, relight_with_options},
    };
    let light = LightOptions {
        legacy_bugs: true,
        x87: true,
        ..Default::default()
    };
    let classic = [
        (b"0aa0dd", Format::V51, 0x879c8d1d96c8f088),
        (b"0aa0dd", Format::V50, 0x30a83c57a3decc50),
        (b"0adda0", Format::V51, 0x20871d48ecb56ff4),
        (b"0adda0", Format::V50, 0x145d997909a8def9),
        // A one-byte red difference at (37, 4) if the first interpolation
        // pass retains double precision normals.
        (b"dd0a0a", Format::V51, 0x2c4edc4cfed72078),
    ];
    let volume = [
        (b"a0a0dd", 0, 0xf346d49a0a9ca879),
        (b"dd0aa0", 1, 0x88dd7ffed013d871),
        // Fractional bounce origins change coverage after storing the
        // beam corners. Check both the direct and bounced lightmaps.
        (b"dda00a", 0, 0x0708b312b0ccbe3c),
        (b"dda00a", 1, 0x24f08538a089b810),
    ];
    for (flags, format, expected, volume) in classic
        .map(|(flags, format, hash)| (flags, format, hash, None))
        .into_iter()
        .chain(volume.map(|(flags, radiosity, hash)| {
            (
                flags,
                Format::V51,
                hash,
                Some(VolumeOptions {
                    radiosity,
                    ..Default::default()
                }),
            )
        }))
    {
        let light = LightOptions { volume, ..light };
        let mut entities = room(flags);
        entities.extend(
            parse_map(br#"{ "classname" "light" "origin" "122 82 114" "light" "80" }"#).unwrap(),
        );
        let brush = entities[0].brushes.last_mut().unwrap();
        brush[5].points = [[0., 0., 104.], [0., 1., 104.], [1., 0., 104.]];
        for (i, face) in brush.iter_mut().enumerate() {
            for p in &mut face.points {
                p[i / 2] = [48., 104., 52., 108., 32., 104.][i];
            }
        }
        let build = |light| {
            compile_with_options(
                &entities,
                None,
                Stages { vis: None, light },
                BspOptions {
                    format,
                    legacy_bugs: true,
                    ..Default::default()
                },
            )
            .unwrap()
        };
        let base = build(None);
        for bytes in [
            build(Some(light)),
            relight_with_options(&base, light, None).unwrap(),
        ] {
            let archive = ResourceArchive::parse(&bytes).unwrap();
            let data = archive.read(b"SLighting", 1 << 20).unwrap().unwrap();
            let hash = data.iter().fold(0xcbf29ce484222325u64, |h, &b| {
                (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
            });
            assert_eq!(hash, expected, "{format:?} {flags:?}");
        }
    }
}

// Same length-delimited FNV-1a as tests/parity.rs, excluding archive padding.
fn decoded_hash(bytes: &[u8]) -> u64 {
    let archive = ResourceArchive::parse(bytes).unwrap();
    let mut names: Vec<_> = archive.entries().iter().map(|e| e.name).collect();
    names.sort();
    let mut hash = 0xcbf29ce484222325u64;
    for name in names {
        let data = archive.read(name, 1 << 20).unwrap().unwrap();
        for byte in name
            .iter()
            .copied()
            .chain([0])
            .chain((data.len() as u64).to_le_bytes())
            .chain(data)
        {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }
    }
    hash
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with a_city_1.stx"]
fn original_sloped_curves() {
    // Wine +bsp -threads 1, v50 de64f7d6 and v51 3d07660b.
    let textures =
        PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap()).join("Textures");
    for (flags, hashes) in [
        (b"a0a000", [0x4b8309f1af780b0f, 0x6f4b7ded2f907627]),
        (b"a0a0cc", [0x2c8027d998507a3c, 0xcd2c9cad26318a67]),
        (b"a0a0dd", [0x76389709946aa256, 0x039f4f46c281206b]),
        (b"aab0cc", [0xa920ef92b91e3d9, 0xcd1bc62ddbf8cc12]),
        (b"bbbbcc", [0xa99fa602c26ed142, 0xaf7758a43eaa9404]),
        (b"bbbbdd", [0x184d556721b9d54, 0x2cf5685b500baa21]),
        (b"bbbbbb", [0x161f5a9caebf3634, 0x25fa984c39651029]),
        (b"aaaaac", [0x68492ebbfae84aa6, 0xa065d99242cd24ce]),
        (b"bbbbbc", [0x108df9ea5c53a4a0, 0xe58985337b76f315]),
        (b"cbbbbb", [0x46a932d18f53ac8f, 0x5847f482e8da6a6b]),
        (b"00000c", [0xe8f220a895c17b14, 0xf7edb6779c2d5b7]),
        (b"acac00", [0x3382d9d4114ec533, 0x503f6334849e8bf5]),
        (b"00acca", [0xb9b74315e438b783, 0x721913f58eb7af1d]),
        (b"00bcaa", [0x99483f03e0e2677b, 0x6c4f71a8a9e15aff]),
    ] {
        for (format, expected) in [Format::V50, Format::V51].into_iter().zip(hashes) {
            let bytes = compile_with_options(
                &room(flags),
                Some(&textures),
                Default::default(),
                BspOptions {
                    format,
                    legacy_bugs: true,
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(decoded_hash(&bytes), expected, "{format:?} {flags:?}");
        }
    }
}
