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
