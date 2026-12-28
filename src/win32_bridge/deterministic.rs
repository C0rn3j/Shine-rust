//! Opt-in deterministic execution and OG AI trace hooks for `ShineEng.dll`.
//!
//! All hooks are strictly opt-in via environment variables so normal gameplay
//! is untouched:
//! - `SHINE_DETERMINISTIC=1`: shorthand for `SHINE_DETERMINISTIC_RNG=const:16383`
//!   and `SHINE_FIXED_DT=0.05` (unless overridden).
//! - `SHINE_DETERMINISTIC_RNG=const[:N]|lcg[:seed]`: patches `ShineEng.dll`'s
//!   MSVCRT `rand`/`srand` IAT slots (`0x1561dc` / `0x156210`).
//!   `const:16383` returns `0x3fff` (`rand01 ≈ 0.499985`), zeroing symmetric
//!   `(rand01 - 0.5)` jitter and forcing deterministic forward path/spawn order.
//!   `lcg:<seed>` runs a pinned MSVC-compatible LCG and ignores `srand()`.
//! - `SHINE_RENDERER_RNG=1`: include the loaded RendOGL in that same stream.
//! - `SHINE_FIXED_DT=<sec>`: replaces `AdvanceEngineFrameClock` (`0x13d430`)
//!   with an exact fixed frame delta so simulation is independent of wall clock.
//! - `SHINE_STARTUP_CMDS=<cmds>`: injects `;` or `\n`-separated console commands
//!   into `CCmd` (`0x348d98`) via `CommandBufferAppendText` (`0x123b60`) on frame 1.
//! - `SHINE_STOP_AT_TIME=<sec>`: exits cleanly once `g_nServer_active != 0` and
//!   `g_flServer_game_time >= sec`.
//! - `SHINE_MAX_FRAMES=<N>`: frame-count safety cap when `SHINE_STOP_AT_TIME` is set.
//! - `SHINE_AI_TRACE_OG=1|<path>`: hooks `CALL ThinkIdealWorldFrame` (`0x0f6863`)
//!   inside `ThinkBotObject` (`10 Hz` per bot) and logs `[AI_TRACE]` lines matching
//!   `ShineNative`'s `SHINE_AI_TRACE=1` schema.

use super::{
    install_call_hook, log, verify_engine, GetLastError, GetModuleHandleA, GetProcAddress,
    Handle, VirtualProtect,
};
use std::ffi::{c_char, CStr, CString};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;

#[path = "projectile_trace.rs"]
mod projectile_trace;
#[path = "physics_trace.rs"]
mod physics_trace;

// Verified RVAs for Bin/ShineEng.dll (SHA-256 0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70).
const IAT_RAND_RVA: usize = 0x1561dc;
const IAT_SRAND_RVA: usize = 0x156210;

const ADVANCE_CLOCK_CALL_RVA: usize = 0x13d742;
const ADVANCE_CLOCK_CALL_EXPECTED: [u8; 5] = [0xe8, 0xe9, 0xfc, 0xff, 0xff];
const ADVANCE_CLOCK_RVA: usize = 0x13d430;

const THINK_IDEAL_CALL_RVA: usize = 0x0f6863;
const THINK_IDEAL_CALL_EXPECTED: [u8; 5] = [0xe8, 0x98, 0x6a, 0xfd, 0xff];
const THINK_IDEAL_RVA: usize = 0x0cd300;

const CMD_GLOBAL_RVA: usize = 0x348d98;
const CMD_APPEND_TEXT_RVA: usize = 0x123b60;
const SERVER_GAME_TIME_RVA: usize = 0x29f908;
const SERVER_ACTIVE_RVA: usize = 0x3379f8;
const IS_DEDICATED_RVA: usize = 0x460ad4;

// RNG state: mode 0 = off, 1 = constant, 2 = pinned MSVC LCG.
static RNG_MODE: AtomicU32 = AtomicU32::new(0);
static RNG_CONST_VALUE: AtomicI32 = AtomicI32::new(0x3fff);
static RNG_LCG_STATE: AtomicU32 = AtomicU32::new(1);
static RNG_CALL_COUNT: AtomicU64 = AtomicU64::new(0);
static SPRAY_ROLL_RETURN: AtomicUsize = AtomicUsize::new(0);

// The verified x86 RenderParticleSpray update calls rand once to choose
// the emission count. Observe that call without consuming another roll.
#[unsafe(naked)]
unsafe extern "C" fn traced_renderer_rand() -> i32 {
    std::arch::naked_asm!(
        "mov eax, [esp]",
        "cmp eax, [{site}]",
        "je {trace}",
        "jmp {normal}",
        site = sym SPRAY_ROLL_RETURN,
        trace = sym trace_spray_roll,
        normal = sym deterministic_rand,
    )
}

unsafe extern "C" fn trace_spray_roll() -> i32 {
    // At 2002dce1 the current entity still holds the attached emitter pose.
    let base = SPRAY_ROLL_RETURN.load(Ordering::Relaxed) - 0x2dce1;
    let origin = unsafe {
        let entity = *((base + 0x4bd5f8) as *const usize);
        (entity != 0).then(|| *((entity + 0x160) as *const [f32; 3]))
    };
    log(&format!("spray RNG draws={} origin={origin:?}", rng_draw_count()));
    deterministic_rand()
}

pub(super) fn rng_draw_count() -> u64 {
    RNG_CALL_COUNT.load(Ordering::Relaxed)
}

// Clock / lifecycle hook state.
static ENGINE_BASE: AtomicUsize = AtomicUsize::new(0);
static FIXED_DT_BITS: AtomicU64 = AtomicU64::new(0); // 0 => call original AdvanceEngineFrameClock
static STOP_AT_TIME_BITS: AtomicU32 = AtomicU32::new(0); // 0 => disabled
static MAX_FRAMES: AtomicU64 = AtomicU64::new(0);
static FRAME_COUNT: AtomicU64 = AtomicU64::new(0);
static STARTUP_SENT: AtomicBool = AtomicBool::new(false);
static QUIT_SENT_FRAME: AtomicU64 = AtomicU64::new(0);
static STARTUP_CMDS: Mutex<Option<CString>> = Mutex::new(None);

// AI trace output file.
static AI_TRACE_FILE: Mutex<Option<File>> = Mutex::new(None);
static AI_TRACE_LINES: AtomicU64 = AtomicU64::new(0);

unsafe extern "C" fn deterministic_rand() -> i32 {
    RNG_CALL_COUNT.fetch_add(1, Ordering::Relaxed);
    match RNG_MODE.load(Ordering::Relaxed) {
        1 => RNG_CONST_VALUE.load(Ordering::Relaxed) & 0x7fff,
        2 => {
            let mut prev = RNG_LCG_STATE.load(Ordering::Relaxed);
            loop {
                let next = prev.wrapping_mul(214013).wrapping_add(2531011);
                match RNG_LCG_STATE.compare_exchange_weak(
                    prev,
                    next,
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                ) {
                    Ok(_) => return ((next >> 16) & 0x7fff) as i32,
                    Err(actual) => prev = actual,
                }
            }
        }
        _ => 0x3fff,
    }
}

unsafe extern "C" fn deterministic_srand(_seed: u32) {
    // Intentionally ignored so wall-clock timeGetTime() seeding cannot alter RNG state.
}

unsafe fn patch_iat_slot(slot: *mut usize, replacement: usize) -> Result<usize, String> {
    let original = ptr::read_volatile(slot);
    let mut old = 0u32;
    if VirtualProtect(slot.cast(), std::mem::size_of::<usize>(), 0x04, &mut old) == 0 {
        return Err(format!("VirtualProtect on IAT failed: {}", GetLastError()));
    }
    ptr::write_volatile(slot, replacement);
    let mut ignored = 0u32;
    if VirtualProtect(slot.cast(), std::mem::size_of::<usize>(), old, &mut ignored) == 0 {
        log(&format!(
            "fatal: could not restore IAT page protection: {}",
            GetLastError()
        ));
        std::process::exit(1);
    }
    Ok(original)
}

unsafe fn append_console_command(base: usize, cmd: &CStr) {
    let cmd_global = (base + CMD_GLOBAL_RVA) as *mut u8;
    let append: unsafe extern "thiscall" fn(*mut u8, *const c_char) =
        std::mem::transmute(base + CMD_APPEND_TEXT_RVA);
    append(cmd_global, cmd.as_ptr());
}

fn flush_trace_file() {
    if let Ok(mut guard) = AI_TRACE_FILE.lock() {
        if let Some(ref mut file) = *guard {
            let _ = file.flush();
        }
    }
}

unsafe extern "thiscall" fn advance_engine_frame_clock_hook(
    this: *mut u8,
    delta_sec: f64,
) -> i32 {
    let base = ENGINE_BASE.load(Ordering::Relaxed);
    let frame = FRAME_COUNT.fetch_add(1, Ordering::Relaxed) + 1;

    // Inject startup commands on frame 1 (after CRealShineApp::mfInitialize has completed).
    if !STARTUP_SENT.swap(true, Ordering::AcqRel) {
        if let Ok(frames) = std::env::var("SHINE_CAPTURE_DEMO_FRAMES") {
            if let Err(error) = super::demo_capture::install(base, &frames) {
                log(&format!("Demo capture failed: {error}"));
                std::process::exit(1);
            }
        }
        if let Ok(mut guard) = STARTUP_CMDS.lock() {
            if let Some(cmds) = guard.take() {
                log(&format!(
                    "deterministic: injecting startup commands ({} bytes)",
                    cmds.as_bytes().len()
                ));
                append_console_command(base, &cmds);
                projectile_trace::add_bots(base);
                physics_trace::add_bot(base);
            }
        }
    }

    projectile_trace::frame(base);
    physics_trace::frame(base);

    // Check stop condition based on g_nServer_active and g_flServer_game_time.
    let stop_bits = STOP_AT_TIME_BITS.load(Ordering::Relaxed);
    if stop_bits != 0 {
        let stop_at = f32::from_bits(stop_bits);
        let server_active = ptr::read_volatile((base + SERVER_ACTIVE_RVA) as *const i32);
        let server_time = ptr::read_volatile((base + SERVER_GAME_TIME_RVA) as *const f32);
        let quit_frame = QUIT_SENT_FRAME.load(Ordering::Relaxed);
        if quit_frame != 0 {
            if frame >= quit_frame + 3 {
                flush_trace_file();
                log(&format!(
                    "deterministic: exiting cleanly at server_time={server_time:.3}s frame={frame} rand_calls={} trace_lines={}",
                    RNG_CALL_COUNT.load(Ordering::Relaxed),
                    AI_TRACE_LINES.load(Ordering::Relaxed),
                ));
                std::process::exit(0);
            }
        } else if server_active != 0 && server_time >= stop_at {
            QUIT_SENT_FRAME.store(frame, Ordering::Relaxed);
            flush_trace_file();
            log(&format!(
                "deterministic: reached stop_at={stop_at:.3}s (server_time={server_time:.3}s, frame={frame}); sending quit"
            ));
            let quit_cmd = CStr::from_bytes_with_nul_unchecked(b"quit\n\0");
            append_console_command(base, quit_cmd);
        }
    }

    let max_frames = MAX_FRAMES.load(Ordering::Relaxed);
    if max_frames != 0 && frame >= max_frames {
        let server_active = ptr::read_volatile((base + SERVER_ACTIVE_RVA) as *const i32);
        let server_time = ptr::read_volatile((base + SERVER_GAME_TIME_RVA) as *const f32);
        let dedicated = ptr::read_volatile((base + IS_DEDICATED_RVA) as *const i32);
        flush_trace_file();
        log(&format!(
            "deterministic: reached SHINE_MAX_FRAMES={max_frames} (server_active={server_active} server_time={server_time:.3}s dedicated={dedicated}); exiting"
        ));
        std::process::exit(0);
    }

    let dt_bits = FIXED_DT_BITS.load(Ordering::Relaxed);
    if dt_bits != 0 {
        let dt = f64::from_bits(dt_bits);
        let raw_time = ptr::read_unaligned(this.add(0x30).cast::<f64>()) + dt;
        ptr::write_unaligned(this.add(0x30).cast::<f64>(), raw_time);
        ptr::write_unaligned(this.add(0x20).cast::<f64>(), dt);
        ptr::write_unaligned(this.add(0x38).cast::<f64>(), raw_time);
        1
    } else {
        let original: unsafe extern "thiscall" fn(*mut u8, f64) -> i32 =
            std::mem::transmute(base + ADVANCE_CLOCK_RVA);
        original(this, delta_sec)
    }
}

unsafe fn read_cstr_lossy(ptr_char: *const c_char, max_len: usize) -> String {
    if ptr_char.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while len < max_len {
        if *ptr_char.add(len) == 0 {
            break;
        }
        len += 1;
    }
    let slice = std::slice::from_raw_parts(ptr_char.cast::<u8>(), len);
    String::from_utf8_lossy(slice).into_owned()
}

fn fmt_opt_pt(pt: Option<[f32; 3]>) -> String {
    match pt {
        Some([x, y, z]) => format!("({x:.1},{y:.1},{z:.1})"),
        None => "none".to_string(),
    }
}

unsafe extern "thiscall" fn think_ideal_world_trace_hook(ideal_world: *mut u8) {
    let base = ENGINE_BASE.load(Ordering::Relaxed);
    let original: unsafe extern "thiscall" fn(*mut u8) =
        std::mem::transmute(base + THINK_IDEAL_RVA);
    original(ideal_world);

    if ideal_world.is_null() {
        return;
    }
    let owner = ptr::read_unaligned(ideal_world.add(0x1a50).cast::<*const u8>());
    if owner.is_null() {
        return;
    }

    let t_now = ptr::read_volatile((base + SERVER_GAME_TIME_RVA) as *const f32);
    let pos = ptr::read_unaligned(owner.add(0x01c).cast::<[f32; 3]>());
    let vel = ptr::read_unaligned(owner.add(0x028).cast::<[f32; 3]>());
    let hp_f = ptr::read_unaligned(owner.add(0x04c).cast::<f32>());
    let angles = ptr::read_unaligned(owner.add(0x05c).cast::<[f32; 3]>());
    let team_num = ptr::read_unaligned(owner.add(0x394).cast::<i32>());
    let ent_num = ptr::read_unaligned(owner.add(0x2a8).cast::<i32>());
    let ps = ptr::read_unaligned(owner.add(0x358).cast::<*const u8>());

    let (name, yaw, hp, arm, weap, own_w, fwd, right) = if !ps.is_null() {
        let name = read_cstr_lossy(ps.add(0x024).cast::<c_char>(), 64);
        let view_angles = ptr::read_unaligned(ps.add(0x124).cast::<[f32; 3]>());
        let weap = ptr::read_unaligned(ps.add(0x160).cast::<i32>());
        let stats_hp = ptr::read_unaligned(ps.add(0x164).cast::<i16>());
        let stats_arm = ptr::read_unaligned(ps.add(0x164 + 4 * 2).cast::<i16>());
        let stats_own_w = ptr::read_unaligned(ps.add(0x164 + 7 * 2).cast::<u16>());
        let cmd_fwd = ptr::read_unaligned(ps.add(0x208 + 10).cast::<i8>());
        let cmd_right = ptr::read_unaligned(ps.add(0x208 + 11).cast::<i8>());
        let hp_out = if stats_hp != 0 {
            i32::from(stats_hp)
        } else {
            hp_f.round() as i32
        };
        (
            if name.is_empty() {
                format!("Bot{ent_num}")
            } else {
                name
            },
            view_angles[1],
            hp_out,
            i32::from(stats_arm),
            weap,
            stats_own_w,
            cmd_fwd,
            cmd_right,
        )
    } else {
        (
            format!("Bot{ent_num}"),
            angles[1],
            hp_f.round() as i32,
            0,
            0,
            0u16,
            0i8,
            0i8,
        )
    };

    let team_s = match team_num {
        1 => "B",
        2 => "R",
        _ => "N",
    };

    let b_direct = ptr::read_unaligned(ideal_world.add(0x0e95).cast::<u8>());
    let stuck_flag = ptr::read_unaligned(ideal_world.add(0x0e96).cast::<i16>());
    let nav_cursor = ptr::read_unaligned(ideal_world.add(0x13b4).cast::<i16>());
    let nav_count = ptr::read_unaligned(ideal_world.add(0x13b6).cast::<i16>());
    let buttons = ptr::read_unaligned(ideal_world.add(0x13f4).cast::<u32>());
    let main_obj = ptr::read_unaligned(ideal_world.add(0x14bc).cast::<*const u8>());

    let mut obj_name = "none".to_string();
    let mut target_pt: Option<[f32; 3]> = None;
    let mut target_cls = String::new();
    if !main_obj.is_null() {
        let name_ptr = ptr::read_unaligned(main_obj.add(0x28).cast::<*const c_char>());
        let s = read_cstr_lossy(name_ptr, 64);
        if !s.is_empty() {
            obj_name = s;
        }
        let item_ent = ptr::read_unaligned(main_obj.add(0xa0).cast::<*const u8>());
        let enemy_ent = ptr::read_unaligned(main_obj.add(0x98).cast::<*const u8>());
        let obj_pos = ptr::read_unaligned(main_obj.add(0x7c).cast::<[f32; 3]>());
        if !item_ent.is_null() {
            target_pt = Some(ptr::read_unaligned(item_ent.add(0x01c).cast::<[f32; 3]>()));
            let cls_ptr = ptr::read_unaligned(item_ent.add(0x08c).cast::<*const c_char>());
            target_cls = read_cstr_lossy(cls_ptr, 48);
        } else if !enemy_ent.is_null() {
            target_pt = Some(ptr::read_unaligned(enemy_ent.add(0x01c).cast::<[f32; 3]>()));
            let cls_ptr = ptr::read_unaligned(enemy_ent.add(0x08c).cast::<*const c_char>());
            target_cls = read_cstr_lossy(cls_ptr, 48);
        } else if obj_pos[0].is_finite()
            && obj_pos[1].is_finite()
            && obj_pos[2].is_finite()
            && (obj_pos[0] != 0.0 || obj_pos[1] != 0.0 || obj_pos[2] != 0.0)
        {
            target_pt = Some(obj_pos);
        }
    }

    let (wp_str, wp_pt) = if nav_cursor >= 0 && nav_cursor < nav_count && nav_count <= 64 {
        let desc = ideal_world.add(0x0eb4 + (nav_cursor as usize) * 20);
        let p_node = ptr::read_unaligned(desc.cast::<*const u8>());
        if !p_node.is_null() {
            let w_num = ptr::read_unaligned(p_node.add(0xdc).cast::<u16>());
            let node_pos = ptr::read_unaligned(p_node.add(0xe8).cast::<[f32; 3]>());
            (
                format!("#{w_num}({:.1},{:.1},{:.1})", node_pos[0], node_pos[1], node_pos[2]),
                Some(node_pos),
            )
        } else {
            let pt = ptr::read_unaligned(desc.add(8).cast::<[f32; 3]>());
            (fmt_opt_pt(Some(pt)), Some(pt))
        }
    } else {
        ("none".to_string(), None)
    };
    let _ = wp_pt;

    let cls_suffix = if target_cls.is_empty() {
        String::new()
    } else {
        format!(" target_cls={target_cls}")
    };

    let line = format!(
        "[AI_TRACE] t={t_now:.2} bot={name} ent={ent_num} team={team_s} pos=({:.1},{:.1},{:.1}) vel=({:.1},{:.1},{:.1}) yaw={yaw:.1} hp={hp} arm={arm} weap={weap} own_w={own_w:#06x} stuck={stuck_flag} direct={b_direct} nav={nav_cursor}/{nav_count} obj={obj_name} target={} wp={wp_str} wish=({fwd},{right}) btn={buttons:#010x}{cls_suffix}\n",
        pos[0],
        pos[1],
        pos[2],
        vel[0],
        vel[1],
        vel[2],
        fmt_opt_pt(target_pt),
    );

    if let Ok(mut guard) = AI_TRACE_FILE.lock() {
        if let Some(ref mut file) = *guard {
            let _ = file.write_all(line.as_bytes());
            let _ = file.flush();
            AI_TRACE_LINES.fetch_add(1, Ordering::Relaxed);
        }
    }
}

fn parse_rng_spec(spec: &str) -> Result<(u32, i32, u32), String> {
    let trimmed = spec.trim();
    if trimmed == "1" || trimmed.eq_ignore_ascii_case("const") {
        return Ok((1, 0x3fff, 1));
    }
    if let Some(rest) = trimmed
        .strip_prefix("const:")
        .or_else(|| trimmed.strip_prefix("CONST:"))
    {
        let val: i32 = rest
            .trim()
            .parse()
            .map_err(|_| format!("invalid const RNG value: {rest}"))?;
        return Ok((1, val & 0x7fff, 1));
    }
    if trimmed.eq_ignore_ascii_case("lcg") {
        return Ok((2, 0x3fff, 1));
    }
    if let Some(rest) = trimmed
        .strip_prefix("lcg:")
        .or_else(|| trimmed.strip_prefix("LCG:"))
    {
        let seed: u32 = rest
            .trim()
            .parse()
            .map_err(|_| format!("invalid LCG seed: {rest}"))?;
        return Ok((2, 0x3fff, seed));
    }
    Err(format!(
        "unrecognized SHINE_DETERMINISTIC_RNG={trimmed:?} (expected const[:N] or lcg[:seed])"
    ))
}

unsafe fn install_rng_hook(engine: Handle, spec: &str) -> Result<(), String> {
    verify_engine(engine)?;
    let (mode, const_val, lcg_seed) = parse_rng_spec(spec)?;
    RNG_MODE.store(mode, Ordering::Relaxed);
    RNG_CONST_VALUE.store(const_val, Ordering::Relaxed);
    RNG_LCG_STATE.store(lcg_seed, Ordering::Relaxed);

    install_rng_slots(engine, IAT_RAND_RVA, IAT_SRAND_RVA)?;
    log(&format!(
        "deterministic RNG installed: mode={spec} (const={const_val}, lcg_seed={lcg_seed})"
    ));
    if std::env::var("SHINE_RENDERER_RNG").as_deref() == Ok("1") {
        let renderer = GetModuleHandleA(b"RendOGL.dll\0".as_ptr().cast());
        if renderer.is_null() {
            return Err("RendOGL is not loaded".into());
        }
        super::verify_renderer(renderer)?;
        // Both DLLs normally consume the same thread's MSVCRT sequence.
        install_rng_slots(renderer, 0x8f0a4, 0x8f108)?;
        log("RendOGL deterministic RNG installed");
    }
    Ok(())
}

unsafe fn install_rng_slots(module: Handle, rand_rva: usize, srand_rva: usize) -> Result<(), String> {
    let rand_slot = (module as usize + rand_rva) as *mut usize;
    let srand_slot = (module as usize + srand_rva) as *mut usize;
    let msvcrt = GetModuleHandleA(b"MSVCRT.dll\0".as_ptr().cast());
    if msvcrt.is_null() {
        return Err("MSVCRT is not loaded".into());
    }
    {
        let expected_rand = GetProcAddress(msvcrt, b"rand\0".as_ptr().cast()) as usize;
        let expected_srand = GetProcAddress(msvcrt, b"srand\0".as_ptr().cast()) as usize;
        let actual_rand = ptr::read_volatile(rand_slot);
        let actual_srand = ptr::read_volatile(srand_slot);
        if expected_rand == 0 || actual_rand != expected_rand {
            return Err(format!(
                "rand IAT slot {:#x} holds {:#x}, expected MSVCRT rand {:#x}",
                rand_rva, actual_rand, expected_rand
            ));
        }
        if expected_srand == 0 || actual_srand != expected_srand {
            return Err(format!(
                "srand IAT slot {:#x} holds {:#x}, expected MSVCRT srand {:#x}",
                srand_rva, actual_srand, expected_srand
            ));
        }
    }

    let rand_fn = if rand_rva == 0x8f0a4 && std::env::var("SHINE_TRACE_DEMO_RNG").as_deref() == Ok("1") {
        SPRAY_ROLL_RETURN.store(module as usize + 0x2dce1, Ordering::Relaxed);
        traced_renderer_rand
    } else {
        deterministic_rand
    };
    let original = patch_iat_slot(rand_slot, rand_fn as *const () as usize)?;
    if let Err(err) = patch_iat_slot(srand_slot, deterministic_srand as *const () as usize) {
        patch_iat_slot(rand_slot, original)?;
        return Err(err);
    }
    Ok(())
}

pub unsafe fn install_from_env(engine: Handle) {
    let base = engine as usize;
    ENGINE_BASE.store(base, Ordering::Relaxed);

    let shorthand = std::env::var_os("SHINE_DETERMINISTIC").as_deref()
        == Some(std::ffi::OsStr::new("1"));

    let rng_spec = std::env::var("SHINE_DETERMINISTIC_RNG")
        .ok()
        .filter(|s| !s.trim().is_empty() && s.trim() != "0")
        .or_else(|| shorthand.then(|| "const:16383".to_string()));

    if let Some(ref spec) = rng_spec {
        if let Err(err) = install_rng_hook(engine, spec) {
            log(&format!("deterministic RNG setup incomplete: {err}"));
        }
    }

    let fixed_dt = std::env::var("SHINE_FIXED_DT")
        .ok()
        .and_then(|s| s.trim().parse::<f64>().ok())
        .filter(|&v| v.is_finite() && v > 0.0 && v <= 1.0)
        .or_else(|| shorthand.then_some(0.05));

    let stop_at = std::env::var("SHINE_STOP_AT_TIME")
        .ok()
        .and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|&v| v.is_finite() && v > 0.0);

    let max_frames = std::env::var("SHINE_MAX_FRAMES")
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .or_else(|| stop_at.map(|_| 200_000));

    let startup_cmds = std::env::var("SHINE_STARTUP_CMDS")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(|s| {
            let mut normalized = s.replace(';', "\n");
            if !normalized.ends_with('\n') {
                normalized.push('\n');
            }
            normalized
        });

    let projectiles = projectile_trace::install(engine).unwrap_or_else(projectile_trace::fail);
    let physics = physics_trace::install(engine).unwrap_or_else(physics_trace::fail);
    let need_clock_hook =
        projectiles || physics || fixed_dt.is_some() || stop_at.is_some() || max_frames.is_some() || startup_cmds.is_some();

    if need_clock_hook {
        if let Some(dt) = fixed_dt {
            FIXED_DT_BITS.store(dt.to_bits(), Ordering::Relaxed);
        }
        if let Some(t) = stop_at {
            STOP_AT_TIME_BITS.store(t.to_bits(), Ordering::Relaxed);
        }
        if let Some(mf) = max_frames {
            MAX_FRAMES.store(mf, Ordering::Relaxed);
        }
        if let Some(cmds) = startup_cmds {
            match CString::new(cmds) {
                Ok(cstr) => {
                    if let Ok(mut guard) = STARTUP_CMDS.lock() {
                        *guard = Some(cstr);
                    }
                }
                Err(_) => log("deterministic: SHINE_STARTUP_CMDS contains NUL byte; ignored"),
            }
        }
        if let Err(err) = install_call_hook(
            engine,
            ADVANCE_CLOCK_CALL_RVA,
            ADVANCE_CLOCK_CALL_EXPECTED,
            advance_engine_frame_clock_hook as *const (),
        ) {
            log(&format!("deterministic clock hook not installed: {err}"));
            if projectiles || physics {
                std::process::exit(1);
            }
        } else {
            log(&format!(
                "deterministic clock hook installed: fixed_dt={fixed_dt:?} stop_at={stop_at:?} max_frames={max_frames:?}"
            ));
        }
    }

    if let Ok(trace_val) = std::env::var("SHINE_AI_TRACE_OG") {
        let trimmed = trace_val.trim();
        if !trimmed.is_empty() && trimmed != "0" {
            let path = if trimmed == "1" {
                "og-ai-trace.log"
            } else {
                trimmed
            };
            match OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(path)
            {
                Ok(file) => {
                    if let Ok(mut guard) = AI_TRACE_FILE.lock() {
                        *guard = Some(file);
                    }
                    if let Err(err) = install_call_hook(
                        engine,
                        THINK_IDEAL_CALL_RVA,
                        THINK_IDEAL_CALL_EXPECTED,
                        think_ideal_world_trace_hook as *const (),
                    ) {
                        log(&format!("OG AI trace hook not installed: {err}"));
                    } else {
                        log(&format!("OG AI trace hook installed: output={path}"));
                    }
                }
                Err(err) => {
                    log(&format!("OG AI trace failed to open {path}: {err}"));
                }
            }
        }
    }
}
