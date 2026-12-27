use shinemap::{
    map::parse_map,
    slv::{BspOptions, Format, compile_with_options, decompile_map, object_text, update_objects},
    spck::ResourceArchive,
};
use std::{fs, path::Path, process::Command};

fn brush_contents(bytes: &[u8]) -> Vec<u32> {
    ResourceArchive::parse(bytes)
        .unwrap()
        .read(b"SBrushes", 1 << 24)
        .unwrap()
        .unwrap()
        .as_chunks::<12>()
        .0
        .iter()
        .map(|r| u32::from_le_bytes(r[8..].try_into().unwrap()))
        .collect()
}

#[test]
fn v50_recovery_preserves_trans_on_visible_inline_faces() {
    use shinemap::slv::update_objects_with_options;
    let mut entities = parse_map(include_bytes!("fixtures/room.map")).unwrap();
    entities.extend(parse_map(include_bytes!("fixtures/door.inc")).unwrap());
    let recover = BspOptions {
        keep_v50_contents: true,
        ..Default::default()
    };
    for (stored, normal) in [
        (1, 0x1800_0002),
        (0x0800_0001, 0x1800_0002),
        (0x0800_0008, 0x1800_0008),
        (0x0800_0020, 0x1800_0020),
        (0x0800_0040, 0x1800_0040),
    ] {
        for face in &mut entities[2].brushes[0] {
            face.overrides = Some([stored, 0x10, 0]);
        }
        let compile = |options| compile_with_options(&entities, None, Default::default(), options);
        let standard = compile(Default::default()).unwrap();
        let bytes = compile(recover).unwrap();
        assert_eq!(brush_contents(&standard).last(), Some(&normal));
        assert_eq!(brush_contents(&bytes).last(), Some(&(stored as u32)));
        let textures = |data: &[u8]| {
            ResourceArchive::parse(data)
                .unwrap()
                .read(b"STexInfo", 1 << 20)
                .unwrap()
                .unwrap()
        };
        assert_eq!(textures(&bytes), textures(&standard));
        assert!(update_objects(&bytes, &entities).is_err());
        assert!(
            update_objects_with_options(&bytes, &entities, None, recover)
                .unwrap()
                .bytes
                == bytes
        );
    }
    for options in [
        BspOptions {
            format: Format::V51,
            ..recover
        },
        BspOptions {
            full_detail: true,
            ..recover
        },
    ] {
        assert!(compile_with_options(&entities, None, Default::default(), options).is_err());
    }
}

#[test]
fn v50_recovery_leaves_mixed_and_unsupported_contents_alone() {
    let mut entities = parse_map(include_bytes!("fixtures/room.map")).unwrap();
    entities.extend(parse_map(include_bytes!("fixtures/door.inc")).unwrap());
    for (first, last) in [(1, 0x0800_0001), (0x0800_0020, 0x0800_0008), (0x20, 0x20)] {
        let sides = &mut entities[2].brushes[0];
        for side in &mut *sides {
            side.overrides = Some([first, 0x10, 0]);
        }
        sides.last_mut().unwrap().overrides = Some([last, 0x10, 0]);
        let compile = |keep_v50_contents| {
            compile_with_options(
                &entities,
                None,
                Default::default(),
                BspOptions {
                    keep_v50_contents,
                    ..Default::default()
                },
            )
            .unwrap()
        };
        let normal = compile(false);
        assert_ne!(brush_contents(&normal).last(), Some(&(first as u32)));
        assert!(normal == compile(true));
    }
}

#[test]
fn cli_rejects_recovery_outside_v50_bsp() {
    let preview = Command::new(env!("CARGO_BIN_EXE_ShineMap"))
        .args([
            "--keep-v50-contents",
            "--dry-run",
            "+bsp",
            "-onlyobjs",
            "room.map",
        ])
        .output()
        .unwrap();
    assert!(preview.status.success());
    assert!(String::from_utf8_lossy(&preview.stdout).contains("keep_v50_contents: true"));
    for args in [
        &["+light", "room.slv"][..],
        &["--format", "51", "+bsp", "room.map"],
        &["+bsp", "-fulldetail", "room.map"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_ShineMap"))
            .args(["--keep-v50-contents", "--dry-run"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("--keep-v50-contents requires"),
            "{args:?}"
        );
    }
}

#[test]
fn recover_world_door_and_patch_in_both_formats() {
    let mut entities = parse_map(include_bytes!("fixtures/room.map")).unwrap();
    entities.extend(parse_map(include_bytes!("fixtures/door.inc")).unwrap());
    let source = concat!("{", include_str!("fixtures/arch.inc"), "}");
    entities[0].patches = parse_map(source.as_bytes()).unwrap().remove(0).patches;
    for face in &mut entities[2].brushes[0] {
        face.texture = [17., -13., 90., 0.5, -2.];
        face.overrides = Some([1, 1, 77]);
    }
    for format in [Format::V50, Format::V51] {
        let options = BspOptions {
            format,
            ..Default::default()
        };
        let bytes = compile_with_options(&entities, None, Default::default(), options).unwrap();
        let map = decompile_map(&bytes).unwrap();
        assert_eq!(
            (map.brushes, map.patches, map.fallbacks, map.approximations),
            (7, 1, 0, 0)
        );
        assert!(map.collapsed.is_empty());
        let recovered = parse_map(&map.source).unwrap();
        assert_eq!(
            recovered[0].patches[0].points,
            entities[0].patches[0].points
        );
        assert_eq!(recovered[2].properties, entities[2].properties);
        assert_eq!(
            recovered[2].brushes[0][0].texture,
            [17., -13., 90., 0.5, -2.]
        );
        assert_eq!(recovered[2].brushes[0][0].overrides, Some([1, 1, 77]));
        assert!(update_objects(&bytes, &recovered).unwrap() == bytes);
        let rebuilt = compile_with_options(&recovered, None, Default::default(), options).unwrap();
        assert_eq!(object_text(&bytes).unwrap(), object_text(&rebuilt).unwrap());
        for name in [b"SBrushes".as_slice(), b"SModels", b"SVertexes"] {
            let read = |b: &[u8]| {
                ResourceArchive::parse(b)
                    .unwrap()
                    .read(name, 1 << 20)
                    .unwrap()
                    .unwrap()
            };
            assert!(read(&bytes) == read(&rebuilt), "{format:?} {name:?}");
        }
    }
}

#[test]
fn cli_requires_fresh_output_and_valid_geometry_lumps() {
    let root = std::env::temp_dir().join(format!("shinemap-decompile-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let src = root.join("room.slv");
    let out = root.join("room.map");
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_ShineMap"))
            .arg("--decompile-map")
            .arg(&src)
            .arg(&out)
            .output()
            .unwrap()
    };
    let entities = parse_map(include_bytes!("fixtures/room.map")).unwrap();
    let mut bytes = shinemap::slv::compile_bsp(&entities, None).unwrap();
    let offset = bytes.windows(11).position(|s| s == b"SBrushSides").unwrap();
    bytes[offset] = b'X';
    fs::write(&src, &bytes).unwrap();
    assert!(!run().status.success());
    assert!(!out.exists());
    bytes[offset] = b'S';
    fs::write(&src, bytes).unwrap();
    assert!(run().status.success());
    assert!(!run().status.success());
    assert_eq!(
        parse_map(&fs::read(out).unwrap()).unwrap()[0].brushes.len(),
        6
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with shipped maps and textures"]
fn recovered_spawn_maps_keep_objects_brush_bounds_and_patch_controls() {
    fn geometry(bytes: &[u8]) -> (Vec<[f32; 6]>, Vec<Vec<u8>>) {
        let archive = ResourceArchive::parse(bytes).unwrap();
        let read = |key| archive.read(key, 1 << 24).unwrap().unwrap();
        let word = |data: &[u8], i| u32::from_le_bytes(data[i..][..4].try_into().unwrap()) as usize;
        let planes = read(b"SPlanes");
        let sides = read(b"SBrushSides");
        let bounds = read(b"SBrushes")
            .as_chunks::<12>()
            .0
            .iter()
            .map(|brush| {
                std::array::from_fn(|i| {
                    let plane = word(&sides, (word(brush, 0) + i) * 8);
                    f32::from_bits(word(&planes, plane * 20 + 12) as u32)
                })
            })
            .collect();
        let vertices = read(b"SVertexes");
        let mut grids = Vec::new();
        for surface in read(b"SSurfaces")
            .as_chunks::<136>()
            .0
            .iter()
            .filter(|&s| word(s, 8) == 2)
        {
            let mut grid = surface[128..136].to_vec();
            let start = word(surface, 12);
            for i in start..start + word(surface, 16) {
                grid.extend_from_slice(&vertices[i * 44..][..20]);
            }
            grids.push(grid);
        }
        grids.sort_unstable();
        (bounds, grids)
    }

    let root = std::path::PathBuf::from(std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    for (name, format, brushes, patches) in [
        ("esut", Format::V50, 597, 74),
        ("ruiner", Format::V50, 576, 27),
        ("Site667", Format::V50, 254, 11),
        ("halls", Format::V51, 1164, 330),
    ] {
        let original = fs::read(root.join(format!("Maps/{name}.slv"))).unwrap();
        let map = decompile_map(&original).unwrap();
        if name == "ruiner" {
            assert_eq!(map.restored_solids, [89, 168]);
        } else {
            assert!(map.restored_solids.is_empty(), "{name}");
        }
        let rebuilt = compile_with_options(
            &parse_map(&map.source).unwrap(),
            Some(&root.join("Textures")),
            Default::default(),
            BspOptions {
                format,
                legacy_bugs: true,
                keep_v50_contents: format == Format::V50,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            object_text(&original).unwrap(),
            object_text(&rebuilt).unwrap(),
            "{name}"
        );
        let (a, x) = geometry(&original);
        let (b, y) = geometry(&rebuilt);
        assert_eq!(
            brush_contents(&original),
            brush_contents(&rebuilt),
            "{name}"
        );
        assert_eq!(
            (a.len(), b.len(), x.len()),
            (brushes, brushes, patches),
            "{name}"
        );
        assert!(x == y, "{name}: changed patch dimensions or XYZ/ST");
        for (i, (old, new)) in a.iter().zip(b).enumerate() {
            assert!(
                old.iter().zip(new).all(|(p, q)| (p - q).abs() < 0.01),
                "{name} brush {i}: {old:?} vs {new:?}"
            );
        }
    }
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with loose SLVs"]
fn shipped_collision_brushes_and_patch_grids() {
    let root = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap();
    let mut counts = (0, 0, 0);
    let mut off_axis = 0;
    for entry in fs::read_dir(Path::new(&root).join("Maps")).unwrap() {
        let path = entry.unwrap().path();
        if !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("slv"))
        {
            continue;
        }
        let bytes = fs::read(&path).unwrap();
        let map = decompile_map(&bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let entities = parse_map(&map.source).unwrap();
        assert_eq!(
            map.brushes,
            entities.iter().map(|e| e.brushes.len()).sum::<usize>()
        );
        assert_eq!(
            map.patches,
            entities.iter().map(|e| e.patches.len()).sum::<usize>()
        );
        let archive = ResourceArchive::parse(&bytes).unwrap();
        let brushes = archive.read(b"SBrushes", 8192 * 12).unwrap().unwrap();
        assert_eq!(map.brushes + map.collapsed.len(), brushes.len() / 12);
        counts.0 += 1;
        counts.1 += map.brushes;
        counts.2 += map.collapsed.len();
        assert_eq!(
            map.approximations,
            map.off_axis_projections,
            "{}",
            path.display()
        );
        off_axis += map.off_axis_projections;
    }
    assert_eq!(counts, (31, 36348, 5));
    assert_eq!(off_axis, 370);
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with all Gold levels and assets"]
fn recovered_levels_keep_collision_contents_and_accept_full_object_updates() {
    use shinemap::slv::{
        AssetPaths, compile_with_assets, recover_model, update_objects_with_assets,
    };
    let data = std::path::PathBuf::from(std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let models = std::env::temp_dir().join(format!("shinemap-recovered-{}", std::process::id()));
    fs::create_dir(&models).unwrap();
    fs::create_dir(models.join("decor")).unwrap();
    let mut count = 0;
    for entry in fs::read_dir(data.join("Maps")).unwrap() {
        let path = entry.unwrap().path();
        if !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("slv"))
        {
            continue;
        }
        let name = path.file_stem().unwrap().to_str().unwrap();
        let original = fs::read(&path).unwrap();
        let archive = ResourceArchive::parse(&original).unwrap();
        let format = match archive.read(b"SHeader", 4096).unwrap().unwrap()[4] {
            50 => Format::V50,
            51 => Format::V51,
            v => panic!("{name}: unexpected version {v}"),
        };
        let missing = match name {
            "Cross" => Some("decor/viz01.smd"),
            "PONR" => Some("tank.smd"),
            _ => None,
        };
        if let Some(model) = missing {
            fs::write(
                models.join(model),
                recover_model(&original, model.as_bytes()).unwrap(),
            )
            .unwrap();
        }
        let assets = AssetPaths {
            textures: Some(&data.join("Textures")),
            models: missing.map(|_| models.as_path()),
            ..Default::default()
        };
        let options = BspOptions {
            format,
            legacy_bugs: true,
            keep_v50_contents: format == Format::V50,
            ..Default::default()
        };
        let map = decompile_map(&original).unwrap();
        let entities = parse_map(&map.source).unwrap();
        let bsp = compile_with_assets(&entities, assets, Default::default(), options, None, None)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let mut expected = brush_contents(&original);
        for &i in map.collapsed.iter().rev() {
            expected.remove(i);
        }
        assert_eq!(brush_contents(&bsp), expected, "{name}");
        assert_eq!(
            object_text(&bsp).unwrap(),
            object_text(&original).unwrap(),
            "{name}"
        );
        let updated = update_objects_with_assets(&bsp, &entities, assets, options)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(updated.bytes == bsp, "{name}: unchanged object update");
        count += expected.len();
    }
    fs::remove_dir_all(models).unwrap();
    assert_eq!(count, 36348);
}
