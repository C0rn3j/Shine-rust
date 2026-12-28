use shinemap::{
    map::{parse_map, prepare_build, restore_patch_headers, write_map},
    slv::{BspOptions, Format, Stages, compile_with_options, decompile_map, update_objects},
    vis::VisOptions,
};

#[test]
fn omitted_default_layer_keeps_world_settings_and_custom_layers() {
    let mut entities = parse_map(include_bytes!("../trenchbroom/room.map")).unwrap();
    entities[0].properties.extend([
        (b"_tb_layer_omit_from_export".as_slice(), b"1".as_slice()),
        (b"message", b"Keep world settings"),
    ]);
    entities.extend(
        parse_map(
            br#"
        { classname func_group _tb_type _tb_layer _tb_id 1 _tb_layer_hidden 1 }
        { classname func_group _tb_type _tb_group _tb_id 1 _tb_layer 1 }
        { classname info_player_start _tb_group 1 origin "80 80 80" }
    "#,
        )
        .unwrap(),
    );
    prepare_build(&mut entities).unwrap();
    assert_eq!(entities.len(), 4);
    assert!(entities[0].brushes.is_empty());
    assert!(entities[0].patches.is_empty());
    assert!(entities[0].patch_brush_counts.is_empty());
    assert_eq!(entities[0].properties[1].1, b"Keep world settings");
    assert_eq!(entities[3].properties[0].1, b"info_player_start");
    assert!(
        entities
            .iter()
            .flat_map(|e| &e.properties)
            .all(|p| !p.0.starts_with(b"_tb_"))
    );
}

#[test]
fn malformed_layer_graphs_fail_before_filtering() {
    for (extra, reason) in [
        ("{ classname light _tb_layer 9 }", "missing _tb_layer"),
        (
            "{ classname func_group _tb_type _tb_group _tb_id 1 _tb_group 2 }
          { classname func_group _tb_type _tb_group _tb_id 2 _tb_group 1 }",
            "cyclic",
        ),
        (
            "{ classname func_group _tb_type _tb_layer _tb_id 1 }
          { classname func_group _tb_type _tb_layer _tb_id 1 }",
            "duplicate",
        ),
        ("{ classname light _tb_layer 2 _tb_group 1 }", "multiple"),
        (
            "{ classname func_group _tb_type _tb_group _tb_id 0 }",
            "invalid",
        ),
    ] {
        let text = format!("{{ classname worldspawn }}{extra}");
        let mut entities = parse_map(text.as_bytes()).unwrap();
        let before = write_map(&entities).unwrap();
        assert!(prepare_build(&mut entities).unwrap_err().contains(reason));
        assert_eq!(write_map(&entities).unwrap(), before);
    }
}

#[test]
fn saved_map_and_editor_export_build_identically() {
    use std::{fs, process::Command};
    let dir = std::env::temp_dir().join(format!("shine-layers-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let room = include_str!("../trenchbroom/room.map");
    let export = room
        .replace("// brush 5", "}\n{\nclassname func_group\n// brush 5")
        .replace("// brush 6", "}\n{\nclassname func_group\n// brush 6");
    let mut saved = export
        .replace(
            "// brush 5",
            "_tb_type _tb_layer\n_tb_id 1\n_tb_layer_hidden 1\n// brush 5",
        )
        .replace(
            "// brush 6",
            "_tb_type _tb_group\n_tb_id 2\n_tb_layer 1\n// brush 6",
        )
        .replace("\"light\" \"300\"", "_tb_group 2\n\"light\" \"300\"");
    saved.push_str(
        r#"
        { classname light origin "999 999 999" _tb_group 5 }
        { classname map_model model missing.smd _tb_layer 3 }
        { classname func_group _tb_type _tb_group _tb_id 5 _tb_group 4 }
        { classname func_group _tb_type _tb_group _tb_id 4 _tb_layer 3 }
        { classname func_group _tb_type _tb_layer _tb_id 3 _tb_layer_omit_from_export 1 }
    "#,
    );
    fs::write(dir.join("saved.map"), saved).unwrap();
    fs::write(dir.join("export.map"), export).unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_ShineMap"))
            .current_dir(&dir)
            .args(args)
            .output()
            .unwrap()
    };
    let check = run(&["--check-leaks", "saved.map"]);
    assert!(check.status.success(), "{check:?}");
    for version in ["50", "51"] {
        for input in ["saved", "export"] {
            let result = run(&[
                "--format",
                version,
                "--output",
                &format!("{input}{version}.slv"),
                "+bsp",
                "+vis",
                "-fast",
                "+light",
                &format!("{input}.map"),
            ]);
            assert!(result.status.success(), "{result:?}");
        }
        let base = format!("export{version}.slv");
        let edit = format!("edit{version}.slv");
        let result = run(&[
            "--from",
            &base,
            "--output",
            &edit,
            "+bsp",
            "-onlyobjs",
            "saved.map",
        ]);
        assert!(result.status.success(), "{result:?}");
        let reference = fs::read(dir.join(base)).unwrap();
        assert!(fs::read(dir.join(format!("saved{version}.slv"))).unwrap() == reference);
        assert!(fs::read(dir.join(edit)).unwrap() == reference);
    }
    fs::write(
        dir.join("excluded.map"),
        room.replace("// brush 0", "_tb_layer_omit_from_export 1\n// brush 0"),
    )
    .unwrap();
    let rejected = run(&[
        "--from",
        "export50.slv",
        "--output",
        "bad.slv",
        "+bsp",
        "-onlyobjs",
        "excluded.map",
    ]);
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("all geometry excluded"));
    assert!(!dir.join("bad.slv").exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn editor_room_retains_projection_flags_and_patch_in_both_formats() {
    let source = include_bytes!("../trenchbroom/room.map");
    let header = b"// Game: Hired Team: Trial Gold\n// Format: Quake3 (legacy)\n";
    assert!(
        source.starts_with(header)
            || source
                .starts_with(b"// Game: Hired Team: Trial Gold\r\n// Format: Quake3 (legacy)\r\n")
    );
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
        // The editor preserves value 77. Both compilers clear that value
        // on the slick side because neither MAP nor SES enables emission.
        assert!(recovered[0].brushes.iter().flatten().any(|side| {
            side.overrides == Some([1, 2, 0])
                && side.material.eq_ignore_ascii_case(b"a_city_1/Vil1")
        }));
        assert!(update_objects(&slv, &entities).unwrap() == slv);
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
