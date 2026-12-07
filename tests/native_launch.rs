#![cfg(target_os = "linux")]

use std::process::Command;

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
        assert!(stderr.contains("ConfigFileConstructAndLoad"), "{stderr}");
        assert!(stderr.contains("no game was launched"), "{stderr}");
    }
    std::fs::remove_dir(&dir).expect("launcher left files in test directory");
}
