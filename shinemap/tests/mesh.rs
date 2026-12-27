use shinemap::{
    map::parse_map,
    slv::{compile_bsp, object_text},
    spck::ResourceArchive,
};
use std::{fs, path::PathBuf};

fn word(b: &[u8], i: usize) -> usize {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize
}
fn f(b: &[u8], i: usize) -> f32 {
    f32::from_bits(word(b, i) as u32)
}
type Mesh = (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>);

fn decoded_hash(bytes: &[u8]) -> u64 {
    let file = ResourceArchive::parse(bytes).unwrap();
    let mut names: Vec<_> = file.entries().iter().map(|e| e.name).collect();
    names.sort_unstable();
    let mut hash = 0xcbf29ce484222325u64;
    for name in names {
        let data = file.read(name, 1 << 26).unwrap().unwrap();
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
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with retail models"]
fn editor_preview_tracks_placed_meshes_across_bones() {
    let root = PathBuf::from(std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let mut room = parse_map(include_bytes!("fixtures/room.map")).unwrap();
    room.extend(
        parse_map(br#"{ classname map_model model players/baster.smd origin "80 80 20" }"#)
            .unwrap(),
    );
    let placed = meshes(&compile_bsp(&room, Some(&root.join("Textures"))).unwrap());
    assert!(placed.len() > 1);
    let obj =
        shinemap::slv::model_preview(&fs::read(root.join("models/players/baster.smd")).unwrap())
            .unwrap();
    let text = std::str::from_utf8(&obj).unwrap();
    let mut positions = text.lines().filter_map(|s| s.strip_prefix("v "));
    let mut faces = text
        .lines()
        .filter_map(|s| s.strip_prefix("f "))
        .flat_map(str::split_whitespace);
    let mut base = 1;
    for (_, _, vertices, indices) in placed {
        for v in vertices.as_chunks::<44>().0 {
            let mut xyz = positions.next().unwrap().split_whitespace();
            for (offset, origin) in [(4, 80.), (8, 20.), (0, 80.)] {
                let local = xyz.next().unwrap().parse::<f32>().unwrap();
                assert!((local + origin - f(v, offset)).abs() < 0.0001);
            }
            assert!(xyz.next().is_none());
        }
        for i in indices.as_chunks::<4>().0 {
            let index = base + word(i, 0);
            assert_eq!(faces.next().unwrap(), format!("{index}/{index}"));
        }
        base += vertices.len() / 44;
    }
    assert!(positions.next().is_none() && faces.next().is_none());
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with retail maps and effectors"]
fn compare_point_effects() {
    fn effects(bytes: &[u8]) -> Vec<[u8; 48]> {
        let a = ResourceArchive::parse(bytes).unwrap();
        let read = |k: &[u8]| a.read(k, 1 << 26).unwrap().unwrap();
        let t = read(b"STexInfo");
        read(b"SSurfaces")
            .as_chunks::<136>()
            .0
            .iter()
            .filter(|s| {
                let i = word(&s[..], 0) * 76 + 40;
                word(&s[..], 8) == 4
                    && matches!(
                        t[i..i + 32].split(|&v| v == 0).next().unwrap(),
                        b"LampFlareN90" | b"CoronaN02"
                    )
            })
            .map(|s| s[64..112].try_into().unwrap())
            .collect()
    }
    let root = PathBuf::from(std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let mut count = 0;
    for level in [
        "af",
        "prayer",
        "Cross",
        "Guards",
        "Orcstone",
        "Summoning",
        "towers",
    ] {
        let bytes = fs::read(root.join(format!("Maps/{level}.slv"))).unwrap();
        let objects = object_text(&bytes).unwrap();
        let mut room = parse_map(include_bytes!("fixtures/room.map")).unwrap();
        for face in room[0].brushes.iter_mut().flatten() {
            for p in face.points.iter_mut().flatten() {
                *p = (*p - 80.) * 128.;
            }
        }
        room.extend(
            parse_map(objects.strip_suffix(&[0]).unwrap())
                .unwrap()
                .into_iter()
                .filter(|e| {
                    e.properties
                        .contains(&(b"classname".as_slice(), b"map_effect".as_slice()))
                }),
        );
        let output = compile_bsp(&room, Some(&root.join("Textures"))).unwrap();
        let a = effects(&bytes);
        let b = effects(&output);
        assert_eq!(a.len(), b.len(), "{level}");
        for (i, (x, y)) in a.iter().zip(&b).enumerate() {
            for k in (0..48).step_by(4) {
                assert!(
                    word(x, k) == word(y, k),
                    "{level} effect {i} +{k}: {} vs {}",
                    f(x, k),
                    f(y, k)
                );
            }
        }
        count += b.len();
    }
    assert_eq!(count, 135);
}
fn meshes(bytes: &[u8]) -> Vec<Mesh> {
    let file = ResourceArchive::parse(bytes).unwrap();
    let read = |k: &[u8]| file.read(k, 1 << 26).unwrap().unwrap();
    let t = read(b"STexInfo");
    let vertices = read(b"SVertexes");
    let indices = read(b"SIndexes");
    let stride = if read(b"SHeader")[4] == 50 { 76 } else { 104 };
    read(b"SSurfaces")
        .as_chunks::<136>()
        .0
        .iter()
        .filter(|s| word(&s[..], 8) == 3)
        .map(|s| {
            let tex = word(s, 0) * stride;
            let v = word(s, 12) * 44;
            let i = word(s, 20) * 4;
            assert_eq!(word(s, 44), u32::MAX as usize);
            assert_eq!(word(s, 120), 1);
            (
                t[tex + 40..tex + 72].to_vec(),
                s[64..104].to_vec(),
                vertices[v..v + word(s, 16) * 44].to_vec(),
                indices[i..i + word(s, 24) * 4].to_vec(),
            )
        })
        .collect()
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with PONR.slv"]
fn recovered_ponr_model_rebuilds_every_placement() {
    let (original, output) = rebuild_ponr(Default::default(), None, "mesh");
    // Original v51 +bsp -threads 1, using the same recovered MAP and SMD.
    assert_eq!(decoded_hash(&output), 0x2faed7f799069d26);
    check_ponr_placements(&original, &output);
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with PONR.slv"]
fn recovered_ponr_coarse_bsp() {
    // Serial v51 Wine +bsp +vis with [LIGHT] LMResolution=64, excluding
    // SVisibility. The level uses seven atlas pages instead of 51.
    let (_, output) = rebuild_ponr(Default::default(), Some(64), "coarse");
    assert_eq!(decoded_hash(&output), 0xfba8ab20cdadd911);
}

fn rebuild_ponr(
    stages: shinemap::slv::Stages,
    lm_resolution: Option<u32>,
    tag: &str,
) -> (Vec<u8>, Vec<u8>) {
    use shinemap::slv::{AssetPaths, BspOptions, Format, compile_with_assets, decompile_map};
    use std::process::Command;
    let root = PathBuf::from(std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let level = root.join("Maps/PONR.slv");
    let original = fs::read(&level).unwrap();
    let map = decompile_map(&original).unwrap();
    let models = std::env::temp_dir().join(format!("shinemap-ponr-{tag}-{}", std::process::id()));
    fs::create_dir(&models).unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ShineMap"));
    cmd.arg("--recover-model")
        .arg(&level)
        .arg("Tank.smd")
        .arg(models.join("tank.smd"));
    assert!(cmd.output().unwrap().status.success());
    assert!(!cmd.output().unwrap().status.success());
    let output = compile_with_assets(
        &parse_map(&map.source).unwrap(),
        AssetPaths {
            textures: Some(&root.join("Textures")),
            models: Some(&models),
            ..Default::default()
        },
        stages,
        BspOptions {
            format: Format::V51,
            legacy_bugs: true,
            lm_resolution,
            ..Default::default()
        },
        None,
        None,
    );
    fs::remove_dir_all(models).unwrap();
    (original, output.unwrap())
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with PONR.slv; exact VIS and volume LIGHT"]
fn recovered_ponr_coarse_two_bounces() {
    use shinemap::{
        Workers,
        light::{LightOptions, VolumeOptions},
        slv::{Stages, relight_with_options},
        vis::VisOptions,
    };
    // Serial v51 Wine with [LIGHT] LMResolution=64 for both commands.
    let workers = Workers::new(4).unwrap();
    let lm_resolution = Some(64);
    let stages = Stages {
        vis: Some(VisOptions {
            workers,
            ..Default::default()
        }),
        light: None,
    };
    let (_, base) = rebuild_ponr(stages, lm_resolution, "coarse-vol");
    assert_eq!(decoded_hash(&base), 0x4317b2ab321abb98);
    let options = LightOptions {
        lm_resolution,
        volume: Some(VolumeOptions {
            radiosity: 2,
            ..Default::default()
        }),
        x87: true,
        legacy_bugs: true,
        workers,
        ..Default::default()
    };
    let textures =
        PathBuf::from(std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap()).join("Textures");
    let lit = relight_with_options(&base, options, Some(&textures)).unwrap();
    assert_eq!(decoded_hash(&lit), 0x92fca18415e0032f);
    let (_, combined) = rebuild_ponr(
        Stages {
            light: Some(options),
            ..stages
        },
        lm_resolution,
        "coarse-combined",
    );
    assert_eq!(decoded_hash(&combined), 0x92fca18415e0032f);
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with PONR.slv; expensive VIS and volume LIGHT"]
fn recovered_ponr_exact_vis_and_interior_beams() {
    use shinemap::{
        Workers,
        light::{LightOptions, VolumeOptions},
        slv::{Stages, relight_with_options},
        vis::VisOptions,
    };
    let workers = Workers::new(4).unwrap();
    let (_, base) = rebuild_ponr(
        Stages {
            vis: Some(VisOptions {
                workers,
                ..Default::default()
            }),
            light: None,
        },
        None,
        "volume",
    );
    assert_eq!(decoded_hash(&base), 0xacf87ee4edbc7921);
    let textures =
        PathBuf::from(std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap()).join("Textures");
    // Original v51 standalone +light -vol -radiosity N -threads 1.
    for (radiosity, rgb, expected) in [
        (0, [171, 169, 169], 0x5d255e9be689e9fc),
        (1, [255, 254, 254], 0x7c03ff02494ac958),
        (2, [255, 255, 255], 0x798c3c387db040ed),
    ] {
        let options = LightOptions {
            volume: Some(VolumeOptions {
                radiosity,
                ..Default::default()
            }),
            x87: true,
            legacy_bugs: true,
            workers,
            ..Default::default()
        };
        let lit = relight_with_options(&base, options, Some(&textures)).unwrap();
        let file = ResourceArchive::parse(&lit).unwrap();
        let data = file.read(b"SLighting", 1 << 24).unwrap().unwrap();
        // Surface 4494, t12/hole05y6: Wine reports zero coverage on the
        // entire rectangle but lights pixels inside the projected beam.
        let offset = (48 * 16384 + 2 * 128 + 10) * 3;
        assert_eq!(data[offset..offset + 3], rgb);
        if radiosity == 2 {
            // Before the clipping fixes this red channel rounded to 254.
            let red = (30 * 16384 + 23 * 128 + 109) * 3;
            assert_eq!(data[red], 255);
        }
        if radiosity == 0 {
            // Surfaces 1612 and 1631 sit directly behind linked flares.
            for (x, y) in [(123, 33), (124, 23)] {
                for row in y..y + 2 {
                    let start = (128 * row + x) * 3;
                    assert_eq!(data[start..start + 9], [0; 9]);
                }
            }
        }
        assert_eq!(decoded_hash(&lit), expected, "radiosity {radiosity}");
    }
}

fn check_ponr_placements(original: &[u8], output: &[u8]) {
    assert_eq!(object_text(original).unwrap(), object_text(output).unwrap());
    let old = meshes(original);
    let new = meshes(output);
    assert_eq!((old.len(), new.len()), (4, 4));
    for (i, (a, b)) in old.iter().zip(new).enumerate() {
        assert_eq!(a.0, b.0);
        assert_eq!(a.3, b.3);
        assert_eq!((a.2.len(), b.2.len()), (144 * 44, 144 * 44));
        for (u, v) in a.2.as_chunks::<44>().0.iter().zip(b.2.as_chunks::<44>().0) {
            if i < 3 {
                assert_eq!(&u[..40], &v[..40]);
            }
            assert_eq!(&u[12..20], &v[12..20]);
            for k in [0, 4, 8] {
                assert!((f(u, k) - f(v, k)).abs() <= 0.000245);
                assert!((f(u, k + 28) - f(v, k + 28)).abs() <= 1e-7);
            }
        }
    }
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with Cross and monk_1.smd"]
fn recovered_cross_keeps_mesh_and_point_flares() {
    use shinemap::slv::{AssetPaths, BspOptions, compile_with_assets, decompile_map};
    let root = PathBuf::from(std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let original = fs::read(root.join("Maps/Cross.slv")).unwrap();
    let map = decompile_map(&original).unwrap();
    assert_eq!((map.brushes, map.patches), (1432, 316));

    // The local edition lacks decor/viz01.smd. Its embedded mesh matches
    // monk_1.smd with a different scale in the uncompressed model header.
    let mut model = fs::read(root.join("models/monk_1.smd")).unwrap();
    let archive = ResourceArchive::parse(&model).unwrap();
    let info = archive.find(b"MModelInfo").unwrap();
    assert_eq!((info.compression, info.stored_size), (0, 168));
    let scale = info.file_offset as usize + 160;
    assert_eq!(f(&model, scale), 1.8);
    model[scale..scale + 4].copy_from_slice(&1.45f32.to_le_bytes());
    let models = std::env::temp_dir().join(format!("shinemap-cross-{}", std::process::id()));
    fs::create_dir(&models).unwrap();
    fs::create_dir(models.join("decor")).unwrap();
    fs::write(models.join("decor/viz01.smd"), model).unwrap();
    let entities = parse_map(&map.source).unwrap();
    let compile = |format| {
        compile_with_assets(
            &entities,
            AssetPaths {
                textures: Some(&root.join("Textures")),
                models: Some(&models),
                ..Default::default()
            },
            Default::default(),
            BspOptions {
                format,
                legacy_bugs: true,
                ..Default::default()
            },
            None,
            None,
        )
    };
    let output = compile(shinemap::slv::Format::V50);
    // The v51 Wine run used the recovered SMD. Cluster 627 keeps one
    // reference even though all its portal windings were discarded.
    let recovered = shinemap::slv::recover_model(&original, b"decor/viz01.smd").unwrap();
    fs::write(models.join("decor/viz01.smd"), recovered).unwrap();
    let extended = compile(shinemap::slv::Format::V51);
    fs::remove_dir_all(models).unwrap();
    assert_eq!(decoded_hash(&extended.unwrap()), 0xd40426c3cbbc2208);
    let output = output.unwrap();
    assert_eq!(
        object_text(&original).unwrap(),
        object_text(&output).unwrap()
    );
    let [old] = meshes(&original)
        .try_into()
        .unwrap_or_else(|_: Vec<Mesh>| panic!("expected one original mesh"));
    let [new] = meshes(&output)
        .try_into()
        .unwrap_or_else(|_: Vec<Mesh>| panic!("expected one rebuilt mesh"));
    assert_eq!(old.0, new.0);
    assert_eq!(old.3, new.3);
    assert_eq!((new.2.len(), new.3.len()), (286 * 44, 1254 * 4));
    assert_eq!(old.2.len(), new.2.len());
    for (a, b) in old
        .2
        .as_chunks::<44>()
        .0
        .iter()
        .zip(new.2.as_chunks::<44>().0)
    {
        assert_eq!(&a[..40], &b[..40]);
    }
    let file = ResourceArchive::parse(&output).unwrap();
    // Inside fog intersections on both walls retain the stored float;
    // snapping them again at T-junction repair gives -6.125.
    let vertices = file.read(b"SVertexes", 1 << 24).unwrap().unwrap();
    for i in [12824, 12826] {
        assert_eq!(f(&vertices, i * 44 + 8), -6.1052628);
    }
    let surfaces = file.read(b"SSurfaces", 1 << 24).unwrap().unwrap();
    assert_eq!(
        surfaces
            .as_chunks::<136>()
            .0
            .iter()
            .filter(|s| word(&s[..], 8) == 4)
            .count(),
        60
    );
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with retail maps and models"]
fn compare_embedded_models() {
    let root = PathBuf::from(std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let mut total = 0;
    for level in ["blade", "ruiner", "prayer", "rng", "run_ctf"] {
        let bytes = fs::read(root.join(format!("Maps/{level}.slv"))).unwrap();
        let objects = object_text(&bytes).unwrap();
        let mut room = parse_map(include_bytes!("fixtures/room.map")).unwrap();
        // Enclose the archived origins without moving the models themselves.
        for face in room[0].brushes.iter_mut().flatten() {
            for p in face.points.iter_mut().flatten() {
                *p = (*p - 80.) * 64.;
            }
        }
        room.extend(
            parse_map(objects.strip_suffix(&[0]).unwrap())
                .unwrap()
                .into_iter()
                .filter(|e| {
                    e.properties
                        .contains(&(b"classname".as_slice(), b"map_model".as_slice()))
                }),
        );
        let output = compile_bsp(&room, Some(&root.join("Textures"))).unwrap();
        let original = meshes(&bytes);
        let rebuilt = meshes(&output);
        assert_eq!(original.len(), rebuilt.len(), "{level}");
        let mut max_error = [0f32; 3];
        let mut mismatches = [0usize; 3];
        for (i, (a, b)) in original.iter().zip(&rebuilt).enumerate() {
            assert_eq!(a.0, b.0, "{level} material {i}");
            assert_eq!(a.3, b.3, "{level} triangles {i}");
            assert_eq!(a.2.len(), b.2.len());
            for k in (0..40).step_by(4) {
                mismatches[0] += usize::from(word(&a.1, k) != word(&b.1, k));
                max_error[0] = max_error[0].max((f(&a.1, k) - f(&b.1, k)).abs());
            }
            for (p, q) in a.2.as_chunks::<44>().0.iter().zip(b.2.as_chunks::<44>().0) {
                assert_eq!(p[12..20], q[12..20], "{level} uv {i}");
                for k in [0, 4, 8, 28, 32, 36] {
                    let group = if k < 12 { 1 } else { 2 };
                    mismatches[group] += usize::from(word(p, k) != word(q, k));
                    max_error[group] = max_error[group].max((f(p, k) - f(q, k)).abs());
                }
            }
        }
        total += original.len();
        eprintln!(
            "{level}: {} meshes; differing bounds/position/normal words {mismatches:?}, max differences {max_error:?}",
            original.len()
        );
        assert_eq!(
            mismatches, [0; 3],
            "{level}: expected bit-exact SMD geometry"
        );
    }
    assert_eq!(total, 193);
}
