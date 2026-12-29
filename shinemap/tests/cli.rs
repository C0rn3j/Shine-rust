use std::process::Command;

#[test]
fn legacy_portal_export_skips_the_same_invalid_curve_as_bsp() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("shinemap-curve-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let room = include_str!("fixtures/room.map").replace("\r\n", "\n");
    let divider = include_str!("fixtures/curve-divider.inc").replace("\r\n", "\n");
    let room = room.replacen("\n}\n}\n", &format!("\n}}\n{divider}}}\n"), 1);
    let door = include_str!("fixtures/door.inc").replace("\r\n", "\n");
    let brush = door[door.find("\n{\n").unwrap()..door.rfind('}').unwrap()]
        .replace(" 0 0 0 1 1", " 0 0 0 1 1 256 0 0")
        .replacen("256 0 0", "256 16384 0", 1);
    let mut curved = room.clone();
    curved.insert_str(room.find("\n}\n}\n").unwrap() + 2, &brush);
    fs::write(dir.join("room.map"), room).unwrap();
    fs::write(dir.join("curve.map"), curved).unwrap();
    for version in ["50", "51"] {
        let run = |legacy, map, output| {
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_ShineMap"));
            cmd.current_dir(&dir).args(["--format", version]);
            if legacy {
                cmd.arg("--legacy-bugs");
            }
            cmd.args(["--export-portals", map, output])
                .output()
                .unwrap()
        };
        let strict = run(false, "curve.map", "strict.spt");
        assert_eq!(strict.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&strict.stderr).contains("unsupported curved brush"));
        assert!(!dir.join("strict.spt").exists());
        let flood = Command::new(env!("CARGO_BIN_EXE_ShineMap"))
            .current_dir(&dir)
            .args([
                "--format",
                version,
                "--legacy-bugs",
                "--check-leaks",
                "curve.map",
                "curve.lin",
            ])
            .output()
            .unwrap();
        assert!(flood.status.success(), "{flood:?}");
        assert!(String::from_utf8_lossy(&flood.stdout).contains("sealed:"));
        assert!(!dir.join("curve.lin").exists());
        let plain = format!("room{version}.spt");
        let skipped = format!("curve{version}.spt");
        assert!(run(false, "room.map", &plain).status.success());
        assert!(run(true, "curve.map", &skipped).status.success());
        assert!(
            fs::read_to_string(dir.join(&plain))
                .unwrap()
                .contains("\r\n3\r\n2\r\n")
        );
        assert_eq!(
            fs::read(dir.join(plain)).unwrap(),
            fs::read(dir.join(skipped)).unwrap()
        );
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn nested_includes_respect_quotes_and_report_cycles() {
    use std::fs;
    let root = std::env::temp_dir().join(format!("shinemap-include-{}", std::process::id()));
    let sub = root.join("parts");
    fs::create_dir_all(&sub).unwrap();
    let main = root.join("main.map");
    fs::write(
        &main,
        br#"// $include missing
$include "parts\room file.map"
{ classname info_null message "$include" }
"#,
    )
    .unwrap();
    fs::write(sub.join("room file.map"), b"$include walls.map").unwrap();
    fs::write(sub.join("walls.map"), include_bytes!("fixtures/room.map")).unwrap();
    let check = || {
        Command::new(env!("CARGO_BIN_EXE_ShineMap"))
            .arg("--check-leaks")
            .arg(&main)
            .output()
            .unwrap()
    };
    let out = check();
    assert!(out.status.success(), "{:?}", out.stderr);
    let flat = root.join("flat.map");
    let rewrite = || {
        Command::new(env!("CARGO_BIN_EXE_ShineMap"))
            .arg("--rewrite-map")
            .arg(&main)
            .arg(&flat)
            .output()
            .unwrap()
    };
    assert!(!rewrite().status.success());
    assert!(!flat.exists());
    fs::write(&main, b"$include \"parts\\room file.map\"\n").unwrap();
    assert!(rewrite().status.success());
    let bytes = fs::read(&flat).unwrap();
    assert_eq!(
        bytes,
        shinemap::map::write_map(
            &shinemap::map::parse_map(include_bytes!("fixtures/room.map")).unwrap()
        )
        .unwrap()
    );
    assert!(!rewrite().status.success());
    assert_eq!(fs::read(&flat).unwrap(), bytes);
    fs::write(sub.join("walls.map"), b"$include ../main.map").unwrap();
    let out = check();
    let message = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success()
            && message.contains("cyclic include")
            && message.contains("room file.map")
            && message.contains("walls.map"),
        "{message}"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn check_source_file() {
    let output = Command::new(env!("CARGO_BIN_EXE_ShineMap"))
        .args(["--check", "tests/fixtures/brush.map"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output.stderr);
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .contains("entities=2, brushes=1, faces=6, patches=0")
    );
}

#[test]
fn preview_requires_no_game_installation() {
    let output = Command::new(env!("CARGO_BIN_EXE_ShineMap"))
        .args(["--dry-run", "+light", "+bsp", "Test Room.map"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let plan = String::from_utf8(output.stdout).unwrap();
    assert!(plan.contains("Test Room.map"));
    assert!(plan.find("Bsp").unwrap() < plan.find("Light").unwrap());
}

#[test]
fn bsp_requires_an_explicit_output() {
    let output = Command::new(env!("CARGO_BIN_EXE_ShineMap"))
        .args(["+bsp", "Test Room.map"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("--output"));
}

#[test]
fn object_update_reports_only_the_conflicting_option() {
    for (flag, value, message) in [
        ("--format", "51", "omit --format with -onlyobjs"),
        (
            "--padding-from",
            "ref.slv",
            "--padding-from requires a new BSP",
        ),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_ShineMap"))
            .args([
                "--legacy-bugs",
                flag,
                value,
                "--from",
                "base.slv",
                "--output",
                "new.slv",
                "+bsp",
                "-onlyobjs",
                "edited.map",
            ])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
        let diagnostic = String::from_utf8_lossy(&output.stderr);
        assert!(diagnostic.starts_with(message), "{diagnostic}");
        assert!(!diagnostic.contains("--legacy-bugs"));
    }
}

fn box_brush(x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32, tex: &str, ct: i32, fl: i32) -> String {
    let mut s = String::from("{\n");
    let min = [x0, y0, z0];
    let max = [x1, y1, z1];
    for axis in 0..3 {
        for side in 0..2 {
            let mut p = min;
            p[axis] = if side == 0 { min[axis] } else { max[axis] };
            let mut a = p;
            let mut b = p;
            a[(axis + 1 + side) % 3] += 64;
            b[(axis + 2 - side) % 3] += 64;
            s.push_str(&format!(
                "( {} {} {} ) ( {} {} {} ) ( {} {} {} ) {} 0 0 0 1 1 {} {} 0\n",
                p[0], p[1], p[2], a[0], a[1], a[2], b[0], b[1], b[2], tex, ct, fl
            ));
        }
    }
    s.push_str("}\n");
    s
}

#[test]
fn overlapping_coplanar_faces_halt_bsp_unless_skipped() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("shinemap-overlap-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir(&dir).unwrap();
    let base_room = include_str!("fixtures/room.map").replace("\r\n", "\n");
    let insert_at = base_room.find("\n}\n").unwrap() + 3;

    // Two overlapping detail brushes inside the sealed room (16..144^3) share y = 32 (facing -Y) and other faces.
    let mut overlap = base_room.clone();
    let extra = format!(
        "{}{}",
        box_brush(32, 32, 32, 96, 64, 96, "probe/wall_a", 0x0800_0000, 0),
        box_brush(64, 32, 32, 128, 64, 96, "probe/wall_b", 0x0800_0000, 0),
    );
    overlap.insert_str(insert_at, &extra);
    let overlap_map = dir.join("overlap.map");
    fs::write(&overlap_map, overlap).unwrap();

    let strict_out = dir.join("strict.slv");
    let strict = Command::new(env!("CARGO_BIN_EXE_ShineMap"))
        .args(["--format", "51", "--output"])
        .arg(&strict_out)
        .args(["+bsp"])
        .arg(&overlap_map)
        .output()
        .unwrap();
    assert!(!strict.status.success());
    let stderr = String::from_utf8_lossy(&strict.stderr);
    assert!(stderr.contains("overlapping coplanar"), "{stderr}");
    assert!(stderr.contains("--allow-overlapping-faces"), "{stderr}");
    assert!(!strict_out.exists());

    let skipped_out = dir.join("skipped.slv");
    let skipped = Command::new(env!("CARGO_BIN_EXE_ShineMap"))
        .args(["--format", "51", "--allow-overlapping-faces", "--output"])
        .arg(&skipped_out)
        .args(["+bsp"])
        .arg(&overlap_map)
        .output()
        .unwrap();
    assert!(skipped.status.success(), "{:?}", String::from_utf8_lossy(&skipped.stderr));
    assert!(skipped_out.exists());

    let legacy_out = dir.join("legacy.slv");
    let legacy = Command::new(env!("CARGO_BIN_EXE_ShineMap"))
        .args(["--format", "51", "--legacy-bugs", "--output"])
        .arg(&legacy_out)
        .args(["+bsp"])
        .arg(&overlap_map)
        .output()
        .unwrap();
    assert!(legacy.status.success(), "{:?}", String::from_utf8_lossy(&legacy.stderr));
    assert!(legacy_out.exists());

    // Same overlapping pair where the second brush is a fog volume (SURF_FOG = 0x400 / CONTENTS_FOG = 0x80) passes.
    let mut fog_ok = base_room;
    let fog_extra = format!(
        "{}{}",
        box_brush(32, 32, 32, 96, 64, 96, "probe/water", 0x1000_0020, 0),
        box_brush(32, 32, 32, 96, 64, 96, "probe/fog", 0x1000_0080, 0x400),
    );
    fog_ok.insert_str(insert_at, &fog_extra);
    let fog_map = dir.join("fog_ok.map");
    let fog_out = dir.join("fog_ok.slv");
    fs::write(&fog_map, fog_ok).unwrap();
    let fog_res = Command::new(env!("CARGO_BIN_EXE_ShineMap"))
        .args(["--format", "51", "--output"])
        .arg(&fog_out)
        .args(["+bsp"])
        .arg(&fog_map)
        .output()
        .unwrap();
    assert!(fog_res.status.success(), "{:?}", String::from_utf8_lossy(&fog_res.stderr));
    assert!(fog_out.exists());

    // --allow-overlapping-faces requires a new BSP (not -onlyobjs).
    let bad = Command::new(env!("CARGO_BIN_EXE_ShineMap"))
        .args(["--allow-overlapping-faces", "--from", "base.slv", "--output", "new.slv", "+bsp", "-onlyobjs", "edited.map"])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad.stderr).contains("--allow-overlapping-faces requires a new BSP"));

    fs::remove_dir_all(dir).unwrap();
}
