//! SDL3 window test suite facade and shared `staged_engine` helper.

mod audio_gameplay;
mod settings_ui;
mod staged;

#[cfg(target_os = "linux")]
use super::*;

#[cfg(target_os = "linux")]
pub(in crate::frontend::sdl3_window) fn staged_engine() -> EngineFrameState {
    use crate::engine::runtime::*;
    let stage = std::env::current_dir().unwrap();
    assert!(stage.join("Data/Maps").is_dir());
    for key in ["XDG_CONFIG_HOME", "XDG_DATA_HOME"] {
        assert!(std::path::PathBuf::from(std::env::var_os(key).unwrap()).starts_with(&stage));
    }
    EngineFrameState {
        timer: FrameTimer::new(),
        input_queue: InputEventQueue::default(),
        command_buffer: Vec::new(),
        display_mode: VideoDisplayModeState { width: 800, height: 600, ..Default::default() },
        net_callbacks: Vec::new(),
        server: ServerFrameState::default(),
        client: ClientFrameState::default(),
        mci: MciPlaybackState { initialized: false, last_volume: 0.0, mixer_enabled: false, min_volume: 0.0 },
        total_time: 0.0, frame_count: 0, server_active: false, dedicated: false,
    }
}
