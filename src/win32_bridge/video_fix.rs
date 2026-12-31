//! Default-on Rust hook for `ShineEng.dll`'s `VideoApplyChangedDisplayMode`
//! (`RVA 0x13dc40`, called at `RVA 0x13d8d9`).
//!
//! 1. On the first frame after init, clears `vid_ColorDepth`'s `Modified` bit
//!    (`0x2`), which `CRealShineApp::mfInitialize` forgot to clear alongside
//!    `vid_Width`, `vid_Height`, and `vid_FullScreen`.
//! 2. Skips redundant `Shutdown(1)` + `Initialize("Shine-2")` renderer
//!    re-creations when `vid_*` `Modified` flags are set without an actual
//!    change to `(vid_FullScreen, vid_Width, vid_Height, vid_ColorDepth)`
//!    (and Alt+Enter was not pressed).
//! 3. Logs any real mode change triggered through `VideoApplyChangedDisplayMode`
//!    to `shine-rust.log`.
//!
//! Opt out with `SHINE_FIX_VIDEO_BLINK=0`.

use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};

use super::{
    FlushInstructionCache, GetCurrentProcess, GetLastError, Handle, VirtualProtect,
    install_call_hook, log, replacement_enabled, verify_engine, verify_renderer,
};

const RVA_RENDOGL_ON_ACTIVATE: usize = 0x7b050;
const EXPECTED_RENDOGL_ON_ACTIVATE: [u8; 8] = [0x56, 0x8b, 0xf1, 0x33, 0xc0, 0x39, 0x86, 0x98];
// mov eax, 1; ret 4
const PATCH_RENDOGL_ON_ACTIVATE: [u8; 8] = [0xb8, 0x01, 0x00, 0x00, 0x00, 0xc2, 0x04, 0x00];

const RVA_PUMP_FRAME_FS_SKIP: usize = 0x1310d9;
const EXPECTED_PUMP_FRAME_FS_SKIP: [u8; 6] = [0x0f, 0x85, 0x71, 0xff, 0xff, 0xff];
const PATCH_PUMP_FRAME_FS_SKIP: [u8; 6] = [0x90; 6];

const RVA_VIDEO_APPLY_MODE_CALL: usize = 0x13d8d9;
const EXPECTED_VIDEO_APPLY_MODE_CALL: [u8; 5] = [0xe8, 0x62, 0x03, 0x00, 0x00];
const RVA_VIDEO_APPLY_MODE: usize = 0x13dc40;

const RVA_DEBUG_KEY: usize = 0x340154;
const RVA_ALT_DOWN: usize = 0x3bb06c;

const RVA_VID_FULLSCREEN_FLAGS: usize = 0x1995d8;
const RVA_VID_FULLSCREEN_INT: usize = 0x1995e0;
const RVA_VID_WIDTH_FLAGS: usize = 0x1994e8;
const RVA_VID_WIDTH_INT: usize = 0x1994f0;
const RVA_VID_HEIGHT_FLAGS: usize = 0x199510;
const RVA_VID_HEIGHT_INT: usize = 0x199518;
const RVA_VID_DEPTH_FLAGS: usize = 0x199538;
const RVA_VID_DEPTH_INT: usize = 0x199540;

const CVAR_MODIFIED: i32 = 0x2;

type VideoApplyModeFn = unsafe extern "C" fn();

static ENGINE_BASE: AtomicUsize = AtomicUsize::new(0);
static INITIALIZED: AtomicBool = AtomicBool::new(false);
static LAST_FULLSCREEN: AtomicI32 = AtomicI32::new(0);
static LAST_WIDTH: AtomicI32 = AtomicI32::new(0);
static LAST_HEIGHT: AtomicI32 = AtomicI32::new(0);
static LAST_DEPTH: AtomicI32 = AtomicI32::new(0);

unsafe fn read_mode(base: usize) -> (i32, i32, i32, i32) {
    (
        *((base + RVA_VID_FULLSCREEN_INT) as *const i32),
        *((base + RVA_VID_WIDTH_INT) as *const i32),
        *((base + RVA_VID_HEIGHT_INT) as *const i32),
        *((base + RVA_VID_DEPTH_INT) as *const i32),
    )
}

unsafe fn read_modified(base: usize) -> i32 {
    let mut mask = 0;
    if (*((base + RVA_VID_FULLSCREEN_FLAGS) as *const i32) & CVAR_MODIFIED) != 0 {
        mask |= 1;
    }
    if (*((base + RVA_VID_WIDTH_FLAGS) as *const i32) & CVAR_MODIFIED) != 0 {
        mask |= 2;
    }
    if (*((base + RVA_VID_HEIGHT_FLAGS) as *const i32) & CVAR_MODIFIED) != 0 {
        mask |= 4;
    }
    if (*((base + RVA_VID_DEPTH_FLAGS) as *const i32) & CVAR_MODIFIED) != 0 {
        mask |= 8;
    }
    mask
}

unsafe fn clear_modified(base: usize) {
    for rva in [
        RVA_VID_FULLSCREEN_FLAGS,
        RVA_VID_WIDTH_FLAGS,
        RVA_VID_HEIGHT_FLAGS,
        RVA_VID_DEPTH_FLAGS,
    ] {
        let p = (base + rva) as *mut i32;
        *p &= !CVAR_MODIFIED;
    }
}

unsafe extern "C" fn video_apply_mode_hook() {
    let base = ENGINE_BASE.load(Ordering::Relaxed);
    if base == 0 {
        return;
    }
    let alt_enter = *((base + RVA_DEBUG_KEY) as *const i32) == 10
        && *((base + RVA_ALT_DOWN) as *const i32) != 0;

    if !INITIALIZED.swap(true, Ordering::Relaxed) {
        let (fs, w, h, d) = read_mode(base);
        let mod_mask = read_modified(base);
        LAST_FULLSCREEN.store(fs, Ordering::Relaxed);
        LAST_WIDTH.store(w, Ordering::Relaxed);
        LAST_HEIGHT.store(h, Ordering::Relaxed);
        LAST_DEPTH.store(d, Ordering::Relaxed);
        if (mod_mask & 8) != 0 && !alt_enter {
            log(&format!(
                "video_fix: cleared stale startup vid_ColorDepth Modified flag (mode={w}x{h}x{d} fs={fs}, mask={mod_mask:#x})"
            ));
            clear_modified(base);
            return;
        }
    }

    if !alt_enter {
        let mod_mask = read_modified(base);
        if mod_mask != 0 {
            let (fs, w, h, d) = read_mode(base);
            let prev = (
                LAST_FULLSCREEN.load(Ordering::Relaxed),
                LAST_WIDTH.load(Ordering::Relaxed),
                LAST_HEIGHT.load(Ordering::Relaxed),
                LAST_DEPTH.load(Ordering::Relaxed),
            );
            if (fs, w, h, d) == prev {
                log(&format!(
                    "video_fix: skipped redundant GL re-init (unchanged {w}x{h}x{d} fs={fs}, mask={mod_mask:#x})"
                ));
                clear_modified(base);
                return;
            }
            log(&format!(
                "video_fix: applying mode change {:?} -> ({fs}, {w}, {h}, {d}) mask={mod_mask:#x}",
                prev
            ));
        }
    } else {
        log("video_fix: Alt+Enter detected; allowing mode toggle");
    }

    let orig: VideoApplyModeFn = std::mem::transmute(base + RVA_VIDEO_APPLY_MODE);
    orig();

    let (fs, w, h, d) = read_mode(base);
    LAST_FULLSCREEN.store(fs, Ordering::Relaxed);
    LAST_WIDTH.store(w, Ordering::Relaxed);
    LAST_HEIGHT.store(h, Ordering::Relaxed);
    LAST_DEPTH.store(d, Ordering::Relaxed);
}

/// Patches `RendOGL.dll`'s `CRender3DOpenGL::OnActivate` (`RVA 0x7b050`) to
/// return 1 without calling `ChangeDisplaySettingsA(NULL, 0)` or tearing down
/// and recreating the OpenGL context on fullscreen `WM_ACTIVATE` focus bounces.
pub(super) unsafe fn install_renderer(renderer: Handle) {
    if !replacement_enabled("SHINE_FIX_VIDEO_BLINK") {
        return;
    }
    if let Err(err) = verify_renderer(renderer) {
        log(&format!("video_fix: RendOGL OnActivate patch skipped: {err}"));
        return;
    }
    let site = (renderer as usize + RVA_RENDOGL_ON_ACTIVATE) as *mut u8;
    if std::slice::from_raw_parts(site, EXPECTED_RENDOGL_ON_ACTIVATE.len())
        != EXPECTED_RENDOGL_ON_ACTIVATE
    {
        log("video_fix: RendOGL OnActivate bytes differ from baseline; skipping patch");
        return;
    }
    let mut old = 0;
    if VirtualProtect(site.cast(), PATCH_RENDOGL_ON_ACTIVATE.len(), 0x40, &mut old) == 0 {
        log(&format!("video_fix: VirtualProtect failed on RendOGL OnActivate: {}", GetLastError()));
        return;
    }
    ptr::copy_nonoverlapping(
        PATCH_RENDOGL_ON_ACTIVATE.as_ptr(),
        site,
        PATCH_RENDOGL_ON_ACTIVATE.len(),
    );
    let mut ignored = 0;
    if VirtualProtect(site.cast(), PATCH_RENDOGL_ON_ACTIVATE.len(), old, &mut ignored) == 0
        || FlushInstructionCache(GetCurrentProcess(), site.cast(), PATCH_RENDOGL_ON_ACTIVATE.len()) == 0
    {
        log("fatal: video_fix failed to restore protection/flush cache on RendOGL OnActivate");
        std::process::exit(1);
    }
    log("video_fix: RendOGL OnActivate re-init patch installed (RVA=0x7b050)");
}

unsafe fn patch_pump_frame_fullscreen_skip(engine: Handle) {
    if let Err(err) = verify_engine(engine) {
        log(&format!("video_fix: PumpFrame fullscreen skip patch skipped: {err}"));
        return;
    }
    let site = (engine as usize + RVA_PUMP_FRAME_FS_SKIP) as *mut u8;
    if std::slice::from_raw_parts(site, EXPECTED_PUMP_FRAME_FS_SKIP.len())
        != EXPECTED_PUMP_FRAME_FS_SKIP
    {
        log("video_fix: PumpFrame bytes differ from baseline; skipping patch");
        return;
    }
    let mut old = 0;
    if VirtualProtect(site.cast(), PATCH_PUMP_FRAME_FS_SKIP.len(), 0x40, &mut old) == 0 {
        log(&format!("video_fix: VirtualProtect failed on PumpFrame: {}", GetLastError()));
        return;
    }
    ptr::copy_nonoverlapping(
        PATCH_PUMP_FRAME_FS_SKIP.as_ptr(),
        site,
        PATCH_PUMP_FRAME_FS_SKIP.len(),
    );
    let mut ignored = 0;
    if VirtualProtect(site.cast(), PATCH_PUMP_FRAME_FS_SKIP.len(), old, &mut ignored) == 0
        || FlushInstructionCache(GetCurrentProcess(), site.cast(), PATCH_PUMP_FRAME_FS_SKIP.len()) == 0
    {
        log("fatal: video_fix failed to restore protection/flush cache on PumpFrame");
        std::process::exit(1);
    }
    log("video_fix: PumpFrame fullscreen inactive-skip patch installed (RVA=0x1310d9)");
}

pub(super) unsafe fn install(engine: Handle) {
    if !replacement_enabled("SHINE_FIX_VIDEO_BLINK") {
        log("video_fix disabled (SHINE_FIX_VIDEO_BLINK=0)");
        return;
    }
    ENGINE_BASE.store(engine as usize, Ordering::Relaxed);
    patch_pump_frame_fullscreen_skip(engine);
    if let Err(err) = install_call_hook(
        engine,
        RVA_VIDEO_APPLY_MODE_CALL,
        EXPECTED_VIDEO_APPLY_MODE_CALL,
        video_apply_mode_hook as *const (),
    ) {
        log(&format!("video_fix: VideoApplyChangedDisplayMode hook not installed: {err}"));
    }
}
