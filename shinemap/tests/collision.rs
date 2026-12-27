use shinemap::{
    map::parse_map,
    slv::{compile_collision, object_text, update_objects},
    spck::ResourceArchive,
};
use std::{fs, process::Command};

const ROOM: &[u8] = include_bytes!("fixtures/room.map");

fn int(data: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes(data[offset..offset + 4].try_into().unwrap())
}

#[test]
fn room_disk_layout_and_object_roundtrip() {
    let source = parse_map(ROOM).unwrap();
    let bytes = compile_collision(&source).unwrap();
    let archive = ResourceArchive::parse(&bytes).unwrap();
    let read = |name: &str| archive.read(name.as_bytes(), 1 << 20).unwrap().unwrap();
    assert_eq!(read("SHeader"), b"SBSP\x32\0\0\0");
    assert_eq!(archive.entries().len(), 14);
    for entry in archive.entries() {
        assert_eq!(
            entry.compression,
            if entry.name == b"SHeader" { 0 } else { 2 }
        );
    }
    let nodes = read("SNodes");
    let leaves = read("SLeafs");
    let refs = read("SLeafBrushes");
    assert_eq!(nodes.len(), 6 * 36);
    assert_eq!(leaves.len(), 8 * 48);
    assert_eq!(int(&leaves, 44), 1);
    assert_eq!((int(&nodes, 12), int(&nodes, 24)), (8, 152));
    let mut ids = Vec::new();
    for (i, node) in nodes.as_chunks::<36>().0.iter().enumerate() {
        assert_eq!(int(node, 0) & 1, 0);
        for offset in [4, 8] {
            let child = int(node, offset);
            assert!(child < -1 || child > i as i32);
            ids.push(child);
        }
    }
    ids.sort();
    assert_eq!(ids, [-8, -7, -6, -5, -4, -3, -2, 1, 2, 3, 4, 5]);
    let mut referenced = [false; 6];
    for leaf in &leaves.as_chunks::<48>().0[1..] {
        let start = u16::from_le_bytes([leaf[40], leaf[41]]) as usize;
        let count = u16::from_le_bytes([leaf[42], leaf[43]]) as usize;
        for i in start..start + count {
            referenced[int(&refs, i * 4) as usize] = true;
        }
        if int(leaf, 0) == 0 {
            assert_eq!(count, 0);
            assert_eq!((int(leaf, 8), int(leaf, 20)), (16, 144));
        } else {
            assert_eq!(int(leaf, 0), -1);
            assert_eq!(int(leaf, 44), 1);
        }
    }
    assert!(referenced.into_iter().all(|v| v));
    assert_eq!(read("SBrushes").len(), 6 * 12);
    assert_eq!(read("SBrushSides").len(), 36 * 8);
    let model = read("SModels");
    assert_eq!(model.len(), 56);
    assert_eq!(int(&model, 52), 6);
    assert_eq!(int(&model, 12), 160f32.to_bits() as i32);
    assert_eq!(read("SSurfaces"), Vec::<u8>::new());
    let rebuilt = update_objects(&bytes, &source).unwrap();
    assert_eq!(object_text(&rebuilt).unwrap(), read("SObjects"));
}

#[test]
fn sloping_detail_keeps_bevels_and_remapped_leaf_reference() {
    let mut source = parse_map(ROOM).unwrap();
    let mut detail = parse_map(include_bytes!("fixtures/brush.map"))
        .unwrap()
        .remove(0)
        .brushes
        .remove(0);
    detail[5].points = [[64., 0., 0.], [0., 0., 64.], [0., 64., 0.]];
    detail.remove(3);
    detail.remove(1);
    for face in &mut detail {
        face.overrides = Some([0x0800_0001, 0, 0]);
        for value in face.points.iter_mut().flatten() {
            *value += 32.;
        }
    }
    source[0].brushes.push(detail);
    let bytes = compile_collision(&source).unwrap();
    assert!(update_objects(&bytes, &source).is_ok());
    let archive = ResourceArchive::parse(&bytes).unwrap();
    let read = |name: &str| archive.read(name.as_bytes(), 1 << 20).unwrap().unwrap();
    let brushes = read("SBrushes");
    assert_eq!(
        (int(&brushes, 0), int(&brushes, 4), int(&brushes, 8)),
        (0, 7, 0x0800_0001)
    );
    let sides = read("SBrushSides");
    let planes = read("SPlanes");
    for i in 0..6 {
        let plane = int(&sides, i * 8) as usize * 20;
        assert_eq!(int(&planes, plane + 16), (i / 2) as i32);
    }
    let leaves = read("SLeafs");
    let open = leaves.as_chunks::<48>().0[1..]
        .iter()
        .find(|l| int(*l, 0) == 0)
        .unwrap();
    let offset = u16::from_le_bytes([open[40], open[41]]) as usize;
    assert_eq!(int(&read("SLeafBrushes"), offset * 4), 0);
    assert_eq!(int(open, 44), 0x0800_0001);
}

#[test]
fn collision_rejects_leaks_and_unsupported_geometry() {
    let mut source = parse_map(ROOM).unwrap();
    let ceiling = source[0].brushes.pop().unwrap();
    assert!(compile_collision(&source).unwrap_err().contains("leak"));
    source[1].brushes.push(ceiling);
    // Moving the ceiling to an inline model cannot seal the structural BSP.
    assert!(compile_collision(&source).unwrap_err().contains("leak"));
    let mut source = parse_map(ROOM).unwrap();
    source[0].brushes[0][0].overrides = Some([0x100, 0, 0]);
    assert!(compile_collision(&source).unwrap_err().contains("curved"));
}

#[test]
fn legacy_leak_fallback_requires_no_vis_or_leaktest() {
    use shinemap::slv::{BspOptions, Format, Stages, compile_with_options};
    let mut source = parse_map(ROOM).unwrap();
    source[0].brushes.pop();
    for format in [Format::V50, Format::V51] {
        let legacy = BspOptions {
            format,
            legacy_bugs: true,
            ..Default::default()
        };
        let compile = |options, vis| {
            compile_with_options(&source, None, Stages { vis, light: None }, options)
        };
        assert!(compile(legacy, None).is_ok());
        for (options, vis) in [
            (
                BspOptions {
                    leak_test: true,
                    ..legacy
                },
                None,
            ),
            (
                BspOptions {
                    format,
                    ..Default::default()
                },
                None,
            ),
            (legacy, Some(Default::default())),
        ] {
            assert!(compile(options, vis).unwrap_err().contains("leak"));
        }
    }
}

#[test]
fn legacy_volume_requires_portals_even_for_trace_lighting() {
    use shinemap::{
        light::{LightOptions, VolumeOptions},
        slv::{BspOptions, Format, Stages, compile_with_options},
    };
    let mut leak = parse_map(ROOM).unwrap();
    leak[0].brushes.pop();
    let mut no_seed = parse_map(ROOM).unwrap();
    no_seed.truncate(1);
    for source in [leak, no_seed] {
        let compile = |volume| {
            compile_with_options(
                &source,
                None,
                Stages {
                    vis: None,
                    light: Some(LightOptions {
                        volume,
                        ..Default::default()
                    }),
                },
                BspOptions {
                    format: Format::V51,
                    legacy_bugs: true,
                    ..Default::default()
                },
            )
        };
        compile(None).unwrap();
        for (trace_light, no_stitching) in [(false, false), (true, false), (false, true)] {
            let err = compile(Some(VolumeOptions {
                trace_light,
                no_stitching,
                ..Default::default()
            }))
            .unwrap_err();
            assert!(err.contains("LoadPortals: couldn't read"), "{err}");
        }
    }
}

#[test]
fn cli_creates_only_fresh_collision_files() {
    let dir = std::env::temp_dir().join(format!("shinemap-collision-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let output = dir.join("room.slv");
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_ShineMap"))
            .args(["--export-collision", "tests/fixtures/room.map"])
            .arg(&output)
            .output()
            .unwrap()
    };
    assert!(run().status.success());
    assert!(object_text(&fs::read(&output).unwrap()).is_ok());
    fs::write(&output, "keep").unwrap();
    assert!(!run().status.success());
    assert_eq!(fs::read(&output).unwrap(), b"keep");
    fs::remove_dir_all(dir).unwrap();
}
