//! Opt-in EffectLab dynamic scenario driver for verified OG `ShineEng.dll`.
//!
//! Activated only when `SHINE_LAB_SCENARIO=<kind>:<cx>` is set alongside
//! `SHINE_CAPTURE_LIVE=1`. Emits per-frame state to `lab-state.txt` so
//! `ShineNative --render-snapshot --lab-trace` can replay the same timings
//! and positions.

use std::io::Write;
use std::ptr;
use std::sync::{Mutex, OnceLock};

const CLIENT_GAME_RVA: usize = 0x1a53d0;
const CLIENT_TIME_RVA: usize = 0x1d0940;
const SERVER_TIME_RVA: usize = 0x29f908;
const SERVER_INSTANCE_RVA: usize = 0x2a7b88;
const SERVER_ENTITIES_RVA: usize = 0x2a83c0;
const SERVER_ENTITY_COUNT_RVA: usize = 0x337e70;
const CLIENT_PREDICT_ACTIVE_RVA: usize = 0x34d418;

const FN_CLIENT_CREATE_TIMED_MEDIA: usize = 0x7bb0;
const FN_CLIENT_PROJECT_MARK: usize = 0xad30;
const FN_CLIENT_MEDIA_GET_VARIANT: usize = 0xb300;
const FN_CLIENT_SPAWN_VECTOR_SPRITE: usize = 0x11860;
const FN_CLIENT_SPAWN_CURVED_SPRITE: usize = 0x17ef0;
const FN_SERVER_CREATE_ENTITY: usize = 0x57040;
const FN_SERVER_SPAWN_TEMP_EVENT: usize = 0x5abf0;
const FN_INIT_BLASTER: usize = 0x5e4b0;
const FN_INIT_GRENADE: usize = 0x5e9e0;
const FN_INIT_ROCKET: usize = 0x5f260;
const FN_INIT_SONIC: usize = 0x5f970;
const FN_BOT_THINK: usize = 0xf6850;
const FN_PLAYER_DIE: usize = 0x116d40;
const FN_RESPAWN_CLIENT_ENTITY: usize = 0x117a80;
const FN_SELECT_WEAPON: usize = 0x11ab90;

const SOUTH_BYTE_NORMAL: i32 = 104; // (0, -1, 0) in LookupByteNormalVector table
const SNAP_EVENT_GRENADE_MARK: i32 = 34;

const MEDIA_BLOOD_EXPLODE: i32 = 0x11;
const MEDIA_BLOOD_FLOW: i32 = 0x12;
const MEDIA_BLOOD_MARK: i32 = 0x13;
const MEDIA_BLOOD_TRAIL: i32 = 0x17;
const MEDIA_OIL_EXPLODE: i32 = 0x62;

struct LabState {
    kind: String,
    cx: f32,
    ry: f32,
    spawned: bool,
    proj_ent: usize,
    proj_exploded: bool,
    bot_ent: usize,
    bot_posed: bool,
    bot_killed: bool,
    bot_weapon_selected: bool,
    pulser_frames: u8,
}

static STATE: OnceLock<Mutex<LabState>> = OnceLock::new();

pub(super) unsafe fn install(engine: usize, spec: &str) -> Result<(), String> {
    let mut parts = spec.split(':');
    let kind = parts
        .next()
        .ok_or_else(|| format!("SHINE_LAB_SCENARIO must be <kind>:<cx>[:<ry>], got {spec:?}"))?;
    let cx_str = parts
        .next()
        .ok_or_else(|| format!("SHINE_LAB_SCENARIO must be <kind>:<cx>[:<ry>], got {spec:?}"))?;
    let cx: f32 = cx_str
        .trim()
        .parse()
        .map_err(|_| format!("invalid cx in SHINE_LAB_SCENARIO: {cx_str:?}"))?;
    let ry: f32 = match parts.next() {
        Some(ry_str) => ry_str
            .trim()
            .parse()
            .map_err(|_| format!("invalid ry in SHINE_LAB_SCENARIO: {ry_str:?}"))?,
        None => 0.0,
    };
    if !cx.is_finite() || !ry.is_finite() {
        return Err("non-finite coordinate in SHINE_LAB_SCENARIO".into());
    }

    // Verify a few key prologues on the baseline DLL before calling any RVAs.
    unsafe {
        for (rva, bytes) in [
            (FN_SERVER_CREATE_ENTITY, &[0x53, 0x55, 0x56, 0x57, 0x8b, 0xf1][..]),
            (FN_INIT_ROCKET, &[0x51, 0x53, 0x55, 0x56][..]),
            (FN_INIT_GRENADE, &[0x83, 0xec, 0x20][..]),
            (FN_INIT_BLASTER, &[0x83, 0xec, 0x08][..]),
            (FN_INIT_SONIC, &[0x83, 0xec, 0x08][..]),
        ] {
            if std::slice::from_raw_parts((engine + rva) as *const u8, bytes.len()) != bytes {
                return Err(format!("lab_scenario: unexpected prologue at RVA {rva:#x}"));
            }
        }
    }

    STATE
        .set(Mutex::new(LabState {
            kind: kind.trim().to_ascii_lowercase(),
            cx,
            ry,
            spawned: false,
            proj_ent: 0,
            proj_exploded: false,
            bot_ent: 0,
            bot_posed: false,
            bot_killed: false,
            bot_weapon_selected: false,
            pulser_frames: 0,
        }))
        .map_err(|_| "lab_scenario already installed".to_string())?;

    let _ = std::fs::File::create("lab-state.txt");
    super::log(&format!("Lab scenario installed: kind={kind} cx={cx} ry={ry}"));
    Ok(())
}

fn log_state(line: &str) -> std::io::Result<()> {
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("lab-state.txt")?;
    writeln!(f, "{line}")
}

unsafe fn link_entity(ent: usize) {
    unsafe {
        let vtable = *(ent as *const usize);
        let link: unsafe extern "thiscall" fn(usize) =
            std::mem::transmute(*((vtable + 0x98) as *const usize));
        link(ent);
    }
}

unsafe fn with_server_predict_disabled<T>(engine: usize, f: impl FnOnce() -> T) -> T {
    unsafe {
        let slot = (engine + CLIENT_PREDICT_ACTIVE_RVA) as *mut i32;
        let prev = ptr::read_volatile(slot);
        ptr::write_volatile(slot, 0);
        let out = f();
        ptr::write_volatile(slot, prev);
        out
    }
}

unsafe fn spawn_projectile(
    engine: usize,
    kind_id: i32,
    init_rva: usize,
    pos: [f32; 3],
    vel: [f32; 3],
) -> usize {
    unsafe {
        with_server_predict_disabled(engine, || {
            let create: unsafe extern "thiscall" fn(usize, i32, i32, i32) -> usize =
                std::mem::transmute(engine + FN_SERVER_CREATE_ENTITY);
            let init: unsafe extern "fastcall" fn(usize) = std::mem::transmute(engine + init_rva);
            let ent = create(engine + SERVER_INSTANCE_RVA, kind_id, 0, 0);
            if ent == 0 {
                return 0;
            }
            let state = [pos[0], pos[1], pos[2], vel[0], vel[1], vel[2]];
            *((ent + 0x1c) as *mut [f32; 6]) = state;
            let table = *((engine + SERVER_ENTITIES_RVA) as *const *const usize);
            *((ent + 0x68) as *mut usize) = *table; // worldspawn owner
            *((ent + 0x2dc) as *mut i32) = 7; // CLIENT_ENT_PROJECTILE
            init(ent);
            *((ent + 0x1c) as *mut [f32; 6]) = state;
            *((ent + 0x2f0) as *mut [f32; 6]) = state;
            link_entity(ent);
            ent
        })
    }
}

unsafe fn log_client_actor(obj: usize, frame: u32) -> std::io::Result<()> {
    unsafe {
        let [x, y, z] = *((obj + 0x160) as *const [f32; 3]);
        let yaw = *((obj + 0x194) as *const f32);
        let anim = *((obj + 0x3ac) as *const u32);
        let flags = *((obj + 0x20) as *const u32);
        let weapon = *((obj + 0x99) as *const u8);
        log_state(&format!("bot_client {frame} {x} {y} {z} {yaw} {weapon} {anim} {flags}"))?;
        // CSmdActionSlot: omit event and callback pointers.
        for j in 0..4 {
            let slot = (obj + 0x1b0 + j * 64) as *const u32;
            if *slot == 0 { continue; }
            let words = (0..13).chain([15]).map(|i| (*slot.add(i)).to_string())
                .collect::<Vec<_>>().join(" ");
            log_state(&format!("bot_action {frame} {j} {words}"))?;
        }
    }
    Ok(())
}

unsafe fn find_bot(engine: usize) -> usize {
    unsafe {
        let table = *((engine + SERVER_ENTITIES_RVA) as *const *const usize);
        let count = *((engine + SERVER_ENTITY_COUNT_RVA) as *const usize);
        if table.is_null() {
            return 0;
        }
        for i in 1..count {
            let e = *table.add(i);
            if e != 0
                && *((e + 0x358) as *const usize) != 0
                && *((*(e as *const usize) + 0x84) as *const usize) == engine + FN_BOT_THINK
            {
                return e;
            }
        }
        0
    }
}

unsafe fn pose_bot(ent: usize, origin: [f32; 3], yaw: f32) {
    unsafe {
        let ps = *((ent + 0x358) as *const usize);
        let angles = [0.0f32, yaw, 0.0];
        *((ent + 0x1c) as *mut [f32; 3]) = origin;
        *((ent + 0x28) as *mut [f32; 3]) = [0.0; 3];
        *((ent + 0x5c) as *mut [f32; 3]) = angles;
        *((ps + 0xa4) as *mut [f32; 3]) = origin;
        *((ps + 0xbc) as *mut [f32; 3]) = [0.0; 3];
        *((ps + 0xd0) as *mut [i32; 3]) = [0; 3]; // aDelta_angles
        *((ps + 0x124) as *mut [f32; 3]) = angles;
        *((ent + 0x6c) as *mut [f32; 6]) = [-16.0, -16.0, 0.0, 16.0, 16.0, 64.0];
        *((ent + 0x87) as *mut u8) = 3;
        link_entity(ent);
    }
}

static SORTED_3D_FANS: Mutex<(usize, Vec<usize>)> = Mutex::new((0, Vec::new()));

pub(super) unsafe fn capture_sorted_3d_fans(renderer: usize) {
    unsafe {
        let fan_count = *((renderer + 0x2fa6b8) as *const usize);
        let queue_count = *((renderer + 0x440770) as *const usize);
        if fan_count == 0 || fan_count > 0x800 || queue_count == 0 || queue_count > 0x10000 {
            return;
        }
        let fans_base = renderer + 0x2146b8;
        let stride = 0x1ccusize;
        let fans_end = fans_base + fan_count * stride;
        let queue = (renderer + 0x3c0770) as *const [u32; 2];
        let mut indices = Vec::new();
        for i in 0..queue_count {
            let ptr = (*queue.add(i))[1] as usize;
            if ptr >= fans_base && ptr < fans_end && (ptr - fans_base) % stride == 0 {
                indices.push((ptr - fans_base) / stride);
            }
        }
        if !indices.is_empty() {
            *SORTED_3D_FANS.lock().unwrap() = (fan_count, indices);
        }
    }
}

unsafe fn log_smoke_sprites(engine: usize, frame: u32) -> std::io::Result<()> {
    struct SmokeEntry {
        fan_offset: usize,
        kind: u8,
        variant: usize,
        pos: [f32; 3],
        radius: f32,
        angle_deg: f32,
        rgba: [u8; 4],
    }
    let mut entries = Vec::new();
    let mut fan_cursor = 0usize;
    unsafe {
        // CClientGame (0x1a53d0) + 0x429f0 = ppRender_sprites, +0x429f4 = nNum_sprites (cap 0x180).
        let sprites = *((engine + 0x1e7dc0) as *const *const usize);
        let count = *((engine + 0x1e7dc4) as *const usize);
        if sprites.is_null() || count > 0x180 {
            return Ok(());
        }
        for i in 0..count {
            let rs = *sprites.add(i);
            if rs <= 0xac {
                continue;
            }
            let sprite_kind = *((rs + 0x30) as *const i32);
            let fan_offset = fan_cursor;
            fan_cursor += if sprite_kind == 0 { 1 } else { 3 };
            let flags = *(rs as *const u32);
            if (flags != 0x212 && flags != 0x242) || sprite_kind != 0 {
                continue;
            }
            let base = rs - 0xac;
            let variant_count = *((base + 0x18) as *const i32);
            if variant_count != 8 {
                continue;
            }
            let active_handle = *((rs + 0x2c) as *const i16);
            let handles = *((base + 0x1c) as *const [i16; 8]);
            let variant = handles.iter().position(|&h| h == active_handle).unwrap_or(0);
            let angle_deg = *((rs + 0x04) as *const f32);
            let radius = *((rs + 0x08) as *const f32);
            let pos = *((rs + 0x0c) as *const [f32; 3]);
            let rgba = *((rs + 0x24) as *const [u8; 4]);
            let kind = u8::from(flags == 0x242);
            entries.push(SmokeEntry { fan_offset, kind, variant, pos, radius, angle_deg, rgba });
        }
    }
    if entries.is_empty() {
        return Ok(());
    }
    let (fan_count, sorted_fans) = {
        let guard = SORTED_3D_FANS.lock().unwrap();
        (guard.0, guard.1.clone())
    };
    let mut emitted = false;
    if fan_count >= fan_cursor && !sorted_fans.is_empty() {
        let sprite_fan_base = fan_count - fan_cursor;
        for fan_idx in &sorted_fans {
            if let Some(e) = entries.iter().find(|e| sprite_fan_base + e.fan_offset == *fan_idx) {
                log_state(&format!(
                    "smoke {frame} {} {} {} {} {} {} {} {} {} {} {}",
                    e.kind, e.variant, e.pos[0], e.pos[1], e.pos[2], e.radius, e.angle_deg,
                    e.rgba[0], e.rgba[1], e.rgba[2], e.rgba[3]
                ))?;
                emitted = true;
            }
        }
    }
    if !emitted {
        for e in &entries {
            log_state(&format!(
                "smoke {frame} {} {} {} {} {} {} {} {} {} {} {}",
                e.kind, e.variant, e.pos[0], e.pos[1], e.pos[2], e.radius, e.angle_deg,
                e.rgba[0], e.rgba[1], e.rgba[2], e.rgba[3]
            ))?;
        }
    }
    Ok(())
}

pub(super) unsafe fn tick(engine: usize, frame: u32) -> std::io::Result<()> {
    let Some(cell) = STATE.get() else {
        return Ok(());
    };
    let mut s = cell.lock().unwrap();
    unsafe {
        let client_time = f32::from_bits(ptr::read_volatile((engine + CLIENT_TIME_RVA) as *const u32));
        let _server_time = f32::from_bits(ptr::read_volatile((engine + SERVER_TIME_RVA) as *const u32));
        let cg = engine + CLIENT_GAME_RVA;
        let cx = s.cx;
        let ry = s.ry;
        log_smoke_sprites(engine, frame)?;

        match s.kind.as_str() {
            "mirror_player" => {
                let player = *((engine + 0x1e7db0) as *const usize);
                if player != 0 { log_client_actor(player, frame)?; }
            }
            "blood_explode" | "oil_explode" => {
                if !s.spawned && frame >= 14 {
                    s.spawned = true;
                    let origin = [cx, ry + 180.0f32, 108.0];
                    let delta = [0.0f32; 3];
                    let color = [0.988_235f32, 0.988_235, 0.988_235, 1.0];
                    let media = if s.kind == "oil_explode" {
                        MEDIA_OIL_EXPLODE
                    } else {
                        MEDIA_BLOOD_EXPLODE
                    };
                    let create: unsafe extern "thiscall" fn(
                        usize,
                        *const f32,
                        *const f32,
                        f32,
                        *const f32,
                        f32,
                        f32,
                        u32,
                        i32,
                    ) -> usize = std::mem::transmute(engine + FN_CLIENT_CREATE_TIMED_MEDIA);
                    let sprite = create(cg, origin.as_ptr(), delta.as_ptr(), 20.0, color.as_ptr(), 1.0, client_time, 0x612, media);
                    let mut angle = 0.0f32;
                    if sprite != 0 {
                        *((sprite + 0x98) as *mut f32) = origin[2]; // trajectory.base[2]
                        *((sprite + 0xa4) as *mut f32) = 50.0; // trajectory.delta[2]
                        angle = *((sprite + 0x60) as *const f32);
                    }
                    log_state(&format!(
                        "{} {frame} {client_time} {} {} {} {angle}",
                        s.kind, origin[0], origin[1], origin[2]
                    ))?;
                }
            }
            "blood_trail" => {
                if !s.spawned && frame >= 14 {
                    s.spawned = true;
                    let origin = [cx, ry + 180.0f32, 108.0];
                    let delta = [0.0f32; 3];
                    let color = [0.988_235f32, 0.988_235, 0.988_235, 1.0];
                    let create: unsafe extern "thiscall" fn(
                        usize,
                        *const f32,
                        *const f32,
                        f32,
                        *const f32,
                        f32,
                        f32,
                        u32,
                        i32,
                    ) -> usize = std::mem::transmute(engine + FN_CLIENT_CREATE_TIMED_MEDIA);
                    let sprite = create(cg, origin.as_ptr(), delta.as_ptr(), 20.0, color.as_ptr(), 2.0, client_time, 0x612, MEDIA_BLOOD_TRAIL);
                    let mut angle = 0.0f32;
                    if sprite != 0 {
                        *((sprite + 0x98) as *mut f32) = origin[2];
                        *((sprite + 0xa4) as *mut f32) = 50.0;
                        angle = *((sprite + 0x60) as *const f32);
                    }
                    log_state(&format!(
                        "blood_trail {frame} {client_time} {} {} {} {angle}",
                        origin[0], origin[1], origin[2]
                    ))?;
                }
            }
            "blood_mark" => {
                if !s.spawned && frame >= 14 {
                    s.spawned = true;
                    let get_var: unsafe extern "thiscall" fn(usize, i32, i32, i32, i32) -> usize =
                        std::mem::transmute(engine + FN_CLIENT_MEDIA_GET_VARIANT);
                    let variant = get_var(cg, MEDIA_BLOOD_MARK, 0, 1, 1);
                    if variant != 0 {
                        let handle = *((variant + 4) as *const i32);
                        let origin = [cx, ry + 256.0f32, 96.0];
                        let normal = [0.0f32, -1.0, 0.0];
                        let color = [1.0f32; 4];
                        let project: unsafe extern "thiscall" fn(
                            usize,
                            i32,
                            *const f32,
                            *const f32,
                            f32,
                            *const f32,
                            u32,
                            f32,
                            i32,
                        ) = std::mem::transmute(engine + FN_CLIENT_PROJECT_MARK);
                        project(cg, handle, origin.as_ptr(), normal.as_ptr(), 0.0, color.as_ptr(), 3, 28.0, 0);
                        log_state(&format!(
                            "blood_mark {frame} {client_time} {} {} {} 0 -1 0 28.0",
                            origin[0], origin[1], origin[2]
                        ))?;
                    }
                }
            }
            "blood_flow" => {
                if !s.spawned && frame >= 9 {
                    s.spawned = true;
                    let origin = [cx, ry + 192.0f32, 0.0];
                    let normal = [0.0f32, 0.0, 1.0];
                    let spawn: unsafe extern "thiscall" fn(usize, *const f32, *const f32, i32) =
                        std::mem::transmute(engine + FN_CLIENT_SPAWN_VECTOR_SPRITE);
                    spawn(cg, origin.as_ptr(), normal.as_ptr(), MEDIA_BLOOD_FLOW);
                    log_state(&format!(
                        "blood_flow {frame} {client_time} {} {} {}",
                        origin[0], origin[1], origin[2]
                    ))?;
                }
            }
            "rocket_fly" | "grenade_fly" | "blaster_fly" | "sonic_fly" => {
                if !s.spawned && frame >= 14 {
                    s.spawned = true;
                    let (kind_id, init_rva, pos, vel) = match s.kind.as_str() {
                        "rocket_fly" => (11, FN_INIT_ROCKET, [cx - 60.0, ry + 180.0, 96.0], [200.0, 0.0, 0.0]),
                        "grenade_fly" => (12, FN_INIT_GRENADE, [cx - 56.0, ry + 180.0, 112.0], [180.0, 0.0, 120.0]),
                        "blaster_fly" => (15, FN_INIT_BLASTER, [cx - 60.0, ry + 180.0, 96.0], [200.0, 0.0, 0.0]),
                        _ => (16, FN_INIT_SONIC, [cx - 60.0, ry + 180.0, 96.0], [200.0, 0.0, 0.0]),
                    };
                    s.proj_ent = spawn_projectile(engine, kind_id, init_rva, pos, vel);
                }
                if s.spawned && s.proj_ent != 0 {
                    let removed = *((s.proj_ent + 0x39c) as *const i32) != 0;
                    let alive = u8::from(!removed);
                    let [x, y, z] = *((s.proj_ent + 0x1c) as *const [f32; 3]);
                    let [vx, vy, vz] = *((s.proj_ent + 0x28) as *const [f32; 3]);
                    log_state(&format!(
                        "proj {frame} {client_time} {alive} {x} {y} {z} {vx} {vy} {vz}"
                    ))?;
                }
            }
            "rocket_explode" | "blaster_explode" | "sonic_explode" => {
                let trigger_frame = if s.kind == "sonic_explode" { 15 } else { 17 };
                if s.kind == "sonic_explode" && frame >= 15 {
                    let table = *((engine + SERVER_ENTITIES_RVA) as *const *const usize);
                    let count = *((engine + SERVER_ENTITY_COUNT_RVA) as *const usize);
                    if !table.is_null() && count > 1 {
                        let local = *table.add(1);
                        if local != 0 {
                            *((local + 0x94) as *mut f32) = 0.0; // flTakedamage
                            *((local + 0x87) as *mut u8) = 0; // SOLID_NOT
                        }
                    }
                }
                if !s.spawned && frame >= trigger_frame {
                    s.spawned = true;
                    let (kind_id, init_rva) = match s.kind.as_str() {
                        "rocket_explode" => (11, FN_INIT_ROCKET),
                        "blaster_explode" => (15, FN_INIT_BLASTER),
                        _ => (16, FN_INIT_SONIC),
                    };
                    s.proj_ent = spawn_projectile(engine, kind_id, init_rva, [cx, ry + 210.0, 96.0], [0.0, 1000.0, 0.0]);
                }
                if s.spawned && s.proj_ent != 0 && !s.proj_exploded {
                    let removed = *((s.proj_ent + 0x39c) as *const i32) != 0;
                    if removed {
                        s.proj_exploded = true;
                        let [x, y, z] = *((s.proj_ent + 0x1c) as *const [f32; 3]);
                        log_state(&format!("explode {frame} {client_time} {x} {y} {z}"))?;
                    }
                }
            }
            "grenade_explode" => {
                if !s.spawned && frame >= 17 {
                    s.spawned = true;
                    let origin = [cx, ry + 240.0f32, 96.0];
                    with_server_predict_disabled(engine, || {
                        let spawn_te: unsafe extern "C" fn(i32, *const f32, i32) -> usize =
                            std::mem::transmute(engine + FN_SERVER_SPAWN_TEMP_EVENT);
                        spawn_te(SNAP_EVENT_GRENADE_MARK, origin.as_ptr(), SOUTH_BYTE_NORMAL);
                    });
                    log_state(&format!(
                        "explode {frame} {client_time} {} {} {}",
                        origin[0], origin[1], origin[2]
                    ))?;
                }
            }
            "pulser_ribbon" => {
                let bit = match frame {
                    18 => 1u8,
                    21 => 2u8,
                    _ => 0u8,
                };
                if bit != 0 && (s.pulser_frames & bit) == 0 {
                    s.pulser_frames |= bit;
                    let start = [cx - 60.0f32, ry + 180.0, 96.0];
                    let end = [cx + 60.0f32, ry + 254.0, 96.0];
                    let normal = [0.0f32, -1.0, 0.0];
                    let spawn: unsafe extern "thiscall" fn(usize, *const f32, *const f32, *const f32) =
                        std::mem::transmute(engine + FN_CLIENT_SPAWN_CURVED_SPRITE);
                    let draws = super::super::deterministic::rng_draw_count();
                    spawn(cg, start.as_ptr(), end.as_ptr(), normal.as_ptr());
                    let consumed = super::super::deterministic::rng_draw_count().saturating_sub(draws);
                    let rng = if (8..=10).contains(&consumed) {
                        format!(" {draws} {consumed}")
                    } else { String::new() };
                    log_state(&format!(
                        "pulser {frame} {client_time} {} {} {} {} {} {}{rng}",
                        start[0], start[1], start[2], end[0], end[1], end[2]
                    ))?;
                }
            }
            "baster_idle" | "baster_run" | "baster_jump" | "baster_fire" | "baster_death"
            | "baster_pistol" | "baster_machinegun" | "baster_shotgun" | "baster_grenade"
            | "baster_rifle" | "baster_rocket" | "baster_hyperblaster" | "baster_elektra"
            | "baster_supersonic"
            | "lr300_idle" | "fatman_idle" | "ron_idle" | "cat_idle" | "paul_idle"
            | "soldier_idle" | "kc_301f_idle" | "rd_600m_idle" | "rock_ray_idle" => {
                let weapon_sel: Option<u32> = match s.kind.as_str() {
                    "baster_pistol" => Some(0),
                    "baster_fire" | "baster_machinegun" => Some(1),
                    "baster_shotgun" => Some(2),
                    "baster_grenade" => Some(3),
                    "baster_rifle" => Some(4),
                    "baster_rocket" => Some(5),
                    "baster_hyperblaster" => Some(6),
                    "baster_elektra" => Some(7),
                    "baster_supersonic" => Some(8),
                    _ => None,
                };
                if s.bot_ent == 0 {
                    s.bot_ent = find_bot(engine);
                }
                let ent = s.bot_ent;
                if ent != 0 {
                    // The client has already rendered this frame. Its interpolated
                    // transform and muzzle event can lag the server command below.
                    let queue = *((engine + 0x1e7db4) as *const *const usize);
                    let count = *((engine + 0x1e7db8) as *const usize);
                    let table = *((engine + SERVER_ENTITIES_RVA) as *const *const usize);
                    let entities = *((engine + SERVER_ENTITY_COUNT_RVA) as *const usize);
                    if !queue.is_null() && !table.is_null() && count <= 1024 {
                        // ClientEjectBulletShellCasing (10016810) marks tumbling
                        // brass with MEDIA_BRASS_SOUND. Record only queued poses.
                        for i in 0..count {
                            let obj = *queue.add(i);
                            if obj == 0 || *((obj + 0x3dc) as *const u32) != 0x43
                                || *((obj + 0x38) as *const u32) != 0x8000 { continue; }
                            let pose = *((obj + 0x160) as *const [f32; 12]);
                            let values = pose.iter().map(f32::to_string).collect::<Vec<_>>().join(" ");
                            log_state(&format!("brass {frame} {values}"))?;
                        }
                        for i in 0..count {
                            let obj = *queue.add(i);
                            if obj == 0 { continue; }
                            let id = *(obj as *const usize);
                            if id == 0 || id >= entities || *table.add(id) != ent { continue; }
                            log_client_actor(obj, frame)?;
                            break;
                        }
                    }
                    // Record active client dynamic lights (projectile glow, muzzle flash, etc.)
                    // emitted during this frame (`CClientGame` +0x11a4 pDlights, +0x11a8 nNum_dlights).
                    let dlights = *((cg + 0x11a4) as *const usize);
                    let num_dlights = *((cg + 0x11a8) as *const i32);
                    if dlights != 0 && (1..=32).contains(&num_dlights) {
                        for i in 0..num_dlights as usize {
                            let dl = dlights + i * 0x38;
                            let [ox, oy, oz] = *(dl as *const [f32; 3]);
                            let [r, g, b] = *((dl + 0x0c) as *const [f32; 3]);
                            let rad = *((dl + 0x18) as *const f32);
                            if [ox, oy, oz, r, g, b, rad].iter().all(|v| v.is_finite()) && rad > 0.0 {
                                log_state(&format!("dlight {frame} {ox} {oy} {oz} {rad} {r} {g} {b}"))?;
                            }
                        }
                    }
                    // Disable AI think so our deterministic CUserCmd owns the bot.
                    *((ent + 0x34) as *mut f32) = 0.0;
                    *((ent + 12208) as *mut usize) = 0;
                    let ps = *((ent + 0x358) as *const usize);
                    if !s.bot_posed {
                        s.bot_posed = true;
                        // In single-spawn DM EffectLab, the bot spawns on top of the local
                        // player and gets telefragged (-900 HP). Temporarily step the local
                        // player aside while respawning the bot cleanly.
                        if *((ent + 0x4c) as *const f32) <= 0.0 {
                            let table = *((engine + SERVER_ENTITIES_RVA) as *const *const usize);
                            let count = *((engine + SERVER_ENTITY_COUNT_RVA) as *const usize);
                            let local = if !table.is_null() && count > 1 { *table.add(1) } else { 0 };
                            let saved_origin = if local != 0 && local != ent {
                                let orig = *((local + 0x1c) as *const [f32; 3]);
                                *((local + 0x1c) as *mut [f32; 3]) = [cx, ry + 200.0, 96.0];
                                link_entity(local);
                                Some(orig)
                            } else {
                                None
                            };
                            let respawn: unsafe extern "C" fn(usize, i32) -> i32 =
                                std::mem::transmute(engine + FN_RESPAWN_CLIENT_ENTITY);
                            with_server_predict_disabled(engine, || {
                                let _ = respawn(ent, 0);
                            });
                            if let Some(orig) = saved_origin {
                                *((local + 0x1c) as *mut [f32; 3]) = orig;
                                link_entity(local);
                            }
                        }
                        let (pos, yaw) = if s.kind == "baster_run" {
                            ([cx - 64.0, ry + 180.0, 1.0], 0.0)
                        } else if weapon_sel.is_some() {
                            ([cx, ry + 180.0, 1.0], 225.0)
                        } else {
                            ([cx, ry + 180.0, 1.0], 270.0)
                        };
                        pose_bot(ent, pos, yaw);
                        if let Some(wid) = weapon_sel {
                            *((ps + 0x172) as *mut u16) |= 0x1ff;
                            for i in 0..9 {
                                *((ps + 0x1e4 + 2 * i) as *mut i16) = 100;
                            }
                            let select: unsafe extern "C" fn(usize, u32) -> u8 =
                                std::mem::transmute(engine + FN_SELECT_WEAPON);
                            let _ = select(ent, wid);
                            s.bot_weapon_selected = true;
                        }
                    }

                    // Keep the local player alive and unharmed.
                    let cmd = ent + 1300;
                    let yaw_deg = if s.kind == "baster_run" {
                        0.0f32
                    } else if weapon_sel.is_some() {
                        225.0f32
                    } else {
                        270.0f32
                    };
                    let short_yaw = ((yaw_deg * (65536.0 / 360.0)) as i32) as i16;
                    *((cmd + 4) as *mut [i16; 3]) = [0, short_yaw, 0];

                    let mut fwd: i8 = 0;
                    let mut buttons: u16 = 0;
                    match s.kind.as_str() {
                        "baster_run" if frame >= 15 => fwd = 127,
                        "baster_jump" if frame >= 16 => buttons = 2, // BUTTON16_JUMP
                        _ if weapon_sel.is_some() && frame >= 16 => buttons = 1, // BUTTON16_ATTACK
                        "baster_death" if !s.bot_killed && frame >= 10 => {
                            s.bot_killed = true;
                            *((ent + 0x4c) as *mut f32) = -10.0;
                            *((ps + 0x164) as *mut i16) = -10;
                            let die: unsafe extern "C" fn(usize, usize, usize) =
                                std::mem::transmute(engine + FN_PLAYER_DIE);
                            die(ent, ent, ent);
                        }
                        _ => {}
                    }
                    *((cmd + 10) as *mut i8) = fwd;
                    *((cmd + 11) as *mut i8) = 0;
                    *((cmd + 12) as *mut i8) = 0;
                    *((cmd + 14) as *mut u16) = buttons;

                    let [x, y, z] = *((ent + 0x1c) as *const [f32; 3]);
                    let [vx, vy, vz] = *((ent + 0x28) as *const [f32; 3]);
                    let yaw = *((ps + 0x128) as *const f32);
                    let weapon = *((ps + 0x168) as *const i16);
                    let on_ground = u8::from((*((ent + 0x48) as *const u32) & 0x200) != 0);
                    let crouching = u8::from((*((ps + 0x18) as *const u32) & 1) != 0);
                    let fired = u8::from((buttons & 1) != 0);
                    let health = *((ent + 0x4c) as *const f32);
                    let death_variant = *((ps + 0xee) as *const u8);
                    log_state(&format!(
                        "bot {frame} {client_time} {x} {y} {z} {vx} {vy} {vz} {yaw} {weapon} {on_ground} {crouching} {fired} {health} {death_variant}"
                    ))?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}
