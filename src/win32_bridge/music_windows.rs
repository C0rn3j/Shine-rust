//! Windows folder-music backend for the selected 32-bit engine.
use super::{log, Handle};
use rodio::{buffer::SamplesBuffer, OutputStream, Sink, Source};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, OnceLock};
use std::time::Duration;

static ENGINE: AtomicUsize = AtomicUsize::new(0);
static PLAYING: AtomicBool = AtomicBool::new(false);
static PLAYER: OnceLock<mpsc::Sender<Message>> = OnceLock::new();

enum Message {
    Play(u8, bool),
    Pause,
    Resume,
    Stop,
    Volume(f32),
    Shutdown,
}

fn game_root() -> PathBuf {
    std::env::current_exe().ok()
        .and_then(|p| p.parent().and_then(|p| p.parent()).map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from(".."))
}

fn send(message: Message) {
    if let Some(player) = PLAYER.get() {
        if player.send(message).is_err() {
            PLAYING.store(false, Ordering::Release);
        }
    }
}

fn start_player() {
    PLAYER.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let (_stream, output) = match OutputStream::try_default() {
                Ok(output) => output,
                Err(error) => {
                    log(&format!("folder music: audio device unavailable: {error}"));
                    PLAYING.store(false, Ordering::Release);
                    return;
                }
            };
            let mut sink: Option<Sink> = None;
            let mut volume = 1.0f32;
            loop {
                match rx.recv_timeout(Duration::from_millis(100)) {
                    Ok(Message::Play(track, looping)) => {
                        if let Some(old) = sink.take() { old.stop(); }
                        PLAYING.store(false, Ordering::Release);
                        match shine_launcher::engine::music::load_track(&game_root(), track) {
                            Ok(audio) if !audio.samples.is_empty() => {
                                match Sink::try_new(&output) {
                                    Ok(next) => {
                                        next.set_volume(volume);
                                        let source = SamplesBuffer::new(audio.channels as u16, audio.sample_rate, audio.samples);
                                        if looping { next.append(source.repeat_infinite()); }
                                        else { next.append(source); }
                                        PLAYING.store(true, Ordering::Release);
                                        sink = Some(next);
                                        log(&format!("folder music: playing track {track:02}, loop={looping}"));
                                    }
                                    Err(error) => log(&format!("folder music: output failed: {error}")),
                                }
                            }
                            Ok(_) => log(&format!("folder music: track {track:02} is empty")),
                            Err(error) => log(&format!("folder music: {error}")),
                        }
                    }
                    Ok(Message::Pause) => if let Some(ref s) = sink { s.pause(); },
                    Ok(Message::Resume) => if let Some(ref s) = sink { s.play(); },
                    Ok(Message::Stop) => {
                        if let Some(old) = sink.take() { old.stop(); }
                        PLAYING.store(false, Ordering::Release);
                    }
                    Ok(Message::Volume(value)) => {
                        volume = if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 };
                        if let Some(ref s) = sink { s.set_volume(volume); }
                    }
                    Ok(Message::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                        if let Some(old) = sink.take() { old.stop(); }
                        PLAYING.store(false, Ordering::Release);
                        break;
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        if sink.as_ref().is_some_and(|s| s.empty()) {
                            sink = None;
                            PLAYING.store(false, Ordering::Release);
                        }
                    }
                }
            }
        });
        tx
    });
}

unsafe fn word(state: *mut u8, offset: usize) -> *mut i32 {
    state.add(offset).cast()
}

unsafe extern "fastcall" fn query(state: *mut u8) -> i32 {
    let root = game_root();
    let max = (2..=8).rev().find(|&n| {
        shine_launcher::engine::music::track_path(&root, n).is_some_and(|p| p.is_file())
    }).unwrap_or(0);
    *state.add(0x82) = max;
    *word(state, 0) = i32::from(max != 0);
    if max == 0 { -1 } else { 0 }
}

unsafe extern "fastcall" fn init(state: *mut u8) -> i32 {
    if std::env::args_os().any(|arg| arg.to_string_lossy().eq_ignore_ascii_case("-nocdaudio")) {
        return -1;
    }
    start_player();
    for i in 0..100 { *state.add(0x1c + i) = i as u8; }
    *word(state, 4) = 0;
    *word(state, 8) = 0;
    *word(state, 0xc) = 1;
    *word(state, 0x10) = 1;
    *state.add(0x18).cast::<f32>() = -2.0;
    query(state);
    let base = ENGINE.load(Ordering::Acquire);
    let register: unsafe extern "fastcall" fn(usize, usize, *const u8, usize) =
        std::mem::transmute(base + 0x124430);
    register(base + 0x348d98, 0, (base + 0x19288c) as *const u8, base + 0x12c490);
    log(&format!("folder music: looking in {:?}", game_root().join("Data").join("Music")));
    0
}

unsafe extern "fastcall" fn play(state: *mut u8, _: usize, track: u32, looping: i32) {
    if *word(state, 0x10) == 0 { return; }
    if *word(state, 0) == 0 && query(state) != 0 { return; }
    let logical = (track & 0xff) as usize;
    if logical >= 100 { return; }
    let physical = *state.add(0x1c + logical);
    if !(2..=8).contains(&physical) { return; }
    if *word(state, 4) != 0 && *state.add(0x81) == physical { return; }
    *state.add(0x81) = physical;
    *word(state, 0x14) = looping;
    *word(state, 4) = 1;
    *word(state, 8) = 0;
    PLAYING.store(true, Ordering::Release);
    send(Message::Play(physical, looping != 0));
    if *state.add(0x18).cast::<f32>() == 0.0 { pause(state); }
}

unsafe extern "fastcall" fn stop(state: *mut u8) {
    send(Message::Stop);
    *word(state, 4) = 0;
    *word(state, 8) = 0;
}

unsafe extern "fastcall" fn pause(state: *mut u8) {
    if *word(state, 4) != 0 {
        send(Message::Pause);
        *word(state, 4) = 0;
        *word(state, 8) = 1;
    }
}

unsafe extern "fastcall" fn resume(state: *mut u8) {
    if *word(state, 0x10) != 0 && *word(state, 8) != 0 {
        send(Message::Resume);
        *word(state, 4) = 1;
        *word(state, 8) = 0;
    }
}

unsafe extern "fastcall" fn update(state: *mut u8) {
    if *word(state, 0x10) == 0 { return; }
    let volume = *((ENGINE.load(Ordering::Acquire) + 0x172dec) as *const f32);
    let previous = *state.add(0x18).cast::<f32>();
    if volume != previous {
        if volume == 0.0 && previous != 0.0 { pause(state); }
        else if previous == 0.0 && volume != 0.0 { resume(state); }
        *state.add(0x18).cast::<f32>() = volume;
        send(Message::Volume(volume));
    }
    if *word(state, 4) != 0 && !PLAYING.load(Ordering::Acquire) {
        *word(state, 4) = 0;
    }
}

unsafe extern "fastcall" fn shutdown(state: *mut u8) {
    stop(state);
    send(Message::Shutdown);
    *word(state, 0xc) = 0;
}

unsafe extern "fastcall" fn tray_open(state: *mut u8) { stop(state); *word(state, 0) = 0; }
unsafe extern "fastcall" fn tray_close(state: *mut u8) { query(state); }

pub(super) unsafe fn install(engine: Handle) -> Result<(), String> {
    super::verify_engine(engine)?;
    let sites: &[(usize, &[u8], *const ())] = &[
        (0x12ca90, &[0x83,0xec,0x20,0x56,0x57], init as *const ()),
        (0x12c050, &[0x83,0xec,0x10,0x56,0x8b], query as *const ()),
        (0x12c150, &[0x83,0xec,0x1c,0x53,0x55], play as *const ()),
        (0x12c340, &[0x56,0x8b,0xf1,0x8b,0x46], stop as *const ()),
        (0x12c3a0, &[0x51,0x56,0x8b,0xf1,0x8b], pause as *const ()),
        (0x12c400, &[0x83,0xec,0x0c,0x56,0x8b], resume as *const ()),
        (0x12c940, &[0x51,0x56,0x8b,0xf1,0x8b], update as *const ()),
        (0x12d080, &[0x56,0x8b,0xf1,0x8b,0x46], shutdown as *const ()),
        (0x12bfd0, &[0x8b,0x81,0x84,0x00,0x00], tray_open as *const ()),
        (0x12c010, &[0x8b,0x81,0x84,0x00,0x00], tray_close as *const ()),
    ];
    let base = engine as usize;
    for &(rva, bytes, _) in sites {
        if std::slice::from_raw_parts((base + rva) as *const u8, bytes.len()) != bytes {
            return Err(format!("engine bytes differ at {rva:#x}"));
        }
    }
    ENGINE.store(base, Ordering::Release);
    for &(rva, _, replacement) in sites {
        let site = (base + rva) as *mut u8;
        let mut old = 0;
        if super::VirtualProtect(site.cast(), 5, 0x40, &mut old) == 0 {
            log("fatal: folder music hook could not be installed atomically");
            std::process::exit(1);
        }
        let mut jump = [0xe9,0,0,0,0];
        jump[1..].copy_from_slice(&(replacement as u32).wrapping_sub(site.add(5) as u32).to_le_bytes());
        std::ptr::copy_nonoverlapping(jump.as_ptr(), site, 5);
        let mut ignored = 0;
        if super::VirtualProtect(site.cast(), 5, old, &mut ignored) == 0 ||
            super::FlushInstructionCache(super::GetCurrentProcess(), site.cast(), 5) == 0 {
            log("fatal: folder music hook could not be finalized");
            std::process::exit(1);
        }
    }
    log("folder music hooks installed");
    Ok(())
}
