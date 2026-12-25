use shinemap::{
    map::parse_map,
    objects::export_source,
    slv::{object_text, update_objects},
    spck::ResourceArchive,
};
use std::{fs, path::Path, process::Command};

const WORLD: &[u8] = b"{\n\"classname\" \"worldspawn\"\n}\n\0";

// Interleaved records put SModels after the edited data, forcing relocation.
fn fixture(version: u32, compressed: bool) -> Vec<u8> {
    fixture_with_models(version, compressed, WORLD, 1)
}

fn fixture_with_models(version: u32, compressed: bool, objects: &[u8], models: usize) -> Vec<u8> {
    let mut bytes = b"SPCK\x01\0\0\0\0\0\0\0\x03\0\0\0\x14\0\0\0".to_vec();
    let mut header = b"SBSP".to_vec();
    header.extend(version.to_le_bytes());
    let mut text = objects.to_vec();
    if compressed {
        text = (objects.len() as u32).to_le_bytes().to_vec();
        for chunk in objects.chunks(8) {
            text.push(0xff);
            text.extend_from_slice(chunk);
        }
    }
    let mut prev = u32::MAX;
    for (name, data, codec) in [
        ("SHeader", header, 0),
        ("SObjects", text, if compressed { 2 } else { 0 }),
        ("SModels", vec![0; 56 * models], 0),
    ] {
        let record = bytes.len() as u32;
        bytes.extend_from_slice(name.as_bytes());
        bytes.resize(record as usize + 64, 0);
        let size = data.len() as u32;
        let next = if name == "SModels" {
            u32::MAX
        } else {
            record + 88 + size
        };
        for field in [size, record + 88, next, prev, 0, codec] {
            bytes.extend(field.to_le_bytes());
        }
        bytes.extend(data);
        prev = record;
    }
    bytes
}

fn compare_payloads(before: &[u8], after: &[u8]) {
    let a = ResourceArchive::parse(before).unwrap();
    let b = ResourceArchive::parse(after).unwrap();
    assert_eq!(a.entries().len(), b.entries().len());
    for (l, r) in a.entries().iter().zip(b.entries()) {
        assert_eq!(
            (l.name, l.metadata, l.compression),
            (r.name, r.metadata, r.compression)
        );
        if l.name != b"SObjects" {
            let left = l.file_offset as usize;
            let right = r.file_offset as usize;
            assert_eq!(l.stored_size, r.stored_size);
            assert_eq!(
                &before[left..left + l.stored_size as usize],
                &after[right..right + r.stored_size as usize]
            );
        }
    }
}

#[test]
fn grows_and_shrinks_both_encodings() {
    let extra = "{ classname info_player_start origin \"12 15 55\" }\n".repeat(200);
    let source = format!("{{classname worldspawn}}\n{extra}");
    for compressed in [true, false] {
        let base = fixture(50, compressed);
        let large = update_objects(&base, &parse_map(source.as_bytes()).unwrap()).unwrap();
        assert!(large.len() > base.len());
        compare_payloads(&base, &large);
        let small =
            update_objects(&large, &parse_map(b"{ classname worldspawn }").unwrap()).unwrap();
        assert_eq!(object_text(&small).unwrap(), WORLD);
        compare_payloads(&large, &small);
    }
}

#[test]
fn rejects_moved_inline_pivot() {
    let old = b"{classname worldspawn} {classname func_rotating model *1 origin \"0 0 0\"}\0";
    let base = fixture_with_models(50, true, old, 2);
    let moved =
        parse_map(b"{classname worldspawn} {classname func_rotating model *1 origin \"1 0 0\"}")
            .unwrap();
    assert!(
        update_objects(&base, &moved)
            .unwrap_err()
            .contains("origins")
    );
}

#[test]
fn rejects_mismatched_models_and_invalid_archives() {
    let entities = parse_map(b"{classname worldspawn} {classname func_door model *1}").unwrap();
    assert!(update_objects(&fixture(50, true), &entities).is_err());
    assert_eq!(object_text(&fixture(51, true)).unwrap(), WORLD);
    assert!(object_text(&fixture(52, true)).is_err());
    let mut base = fixture(50, true);
    for i in 0..base.len() {
        assert!(object_text(&base[..i]).is_err());
    }
    base[92..96].copy_from_slice(&20u32.to_le_bytes());
    assert!(object_text(&base).is_err());
}

#[test]
fn cli_replays_brush_filters_before_assigning_inline_models() {
    let dir = std::env::temp_dir().join(format!("shinemap-objfilters-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    fs::create_dir(dir.join("Textures")).unwrap();
    fs::write(dir.join("water.ini"), "[BSP]\nNoWater=1\n").unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_ShineMap"))
            .current_dir(&dir)
            .args(args)
            .output()
            .unwrap()
    };
    for (flag, mask) in [("-nowater", 32), ("-nodetail", 134217729)] {
        let door = include_str!("fixtures/door.inc")
            .replace(" 0 0 0 1 1", &format!(" 0 0 0 1 1 {mask} 0 0"));
        let source =
            format!("{}\n{door}", include_str!("fixtures/room.map")).replace("a_city_1/", "test_");
        let path = dir.join("room.map");
        fs::write(&path, &source).unwrap();
        let base = format!("base{mask}.slv");
        assert!(
            run(&["--output", &base, "+bsp", flag, "room.map"])
                .status
                .success()
        );
        let out = format!("edited{mask}.slv");
        let edit = |filters: bool| {
            let mut args = Vec::new();
            if filters && mask == 32 {
                args.extend(["--ini", "water.ini"])
            }
            args.extend([
                "--textures",
                "Textures",
                "--from",
                &base,
                "--output",
                &out,
                "+bsp",
                "-onlyobjs",
            ]);
            if filters && mask != 32 {
                args.push(flag)
            }
            args.push("room.map");
            run(&args)
        };
        assert!(!edit(false).status.success());
        fs::write(&path, source.replace("test_SR1", "different")).unwrap();
        let changed = edit(true);
        assert!(!changed.status.success());
        assert!(String::from_utf8_lossy(&changed.stderr).contains("material"));
        assert!(!dir.join(&out).exists());
        fs::write(&path, &source).unwrap();
        assert!(edit(true).status.success());
        assert!(fs::read(dir.join(out)).unwrap() == fs::read(dir.join(base)).unwrap());
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn cli_edits_a_copy_and_refuses_overwrites() {
    let dir = std::env::temp_dir().join(format!("shinemap-objects-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let base = fixture(50, true);
    fs::write(dir.join("base.slv"), &base).unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_ShineMap"))
            .current_dir(&dir)
            .args(args)
            .output()
            .unwrap()
    };
    assert!(
        run(&["--export-objects", "base.slv", "edit.map"])
            .status
            .success()
    );
    let path = dir.join("edit.map");
    let mut source = fs::read(&path).unwrap();
    source.extend_from_slice(b"{classname item_health}");
    fs::write(&path, source).unwrap();
    let args = [
        "--from",
        "base.slv",
        "--output",
        "new.slv",
        "+bsp",
        "-onlyobjs",
        "edit.map",
    ];
    assert!(run(&args).status.success());
    assert!(!run(&args).status.success());
    assert_eq!(fs::read(dir.join("base.slv")).unwrap(), base);
    let edited = fs::read(dir.join("new.slv")).unwrap();
    assert!(
        String::from_utf8(object_text(&edited).unwrap())
            .unwrap()
            .contains("item_health")
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with loose SLVs"]
fn shipped_object_roundtrips() {
    let root = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap();
    let mut tested = 0;
    for entry in fs::read_dir(Path::new(&root).join("Maps")).unwrap() {
        let path = entry.unwrap().path();
        if !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("slv"))
        {
            continue;
        }
        let bytes = fs::read(&path).unwrap();
        let original = object_text(&bytes).unwrap();
        let mut source = export_source(&original).unwrap();
        let rebuilt = update_objects(&bytes, &parse_map(&source).unwrap()).unwrap();
        assert_eq!(
            object_text(&rebuilt).unwrap(),
            original,
            "{}",
            path.display()
        );
        source.extend_from_slice(b"{classname info_player_start origin \"0 0 0\"}");
        let updated = update_objects(&bytes, &parse_map(&source).unwrap()).unwrap();
        assert_ne!(object_text(&updated).unwrap(), original);
        compare_payloads(&bytes, &updated);
        tested += 1;
    }
    assert!(tested > 0);
    println!("{tested} v50/v51 maps checked");
}
