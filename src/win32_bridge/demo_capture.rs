//! Opt-in original renderer readback for scripts/compare-demo.py.
use super::{GetModuleHandleA, VirtualProtect, log, verify_engine, verify_renderer};
use std::sync::atomic::{AtomicU32, Ordering};
use std::{ffi::c_void, io::Write, ptr, sync::OnceLock};

#[path = "lab_scenario.rs"]
mod lab_scenario;

struct Capture {
    liquid_range: Option<(u32, u32)>,
    fire_test: bool,
    weapon_test: bool,
    live: bool,
    engine: usize,
    renderer: usize,
    frames: Vec<u32>,
}

static CAPTURE: OnceLock<Capture> = OnceLock::new();
static ORDINAL: AtomicU32 = AtomicU32::new(0);

#[link(name = "opengl32")]
unsafe extern "system" {
    fn glReadPixels(x: i32, y: i32, w: i32, h: i32, format: u32, ty: u32, pixels: *mut c_void);
    fn glGetError() -> u32;
    fn glGetIntegerv(key: u32, value: *mut i32);
    fn glPushClientAttrib(mask: u32);
    fn glPopClientAttrib();
    fn glPixelStorei(key: u32, value: i32);
    fn glReadBuffer(buffer: u32);
}

pub(super) unsafe fn install(engine: usize, list: &str) -> Result<(), String> {
    let mut frames = list
        .split(',')
        .map(str::parse::<u32>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    frames.sort_unstable();
    // SAFETY: the clock hook supplies the loaded module. Verify both disk
    // hashes and the relocated method before touching the vtable.
    unsafe {
        verify_engine(engine as _)?;
        let module = GetModuleHandleA(c"RendOGL.dll".as_ptr());
        if module.is_null() {
            return Err("RendOGL not loaded".into());
        }
        verify_renderer(module)?;
        let renderer = module as usize;
        // OGLRenderer +0x40: thiscall, no stack arguments. Replace only this
        // relocated pointer and forward to the untouched original method.
        let slot = (renderer + 0x95110) as *mut usize;
        if ptr::read_volatile(slot) != renderer + 0x57900 {
            return Err("unexpected renderer end-frame slot".into());
        }
        if let Ok(spec) = std::env::var("SHINE_LAB_SCENARIO")
            && !spec.trim().is_empty()
        {
            lab_scenario::install(engine, &spec)?;
        }
        let hook_flush = std::env::var("SHINE_CAPTURE_LIVE").as_deref() == Ok("1")
            && std::env::var("SHINE_LAB_SCENARIO").is_ok_and(|s| !s.trim().is_empty());
        let flush_slot = (renderer + 0x95170) as *mut usize;
        if hook_flush && ptr::read_volatile(flush_slot) != renderer + 0x4b640 {
            return Err("unexpected renderer reset-and-flush slot".into());
        }
        CAPTURE
            .set(Capture {
                liquid_range: match std::env::var("SHINE_TEST_LIQUID_DAMAGE").as_deref() {
                    Ok("first") => Some((0, 14)),
                    Ok("second") => Some((15, 28)),
                    Ok("armored-first") => Some((29, 43)),
                    Ok("armored-second") => Some((44, 57)),
                    Ok("tmm") => Some((58, 59)),
                    _ => None,
                },
                fire_test: std::env::var("SHINE_TEST_WEAPON_SWITCH").as_deref() == Ok("fire"),
                weapon_test: std::env::var("SHINE_TEST_WEAPON_SWITCH").as_deref() == Ok("1"),
                live: std::env::var("SHINE_CAPTURE_LIVE").as_deref() == Ok("1"),
                engine,
                renderer,
                frames,
            })
            .map_err(|_| "duplicate capture")?;
        let mut old = 0;
        if VirtualProtect(slot.cast(), 4, 4, &mut old) == 0 {
            return Err("cannot write slot".into());
        }
        ptr::write_volatile(slot, end_frame as *const () as usize);
        let mut ignored = 0;
        if VirtualProtect(slot.cast(), 4, old, &mut ignored) == 0 {
            return Err("cannot restore slot protection".into());
        }
        if hook_flush {
            let mut old_flush = 0;
            if VirtualProtect(flush_slot.cast(), 4, 4, &mut old_flush) == 0 {
                return Err("cannot write reset-and-flush slot".into());
            }
            ptr::write_volatile(flush_slot, reset_and_flush_hook as *const () as usize);
            let mut ignored_flush = 0;
            if VirtualProtect(flush_slot.cast(), 4, old_flush, &mut ignored_flush) == 0 {
                return Err("cannot restore reset-and-flush slot protection".into());
            }
        }
        log("Demo capture installed");
        Ok(())
    }
}

unsafe extern "thiscall" fn reset_and_flush_hook(this: *mut c_void) {
    let c = CAPTURE.get().unwrap();
    // SAFETY: installed only on the verified renderer's vtable +0xa0 slot.
    unsafe {
        lab_scenario::capture_sorted_3d_fans(c.renderer);
        let original: unsafe extern "thiscall" fn(*mut c_void) =
            std::mem::transmute(c.renderer + 0x4b640);
        original(this);
    }
}

unsafe extern "thiscall" fn end_frame(this: *mut c_void) {
    let c = CAPTURE.get().unwrap();
    // SAFETY: installed only on the verified renderer's render-thread slot.
    let result = unsafe {
        let original: unsafe extern "thiscall" fn(*mut c_void) =
            std::mem::transmute(c.renderer + 0x57900);
        let result = capture(c);
        original(this);
        result
    };
    match result {
        Ok(false) => {}
        Ok(true) => std::process::exit(0),
        Err(e) => {
            log(&format!("Demo capture failed: {e}"));
            std::process::exit(1);
        }
    }
}

unsafe fn capture(c: &Capture) -> std::io::Result<bool> {
    // SAFETY: RVAs are for the two verified 32-bit images. The active
    // snapshot and OGLViewState remain live until the original swap.
    unsafe {
        let int = |rva: usize| ptr::read_volatile((c.engine + rva) as *const u32);
        if (!c.live && (int(0x1ec59c) == 0 || int(0x1ec5a0) == 0))
            || int(0x1ec5e4) != 4
            || int(0x1d0958) == 0
        {
            return Ok(false);
        }
        let n = ORDINAL.fetch_add(1, Ordering::Relaxed);
        if c.live && let Some((first, last)) = c.liquid_range {
            return trace_liquid_damage(c.engine, n, first, last);
        }
        if c.live && (c.weapon_test || c.fire_test) {
            trace_switch(c.engine, n, c.fire_test)?;
        }
        if c.live {
            lab_scenario::tick(c.engine, n)?;
        }
        if std::env::var("SHINE_TRACE_DEMO_RNG").as_deref() == Ok("1") {
            log(&format!("demo RNG frame={n} draws={}", super::deterministic::rng_draw_count()));
        }
        let view = c.renderer + 0x4be150;
        let f = |offset: usize| ptr::read_volatile((view + offset) as *const f32);
        let mut viewport = [0; 4];
        glGetIntegerv(0xba2, viewport.as_mut_ptr());
        let [x, y, w, h] = viewport;
        if x != 0 || y != 0 || !(1..=8192).contains(&w) || !(1..=8192).contains(&h) {
            return Err(std::io::Error::other("invalid GL viewport"));
        }
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open("og-trace.txt")?;
        write!(
            file,
            "{w} {h} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
            int(0x1ec5ac),
            f32::from_bits(int(0x1d0940)),
            int(0x1ec62c),
            ptr::read_volatile((int(0x1d0958) as usize + 4) as *const f32),
            f(0),
            f(4),
            f(8),
            f(12),
            f(16),
            f(20),
            f(36),
            f(40),
            f(44),
            f(276),
            f(296)
        )?;
        if c.live {
            // Verified RendOGL g_flRender_scene_time, sampled before the swap.
            let scene = ptr::read_volatile((c.renderer + 0x542878) as *const f32);
            // ScrollVertexTexcoords reads this second clock directly.
            let material = ptr::read_volatile((c.renderer + 0x54287c) as *const f32);
            write!(file, " {scene} {material}")?;
            // ClientCalculateViewWeaponTransform reads the three spring offsets
            // at 100148f5. Camera origin alone loses the independent landing dip.
            for axis in 0..3 {
                let offset = ptr::read_volatile((c.engine + 0x28ff80 + axis * 4) as *const f32);
                write!(file, " {offset}")?;
            }
            // ClientCalculateViewWeaponTransform (10014693): the predicted
            // horizontal speed drives sway even while the eye is stationary.
            let speed = f32::from_bits(int(0x1d08c0));
            let stride = f32::from_bits(int(0x1d08c4));
            let signed_stride = if int(0x1d08bc) & 1 == 0 { stride } else { -stride };
            write!(file, " {speed} {signed_stride}")?;
        }
        writeln!(file)?;
        if c.frames.binary_search(&n).is_err() {
            return Ok(false);
        }
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        let mut read = 0;
        let mut draw = 0;
        glGetIntegerv(0xc02, &mut read);
        glGetIntegerv(0xc01, &mut draw);
        glPushClientAttrib(1);
        for key in [0xd02, 0xd03, 0xd04] {
            glPixelStorei(key, 0);
        }
        glPixelStorei(0xd05, 1);
        glReadBuffer(draw as u32);
        glReadPixels(0, 0, w, h, 0x1908, 0x1401, pixels.as_mut_ptr().cast());
        glReadBuffer(read as u32);
        glPopClientAttrib();
        let error = glGetError();
        if error != 0 {
            return Err(std::io::Error::other(format!("GL error {error:#x}")));
        }
        std::fs::write(format!("og-{n}.rgba"), pixels)?;
        Ok(c.frames.last() == Some(&n))
    }
}

// The original handles immersion, damage, death and respawn. Only move
// the local player once per trial, from a dry spawn to the next numbered bay.
unsafe fn trace_liquid_damage(base: usize, n: u32, first: u32, last: u32) -> std::io::Result<bool> {
    static TRIAL: AtomicU32 = AtomicU32::new(0);
    static START: AtomicU32 = AtomicU32::new(40);
    static DEATH: AtomicU32 = AtomicU32::new(0);
    unsafe {
        let word = |p: usize| ptr::read_unaligned(p as *const usize);
        let table = word(base + 0x2a83c0);
        let player = if table != 0 && word(base + 0x337e70) >= 2 { word(table + 4) } else { 0 };
        let ps = if player == 0 { 0 } else { word(player + 0x358) };
        if ps == 0 || word(ps + 0x20) != 1 {
            return Err(std::io::Error::other("expected local DM player"));
        }
        let f = |p| f32::from_bits(word(p) as u32);
        let trial = first + TRIAL.load(Ordering::Relaxed);
        let start = START.load(Ordering::Relaxed);
        let death = DEATH.load(Ordering::Relaxed);
        let hp = f(player + 0x4c);
        if n > start + 850 {
            return Err(std::io::Error::other(format!("liquid trial {trial} timed out")));
        }
        if death != 0 {
            let button = (base + 0x1ebcd0 + 601268 + 1856 + 13*8 + 2) as *mut u8;
            *button = u8::from(hp <= 0.0 && n >= death + 50);
            if hp > 0.0 {
                TRIAL.fetch_add(1, Ordering::Relaxed);
                DEATH.store(0, Ordering::Relaxed);
                START.store(n + 40, Ordering::Relaxed);
            }
            return Ok(false);
        }
        if n < start { return Ok(false); }
        if n == start && trial >= 29 && trial != 58 {
            *((ps + 0x16c) as *mut i16) = 100;
        }
        let armor = *((ps + 0x16c) as *const i16);
        let mut out = std::fs::OpenOptions::new().create(true).append(true).open("damage.txt")?;
        writeln!(out, "{trial} {} {} {} {} {} {} {} {hp} {} {} {} {armor}",
            n-start, f(base+0x29f908), f(player+0x1c), f(player+0x20), f(player+0x24),
            *((player+0x84) as *const u8), word(player+0xf0) & 56,
            f(ps+0x44c), f(ps+8), f(player+0x18))?;
        if n == start {
            let origin = if trial >= 58 { [-600.0, 560.0, -600.0] }
                else { [(88 + 176 * (trial % 29)) as f32, 160.0, 1.0] };
            for p in [player+0x1c, ps+0xa4] { *(p as *mut [f32; 3]) = origin; }
            for p in [player+0x28, ps+0xbc] { *(p as *mut [f32; 3]) = [0.0; 3]; }
            let link: unsafe extern "thiscall" fn(usize) = std::mem::transmute(word(word(player)+0x98));
            link(player);
        } else if hp <= 0.0 {
            DEATH.store(n, Ordering::Relaxed);
            return Ok(trial == last);
        }
        Ok(false)
    }
}

// Only used in a staged, single-player local DM capture with verified DLLs.
// Issue the same request as HandleSelectWeaponByIndexCommand, leaving
// ThinkWeapon, the server handoff and the client's action slots untouched.
unsafe fn trace_switch(base: usize, n: u32, fire: bool) -> std::io::Result<()> {
    unsafe {
        let word = |p: usize| ptr::read_unaligned(p as *const usize);
        let table = word(base + 0x2a83c0);
        let view = word(base + 0x1d082c);
        if table == 0 || view == 0 || word(base + 0x337e70) < 2 {
            return Err(std::io::Error::other("missing local weapon test context"));
        }
        let player = word(table + 4);
        let ps = if player == 0 { 0 } else { word(player + 0x358) };
        if ps == 0 || word(ps + 0x20) != 1 {
            return Err(std::io::Error::other("expected player in entity 1"));
        }
        let slot = view + 0x19c + 20;
        let f = |p| f32::from_bits(word(p) as u32);
        let mut out = std::fs::OpenOptions::new().create(true).append(true).open("switch.txt")?;
        writeln!(out, "{n} {} {} {} {} {} {} {} {} {} {} {}",
            f(base + 0x1d0940), word(ps + 0x168) & 0xffff, word(slot+16) as i32,
            word(slot+20) as i32, word(slot+4), word(slot+8), f(slot+32),
            f(slot+36), f(slot+40), f(slot+44), word(slot+12))?;
        let period = if fire { 150 } else { 80 };
        let trial = n / period;
        if fire {
            let server = ps + 0x230 + 20;
            let ammo: i32 = (0..9).map(|i| *((ps + 0x1e4 + 2*i) as *const i16) as i32).sum();
            let mut events = std::fs::OpenOptions::new().create(true).append(true).open("fire.txt")?;
            writeln!(events, "{n} {} {} {} {} {} {} {} {} {}",
                f(base + 0x29f908), word(ps + 0x168) & 0xffff, word(ps + 0x3f0) & 1,
                word(ps + 0x3e4), word(server+16), word(server+20), ammo, word(ps+0x164) & 0xffff,
                f(ps + 1044))?;
            // ClientInputBuildUserCommand reads HELD/PRESSED from aButtons[13].
            // Supply a local input level; observe the actual server button above.
            if trial > 0 {
                let tick = n % period;
                let held = match (trial - 1) / 9 {
                    0 => (1..4).contains(&tick),
                    1 => (1..23).contains(&tick),
                    2 => {
                        let start = [18, 12, 9, 17, 10, 20, 23, 17, 17][(trial as usize - 1) % 9];
                        (start..start+12).contains(&tick)
                    }
                    3 => (74..86).contains(&tick),
                    // A pulse on the final outgoing action update and
                    // a sustained press through the incoming spin-up.
                    4 => tick == [16, 7, 6, 13, 6, 16, 19, 13, 13][(trial as usize - 1) % 9],
                    5 => (1..36).contains(&tick),
                    _ => false,
                };
                let state = (base + 0x1ebcd0 + 601268 + 1856 + 13*8 + 2) as *mut u8;
                *state = u8::from(held);
            }
        }
        if trial > 0 && trial <= (if fire { 54 } else { 9 }) && n % period == 0 {
            // Prevent splash damage from turning a later trial into a respawn.
            if fire {
                *((player + 0x4c) as *mut f32) = 1000.0;
                *((ps + 0x164) as *mut i16) = 1000;
                // Clear persistent recoil so the no-ammo-cost pistol's
                // first kick is distinguishable from the preceding trial.
                *((ps + 1044) as *mut f32) = 0.0;
            }
            *((ps + 0x172) as *mut u16) |= 0x1ff;
            for i in 0..9 { *((ps + 0x1e4 + 2*i) as *mut i16) = 100; }
            let select: unsafe extern "C" fn(usize, u32) -> u8 = std::mem::transmute(base + 0x11ab90);
            if select(player, trial % 9) == 0 {
                return Err(std::io::Error::other("original rejected switch"));
            }
        }
        Ok(())
    }
}
