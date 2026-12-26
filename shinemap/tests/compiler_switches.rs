use std::{fs, process::Command};

#[test]
fn v51_aliases_and_legacy_mode_preview_without_opening_input() {
    let output = Command::new(env!("CARGO_BIN_EXE_ShineMap"))
        .args([
            "--dry-run",
            "--legacy-bugs",
            "--vis-checkpoint",
            "unused.vis",
            "+VISibility",
            "+RAD",
            "-radiosity",
            "2",
            "-volume",
            "missing.spt",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("legacy_bugs: true"));
    assert!(stdout.contains("volume: Some(") && stdout.contains("radiosity: 2"));
}

#[test]
fn ini_defaults_follow_new_and_archived_sbsp_versions() {
    let dir = std::env::temp_dir().join(format!("shinemap-switches-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let ini = dir.join("compiler.ini");
    fs::write(
        &ini,
        "[BSP]\nVerbose=1\n[LIGHT]\nStylesMin=11\nNoFlareLights=yes\n",
    )
    .unwrap();
    for version in ["50", "51"] {
        let base = dir.join(format!("base{version}.slv"));
        let relit = dir.join(format!("relit{version}.slv"));
        for update in [false, true] {
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_ShineMap"));
            cmd.arg("--ini").arg(&ini);
            if update {
                cmd.arg("--output")
                    .arg(&relit)
                    .args(["+rad", "-v"])
                    .arg(&base);
            } else {
                cmd.args(["--format", version, "--output"])
                    .arg(&base)
                    .args(["+bsp", "-threads", "1", "+light", "tests/fixtures/room.map"]);
            }
            let output = cmd.output().unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            let stdout = String::from_utf8(output.stdout).unwrap();
            assert!(stdout.contains("LightOptions"));
            assert_eq!(stdout.contains("styles_min: Some(11)"), version == "51");
            assert_eq!(stdout.contains("no_flare_lights: true"), version == "51");
        }
    }
    fs::remove_dir_all(dir).unwrap();
}
