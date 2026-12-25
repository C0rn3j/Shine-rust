use shinemap::{
    map::parse_map,
    slv::{
        BspOptions, Format, Stages, compile_with_options, convert, relight, update_objects,
        update_visibility,
    },
    spck::ResourceArchive,
};
use std::{fs, path::PathBuf, process::Command};

fn lump(bytes: &[u8], name: &[u8]) -> Vec<u8> {
    ResourceArchive::parse(bytes)
        .unwrap()
        .read(name, 1 << 24)
        .unwrap()
        .unwrap()
}

#[test]
fn v51_editor_groups_are_removed_before_flood_and_object_updates() {
    let mut entities = parse_map(include_bytes!("fixtures/room.map")).unwrap();
    entities.extend(
        parse_map(
            br#"{ classname group_info origin "1024 1024 1024" }
        { classname Func_Group origin "2048 2048 2048" }
        { classname Group_Info name preserved }"#,
        )
        .unwrap(),
    );
    let bytes = compile_with_options(
        &entities,
        None,
        Stages::default(),
        BspOptions {
            format: Format::V51,
            ..Default::default()
        },
    )
    .unwrap();
    let text = String::from_utf8(lump(&bytes, b"SObjects")).unwrap();
    assert!(!text.contains("group_info") && !text.contains("Func_Group"));
    assert!(text.contains("Group_Info"));
    assert!(update_objects(&bytes, &entities).unwrap() == bytes);
}

#[test]
fn v51_terrain_requires_all_three_settings() {
    for (fields, missing) in [
        ("layers 2 alphamap test", "effector"),
        ("effector grass layers 0 alphamap test", "layers"),
        ("effector grass layers 2", "alphamap"),
    ] {
        let src = format!(
            "{}{{ classname func_group terrain 1 {fields} }}",
            include_str!("fixtures/room.map")
        );
        let entities = parse_map(src.as_bytes()).unwrap();
        let err = compile_with_options(
            &entities,
            None,
            Stages::default(),
            BspOptions {
                format: Format::V51,
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(err.contains(missing), "{err}");
    }
}

#[test]
fn extended_names_survive_all_stages() {
    let name = "a".repeat(63);
    let source = include_str!("fixtures/room.map").replace("a_city_1/SR1", &name);
    let entities = parse_map(source.as_bytes()).unwrap();
    let build = |format, stages| {
        compile_with_options(
            &entities,
            None,
            stages,
            BspOptions {
                format,
                ..Default::default()
            },
        )
    };
    assert!(build(Format::V50, Stages::default()).is_err());
    let base = build(Format::V51, Stages::default()).unwrap();
    assert!(
        convert(&base, Format::V50)
            .unwrap_err()
            .contains("31 bytes")
    );
    let edited = update_objects(&base, &entities).unwrap();
    let visible = update_visibility(&edited, "PRT1\n1\n0\n", false, false).unwrap();
    let baked = relight(&visible, false, false).unwrap();
    let combined = build(
        Format::V51,
        Stages {
            vis: Some(Default::default()),
            light: Some(Default::default()),
        },
    )
    .unwrap();
    assert!(baked == combined);
    assert_eq!(lump(&baked, b"SHeader"), b"SBSP\x33\0\0\0");
    let textures = lump(&baked, b"STexInfo");
    assert!(
        textures
            .as_chunks::<104>()
            .0
            .iter()
            .any(|t| &t[40..103] == name.as_bytes() && t[103] == 0)
    );
    let oversized = source.replace(&name, &"a".repeat(64));
    assert!(
        compile_with_options(
            &parse_map(oversized.as_bytes()).unwrap(),
            None,
            Stages::default(),
            BspOptions {
                format: Format::V51,
                ..Default::default()
            }
        )
        .is_err()
    );
}

#[test]
fn cli_conversion_requires_explicit_target_and_fresh_output() {
    let dir = std::env::temp_dir().join(format!("shinemap-format-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let map = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/room.map");
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_ShineMap"))
            .args(args)
            .current_dir(&dir)
            .output()
            .unwrap()
            .status
            .success()
    };
    assert!(run(&[
        "--format", "51", "--output", "base.slv", "+bsp", map
    ]));
    assert!(!run(&["--convert", "base.slv", "old.slv"]));
    assert!(!run(&[
        "--format",
        "52",
        "--convert",
        "base.slv",
        "old.slv"
    ]));
    assert!(!run(&[
        "--legacy-bugs",
        "--padding-from",
        "base.slv",
        "--output",
        "old.slv",
        "+light",
        "base.slv"
    ]));
    assert!(run(&[
        "--legacy-bugs",
        "--output",
        "relit.slv",
        "+light",
        "base.slv"
    ]));
    assert!(run(&["--format", "50", "--convert", "base.slv", "old.slv"]));
    assert_eq!(
        lump(&fs::read(dir.join("old.slv")).unwrap(), b"SHeader"),
        b"SBSP\x32\0\0\0"
    );
    assert!(!run(&[
        "--format",
        "51",
        "--convert",
        "old.slv",
        "base.slv"
    ]));
    assert!(run(&[
        "--convert",
        "old.slv",
        "--format",
        "51",
        "--output",
        "new.slv"
    ]));
    assert!(fs::read(dir.join("base.slv")).unwrap() == fs::read(dir.join("new.slv")).unwrap());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with original SLVs"]
fn shipped_archives_roundtrip_exactly() {
    let root = PathBuf::from(std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let mut counts = [0; 2];
    for entry in fs::read_dir(root.join("Maps")).unwrap() {
        let path = entry.unwrap().path();
        if !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("slv"))
        {
            continue;
        }
        let bytes = fs::read(&path).unwrap();
        let (source, target) = match lump(&bytes, b"SHeader")[4] {
            50 => (Format::V50, Format::V51),
            51 => (Format::V51, Format::V50),
            _ => panic!("unsupported version: {}", path.display()),
        };
        counts[(source.version() - 50) as usize] += 1;
        let other = convert(&bytes, target).unwrap();
        assert_eq!(lump(&other, b"SHeader")[4], target.version() as u8);
        assert!(
            convert(&other, source).unwrap() == bytes,
            "{}",
            path.display()
        );
    }
    assert!(counts.iter().all(|&n| n > 0));
}
