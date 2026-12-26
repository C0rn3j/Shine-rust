//! Opt-in OG player & elevator physics trace hook for `ShineEng.dll`.
//!
//! Activated only when `SHINE_PHYSICS_SCENARIO=<path>` and
//! `SHINE_PHYSICS_TRACE_OG=<prefix>` are both set (with `-dedicated`,
//! `SHINE_DETERMINISTIC=1`, and `SHINE_FIXED_DT=<dt>`).
//!
//! Writes:
//! - `<prefix>.actor.csv`:
//!   `case_id,tick,server_time,dt,x,y,z,vx,vy,vz,on_ground,ground_ent,water_level,pm_flags,pm_time,health`
//! - `<prefix>.movers.csv`:
//!   `case_id,tick,server_time,model,classname,targetname,ox,oy,oz,vx,vy,vz,move_state`
//!
//! Suppresses autonomous bot movement (`0x0f681d`) and AI thinking (`0x0f6863`)
//! so the single controlled subject bot strictly follows scripted `CUserCmd`s.

use super::*;
use std::io::BufWriter;

#[derive(Clone, Debug)]
struct Segment {
    duration: f64,
    fwd: i8,
    side: i8,
    up: i8,
    yaw: f32,
    pitch: f32,
    buttons: u16,
}

#[derive(Clone, Debug)]
struct Case {
    id: u32,
    pos: [f32; 3],
    vel: [f32; 3],
    yaw: f32,
    pitch: f32,
    grounded: bool,
    watch: Vec<String>,
    segments: Vec<Segment>,
}

struct Run {
    cases: std::vec::IntoIter<Case>,
    active: Option<Case>,
    subject: usize,
    tick: u32,
    seg_idx: usize,
    seg_ticks_left: u32,
    actor_out: BufWriter<File>,
    movers_out: BufWriter<File>,
}

static RUN: Mutex<Option<Run>> = Mutex::new(None);
static ENABLED: AtomicBool = AtomicBool::new(false);

pub(super) fn fail<T>(error: String) -> T {
    log(&format!("physics trace failed: {error}"));
    std::process::exit(1)
}

unsafe extern "stdcall" fn suppress_bot_move(_actor: usize, _cmd: *mut u32) {}
unsafe extern "thiscall" fn suppress_think_ideal(_ideal_world: *mut u8) {}

fn angle2short(deg: f32) -> i16 {
    ((deg * 65536.0 / 360.0).round() as i32) as i16
}

fn seg_ticks(duration: f64, dt: f64) -> u32 {
    ((duration / dt).round().max(1.0)) as u32
}

fn parse_buttons(s: &str) -> Option<u16> {
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u16::from_str_radix(hex, 16).ok()
    } else {
        s.parse::<u16>().ok()
    }
}

fn parse_scenarios(text: &str) -> Result<Vec<Case>, String> {
    let mut cases = Vec::new();
    let mut seen_ids = std::collections::HashSet::new();
    let mut current: Option<Case> = None;

    for (line_no, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let toks: Vec<&str> = line.split_whitespace().collect();
        match toks[0] {
            "case" => {
                if let Some(c) = current.take() {
                    if c.segments.is_empty() {
                        return Err(format!("case {} has no seg lines", c.id));
                    }
                    cases.push(c);
                }
                if toks.len() < 12 || toks[2] != "start" {
                    return Err(format!("line {}: invalid case header: {line}", line_no + 1));
                }
                let id: u32 = toks[1]
                    .parse()
                    .map_err(|_| format!("line {}: invalid case id", line_no + 1))?;
                if id == 0 || !seen_ids.insert(id) {
                    return Err(format!("line {}: invalid or duplicate case id {id}", line_no + 1));
                }
                let p = |i: usize| -> Result<f32, String> {
                    toks[i]
                        .parse::<f32>()
                        .ok()
                        .filter(|v| v.is_finite())
                        .ok_or_else(|| format!("line {}: invalid float {:?}", line_no + 1, toks[i]))
                };
                let grounded = match toks[11] {
                    "0" => false,
                    "1" => true,
                    _ => return Err(format!("line {}: grounded must be 0 or 1", line_no + 1)),
                };
                let mut watch = Vec::new();
                if toks.len() > 12 {
                    if toks.len() != 14 || toks[12] != "watch" {
                        return Err(format!("line {}: expected optional 'watch <list>'", line_no + 1));
                    }
                    watch = toks[13]
                        .split(',')
                        .map(|s| s.trim().to_ascii_lowercase())
                        .filter(|s| !s.is_empty())
                        .collect();
                }
                current = Some(Case {
                    id,
                    pos: [p(3)?, p(4)?, p(5)?],
                    vel: [p(6)?, p(7)?, p(8)?],
                    yaw: p(9)?,
                    pitch: p(10)?,
                    grounded,
                    watch,
                    segments: Vec::new(),
                });
            }
            "seg" => {
                let c = current
                    .as_mut()
                    .ok_or_else(|| format!("line {}: seg before case", line_no + 1))?;
                if toks.len() != 8 {
                    return Err(format!("line {}: seg expects 7 args", line_no + 1));
                }
                let duration: f64 = toks[1]
                    .parse()
                    .ok()
                    .filter(|v: &f64| v.is_finite() && *v > 0.0)
                    .ok_or_else(|| format!("line {}: invalid duration", line_no + 1))?;
                let axis = |i: usize| -> Result<i8, String> {
                    toks[i]
                        .parse::<i8>()
                        .ok()
                        .filter(|&v| v >= -127)
                        .ok_or_else(|| format!("line {}: invalid axis {:?}", line_no + 1, toks[i]))
                };
                let angle = |i: usize| -> Result<f32, String> {
                    toks[i]
                        .parse::<f32>()
                        .ok()
                        .filter(|v| v.is_finite())
                        .ok_or_else(|| format!("line {}: invalid angle {:?}", line_no + 1, toks[i]))
                };
                let buttons = parse_buttons(toks[7])
                    .ok_or_else(|| format!("line {}: invalid buttons {:?}", line_no + 1, toks[7]))?;
                c.segments.push(Segment {
                    duration,
                    fwd: axis(2)?,
                    side: axis(3)?,
                    up: axis(4)?,
                    yaw: angle(5)?,
                    pitch: angle(6)?,
                    buttons,
                });
            }
            other => return Err(format!("line {}: unknown directive {other:?}", line_no + 1)),
        }
    }
    if let Some(c) = current {
        if c.segments.is_empty() {
            return Err(format!("case {} has no seg lines", c.id));
        }
        cases.push(c);
    }
    if cases.is_empty() {
        return Err("empty physics scenario file".into());
    }
    Ok(cases)
}

pub(super) unsafe fn install(engine: Handle) -> Result<bool, String> {
    let input = std::env::var_os("SHINE_PHYSICS_SCENARIO");
    let prefix = std::env::var_os("SHINE_PHYSICS_TRACE_OG");
    let (input, prefix) = match (input, prefix) {
        (None, None) => return Ok(false),
        (Some(i), Some(p)) if !p.is_empty() => (i, p),
        _ => return Err("specify both SHINE_PHYSICS_SCENARIO and SHINE_PHYSICS_TRACE_OG".into()),
    };
    if std::env::var_os("SHINE_PROJECTILE_SCENARIO").is_some() {
        return Err("cannot combine SHINE_PHYSICS_SCENARIO with SHINE_PROJECTILE_SCENARIO".into());
    }
    if std::env::var("SHINE_AI_TRACE_OG")
        .ok()
        .is_some_and(|v| !v.trim().is_empty() && v.trim() != "0")
    {
        return Err("cannot combine SHINE_PHYSICS_TRACE_OG with SHINE_AI_TRACE_OG".into());
    }
    verify_engine(engine)?;

    let text = std::fs::read_to_string(&input).map_err(|e| e.to_string())?;
    let cases = parse_scenarios(&text)?;

    let prefix_str = prefix.to_string_lossy();
    let actor_path = format!("{prefix_str}.actor.csv");
    let movers_path = format!("{prefix_str}.movers.csv");
    let actor_out = BufWriter::new(File::create(&actor_path).map_err(|e| e.to_string())?);
    let movers_out = BufWriter::new(File::create(&movers_path).map_err(|e| e.to_string())?);

    // Suppress autonomous bot movement and AI thinking so subject only executes scripted CUserCmds.
    install_call_hook(
        engine,
        0x0f681d,
        [0xe8, 0x1e, 0x71, 0xf5, 0xff],
        suppress_bot_move as *const (),
    )?;
    install_call_hook(
        engine,
        THINK_IDEAL_CALL_RVA,
        THINK_IDEAL_CALL_EXPECTED,
        suppress_think_ideal as *const (),
    )?;

    *RUN.lock().unwrap() = Some(Run {
        cases: cases.into_iter(),
        active: None,
        subject: 0,
        tick: 0,
        seg_idx: 0,
        seg_ticks_left: 0,
        actor_out,
        movers_out,
    });
    ENABLED.store(true, Ordering::Release);
    log(&format!(
        "physics trace installed: actor={actor_path} movers={movers_path}"
    ));
    Ok(true)
}

pub(super) unsafe fn add_bot(base: usize) {
    if !ENABLED.load(Ordering::Acquire) {
        return;
    }
    append_console_command(base, c"bot Baster t=1 s=0 n=Subject\n");
}

unsafe fn link_entity(ent: usize) {
    let link: unsafe extern "thiscall" fn(usize) =
        std::mem::transmute(*((*(ent as *const usize) + 0x98) as *const usize));
    link(ent);
}

unsafe fn reset_subject(ent: usize, case: &Case, now: f32, dt: f32) {
    let ps = *((ent + 0x358) as *const usize);
    let angles = [-case.pitch, case.yaw, 0.0f32];
    *((ent + 0x1c) as *mut [f32; 3]) = case.pos;
    *((ps + 0xa4) as *mut [f32; 3]) = case.pos;
    *((ps + 0xb0) as *mut [f32; 3]) = case.pos;
    *((ent + 0x28) as *mut [f32; 3]) = case.vel;
    *((ps + 0xbc) as *mut [f32; 3]) = case.vel;
    *((ent + 0x5c) as *mut [f32; 3]) = angles;
    *((ps + 0x124) as *mut [f32; 3]) = angles;
    *((ps + 0xd0) as *mut [i32; 3]) = [0; 3];
    *((ps + 0x18) as *mut u32) = 0; // dwPm_flags
    *((ps + 0x1c) as *mut f32) = 0.0; // flPm_time
    *((ps + 0x0c) as *mut f32) = now - dt; // flCommand_time
    *((ent + 0x4c) as *mut f32) = 500.0; // flHealth
    *((ps + 0x164) as *mut i16) = 500; // aStats[0]
    *((ps + 0x16c) as *mut i16) = 0; // aStats[4] armor
    *((ps + 0x1a4) as *mut [f32; 16]) = [0.0; 16]; // powerups
    *((ent + 0x6c) as *mut [f32; 6]) = [-16.0, -16.0, 0.0, 16.0, 16.0, 64.0];
    *((ent + 0x87) as *mut u8) = 3; // SOLID_BBOX
    *((ent + 0x34) as *mut f32) = 0.0; // flNext_think_time
    *((ent + 0x390) as *mut f32) = 0.0;
    let flags = &mut *((ent + 0x48) as *mut u32);
    if case.grounded {
        *flags |= 0x200;
        *((ps + 0xe8) as *mut i32) = 0;
    } else {
        *flags &= !0x200;
        *((ps + 0xe8) as *mut i32) = 0x3ff;
    }
    link_entity(ent);
}

unsafe fn find_subject(base: usize) -> usize {
    let table = *((base + 0x2a83c0) as *const *const usize);
    let count = *((base + 0x337e70) as *const usize);
    for i in 1..count {
        let e = *table.add(i);
        if e != 0
            && *((e + 0x358) as *const usize) != 0
            && *((*(e as *const usize) + 0x84) as *const usize) == base + 0xf6850
        {
            return e;
        }
    }
    0
}

unsafe fn write_rows(run: &mut Run, base: usize, case: &Case, server_time: f32, dt: f32) {
    let e = run.subject;
    let ps = *((e + 0x358) as *const usize);
    let [x, y, z] = *((e + 0x1c) as *const [f32; 3]);
    let [vx, vy, vz] = *((e + 0x28) as *const [f32; 3]);
    let on_ground = ((*((e + 0x48) as *const u32) & 0x200) != 0) as u8;
    let ground_ent = *((ps + 0xe8) as *const i32);
    let water_level = *((e + 0x84) as *const i16);
    let pm_flags = *((ps + 0x18) as *const u32);
    let pm_time = *((ps + 0x1c) as *const f32);
    let health = *((e + 0x4c) as *const f32);

    if let Err(err) = writeln!(
        run.actor_out,
        "{},{},{server_time},{dt},{x},{y},{z},{vx},{vy},{vz},{on_ground},{ground_ent},{water_level},{pm_flags},{pm_time},{health}",
        case.id, run.tick
    ) {
        return fail(err.to_string());
    }

    if !case.watch.is_empty() {
        let watch_all = case.watch.iter().any(|w| w == "all");
        let table = *((base + 0x2a83c0) as *const *const usize);
        let count = *((base + 0x337e70) as *const usize);
        for i in 1..count {
            let m = *table.add(i);
            if m == 0 {
                continue;
            }
            let cls_ptr = *((m + 0x8c) as *const *const c_char);
            if cls_ptr.is_null() {
                continue;
            }
            let cls = read_cstr_lossy(cls_ptr, 64);
            let is_stateful_door = matches!(
                cls.as_str(),
                "func_door" | "func_plat" | "func_door_rotating"
            );
            if !is_stateful_door && !matches!(cls.as_str(), "func_train" | "func_rotating") {
                continue;
            }
            let model_ptr = *((m + 0xf4) as *const *const c_char);
            let model = read_cstr_lossy(model_ptr, 32);
            let target_ptr = *((m + 0x38) as *const *const c_char);
            let targetname = read_cstr_lossy(target_ptr, 64);
            let model_lc = model.to_ascii_lowercase();
            let target_lc = targetname.to_ascii_lowercase();
            if !watch_all
                && !case
                    .watch
                    .iter()
                    .any(|w| *w == model_lc || (!target_lc.is_empty() && *w == target_lc))
            {
                continue;
            }
            let [ox, oy, oz] = *((m + 0x1c) as *const [f32; 3]);
            let [mvx, mvy, mvz] = *((m + 0x28) as *const [f32; 3]);
            let move_state = if is_stateful_door {
                *((m + 0x4c8) as *const i32)
            } else {
                0
            };
            if let Err(err) = writeln!(
                run.movers_out,
                "{},{},{server_time},{model},{cls},{targetname},{ox},{oy},{oz},{mvx},{mvy},{mvz},{move_state}",
                case.id, run.tick
            ) {
                return fail(err.to_string());
            }
        }
    }
}

pub(super) unsafe fn frame(base: usize) {
    if !ENABLED.load(Ordering::Acquire)
        || *((base + SERVER_ACTIVE_RVA) as *const i32) == 0
        || *((base + SERVER_GAME_TIME_RVA) as *const f32) < 1.2
    {
        return;
    }
    if *((base + IS_DEDICATED_RVA) as *const i32) == 0 {
        return fail("requires -dedicated".into());
    }
    let dt_f64 = f64::from_bits(FIXED_DT_BITS.load(Ordering::Relaxed));
    if !dt_f64.is_finite() || dt_f64 <= 0.0 {
        return fail("requires positive SHINE_FIXED_DT".into());
    }
    let dt = dt_f64 as f32;
    let now = *((base + 0x337a08) as *const f32);

    let mut guard = RUN.lock().unwrap();
    let run = guard.as_mut().unwrap();
    if run.subject == 0 {
        run.subject = find_subject(base);
        if run.subject == 0 {
            if *((base + SERVER_GAME_TIME_RVA) as *const f32) > 3.0 {
                return fail("subject bot never spawned".into());
            }
            return;
        }
    }

    if run.active.is_none() {
        let Some(case) = run.cases.next() else {
            let _ = run.actor_out.flush();
            let _ = run.movers_out.flush();
            log("physics trace complete");
            std::process::exit(0);
        };
        reset_subject(run.subject, &case, now, dt);
        run.tick = 0;
        run.seg_idx = 0;
        run.seg_ticks_left = seg_ticks(case.segments[0].duration, dt_f64);
        write_rows(run, base, &case, now, 0.0);
        run.active = Some(case);
        return;
    }

    let case = run.active.as_ref().unwrap().clone();
    let seg = case.segments[run.seg_idx].clone();
    let e = run.subject;
    let ps = *((e + 0x358) as *const usize);
    *((ps + 0x0c) as *mut f32) = now - dt;

    let mut cmd = [0u8; 16];
    cmd[0..4].copy_from_slice(&now.to_le_bytes());
    let pitch_s = angle2short(-seg.pitch);
    let yaw_s = angle2short(seg.yaw);
    cmd[4..6].copy_from_slice(&pitch_s.to_le_bytes());
    cmd[6..8].copy_from_slice(&yaw_s.to_le_bytes());
    cmd[8..10].copy_from_slice(&0i16.to_le_bytes());
    cmd[10] = seg.fwd as u8;
    cmd[11] = seg.side as u8;
    cmd[12] = seg.up as u8;
    cmd[13] = 0;
    let buttons = if seg.up >= 10 {
        seg.buttons | 0x0002
    } else {
        seg.buttons
    };
    cmd[14..16].copy_from_slice(&buttons.to_le_bytes());

    let step: unsafe extern "stdcall" fn(usize, *mut u32) = std::mem::transmute(base + 0x4d940);
    drop(guard);
    step(e, cmd.as_mut_ptr().cast::<u32>());

    let mut guard = RUN.lock().unwrap();
    let run = guard.as_mut().unwrap();
    run.tick += 1;
    write_rows(run, base, &case, now, dt);

    run.seg_ticks_left = run.seg_ticks_left.saturating_sub(1);
    if run.seg_ticks_left == 0 {
        run.seg_idx += 1;
        if run.seg_idx >= case.segments.len() {
            let _ = run.actor_out.flush();
            let _ = run.movers_out.flush();
            run.active = None;
        } else {
            run.seg_ticks_left = seg_ticks(case.segments[run.seg_idx].duration, dt_f64);
        }
    }
}
