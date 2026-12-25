use shinemap::{
    map::parse_map,
    slv::{compile_bsp, update_visibility},
    spck::ResourceArchive,
    vis::compile,
};
use std::{fs, process::Command};

fn corridor(offset: i32) -> String {
    let mut s = "PRT1\n4\n3\n".to_owned();
    for i in 0..3 {
        let x = i * 32;
        let y = if i == 1 { offset } else { 0 };
        let hi = y + 8;
        s.push_str(&format!(
            "4 {i} {} ({x} {y} 0) ({x} {hi} 0) ({x} {hi} 8) ({x} {y} 8)\n",
            i + 1
        ));
    }
    s
}

#[test]
fn clipping_blocks_offset_doorway_but_keeps_hearability() {
    for no_sort in [false, true] {
        let full = compile(&corridor(64), 4, false, no_sort).unwrap();
        assert_eq!(&full[36..], &[7, 15, 15, 14, 15, 15, 15, 15]);
        let fast = compile(&corridor(64), 4, true, no_sort).unwrap();
        assert_eq!(&fast[36..], &[15; 8]);
        assert_eq!(compile(&corridor(0), 4, false, no_sort).unwrap(), fast);
        for (fast, expected) in [(true, &fast), (false, &full)] {
            let options = shinemap::vis::VisOptions {
                fast,
                no_sort,
                workers: shinemap::Workers::new(4).unwrap(),
            };
            assert_eq!(
                shinemap::vis::compile_with_options(&corridor(64), 4, options).unwrap(),
                *expected
            );
        }
    }
}

#[test]
fn sprt1_validates_boundary_faces_without_adding_connections() {
    let polygon = "(0 0 0)(0 16 0)(0 16 16)";
    let original = format!("PRT1 2 1 3 0 1 {polygon}");
    let extended = format!("SPRT1\r\n2 1 1\n3 0 1 0 {polygon}\n3 1 {polygon}");
    assert_eq!(
        compile(&original, 2, false, false).unwrap(),
        compile(&extended, 2, false, false).unwrap()
    );
    assert_eq!(
        compile("SPRT1 1 0 0", 1, false, false).unwrap(),
        compile("PRT1 1 0", 1, false, false).unwrap()
    );
    let hinted = extended.replace("3 0 1 0", "3 0 1 1");
    for fast in [false, true] {
        assert_eq!(
            compile(&extended, 2, fast, false).unwrap(),
            compile(&hinted, 2, fast, false).unwrap()
        );
    }
    for bad in [
        extended.replace("3 0 1 0", "3 0 1 2"),
        extended.replace("3 0 1 0", "3 0 1 -1"),
        format!("SPRT1 2 1 0 32 0 1 1 {polygon}{}", "(0 1 1)".repeat(29)),
        extended.replace("3 1 (", "3 2 ("),
        extended.replace("2 1 1", "2 1 2"),
        extended.replace("2 1 1", "2 1 0"),
        extended.replace("3 1 (", "129 1 ("),
        extended.replace("3 1 (0", "3 1 (NaN"),
    ] {
        assert!(compile(&bad, 2, false, false).is_err(), "{bad}");
    }
}

#[test]
fn malformed_portals_are_rejected() {
    for input in [
        "PRT1 1 0",
        "PRT1 2 0 extra",
        "PRT1 2 1 3 0 2",
        "PRT1 2 1 3 1 1",
        "PRT1 2 1 3 0 1 (NaN 0 0)",
        "PRT1 2 1 3 0 1 (0 0 0)(1 1 1)(2 2 2)",
        "PRT1 2 1 129 0 1",
        "PRT1 2 1 4 0 1 (0 0 0)",
    ] {
        assert!(compile(input, 2, false, false).is_err(), "{input}");
    }
}

#[test]
fn standalone_vis_adds_and_replaces_one_lump() {
    let source = parse_map(include_bytes!("fixtures/room.map")).unwrap();
    let bsp = compile_bsp(&source, None).unwrap();
    let spt = "PRT1\n1\n0\n";
    let vis = update_visibility(&bsp, spt, false, false).unwrap();
    assert_eq!(update_visibility(&vis, spt, true, true).unwrap(), vis);
    let before = ResourceArchive::parse(&bsp).unwrap();
    let after = ResourceArchive::parse(&vis).unwrap();
    for e in before.entries() {
        assert_eq!(
            before.read(e.name, 1 << 20).unwrap(),
            after.read(e.name, 1 << 20).unwrap()
        );
    }
    assert_eq!(
        after.read(b"SVisibility", 32).unwrap().unwrap(),
        [1, 0, 0, 0, 12, 0, 0, 0, 13, 0, 0, 0, 1, 1]
    );
    assert!(update_visibility(&bsp, "PRT1 2 0", false, false).is_err());
}

#[test]
fn standalone_and_combined_cli_match() {
    let dir = std::env::temp_dir().join(format!("shinemap-vis-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let map = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/room.map");
    let run = |args: &[&str]| {
        assert!(
            Command::new(env!("CARGO_BIN_EXE_ShineMap"))
                .args(args)
                .current_dir(&dir)
                .status()
                .unwrap()
                .success()
        )
    };
    run(&["--output", "base.slv", "+bsp", map]);
    run(&["--export-portals", map, "test.spt"]);
    run(&[
        "--from", "base.slv", "--output", "vis.slv", "+vis", "-nosort", "-threads", "2", "test.spt",
    ]);
    run(&["--output", "both.slv", "+bsp", "+vis", "-fast", map]);
    assert_eq!(
        fs::read(dir.join("vis.slv")).unwrap(),
        fs::read(dir.join("both.slv")).unwrap()
    );
    fs::remove_dir_all(dir).unwrap();
}
