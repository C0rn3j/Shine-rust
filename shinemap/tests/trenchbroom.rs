use shinemap::{
    map::{parse_map, restore_patch_headers, write_map},
    slv::{BspOptions, Format, Stages, compile_with_options, decompile_map, update_objects},
    vis::VisOptions,
};

#[test]
fn editor_room_retains_projection_flags_and_patch_in_both_formats() {
    let source = include_bytes!("../trenchbroom/room.map");
    let header = b"// Game: Shine\n// Format: Quake3 (legacy)\n";
    assert!(source.starts_with(header));
    let entities = parse_map(source).unwrap();
    assert!(write_map(&entities).unwrap().starts_with(header));
    let world = &entities[0];
    assert_eq!(world.brushes.len(), 6);
    let face = world.brushes[0]
        .iter()
        .find(|f| f.overrides.is_some())
        .unwrap();
    assert_eq!(face.material, b"a_city_1/Vil1");
    assert_eq!(face.texture, [7., -3., 30., 0.5, 0.5]);
    assert_eq!(face.overrides, Some([1, 2, 77]));
    assert_eq!(world.patches[0].points[4], [80., 80., 112., 0., 1.]);
    for format in [Format::V50, Format::V51] {
        let stages = Stages {
            vis: Some(VisOptions {
                fast: true,
                ..Default::default()
            }),
            light: Some(Default::default()),
        };
        let slv = compile_with_options(
            &entities,
            None,
            stages,
            BspOptions {
                format,
                ..Default::default()
            },
        )
        .unwrap();
        let exported = decompile_map(&slv).unwrap();
        assert_eq!(exported.nonzero_patch_headers, 0);
        assert!(exported.source.starts_with(header));
        let recovered = parse_map(&exported.source).unwrap();
        assert!(update_objects(&slv, &recovered).unwrap() == slv);
    }
}

#[test]
fn warn_about_patch_flags_lost_on_editor_save() {
    let source = include_str!("../trenchbroom/room.map").replace("3 3 0 0 0", "3 3 32 77 0");
    let entities = parse_map(source.as_bytes()).unwrap();
    let slv = shinemap::slv::compile_bsp(&entities, None).unwrap();
    let exported = decompile_map(&slv).unwrap();
    assert_eq!(exported.nonzero_patch_headers, 1);
    let recovered = parse_map(&exported.source).unwrap();
    assert_eq!(recovered[0].patches[0].parameters, [32., 77., 0.]);
}

#[test]
fn restore_by_grid_preserves_edits_and_header_spelling() {
    let old = b"{ classname worldspawn
        { patchDef2 { tile (1 1 16777217 33.9999999 077) (((1 2 3 0 0))) } }
        { patchDef2 { tile (1 1 64 -3 0) (((1 2 3 0 1))) } } }";
    let edited = b"// editor output\r\n{ classname worldspawn\nmessage \"new \xff\"
        { patchDef2 { tile (1 1 64 -3.0 0) (((1 2 3 0 1))) } }
        { patchDef2 { new (1 1 0 0 0) (((1 2 3 0 0))) } }
        { patchDef2 { tile (1 1 0 /* keep */ \"0\" -0) (((1 2 3 -0 0))) } } }";
    let (result, count) = restore_patch_headers(old, edited).unwrap();
    assert_eq!(count, 1);
    let mut expected = edited.to_vec();
    let start = expected.windows(4).position(|w| w == b"0 /*").unwrap();
    expected.splice(
        start..start + b"0 /* keep */ \"0\" -0".len(),
        b"16777217 /* keep */ \"33.9999999\" 077".iter().copied(),
    );
    assert_eq!(result, expected);
    assert_eq!(restore_patch_headers(old, &result).unwrap(), (expected, 0));
}

#[test]
fn reject_missing_ambiguous_or_conflicting_patch_headers() {
    let patch = "{ patchDef2 { tile (1 1 0 0 0) (((1 2 3 0 1))) } }";
    let flagged = patch.replace("1 1 0 0 0", "1 1 5 6 7");
    let map = |p: &str| format!("{{ classname func_wall\ntargetname a\n{p} }}");
    let old = map(&flagged);
    let edited = map(patch);
    for changed in [
        map(""),
        edited.replace("tile", "brick"),
        edited.replace("targetname a", "targetname b"),
        edited.replace("1 2 3", "1 2 4"),
        edited.replace("3 0 1", "3 0 2"),
        edited.replace("1 1 0 0 0", "1 1 0 2 0"),
        map(&patch.repeat(2)),
    ] {
        assert!(
            restore_patch_headers(old.as_bytes(), changed.as_bytes()).is_err(),
            "{changed}"
        );
    }
    for duplicate in [format!("{patch}{flagged}"), format!("{flagged}{patch}")] {
        assert!(
            restore_patch_headers(map(&duplicate).as_bytes(), edited.as_bytes())
                .unwrap_err()
                .contains("ambiguous")
        );
    }
}

#[test]
fn restore_editor_room_cli_requires_fresh_output() {
    use std::{fs, process::Command};
    let dir = std::env::temp_dir().join(format!("shine-patch-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let room = include_str!("../trenchbroom/room.map");
    let backup = room.replace("3 3 0 0 0", "3 3 16777217 33 77");
    fs::write(dir.join("backup.map"), &backup).unwrap();
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_ShineMap"))
            .current_dir(&dir)
            .args([
                "--restore-patch-headers",
                "backup.map",
                "editor save.map",
                "fixed.map",
            ])
            .output()
            .unwrap()
    };
    fs::write(
        dir.join("editor save.map"),
        room.replace("112 0 1", "113 0 1"),
    )
    .unwrap();
    assert!(!run().status.success());
    assert!(!dir.join("fixed.map").exists());
    fs::write(dir.join("editor save.map"), room).unwrap();
    assert!(run().status.success());
    assert!(!run().status.success());
    assert_eq!(fs::read_to_string(dir.join("fixed.map")).unwrap(), backup);
    fs::remove_dir_all(dir).unwrap();
}
