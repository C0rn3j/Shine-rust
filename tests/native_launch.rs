#![cfg(target_os = "linux")]

use std::process::Command;

#[test]
fn supplied_demo_inspector_distinguishes_models_from_events() {
    let path = std::path::Path::new("demos/enter-sp-2bots.sdm");
    if !path.is_file() { return; }
    let output = Command::new(env!("CARGO_BIN_EXE_ShineNative"))
        .arg("--inspect-demo").arg(path).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let text = String::from_utf8(output.stdout).unwrap();
    let models = text.lines().find(|line| line.starts_with("Object (kind, model_index)")).unwrap();
    let events = text.lines().find(|line| line.starts_with("Object (kind, event_id)")).unwrap();
    assert!(models.contains("(2, 49)") && !models.contains("(2, 840)"));
    assert!(events.contains("(2, 840)"));
    assert!(text.contains("Local fire events by weapon: {0: 245, 1: 114, 2: 11, 3: 2}"));
    let remote = text.lines().find(|line| line.starts_with("Object fire events")).unwrap();
    assert!(remote.contains("(462, 1): 346") && remote.contains("(465, 2): 4"));
}

#[test]
fn demo_inspector_rejects_malformed_commands_after_valid_framing() {
    let path = std::env::temp_dir().join(format!("shine-bad-demo-{}.sdm", std::process::id()));
    let mut demo = vec![0xff; 4];
    demo.extend_from_slice(&11u32.to_le_bytes());
    demo.extend_from_slice(&[0; 10]);
    demo.push(0x1a); // snapshot without its sequence or payload
    std::fs::write(&path, demo).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ShineNative"))
        .arg("--inspect-demo").arg(&path).output().unwrap();
    std::fs::remove_file(path).unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Cannot inspect demo:"));
    assert!(!String::from_utf8_lossy(&output.stdout).contains("32767..-32768"));
}

#[test]
fn starts_without_game_files_and_reports_first_missing_operation() {
    let dir = std::env::temp_dir().join(format!("shine-native-test-{}", std::process::id()));
    std::fs::create_dir(&dir).expect("create empty test directory");
    for binary in [env!("CARGO_BIN_EXE_Shine"), env!("CARGO_BIN_EXE_ShineNative")] {
        let output = Command::new(binary)
            .current_dir(&dir)
            .output()
            .expect("run native launcher");
        assert!(!output.status.success());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("native linux startup"), "{stderr}");
        assert!(stderr.contains("native window/renderer and game runtime"), "{stderr}");
        assert!(stderr.contains("no game was launched"), "{stderr}");
    }
    std::fs::write(dir.join("Profiles.ini"), b"[CurProfile]\nProfile=Alice\n[Users]\nAlice=Alice.ini\n").unwrap();
    std::fs::write(dir.join("Alice.ini"), b"[Settings]\nvalue=test\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ShineNative"))
        .arg("-DEDICATED").current_dir(&dir).output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(stderr.contains("41, 6c, 69, 63, 65, 2e, 69, 6e, 69"), "{stderr}");
    assert!(stderr.contains("native window/renderer and game runtime"), "{stderr}");
    assert!(stderr.contains("dedicated=true"), "{stderr}");
    let output = Command::new(env!("CARGO_BIN_EXE_ShineNative"))
        .arg("--legacy").current_dir(&dir).output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("native window/renderer and game runtime"));
    let output = Command::new(env!("CARGO_BIN_EXE_ShineNative"))
        .args(["-dedicated", "2", "-listen"]).current_dir(&dir).output().unwrap();
    assert!(String::from_utf8_lossy(&output.stderr).contains("conflicting -dedicated and -listen"));
    std::fs::write(dir.join("Alice.ini"), b"[Host]\nmaxFPS=0x40\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ShineNative"))
        .current_dir(&dir).output().unwrap();
    assert!(String::from_utf8_lossy(&output.stderr).contains("unsupported game console variable value"));
    std::fs::write(dir.join("Alice.ini"), b"[Console]\nMaxLines=4\nLineMessageMax=9\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ShineNative"))
        .current_dir(&dir).output().unwrap();
    assert!(String::from_utf8_lossy(&output.stderr).contains("native window/renderer and game runtime"));
    std::fs::write(dir.join("Alice.ini"), b"[Console]\nFont=custom\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ShineNative"))
        .current_dir(&dir).output().unwrap();
    assert!(String::from_utf8_lossy(&output.stderr).contains("unsupported console configuration value"));
    std::fs::write(dir.join("Alice.ini"), b"[Host]\nregistered=0x10\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ShineNative"))
        .current_dir(&dir).output().unwrap();
    assert!(String::from_utf8_lossy(&output.stderr).contains("unsupported registered console value"));
    let output = Command::new(env!("CARGO_BIN_EXE_ShineNative"))
        .arg("-HeLp").current_dir(&dir).output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("-help logging and cleanup"));
    std::fs::write(dir.join("Alice.ini"), b"[Input]\nLeftArrow=+left\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ShineNative"))
        .current_dir(&dir).output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("native window/renderer and game runtime"));
    std::fs::write(dir.join("Alice.ini"), b"[Engine]\nLanguage=French\n").unwrap();
    std::fs::write(dir.join("Strings.ini"), b"[French]\nTitle=Salut\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ShineNative"))
        .current_dir(&dir).output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("native window/renderer and game runtime"));
    std::fs::write(dir.join("Strings.ini"), b"[French]\nTitle=\xe9\nTITLE=\xea\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ShineNative"))
        .current_dir(&dir).output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unsupported non-ASCII localization replacement comparison"));
    std::fs::remove_file(dir.join("Strings.ini")).unwrap();
    std::fs::write(dir.join("Alice.ini"), b"[Settings]\nvalue=\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ShineNative"))
        .current_dir(&dir).output().unwrap();
    assert!(String::from_utf8_lossy(&output.stderr).contains("unsupported selected profile record at line 2"));
    std::fs::remove_file(dir.join("Alice.ini")).unwrap();
    std::fs::remove_file(dir.join("Profiles.ini")).unwrap();
    std::fs::remove_dir(&dir).expect("launcher left files in test directory");
}
