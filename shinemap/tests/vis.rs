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
fn v51_reverse_sphere_test_matches_original_in_both_modes() {
    use shinemap::vis::{VisOptions, compile_with_options};
    let text = "SPRT1 3 2 0
        4 0 1 0 (0 0 0) (0 128 0) (0 128 128) (0 0 128)
        4 1 2 0 (32 16 8) (40 16 8) (40 16 0) (32 16 0)";
    // Original v51 +vis -threads 1, with and without -nopassage.
    for (no_passage, first) in [(false, 7), (true, 3)] {
        for n in [1, 4] {
            let options = VisOptions {
                no_passage,
                workers: shinemap::Workers::new(n).unwrap(),
                ..Default::default()
            };
            let data = compile_with_options(text, 3, options).unwrap();
            assert_eq!(&data[28..], &[first, 7, 7, 7, 7, 7]);
        }
    }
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
                merge: false,
                no_passage: false,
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
fn branching_portals_keep_separate_clipped_windows() {
    // Two corridors joined by seven cross passages. The staggered narrow
    // openings force different paths to the same cluster to clip differently.
    let mut text = String::from("PRT1 14 19\n");
    for i in 0..14 {
        let x = i % 7 * 128;
        if i % 7 < 6 {
            let a = i / 7 * 128 + 8 + i * 53 % 88;
            let b = a + 30;
            let u = x + 128;
            text.push_str(&format!(
                "4 {i} {} ({u} {a} 0)({u} {b} 0)({u} {b} 80)({u} {a} 80)\n",
                i + 1
            ));
        }
        if i < 7 {
            let a = x + 20;
            let b = x + 100;
            text.push_str(&format!(
                "4 {i} {} ({a} 128 80)({b} 128 80)({b} 128 0)({a} 128 0)\n",
                i + 7
            ));
        }
    }
    // PVS and PHS rows from the uncached flow. No zero runs in this grid.
    let expected = [
        0x0787u16, 0x078f, 0x1f9f, 0x1ffe, 0x3f7c, 0x3f78, 0x3f78, 0x038f, 0x0fff, 0x0fff, 0x1f7f,
        0x3f7c, 0x3c7c, 0x3870, 0x1fff, 0x1fff, 0x3fff, 0x3fff, 0x3fff, 0x3fff, 0x3fff, 0x1fff,
        0x3fff, 0x3fff, 0x3fff, 0x3fff, 0x3fff, 0x3f7c,
    ]
    .map(u16::to_le_bytes);
    for no_sort in [false, true] {
        let full = compile(&text, 14, false, no_sort).unwrap();
        assert_eq!(&full[116..], expected.as_flattened());
        for n in [2, 4, 16] {
            let options = shinemap::vis::VisOptions {
                no_sort,
                workers: shinemap::Workers::new(n).unwrap(),
                ..Default::default()
            };
            assert_eq!(
                shinemap::vis::compile_with_options(&text, 14, options).unwrap(),
                full
            );
        }
        assert_ne!(full, compile(&text, 14, true, no_sort).unwrap());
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
fn v51_zero_portals_keep_the_only_cluster_visible_and_audible() {
    use shinemap::vis::{VisOptions, compile_with_options};
    // Wine -fast and -nopassage both produce these bytes. Passage
    // generation faults on the empty graph; keep the same result there.
    for merge in [false, true] {
        for (fast, no_passage) in [(true, false), (false, true), (false, false)] {
            let options = VisOptions {
                merge,
                fast,
                no_passage,
                ..Default::default()
            };
            let vis = compile_with_options("SPRT1 1 0 0", 1, options).unwrap();
            assert_eq!(vis, [1, 0, 0, 0, 12, 0, 0, 0, 13, 0, 0, 0, 1, 1]);
        }
    }
}

#[test]
fn v51_merge_expands_original_cluster_ids_and_respects_hints() {
    use shinemap::vis::{VisOptions, compile_with_options};
    let options = VisOptions {
        merge: true,
        ..Default::default()
    };
    assert!(
        compile_with_options("PRT1 1 0", 1, options)
            .unwrap_err()
            .contains("SPRT1")
    );
    // Original v51 +vis -merge -threads 1, seven clusters with staggered openings.
    for (mask, expected) in [
        (0, [0x7f; 14]),
        (0b101010, [0x7f; 14]),
        (
            0b111111,
            [
                7, 15, 31, 62, 124, 120, 112, 31, 63, 127, 127, 127, 126, 124,
            ],
        ),
    ] {
        let mut text = String::from("SPRT1 7 6 0\n");
        for i in 0..6 {
            let x = i * 32;
            let y = 64 * (i % 2);
            let h = y + 8;
            text.push_str(&format!(
                "4 {i} {} {} ({x} {y} 0)({x} {h} 0)({x} {h} 8)({x} {y} 8)\n",
                i + 1,
                (mask >> i) & 1
            ));
        }
        for workers in [1, 4] {
            let result = compile_with_options(
                &text,
                7,
                VisOptions {
                    workers: shinemap::Workers::new(workers).unwrap(),
                    ..options
                },
            )
            .unwrap();
            assert_eq!(&result[60..], &expected);
        }
    }
}

#[test]
fn narrow_first_triangle_still_validates_the_full_winding() {
    let input = "PRT1 2 1 5 0 1 (0 0 0)(1 0 0)(1 0.001 0.001)(1 8 0)(0 8 0)";
    assert!(compile(input, 2, false, false).is_ok());
    assert!(compile(&input.replace("0.001 0.001", "0.001 1"), 2, false, false).is_err());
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
    run(&["--format", "51", "--export-portals", map, "extended.spt"]);
    run(&["--format", "51", "--output", "base51.slv", "+bsp", map]);
    run(&[
        "--from",
        "base51.slv",
        "--output",
        "vis51.slv",
        "+vis",
        "-merge",
        "extended.spt",
    ]);
    run(&[
        "--format",
        "51",
        "--output",
        "both51.slv",
        "+bsp",
        "+vis",
        "-merge",
        map,
    ]);
    assert_eq!(
        fs::read(dir.join("vis51.slv")).unwrap(),
        fs::read(dir.join("both51.slv")).unwrap()
    );
    let text = fs::read_to_string(dir.join("extended.spt")).unwrap();
    for (version, portals) in [("50", "test.spt"), ("51", "extended.spt")] {
        let base = format!("legacy{version}.slv");
        let vis = format!("vis-legacy{version}.slv");
        let both = format!("both-legacy{version}.slv");
        run(&[
            "--legacy-bugs",
            "--format",
            version,
            "--output",
            &base,
            "+bsp",
            map,
        ]);
        run(&[
            "--legacy-bugs",
            "--from",
            &base,
            "--output",
            &vis,
            "+vis",
            portals,
        ]);
        run(&[
            "--legacy-bugs",
            "--format",
            version,
            "--output",
            &both,
            "+bsp",
            "+vis",
            map,
        ]);
        assert!(fs::read(dir.join(vis)).unwrap() == fs::read(dir.join(both)).unwrap());
    }
    assert!(text.starts_with("SPRT1\r\n1\r\n0\r\n6\r\n"));
    assert_eq!(text.lines().count(), 10);
    assert_eq!(
        compile(&text, 1, false, false).unwrap(),
        compile("PRT1 1 0", 1, false, false).unwrap()
    );
    fs::remove_dir_all(dir).unwrap();
}
