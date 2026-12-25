//! Disposable -dedicated run: SHINE_DETERMINISTIC=1, SHINE_STARTUP_CMDS="sv_GameType DM;lev af Deathmatch",
//! SHINE_PROJECTILE_SCENARIO=scenarios.txt, SHINE_PROJECTILE_TRACE_OG=og.csv.
//! One `id grenade|rocket|blaster|sonic x y z vx vy vz` per line. Launch sequentially
//! without bots. Exit after last removal. CSV: id,tick,dt,event,x,y,z,vx,vy,vz,server_time.
//! Each movement dispatch (including think splits) gets one row. `explode`
//! denotes removal, including sky/expiry. Use SHINE_MAX_FRAMES as a safety cap.

use super::*;
use std::io::BufWriter;

struct Shot {
    id: i32,
    kind: i32,
    init: usize,
    state: [f32; 6],
}

struct Run {
    shots: std::vec::IntoIter<Shot>,
    output: BufWriter<File>,
    active: usize,
    id: i32,
    tick: u32,
    grenade: bool,
}

static RUN: Mutex<Option<Run>> = Mutex::new(None);
static ENABLED: AtomicBool = AtomicBool::new(false);

pub(super) fn fail<T>(error: String) -> T {
    log(&format!("projectile trace failed: {error}"));
    std::process::exit(1)
}

fn parse(line: &str) -> Option<Shot> {
    let mut fields = line.split_whitespace();
    let id = fields.next()?.parse().ok()?;
    // Registry entries at 1005e8b0, 1005f130, 1005e380 and 1005f840.
    let (kind, init) = match fields.next()? {
        "grenade" => (12, 0x5e9e0),
        "rocket" => (11, 0x5f260),
        "blaster" => (15, 0x5e4b0),
        "sonic" => (16, 0x5f970),
        _ => return None,
    };
    let mut state = [0f32; 6];
    for v in &mut state {
        *v = fields.next()?.parse().ok()?;
        if !v.is_finite() {
            return None;
        }
    }
    fields.next().is_none().then_some(Shot {
        id,
        kind,
        init,
        state,
    })
}

pub(super) unsafe fn install(engine: Handle) -> Result<bool, String> {
    let input = std::env::var_os("SHINE_PROJECTILE_SCENARIO");
    let output = std::env::var_os("SHINE_PROJECTILE_TRACE_OG");
    let (input, output) = match (input, output) {
        (None, None) => return Ok(false),
        (Some(i), Some(o)) if i != o => (i, o),
        _ => return Err("specify separate scenario and trace paths".into()),
    };
    verify_engine(engine)?;
    let base = engine as usize;
    for (rva, bytes) in [
        (0x4b720, &[0x81, 0xec, 0xac, 0, 0, 0][..]),
        (0x4b620, &[0x8b, 0x44, 0x24, 4, 0x50]),
        (0xd9e0, &[0x8b, 0x4c, 0x24, 4, 0x8b, 1]),
        (0x57040, &[0x53, 0x55, 0x56, 0x57, 0x8b, 0xf1]),
        (0x5f970, &[0x83, 0xec, 8]),
        (0x5e9e0, &[0x83, 0xec, 0x20]),
        (0x5f260, &[0x51, 0x53, 0x55, 0x56]),
        (0x5e4b0, &[0x83, 0xec, 8]),
    ] {
        if std::slice::from_raw_parts((base + rva) as *const u8, bytes.len()) != bytes {
            return Err(format!("unexpected code at RVA {rva:x}"));
        }
    }
    let text = std::fs::read_to_string(input).map_err(|e| e.to_string())?;
    let mut shots = Vec::new();
    let mut ids = std::collections::HashSet::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        shots.push(
            parse(line)
                .filter(|s| ids.insert(s.id))
                .ok_or_else(|| format!("invalid or duplicate scenario on line {}", i + 1))?,
        );
    }
    if shots.is_empty() {
        return Err("empty scenario".into());
    }
    let output = BufWriter::new(File::create(output).map_err(|e| e.to_string())?);
    install_call_hook(
        engine,
        0x5b545,
        [0xe8, 0xd6, 1, 0xff, 0xff],
        moving as *const (),
    )?;
    install_call_hook(
        engine,
        0x5b51e,
        [0xe8, 0xfd, 0, 0xff, 0xff],
        stationary as *const (),
    )?;
    *RUN.lock().unwrap() = Some(Run {
        shots: shots.into_iter(),
        output,
        active: 0,
        id: 0,
        tick: 0,
        grenade: false,
    });
    ENABLED.store(true, Ordering::Release);
    Ok(true)
}

pub(super) unsafe fn frame(base: usize) {
    if !ENABLED.load(Ordering::Acquire)
        || *((base + SERVER_ACTIVE_RVA) as *const i32) == 0
        || *((base + SERVER_GAME_TIME_RVA) as *const f32) < 1.0
    {
        return;
    }
    if *((base + IS_DEDICATED_RVA) as *const i32) == 0 {
        return fail("requires -dedicated".into());
    }
    let mut guard = RUN.lock().unwrap();
    let run = guard.as_mut().unwrap();
    if run.active != 0 {
        return;
    }
    let Some(shot) = run.shots.next() else {
        log("projectile trace complete");
        std::process::exit(0);
    };
    // SpawnOwnedProjectileEntity (1011c3c0) allocates through the server index.
    let create: unsafe extern "thiscall" fn(usize, i32, i32, i32) -> usize =
        std::mem::transmute(base + 0x57040);
    let init: unsafe extern "fastcall" fn(usize) = std::mem::transmute(base + shot.init);
    let ent = create(base + 0x2a7b88, shot.kind, 0, 0);
    if ent == 0 {
        return fail("factory failed".into());
    }
    // Initializers round the origin and impose weapon speed. Restore both
    // CEntity motion and trajectory fields to the requested launch state.
    *((ent + 0x1c) as *mut [f32; 6]) = shot.state;
    // The grenade sweep passes pOwner as its exclusion: area clipping
    // skips entities owned by that pointer. Use worldspawn in this botless run.
    *((ent + 0x68) as *mut usize) = **((base + 0x2a83c0) as *const *const usize);
    *((ent + 0x2dc) as *mut i32) = 7; // CLIENT_ENT_PROJECTILE
    init(ent);
    *((ent + 0x1c) as *mut [f32; 6]) = shot.state;
    *((ent + 0x2f0) as *mut [f32; 6]) = shot.state;
    let link: unsafe extern "thiscall" fn(usize) =
        std::mem::transmute(*((*(ent as *const usize) + 0x98) as *const usize));
    link(ent);
    run.active = ent;
    run.id = shot.id;
    run.tick = 0;
    run.grenade = shot.kind == 12;
    run.row(base, 0.0, "spawn");
}

impl Run {
    unsafe fn row(&mut self, base: usize, dt: f64, event: &str) {
        let ent = self.active;
        let [x, y, z] = *((ent + 0x1c) as *const [f32; 3]);
        let mut velocity = *((ent + 0x28) as *const [f32; 3]);
        if self.grenade {
            // aVelocity is stale after reflection; evaluate the updated trajectory.
            let evaluate: unsafe extern "stdcall" fn(usize, f32, *mut f32) =
                std::mem::transmute(base + 0xd9e0);
            evaluate(
                ent + 0x2e4,
                *((base + SERVER_GAME_TIME_RVA) as *const f32),
                velocity.as_mut_ptr(),
            );
        }
        let [vx, vy, vz] = velocity;
        if let Err(e) = writeln!(
            self.output,
            "{},{},{dt},{event},{x},{y},{z},{vx},{vy},{vz},{}",
            self.id,
            self.tick,
            *((base + SERVER_GAME_TIME_RVA) as *const f32)
        )
        .and_then(|_| self.output.flush())
        {
            return fail(e.to_string());
        }
        self.tick += 1;
    }
}

unsafe extern "thiscall" fn moving(world: usize, ent: usize) {
    dispatch(world, ent, 0x4b720);
}
unsafe extern "thiscall" fn stationary(world: usize, ent: usize) {
    dispatch(world, ent, 0x4b620);
}

unsafe fn dispatch(world: usize, ent: usize, rva: usize) {
    let base = ENGINE_BASE.load(Ordering::Relaxed);
    let original: unsafe extern "thiscall" fn(usize, usize) = std::mem::transmute(base + rva);
    let start = *((ent + 0x2e8) as *const f32);
    let dt = *((base + 0x34d840) as *const f64);
    original(world, ent);
    // EntityRunMovementByType destroys removed objects only after this call.
    let mut guard = RUN.lock().unwrap();
    let Some(run) = guard.as_mut().filter(|r| r.active == ent) else {
        return;
    };
    let removed = *((ent + 0x39c) as *const i32) != 0;
    let event = if removed {
        "explode"
    } else if *((ent + 0x2e4) as *const i32) == 0 {
        "rest"
    } else if run.grenade && *((ent + 0x2e8) as *const f32) != start {
        "bounce"
    } else {
        "move"
    };
    run.row(base, dt, event);
    if removed {
        run.active = 0;
    }
}
