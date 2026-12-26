//! Disposable -dedicated run: SHINE_DETERMINISTIC=1, SHINE_STARTUP_CMDS="sv_GameType DM;lev af Deathmatch",
//! SHINE_PROJECTILE_SCENARIO=scenarios.txt, SHINE_PROJECTILE_TRACE_OG=og.csv.
//! One `id grenade|rocket|blaster|sonic x y z vx vy vz` per line. Launch sequentially
//! without bots. Exit after last removal. CSV: id,tick,dt,event,x,y,z,vx,vy,vz,server_time.
//! Each movement dispatch (including think splits) gets one row. `explode`
//! denotes removal, including sky/expiry. Use SHINE_MAX_FRAMES as a safety cap.
//! `id fire kind x y z yaw pitch [tx ty tz]` adds its own bot(s) after
//! the map command. Positions are feet, pitch positive up.
//! Target rows go to hits.csv: id,tick,health,armor,vx,vy,vz.
//! Sonic targets append one sample per volume think through removal.

use super::*;
use std::io::BufWriter;

struct Shot {
    id: i32,
    kind: i32,
    init: usize,
    state: [f32; 6],
    fire: bool,
    target: Option<[f32; 3]>,
    motion: Option<Motion>,
}

struct Motion {
    event: Option<(usize, usize, f32)>,
    steering: i8,
    pm: [u32; 2],
    steps: u32,
    pos: [f32; 3],
    vel: [f32; 3],
    armor: i16,
    health: f32,
    grounded: bool,
    time: f32,
}

struct Run {
    churn: bool,
    churn_start: Option<f32>,
    held: Vec<usize>,
    released: usize,
    shots: std::vec::IntoIter<Shot>,
    output: BufWriter<File>,
    active: usize,
    id: i32,
    tick: u32,
    grenade: bool,
    sonic_target: bool,
    firing: usize,
    target: usize,
    motion: Option<Motion>,
    hits: Option<File>,
    bots: usize,
    poses: Vec<(usize, [f32; 3])>,
}

static RUN: Mutex<Option<Run>> = Mutex::new(None);
static BRAKES: Mutex<Vec<usize>> = Mutex::new(Vec::new());

unsafe extern "thiscall" fn observe_arrival(world: usize) -> bool {
    let original: unsafe extern "thiscall" fn(usize) -> bool =
        std::mem::transmute(ENGINE_BASE.load(Ordering::Relaxed) + 0xdcaa0);
    let applied = original(world);
    if applied { BRAKES.lock().unwrap().push(world - 0x524); }
    applied
}

unsafe extern "stdcall" fn observe_bot_move<const SPAWN: bool>(actor: usize, cmd: *mut u32) {
    let base = ENGINE_BASE.load(Ordering::Relaxed);
    let ps = *((actor + 0x358) as *const usize);
    let before = *((actor + 0x1c) as *const [f32; 3]);
    let safe = *((ps + 0xb0) as *const [f32; 3]);
    let index = *((actor + 0x2a8) as *const i32);
    let mut brakes = BRAKES.lock().unwrap();
    let count = brakes.iter().filter(|&&e| e == actor).count();
    brakes.retain(|&e| e != actor);
    drop(brakes);
    let axes = *((cmd as usize + 10) as *const [i8; 3]);
    let buttons = *((cmd as usize + 14) as *const u16);
    let velocity = *((actor + 0x28) as *const [f32; 3]);
    let time = f32::from_bits(*cmd);
    let previous = *((ps + 0xc) as *const f32);
    if !SPAWN && std::env::var_os("SHINE_BOT_CONTROL_LOG").is_some() {
        let w = actor + 0x524;
        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open("controls.txt") {
            let obj = *((w + 0x14bc) as *const usize);
            let objective = if obj == 0 { "none".to_owned() } else {
                let name = read_cstr_lossy(*((obj + 0x28) as *const *const std::ffi::c_char), 64);
                let mode = *((obj + 0x78) as *const u8);
                let item = *((obj + 0xa0) as *const usize);
                let enemy = *((obj + 0x98) as *const usize);
                let pos = if item != 0 { item + 0x1c } else if enemy != 0 { enemy + 0x1c } else { obj + 0x7c };
                format!("{name} {mode} {:?}", *(pos as *const [f32; 3]))
            };
            let _ = writeln!(f, "{index} {time} {:x} {:x} {} {} {axes:?} {before:?} {objective}",
                *((w + 0x1404) as *const u32) & 0x12200, *((w + 0x56c) as *const u8) & 8,
                *((w + 0x13b4) as *const u16), *((w + 0x13b6) as *const u16));
        }
    }
    let next = *((actor + 0x34) as *const f32);
    let step: unsafe extern "stdcall" fn(usize, *mut u32) = std::mem::transmute(base + 0x4d940);
    step(actor, cmd);
    let after = *((actor + 0x1c) as *const [f32; 3]);
    let yaw = *((ps + 0x128) as *const f32);
    let now = *((base + SERVER_GAME_TIME_RVA) as *const f32);
    let mut file = std::fs::OpenOptions::new().append(true).create(true).open("bot-moves.txt").unwrap();
    writeln!(file,"{index} {} {time} {previous} {next} {} {} {} {yaw} {now} {} {} {} {} {} {} {} {} {} {buttons} {} {} {} {count}",
        SPAWN as u8, axes[0], axes[1], axes[2], before[0], before[1], before[2],
        safe[0], safe[1], safe[2], after[0], after[1], after[2], velocity[0], velocity[1], velocity[2]).unwrap();
}

unsafe extern "C" fn gib_actor<const SOURCE: usize>(actor: usize) {
    let base = ENGINE_BASE.load(Ordering::Relaxed);
    let now = *((base + SERVER_GAME_TIME_RVA) as *const f32);
    let mut file = std::fs::OpenOptions::new().append(true).create(true).open("events.txt").unwrap();
    writeln!(file, "{now} {SOURCE}").unwrap();
    let original: unsafe extern "C" fn(usize) = std::mem::transmute(base + 0x116c00);
    original(actor);
}
static ENABLED: AtomicBool = AtomicBool::new(false);

pub(super) fn fail<T>(error: String) -> T {
    log(&format!("projectile trace failed: {error}"));
    std::process::exit(1)
}

fn parse(line: &str) -> Option<Shot> {
    let mut fields = line.split_whitespace();
    let id = fields.next()?.parse().ok()?;
    // Registry entries at 1005e8b0, 1005f130, 1005e380 and 1005f840.
    let first = fields.next()?;
    let fire = first == "fire";
    let (kind, init) = match if fire { fields.next()? } else { first } {
        "grenade" => (12, 0x5e9e0),
        "rocket" => (11, 0x5f260),
        "blaster" => (15, 0x5e4b0),
        "sonic" => (16, 0x5f970),
        _ => return None,
    };
    let mut state = [0f32; 6];
    for v in &mut state[..if fire { 5 } else { 6 }] {
        *v = fields.next()?.parse().ok()?;
        if !v.is_finite() {
            return None;
        }
    }
    let target = if fire && fields.clone().next().is_some() {
        let mut pos = [0f32; 3];
        for v in &mut pos {
            *v = fields.next()?.parse().ok()?;
            if !v.is_finite() {
                return None;
            }
        }
        Some(pos)
    } else {
        None
    };
    let motion = if let Some(first) = fields.next() {
        let vel: [f32;3] = [first.parse().ok()?, fields.next()?.parse().ok()?, fields.next()?.parse().ok()?];
        let armor: i16 = fields.next()?.parse().ok()?;
        if !vel.iter().all(|v| v.is_finite()) || !(0..=200).contains(&armor) { return None; }
        let steps = fields.next().map_or(Some(0), |s| s.parse().ok())?;
        if steps > 2000 || (steps > 0 && kind == 16) { return None; }
        let steering = match fields.next() {
            None => 0,
            Some("4") if steps > 0 || kind == 16 => 4,
            Some("5") if steps > 0 => 5,
            Some(value) if steps > 0 => match value.parse().ok()? { n @ (-1 | 1 | 2 | 3) => n, _ => return None },
            _ => return None,
        };
        Some(Motion { event: None, steering, pm: [0; 2], steps, pos: target?, vel, armor, health: if steering == 5 { 30. } else { 500. }, grounded: true, time: 0. })
    } else { None };
    fields.next().is_none().then_some(Shot {
        motion,
        fire,
        target,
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
        (0x11c230, &[0x83, 0xec, 0x3c, 0x53, 0x56, 0x57]),
        (0x11cec0, &[0xa1]),
        (0x11d460, &[0x83, 0xec, 0x40, 0xa1]),
        (0x11d8f0, &[0x83, 0xec, 0x3c, 0x53, 0x56, 0x57]),
    ] {
        if std::slice::from_raw_parts((base + rva) as *const u8, bytes.len()) != bytes {
            return Err(format!("unexpected code at RVA {rva:x}"));
        }
    }
    if ptr::read_unaligned((base + 0x11cec1) as *const usize) != base + 0x190d4c {
        return Err("unexpected rocket frame guard".into());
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
    let churn = std::env::var_os("SHINE_PROJECTILE_CHURN").is_some();
    if shots.iter().any(|s| s.motion.as_ref().is_some_and(|m| m.steering >= 4)) {
        File::create("bot-moves.txt").map_err(|e| e.to_string())?;
        install_call_hook(engine, 0xd2b53, [0xe8,0x48,0x9f,0,0], observe_arrival as *const ())?;
        install_call_hook(engine, 0xe288f, [0xe8,0x0c,0xa2,0xff,0xff], observe_arrival as *const ())?;
        install_call_hook(engine, 0xf681d, [0xe8,0x1e,0x71,0xf5,0xff], observe_bot_move::<false> as *const ())?;
        install_call_hook(engine, 0x117dc4, [0xe8,0x77,0x5b,0xf3,0xff], observe_bot_move::<true> as *const ())?;
    }
    if churn && shots.iter().any(|s|
        !(1..=3).contains(&s.id) || s.kind != 16 || s.target.is_none() || s.motion.is_some()) {
        return Err("churn requires stationary Sonic trials".into());
    }
    if churn && shots.len() > 1 {
        File::create("events.txt").map_err(|e| e.to_string())?;
        // Respawn, player death and body queue callbacks respectively.
        install_call_hook(engine, 0x116cb6, [0xe8,0x45,0xff,0xff,0xff], gib_actor::<1> as *const ())?;
        install_call_hook(engine, 0x116e32, [0xe8,0xc9,0xfd,0xff,0xff], gib_actor::<2> as *const ())?;
        install_call_hook(engine, 0x117567, [0xe8,0x94,0xf6,0xff,0xff], gib_actor::<3> as *const ())?;
    }
    let bots = if shots.iter().any(|s| s.target.is_some()) {
        2
    } else if shots.iter().any(|s| s.fire) {
        1
    } else {
        0
    };
    let hits = if bots == 2 {
        Some(File::create("hits.csv").map_err(|e| e.to_string())?)
    } else {
        None
    };
    let output = BufWriter::new(File::create(output).map_err(|e| e.to_string())?);
    if shots.iter().any(|s| s.kind == 16 && s.target.is_some()) {
        let slot = (engine as usize + 0x157e34) as *mut usize;
        if *slot != engine as usize + 0x61ae0 {
            return Err("unexpected Sonic think slot".into());
        }
        patch_iat_slot(slot, cloud_think as *const () as usize)?;
    }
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
        churn,
        churn_start: None,
        held: Vec::new(),
        released: 0,
        shots: shots.into_iter(),
        output,
        active: 0,
        id: 0,
        tick: 0,
        grenade: false,
        sonic_target: false,
        firing: 0,
        target: 0,
        motion: None,
        hits,
        bots,
        poses: Vec::new(),
    });
    ENABLED.store(true, Ordering::Release);
    Ok(true)
}

pub(super) unsafe fn add_bots(base: usize) {
    if !ENABLED.load(Ordering::Acquire) {
        return;
    }
    let count = RUN.lock().unwrap().as_ref().unwrap().bots;
    if count > 0 {
        append_console_command(base, c"bot Baster t=1 s=0 n=Shooter\n");
    }
    if count > 1 {
        append_console_command(base, c"bot LR300 t=2 s=0 n=Target\n");
    }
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
    if let Some(m) = run.motion.as_mut().filter(|m| m.steps > 0) {
        if m.steering >= 4 {
            m.steps -= 1;
            let mut suffix = String::new();
            if m.steering == 5 {
                let table = *((base + 0x2a83c0) as *const *const usize);
                let count = *((base + 0x337e70) as *const usize);
                if m.event.is_none() {
                    for (i, &e) in std::slice::from_raw_parts(table, count).iter().enumerate() {
                        if e != 0 && *((e + 0x8c) as *const usize) == base + 0x1766e0
                            && *((e + 0x2dc) as *const i32) == 47
                            && (*( (e + 0x1c) as *const [f32; 3])).iter().zip(m.pos)
                                .all(|(a,b)| (*a-b).abs() <= 1.) {
                            m.event = Some((i, e, *((e + 0x368) as *const f32)));
                            break;
                        }
                    }
                }
                let state = match m.event {
                    None => 0,
                    Some((i, ptr, start)) if *table.add(i) == ptr && *((ptr + 0x368) as *const f32) == start => 1,
                    _ => 2,
                };
                suffix = format!(",{state}");
            }
            run.record_target(&suffix);
            return;
        }
        let forward = match m.steering {
            2 => if m.pos[0] < 128. { 1 } else { -1 },
            3 => if m.pos[0] < 96. { 1 } else { -1 },
            axis => axis,
        };
        let e = run.target;
        let now = *((base + 0x337a08) as *const f32);
        let dt = f64::from_bits(FIXED_DT_BITS.load(Ordering::Relaxed)) as f32;
        run.restore_target(now, 0.);
        run.motion.as_mut().unwrap().steps -= 1;
        let ps = *((e + 0x358) as *const usize);
        *((ps + 0xc) as *mut f32) = now - dt;
        let mut cmd = [0u32; 16];
        cmd[0] = now.to_bits();
        cmd[2] = ((forward * 127) as u8 as u32) << 16;
        let step: unsafe extern "stdcall" fn(usize, *mut u32) = std::mem::transmute(base + 0x4d940);
        drop(guard);
        step(e, cmd.as_mut_ptr());
        let mut guard = RUN.lock().unwrap();
        let run = guard.as_mut().unwrap();
        let m = run.motion.as_mut().unwrap();
        let mut suffix = String::new();
        if m.steering == 3 {
            // One-shot test trigger. Observe the indexed entity through removal.
            let table = *((base + 0x2a83c0) as *const *const usize);
            let origin = (e + 0x1c) as *const f32;
            if m.event.is_none() && *origin >= 96. {
                let spawn: unsafe extern "C" fn(i32, *const f32, i32) -> usize =
                    std::mem::transmute(base + 0x5abf0);
                let entity = spawn(47, origin, 0);
                if entity == 0 { return fail("actor event allocation failed".into()); }
                let count = *((base + 0x337e70) as *const usize);
                let index = std::slice::from_raw_parts(table, count).iter().position(|&p| p == entity).unwrap();
                m.event = Some((index, entity, *((entity + 0x368) as *const f32)));
            }
            let state = match m.event {
                None => 0,
                Some((i, ptr, start)) if *table.add(i) == ptr && *((ptr + 0x368) as *const f32) == start => 1,
                _ => 2,
            };
            suffix = format!(",{state}");
        }
        run.record_target(&suffix);
        return;
    }
    if run.churn {
        for &(entity, position) in &run.poses { pin(entity, position); }
    }
    let mut players = Vec::new();
    if run.bots != 0 {
        let table = *((base + 0x2a83c0) as *const *const usize);
        for i in 1..*((base + 0x337e70) as *const usize) {
            let e = *table.add(i);
            // 1005fb90 creates a separate VolumeBuhh object. Its delayed
            // wind (10062090) can redirect the next shot long after removal.
            if e != 0 && *(e as *const usize) == base + 0x157db0 && (run.sonic_target || !run.shots.as_slice().is_empty())
            {
                return;
            }
            if e != 0
                && *((e + 0x358) as *const usize) != 0
                && *((*(e as *const usize) + 0x84) as *const usize) == base + 0xf6850
            {
                players.push(e);
            }
        }
        if players.len() != run.bots {
            if *((base + SERVER_GAME_TIME_RVA) as *const f32) > 3.0 {
                return fail(format!("expected {} bots, got {}", run.bots, players.len()));
            }
            return;
        }
        for &e in &players {
            // Preserve ThinkBotObject's deadline for autonomous trials.
            if !run.shots.as_slice().first().is_some_and(|s| s.motion.as_ref().is_some_and(|m| m.steering >= 4)) {
                *((e + 0x34) as *mut f32) = 0.0;
            }
            *((e + 0x87) as *mut u8) = 0;
            link(e);
        }
    }
    if run.churn && !run.shots.as_slice().is_empty() {
        let now = *((base + SERVER_GAME_TIME_RVA) as *const f32);
        if run.churn_start.is_none() {
            let destroy: unsafe extern "thiscall" fn(usize) = std::mem::transmute(base + 0x5ad50);
            for entity in run.held.drain(..) { destroy(entity); }
            run.released = 0;
            run.churn_start = Some(now);
        }
        let elapsed = now - run.churn_start.unwrap();
        if run.released == 0 {
            if elapsed < 3.0 { return; }
            // Rebuild in increasing index order after previous frees age out.
            let rebuild: unsafe extern "thiscall" fn(usize) = std::mem::transmute(base + 0x58ea0);
            rebuild(base + 0x2a7b88);
            let create: unsafe extern "C" fn() -> usize = std::mem::transmute(base + 0x5ad30);
            for _ in 0..3 {
                let entity = create();
                if entity == 0 { return fail("churn allocation failed".into()); }
                run.held.push(entity);
            }
            let first = run.held.remove(0);
            let table = *((base + 0x2a83c0) as *const *const usize);
            let count = *((base + 0x337e70) as *const usize);
            run.released = std::slice::from_raw_parts(table, count).iter().position(|&e| e == first).unwrap();
            let destroy: unsafe extern "thiscall" fn(usize) = std::mem::transmute(base + 0x5ad50);
            destroy(first);
            run.churn_start = Some(now);
            return;
        }
        let delay = match run.shots.as_slice()[0].id {
            1 => 0.5, 2 => 1.85, 3 => 2.2, _ => return fail("invalid churn trial".into()),
        };
        if elapsed + 0.001 < delay { return; }
        run.churn_start = None;
    }
    let Some(shot) = run.shots.next() else {
        log("projectile trace complete");
        std::process::exit(0);
    };
    run.id = shot.id;
    run.motion = shot.motion;
    run.sonic_target = shot.kind == 16 && shot.target.is_some();
    run.tick = 0;
    run.grenade = shot.kind == 12;
    run.target = 0;
    run.poses.clear();
    if shot.fire {
        let shooter = players[0];
        let [x, y, z, yaw, pitch, _] = shot.state;
        let ps = pose(shooter, [x, y, z], [-pitch, yaw, 0.0]);
        run.poses.push((shooter, [x, y, z]));
        if let Some(position) = shot.target {
            run.target = players[1];
            pose(run.target, position, [0.0, yaw + 180.0, 0.0]);
            run.poses.push((run.target, position));
            run.restore_target(*((base + SERVER_GAME_TIME_RVA) as *const f32), 0.);
        }
        let (weapon, rva) = match shot.kind {
            12 => (3, 0x11c230),
            11 => (5, 0x11cec0),
            15 => (6, 0x11d460),
            _ => (8, 0x11d8f0),
        };
        *((ps + 0x168) as *mut i16) = weapon;
        *((ps + 0x160) as *mut i32) = weapon as i32;
        *((ps + 0x1e4) as *mut [i16; 16]) = [100; 16];
        run.firing = shooter;
        if run.sonic_target && !run.churn && !run.motion.as_ref().is_some_and(|m| m.steering == 4) {
            // CServer::ServerAllocateObjectIndex (10056920), before either
            // allocation. Preserve free-list order and single-precision ages.
            let server = base + 0x2a7b88;
            let cursor = *((server + 0x834) as *const usize);
            let indices = *((server + 0x1c) as *const *const usize);
            let times = *((server + 0x828) as *const *const f32);
            let mut row = shot.id.to_string();
            let mut ready = 0;
            let threshold = (*((base + SERVER_GAME_TIME_RVA) as *const f32) - 2.).max(1.);
            for i in cursor..1024 {
                let slot = *indices.add(i);
                if !(1..1024).contains(&slot) { return fail("invalid free entity index".into()); }
                let time = *times.add(slot);
                row.push_str(&format!(" {slot}:{time}"));
                // Later entries cannot win either scan as time advances.
                if time < threshold { ready += 1; }
                if ready == 2 { break; }
            }
            let mut file = std::fs::OpenOptions::new().create(true).append(true)
                .open("slots.txt").unwrap();
            writeln!(file, "{row}").unwrap();
        }
        // SpawnOwnedProjectileEntity immediately dispatches movement, even
        // with zero lag compensation. Release the lock for that callback.
        drop(guard);
        let fire: unsafe extern "C" fn(usize) = std::mem::transmute(base + rva);
        fire(shooter);
        if RUN.lock().unwrap().as_ref().unwrap().firing != 0 {
            return fail(format!("no projectile from shot {}", shot.id));
        }
        return;
    }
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
    link(ent);
    run.active = ent;
    run.row(base, 0.0, "spawn");
}

unsafe fn link(ent: usize) {
    let link: unsafe extern "thiscall" fn(usize) =
        std::mem::transmute(*((*(ent as *const usize) + 0x98) as *const usize));
    link(ent);
}

unsafe fn pin(ent: usize, origin: [f32; 3]) {
    let ps = *((ent + 0x358) as *const usize);
    for (offset, value) in [
        (ent + 0x1c, origin),
        (ps + 0xa4, origin),
        (ent + 0x28, [0.; 3]),
        (ps + 0xbc, [0.; 3]),
    ] {
        *(offset as *mut [f32; 3]) = value;
    }
    // Standing bounds from 10117a80, feet at origin.
    *((ent + 0x6c) as *mut [f32; 6]) = [-16., -16., 0., 16., 16., 64.];
    *((ent + 0x87) as *mut u8) = 3;
    link(ent);
}

unsafe fn pose(ent: usize, origin: [f32; 3], angles: [f32; 3]) -> usize {
    let ps = *((ent + 0x358) as *const usize);
    *((ent + 0x5c) as *mut [f32; 3]) = angles;
    *((ps + 0x124) as *mut [f32; 3]) = angles;
    *((ent + 0x390) as *mut f32) = 0.0;
    *((ent + 0x4c) as *mut f32) = 500.;
    *((ps + 0x164) as *mut i16) = 500;
    *((ps + 0x16c) as *mut i16) = 0;
    *((ps + 0x1a4) as *mut [f32; 16]) = [0.; 16];
    pin(ent, origin);
    ps
}

impl Run {
    unsafe fn restore_target(&mut self, time: f32, dt: f32) {
        let Some(m) = &mut self.motion else { return };
        let e = self.target;
        let ps = *((e + 0x358) as *const usize);
        for i in 0..3 { m.pos[i] += m.vel[i] * dt; }
        m.time = time;
        pin(e, m.pos);
        // Keep autonomous bot commands from consuming the knockback timer
        // between our controlled commands (dwPm_flags, flPm_time).
        if m.steps > 0 { *((ps + 0x18) as *mut [u32; 2]) = m.pm; }
        *((e + 0x28) as *mut [f32;3]) = m.vel;
        *((ps + 0xbc) as *mut [f32;3]) = m.vel;
        *((e + 0x4c) as *mut f32) = m.health;
        *((ps + 0x164) as *mut i16) = m.health as i16;
        *((ps + 0x16c) as *mut i16) = m.armor;
        let flags = &mut *((e + 0x48) as *mut u32);
        *flags = (*flags & !0x200) | if m.grounded { 0x200 } else { 0 };
    }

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
        let mut extra = String::new();
        if self.sonic_target && event == "explode" {
            let table = *((base + 0x2a83c0) as *const *const usize);
            let entities = std::slice::from_raw_parts(table, *((base + 0x337e70) as *const usize));
            let shot = entities.iter().position(|&e| e == ent);
            let wave = entities.iter().position(|&e| e != 0 && *(e as *const usize) == base + 0x157db0);
            if let (Some(a), Some(b)) = (shot, wave) {
                extra = format!(",{a},{b}");
                if self.churn { extra.push_str(&format!(",{}", self.released)); }
            }
        }
        self.record_target(&extra);
    }

    unsafe fn record_target(&mut self, timing: &str) {
        if self.target != 0 {
            let e = self.target;
            let health = *((e + 0x4c) as *const f32);
            let armor = *((*((e + 0x358) as *const usize) + 0x16c) as *const i16);
            let [vx, vy, vz] = *((e + 0x28) as *const [f32; 3]);
            let mut motion = String::new();
            if let Some(m) = &mut self.motion {
                m.vel = [vx,vy,vz];
                let ps = *((e + 0x358) as *const usize);
                m.pm = *((ps + 0x18) as *const [u32; 2]);
                m.health = health;
                m.armor = armor;
                m.grounded = *((e + 0x48) as *const u32) & 0x200 != 0;
                m.pos = *((e + 0x1c) as *const [f32;3]);
                let [x,y,z] = m.pos;
                motion = format!(",{x},{y},{z},{}", m.grounded as u8);
            }
            if let Err(e) = writeln!(
                self.hits.as_mut().unwrap(),
                "{},{},{health},{armor},{vx},{vy},{vz}{motion}{timing}",
                self.id,
                self.tick
            ) {
                return fail(e.to_string());
            }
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

unsafe extern "thiscall" fn cloud_think(ent: usize) {
    let base = ENGINE_BASE.load(Ordering::Relaxed);
    let original: unsafe extern "thiscall" fn(usize) = std::mem::transmute(base + 0x61ae0);
    let mut guard = RUN.lock().unwrap();
    let Some(run) = guard.as_mut().filter(|r| r.sonic_target) else {
        drop(guard);
        return original(ent);
    };
    let time = *((base + SERVER_GAME_TIME_RVA) as *const f32);
    if !run.motion.as_ref().is_some_and(|m| m.steering == 4) {
        for &(bot, pos) in &run.poses { pin(bot, pos); }
        *((run.target + 0x48) as *mut u32) |= 0x200;
        let travel = run.motion.as_ref().map_or(0., |m| time - m.time);
        run.restore_target(time, travel);
    }
    let dt = *((base + 0x34d840) as *const f64);
    drop(guard);
    original(ent);
    RUN.lock().unwrap().as_mut().unwrap().record_target(&format!(",{time},{dt}"));
}

unsafe fn dispatch(world: usize, ent: usize, rva: usize) {
    let base = ENGINE_BASE.load(Ordering::Relaxed);
    let original: unsafe extern "thiscall" fn(usize, usize) = std::mem::transmute(base + rva);
    let start = *((ent + 0x2e8) as *const f32);
    let dt = *((base + 0x34d840) as *const f64);
    {
        let mut guard = RUN.lock().unwrap();
        if let Some(run) = guard.as_mut().filter(|r| {
            r.firing != 0
                && *((ent + 0x68) as *const usize) == r.firing
                && *((ent + 0x2dc) as *const i32) == 7
        }) {
            run.active = ent;
            run.firing = 0;
            run.row(base, 0.0, "spawn");
        }
        if let Some(run) = guard.as_mut().filter(|r| r.active == ent) {
            for &(bot, pos) in &run.poses {
                pin(bot, pos);
            }
            run.restore_target(*((base + SERVER_GAME_TIME_RVA) as *const f32), dt as f32);
        }
    }
    original(world, ent);
    // EntityRunMovementByType destroys removed objects only after this call.
    let mut guard = RUN.lock().unwrap();
    let Some(run) = guard.as_mut().filter(|r| r.active == ent) else {
        return;
    };
    let removed = *((ent + 0x39c) as *const i32) != 0;
    // The synchronous zero-offset launch dispatch is already tick zero.
    if dt == 0.0 && !removed {
        return;
    }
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
