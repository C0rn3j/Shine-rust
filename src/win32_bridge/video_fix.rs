//! Default-on Rust hooks fixing Wine/Wayland fullscreen blinking, minimizing,
//! and spurious OpenGL context re-creation (`SHINE_FIX_VIDEO_BLINK`, opt-out
//! with `SHINE_FIX_VIDEO_BLINK=0`):
//!
//! 1. `ShineEng.dll` `RVA 0x1311e2` (`WndProc` `case WM_KILLFOCUS`):
//!    NOPs `ShowWindow(ghWnd, SW_SHOWMINNOACTIVE)` (`7`) so spurious fullscreen
//!    focus loss does not minimize the window to an unrecoverable state.
//! 2. `RendOGL.dll` `RVA 0x7b050` (`CRender3DOpenGL::OnActivate`):
//!    Patches to `mov eax, 1; ret 4` so fullscreen `WM_ACTIVATE` bounces never
//!    call `ChangeDisplaySettingsA(NULL, 0)` or `Shutdown(1)` +
//!    `Initialize("Hired Team")` (which caused repeated grey reloads and
//!    3,700-line GL extension dumps in `ShineLog.txt`).
//! 3. `ShineEng.dll` `RVA 0x1310d9` (`PumpFrame`):
//!    NOPs `if (!g_nApp_active && vid_FullScreen) continue;` so a transient
//!    deactivation cannot freeze the menu on frame 1.
//! 4. `ShineEng.dll` `RVA 0x131207` (`WndProc` `case WM_ACTIVATE` ->
//!    `SetInputSystemActiveAndSoundSuppression`):
//!    Logs activation transitions, ignores spurious `WM_ACTIVATE(0)` when
//!    `ghWnd` is still the foreground window and not minimized, and calls
//!    `ShowWindow(ghWnd, SW_RESTORE)` on `WM_ACTIVATE(1)` if minimized.
//! 5. `ShineEng.dll` `RVA 0x13d8d9` (`VideoApplyChangedDisplayMode`):
//!    Clears the stale startup `vid_ColorDepth` `Modified` flag (missed by
//!    `CRealShineApp::mfInitialize`) and skips redundant GL re-inits when
//!    `(vid_FullScreen, vid_Width, vid_Height, vid_ColorDepth)` are unchanged
//!    (unless Alt+Enter was pressed).

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};

use super::{
    FlushInstructionCache, GetCurrentProcess, GetLastError, Handle, VirtualProtect,
    install_call_hook, log, replacement_enabled, verify_engine, verify_renderer,
};

#[link(name = "user32")]
unsafe extern "system" {
    fn GetForegroundWindow() -> *mut c_void;
    fn IsIconic(hwnd: *mut c_void) -> i32;
    fn ShowWindow(hwnd: *mut c_void, cmd_show: i32) -> i32;
}

const SW_RESTORE: i32 = 9;

const RVA_RENDOGL_ON_ACTIVATE: usize = 0x7b050;
const EXPECTED_RENDOGL_ON_ACTIVATE: [u8; 8] = [0x56, 0x8b, 0xf1, 0x33, 0xc0, 0x39, 0x86, 0x98];
// mov eax, 1; ret 4
const PATCH_RENDOGL_ON_ACTIVATE: [u8; 8] = [0xb8, 0x01, 0x00, 0x00, 0x00, 0xc2, 0x04, 0x00];

const RVA_WM_KILLFOCUS_SHOW_WINDOW: usize = 0x1311e2;
const EXPECTED_WM_KILLFOCUS_SHOW_WINDOW: [u8; 9] = [
    0x6a, 0x07, 0x50, 0xff, 0x15, 0x74, 0x62, 0x15, 0x10,
];
const PATCH_WM_KILLFOCUS_SHOW_WINDOW: [u8; 9] = [0x90; 9];

const RVA_PUMP_FRAME_FS_SKIP: usize = 0x1310d9;
const EXPECTED_PUMP_FRAME_FS_SKIP: [u8; 6] = [0x0f, 0x85, 0x71, 0xff, 0xff, 0xff];
const PATCH_PUMP_FRAME_FS_SKIP: [u8; 6] = [0x90; 6];

const RVA_WM_ACTIVATE_CALL: usize = 0x131207;
const EXPECTED_WM_ACTIVATE_CALL: [u8; 5] = [0xe8, 0x94, 0x0c, 0x00, 0x00];
const RVA_SET_INPUT_ACTIVE: usize = 0x131ea0;
const RVA_GHWND: usize = 0x3db718;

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

type SetInputActiveFn = unsafe extern "C" fn(i32, u32);
type VideoApplyModeFn = unsafe extern "C" fn();

static ENGINE_BASE: AtomicUsize = AtomicUsize::new(0);
static INITIALIZED: AtomicBool = AtomicBool::new(false);
static LAST_FULLSCREEN: AtomicI32 = AtomicI32::new(0);
static LAST_WIDTH: AtomicI32 = AtomicI32::new(0);
static LAST_HEIGHT: AtomicI32 = AtomicI32::new(0);
static LAST_DEPTH: AtomicI32 = AtomicI32::new(0);

unsafe fn patch_module_bytes(
    module: Handle,
    site_rva: usize,
    expected: &[u8],
    patch: &[u8],
    label: &str,
) {
    assert_eq!(expected.len(), patch.len());
    let site = (module as usize + site_rva) as *mut u8;
    if std::slice::from_raw_parts(site, expected.len()) != expected {
        log(&format!("video_fix: {label} bytes differ from baseline at RVA={site_rva:#x}; skipping"));
        return;
    }
    let mut old = 0;
    if VirtualProtect(site.cast(), patch.len(), 0x40, &mut old) == 0 {
        log(&format!("video_fix: VirtualProtect failed on {label}: {}", GetLastError()));
        return;
    }
    ptr::copy_nonoverlapping(patch.as_ptr(), site, patch.len());
    let mut ignored = 0;
    if VirtualProtect(site.cast(), patch.len(), old, &mut ignored) == 0
        || FlushInstructionCache(GetCurrentProcess(), site.cast(), patch.len()) == 0
    {
        log(&format!("fatal: video_fix failed to restore protection/flush cache on {label}"));
        std::process::exit(1);
    }
    log(&format!("video_fix: {label} installed (RVA={site_rva:#x})"));
}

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

unsafe extern "C" fn wm_activate_hook(active: i32, minimized: u32) {
    let base = ENGINE_BASE.load(Ordering::Relaxed);
    if base == 0 {
        return;
    }
    let hwnd = *((base + RVA_GHWND) as *const *mut c_void);
    let fg = GetForegroundWindow();
    let iconic = if hwnd.is_null() { 0 } else { IsIconic(hwnd) };
    log(&format!(
        "video_fix: WM_ACTIVATE active={active} minimized={minimized} hwnd={hwnd:p} fg={fg:p} iconic={iconic}"
    ));
    if active == 0 && minimized == 0 && !hwnd.is_null() && fg == hwnd {
        log("video_fix: ignoring spurious WM_ACTIVATE(0) while hwnd is still foreground");
        return;
    }
    if active != 0 && !hwnd.is_null() && iconic != 0 {
        log("video_fix: restoring iconic hwnd on WM_ACTIVATE(1)");
        ShowWindow(hwnd, SW_RESTORE);
    }
    let orig: SetInputActiveFn = std::mem::transmute(base + RVA_SET_INPUT_ACTIVE);
    orig(active, minimized);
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

/// Patches `RendOGL.dll`'s `CRender3DOpenGL::OnActivate` (`RVA 0x7b050`).
pub(super) unsafe fn install_renderer(renderer: Handle) {
    if !replacement_enabled("SHINE_FIX_VIDEO_BLINK") {
        return;
    }
    if let Err(err) = verify_renderer(renderer) {
        log(&format!("video_fix: RendOGL OnActivate patch skipped: {err}"));
        return;
    }
    patch_module_bytes(
        renderer,
        RVA_RENDOGL_ON_ACTIVATE,
        &EXPECTED_RENDOGL_ON_ACTIVATE,
        &PATCH_RENDOGL_ON_ACTIVATE,
        "RendOGL OnActivate re-init patch",
    );
}

pub(super) unsafe fn install(engine: Handle) {
    if !replacement_enabled("SHINE_FIX_VIDEO_BLINK") {
        log("video_fix disabled (SHINE_FIX_VIDEO_BLINK=0)");
        return;
    }
    ENGINE_BASE.store(engine as usize, Ordering::Relaxed);
    if let Err(err) = verify_engine(engine) {
        log(&format!("video_fix: ShineEng patches skipped: {err}"));
        return;
    }
    patch_module_bytes(
        engine,
        RVA_WM_KILLFOCUS_SHOW_WINDOW,
        &EXPECTED_WM_KILLFOCUS_SHOW_WINDOW,
        &PATCH_WM_KILLFOCUS_SHOW_WINDOW,
        "WM_KILLFOCUS fullscreen minimize patch",
    );
    patch_module_bytes(
        engine,
        RVA_PUMP_FRAME_FS_SKIP,
        &EXPECTED_PUMP_FRAME_FS_SKIP,
        &PATCH_PUMP_FRAME_FS_SKIP,
        "PumpFrame fullscreen inactive-skip patch",
    );
    if let Err(err) = install_call_hook(
        engine,
        RVA_WM_ACTIVATE_CALL,
        EXPECTED_WM_ACTIVATE_CALL,
        wm_activate_hook as *const (),
    ) {
        log(&format!("video_fix: WM_ACTIVATE hook not installed: {err}"));
    }
    if let Err(err) = install_call_hook(
        engine,
        RVA_VIDEO_APPLY_MODE_CALL,
        EXPECTED_VIDEO_APPLY_MODE_CALL,
        video_apply_mode_hook as *const (),
    ) {
        log(&format!("video_fix: VideoApplyChangedDisplayMode hook not installed: {err}"));
    }
}
