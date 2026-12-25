use std::process::Command;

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
fn compilation_cannot_report_success() {
    let output = Command::new(env!("CARGO_BIN_EXE_ShineMap"))
        .args(["+bsp", "Test Room.map"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("not implemented"));
}
