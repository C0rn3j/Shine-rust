use std::process::Command;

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
