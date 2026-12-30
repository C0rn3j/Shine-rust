//! Break flashes, surface marks, blood/shock waves, RNG, vector helpers, trees, flares, and debris.

#[cfg(feature = "frontend")]
use crate::renderer::formats::resource::{PolyBlendSpec, TexCoordMod, TreeSpec};
#[cfg(feature = "frontend")]
use super::super::gl::*;
#[cfg(feature = "frontend")]
use super::*;

/// Brief bright corona drawn when a shootable flare lamp is destroyed.
#[cfg(feature = "frontend")]
#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct BreakFlash {
    pub(in crate::frontend::map_view) texture_id: u32,
    pub(in crate::frontend::map_view) center: [f32; 3],
    pub(in crate::frontend::map_view) color: [f32; 3],
    pub(in crate::frontend::map_view) scale: f32,
    pub(in crate::frontend::map_view) start_time: f32,
}

#[cfg(feature = "frontend")]
pub(in crate::frontend::map_view) const BREAK_FLASH_SECONDS: f32 = 0.12;

#[cfg(feature = "frontend")]
#[derive(Clone, Debug, Default)]
pub(in crate::frontend::map_view) struct ImpactAnimSet {
    pub(in crate::frontend::map_view) explode: Vec<(PolyBlendSpec, Vec<u32>)>,
    pub(in crate::frontend::map_view) plasma: Vec<(PolyBlendSpec, Vec<u32>)>,
    pub(in crate::frontend::map_view) smoke: Vec<(PolyBlendSpec, Vec<u32>)>,
    pub(in crate::frontend::map_view) blood: Vec<u32>,
    pub(in crate::frontend::map_view) oil: Vec<u32>,
    pub(in crate::frontend::map_view) beam_blaster: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(in crate::frontend::map_view) beam_mgun: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(in crate::frontend::map_view) beam_sonic: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(in crate::frontend::map_view) proj_blaster: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(in crate::frontend::map_view) proj_sonic: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(in crate::frontend::map_view) rocket_glow: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(in crate::frontend::map_view) rocket_glow_offset: [f32; 3],
    pub(in crate::frontend::map_view) hb_fly_trail: Option<(PolyBlendSpec, Vec<u32>, Vec<TexCoordMod>)>,
    pub(in crate::frontend::map_view) hb_exp: Vec<(PolyBlendSpec, Vec<u32>)>,
    pub(in crate::frontend::map_view) hb_wave: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(in crate::frontend::map_view) rocket_exp: Vec<(PolyBlendSpec, Vec<u32>)>,
    pub(in crate::frontend::map_view) grenade_exp: Vec<(PolyBlendSpec, Vec<u32>)>,
    pub(in crate::frontend::map_view) rocket_sprays: Vec<(ParticleSprayConfig, u32)>,
    pub(in crate::frontend::map_view) grenade_sprays: Vec<(ParticleSprayConfig, u32)>,
    pub(in crate::frontend::map_view) bullet_sparks: Vec<(ParticleSprayConfig, u32)>,
    pub(in crate::frontend::map_view) sonic_cloud: Option<(ParticleSprayConfig, u32)>,
    pub(in crate::frontend::map_view) sonic_preshot: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(in crate::frontend::map_view) mark_bullet: u32,
    pub(in crate::frontend::map_view) mark_burn: u32,
    pub(in crate::frontend::map_view) mark_blood: Vec<u32>,
    pub(in crate::frontend::map_view) mark_oil: Vec<u32>,
    pub(in crate::frontend::map_view) mark_blood_flow: u32,
    pub(in crate::frontend::map_view) mark_oil_flow: u32,
    pub(in crate::frontend::map_view) mark_hb: u32,
    pub(in crate::frontend::map_view) mark_shadow: u32,
    pub(in crate::frontend::map_view) mark_wake: u32,
    pub(in crate::frontend::map_view) mark_wake_layers: Vec<crate::renderer::formats::resource::WallEffectLayer>,
    /// OG `Player.ses` Layer `1` damage overlay textures: `[Blood/bloodlevel1, Blood/bloodlevel2]`.
    pub(in crate::frontend::map_view) blood_overlay: [u32; 2],
    /// OG `Player.ses` robot (`lr300`) damage overlay procedures:
    /// `[Sparks::LightningBlue256_01, Sparks::LightningBlue256_02]`.
    pub(in crate::frontend::map_view) robot_damage_overlay: [u32; 2],
    pub(in crate::frontend::map_view) water_bubble: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(in crate::frontend::map_view) shock_wave: Option<ShockWaveMaterial>,
    pub(in crate::frontend::map_view) tele_out: Option<(ParticleSprayConfig, u32)>,
    pub(in crate::frontend::map_view) player_spawn: Option<(ParticleSprayConfig, u32)>,
    pub(in crate::frontend::map_view) screen_blood: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(in crate::frontend::map_view) blood_trail: [Option<u32>; 2],
    pub(in crate::frontend::map_view) pulser_ribbon: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(in crate::frontend::map_view) friend_sprite: Option<(PolyBlendSpec, Vec<u32>)>,
}

#[cfg(feature = "frontend")]
#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct SurfaceMarkPoly {
    pub(in crate::frontend::map_view) cluster: Option<i32>,
    pub(in crate::frontend::map_view) mover: Option<usize>,
    pub(in crate::frontend::map_view) rotator: Option<usize>,
    pub(in crate::frontend::map_view) verts: Vec<([f32; 3], [f32; 2])>,
}

#[cfg(feature = "frontend")]
#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct SurfaceMark {
    pub(in crate::frontend::map_view) flow: Option<PoolGrowth>,
    pub(in crate::frontend::map_view) origin: [f32; 3],
    pub(in crate::frontend::map_view) polygons: Vec<SurfaceMarkPoly>,
    pub(in crate::frontend::map_view) tex_id: u32,
    pub(in crate::frontend::map_view) color: [f32; 4],
    pub(in crate::frontend::map_view) spawn_time: f32,
    pub(in crate::frontend::map_view) lifetime: f32,
    pub(in crate::frontend::map_view) fade_alpha_only: bool,
}

#[cfg(feature = "frontend")]
#[derive(Clone, Copy, Debug)]
pub(in crate::frontend::map_view) struct PoolGrowth {
    pub(in crate::frontend::map_view) normal: [f32; 3],
    /// Projection angle in degrees, retained as the pool grows.
    pub(in crate::frontend::map_view) angle: f32,
    pub(in crate::frontend::map_view) radius: f32,
    pub(in crate::frontend::map_view) last_time: Option<f32>,
}

#[cfg(feature = "frontend")]
impl PoolGrowth {
    pub(in crate::frontend::map_view) const DURATION: f32 = 1.5;
    pub(in crate::frontend::map_view) const INITIAL_RADIUS: f32 = 4.0;
    pub(in crate::frontend::map_view) const GROWTH_PER_FRAME: f32 = 1.0;

    // ClientSpawnVectorSpriteEffect (0x10011860) / ClientUpdateAndQueueSpriteEffects (0x10014010):
    // flags 0x2012, initial radius 4.0, +((flags >> 4) & 0xf) = +1.0 per client frame.
    pub(in crate::frontend::map_view) fn step(&mut self, now: f32) -> f32 {
        if self.last_time != Some(now) {
            self.radius += Self::GROWTH_PER_FRAME;
            self.last_time = Some(now);
        }
        self.radius
    }
}

/// Surface-oriented expanding ring spawned by HyperBlaster impact (`HBExpWave.ses`,
/// `ClientSpawnSpriteEffectAndSound` `0x10017e20`: media `0x28`, flags `0x272`,
/// `nSprite_kind = 2`, duration `0.25s`, start radius `1..5`, growth nibble `7` = `+7 u/frame`).
#[cfg(feature = "frontend")]
#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct ExpandingSurfaceWave {
    pub(in crate::frontend::map_view) origin: [f32; 3],
    pub(in crate::frontend::map_view) normal: [f32; 3],
    pub(in crate::frontend::map_view) rot_angle: f32,
    pub(in crate::frontend::map_view) tex_id: u32,
    pub(in crate::frontend::map_view) start_time: f32,
    pub(in crate::frontend::map_view) duration: f32,
    pub(in crate::frontend::map_view) radius: f32,
    pub(in crate::frontend::map_view) grow_per_frame: f32,
    pub(in crate::frontend::map_view) last_step_time: Option<f32>,
    pub(in crate::frontend::map_view) color: [f32; 4],
}

#[cfg(feature = "frontend")]
#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct SunFlareRenderEntry {
    pub(in crate::frontend::map_view) texture: u32,
    pub(in crate::frontend::map_view) location: f32,
    pub(in crate::frontend::map_view) scale: f32,
    pub(in crate::frontend::map_view) color: [f32; 4],
}

#[cfg(feature = "frontend")]
#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) enum MovingWorldEffect {
    BloodTrail(BloodTrail),
    ShockWave(ShockWave),
}

#[cfg(feature = "frontend")]
#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct BloodTrail {
    pub(in crate::frontend::map_view) sprite: AirBloodSprite,
    pub(in crate::frontend::map_view) origin: [f32; 3],
    pub(in crate::frontend::map_view) start: f32,
    pub(in crate::frontend::map_view) oil: bool,
    pub(in crate::frontend::map_view) seed: u32,
}

#[cfg(feature = "frontend")]
impl BloodTrail {
    pub(in crate::frontend::map_view) const LIFE: f32 = 2.0;
    pub(in crate::frontend::map_view) const INTERVAL: f32 = 0.15;

    pub(in crate::frontend::map_view) fn state(&self, now: f32) -> Option<AirBloodSpriteState> {
        let mut state = self.sprite.evaluate(now, self.origin, Self::LIFE - (now - self.start), Self::LIFE, 1, self.seed)?;
        // BloodTrail0/1 specify RgbGen FromClient, unlike the hit sprites.
        state.color[..3].fill(f32::from((0.988_235 * 255.0) as u8) / 255.0);
        Some(state)
    }
}

#[cfg(feature = "frontend")]
#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct ShockWaveMaterial {
    pub(in crate::frontend::map_view) texture: u32,
    pub(in crate::frontend::map_view) blend: (u32, u32),
    pub(in crate::frontend::map_view) mods: Vec<TexCoordMod>,
}

#[cfg(feature = "frontend")]
#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct ShockWave {
    pub(in crate::frontend::map_view) pos: [f32; 3],
    pub(in crate::frontend::map_view) traj_base: [f32; 3],
    pub(in crate::frontend::map_view) traj_start: f32,
    pub(in crate::frontend::map_view) prev_origin: [f32; 3],
    pub(in crate::frontend::map_view) velocity: [f32; 3],
    pub(in crate::frontend::map_view) orient_dir: [f32; 3],
    pub(in crate::frontend::map_view) start: f32,
    pub(in crate::frontend::map_view) age: f32,
    pub(in crate::frontend::map_view) bounces: u8,
    pub(in crate::frontend::map_view) last_step_time: Option<f32>,
}

#[cfg(feature = "frontend")]
#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct CurvedSpriteEffect {
    pub(in crate::frontend::map_view) fixed_step: Option<f64>,
    pub(in crate::frontend::map_view) p0: [f32; 3],
    pub(in crate::frontend::map_view) p3: [f32; 3],
    pub(in crate::frontend::map_view) p1: [f32; 3],
    pub(in crate::frontend::map_view) p2: [f32; 3],
    pub(in crate::frontend::map_view) v1: [f32; 3],
    pub(in crate::frontend::map_view) v2: [f32; 3],
    pub(in crate::frontend::map_view) start_time: f32,
    pub(in crate::frontend::map_view) duration: f32,
    pub(in crate::frontend::map_view) radius: f32,
    pub(in crate::frontend::map_view) radius_rate: f32,
    pub(in crate::frontend::map_view) color: [f32; 4],
    pub(in crate::frontend::map_view) alt_color: [f32; 4],
    pub(in crate::frontend::map_view) u_start: f32,
    pub(in crate::frontend::map_view) u_end: f32,
    pub(in crate::frontend::map_view) last_step_time: Option<f32>,
    pub(in crate::frontend::map_view) frames: Vec<u32>,
    pub(in crate::frontend::map_view) blend_src: u32,
    pub(in crate::frontend::map_view) blend_dst: u32,
    pub(in crate::frontend::map_view) flags: u32,
    pub(in crate::frontend::map_view) u_scale: f32,
}

/// 26 radial probe directions used by `VolumeBuhhTraceRadialSamples` (`0x10060cb0`,
/// table `0x10177298..0x101773d0` in `ShineEng.dll`).
pub(in crate::frontend::map_view) const VOLUME_BUHH_DIRS: [[f32; 3]; 26] = [
    [0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0],
    [1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [1.0, 1.0, 1.0], [-1.0, -1.0, -1.0],
    [-1.0, 1.0, 1.0], [1.0, -1.0, 1.0], [1.0, 1.0, -1.0], [-1.0, -1.0, 1.0],
    [-1.0, 1.0, -1.0], [1.0, -1.0, -1.0], [1.0, 1.0, 0.0], [1.0, 0.0, 1.0],
    [0.0, 1.0, 1.0], [-1.0, 1.0, 0.0], [1.0, -1.0, 0.0], [-1.0, 0.0, 1.0],
    [1.0, 0.0, -1.0], [0.0, -1.0, 1.0], [0.0, 1.0, -1.0], [-1.0, -1.0, 0.0],
    [-1.0, 0.0, -1.0], [0.0, -1.0, -1.0],
];

/// Direction table from `ShineEng.dll` `0x1016e15c..0x1016e3b4` (`ClientSpawnDirectionalMovingEffectObjects`).
pub(in crate::frontend::map_view) const SHOCKWAVE_DIRS: [[f32; 3]; 50] = [
    [0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0],
    [1.0, 0.0, 0.0], [-1.0, 0.0, 0.0],
    [1.0, 1.0, 1.0], [-1.0, -1.0, -1.0], [-1.0, 1.0, 1.0], [1.0, -1.0, 1.0],
    [1.0, 1.0, -1.0], [-1.0, -1.0, 1.0], [-1.0, 1.0, -1.0], [1.0, -1.0, -1.0],
    [1.0, 1.0, 0.0], [1.0, 0.0, 1.0], [0.0, 1.0, 1.0], [-1.0, 1.0, 0.0],
    [1.0, -1.0, 0.0], [-1.0, 0.0, 1.0], [1.0, 0.0, -1.0], [0.0, -1.0, 1.0],
    [0.0, 1.0, -1.0], [-1.0, -1.0, 0.0], [-1.0, 0.0, -1.0], [0.0, -1.0, -1.0],
    [-1.0, -0.5, -0.5], [-1.0, -0.5, 0.5], [-1.0, 0.5, -0.5], [-1.0, 0.5, 0.5],
    [1.0, -0.5, -0.5], [1.0, -0.5, 0.5], [1.0, 0.5, -0.5], [1.0, 0.5, 0.5],
    [-0.5, -1.0, -0.5], [0.5, -1.0, -0.5], [-0.5, -1.0, 0.5], [0.5, -1.0, 0.5],
    [-0.5, 1.0, -0.5], [0.5, 1.0, -0.5], [-0.5, 1.0, 0.5], [0.5, 1.0, 0.5],
    [-0.5, -0.5, -1.0], [0.5, -0.5, -1.0], [-0.5, 0.5, -1.0], [0.5, 0.5, -1.0],
    [-0.5, -0.5, 1.0], [0.5, -0.5, 1.0], [-0.5, 0.5, 1.0], [0.5, 0.5, 1.0],
];

pub(in crate::frontend::map_view) fn push_capped<T>(items: &mut Vec<T>, cap: usize, item: T) {
    if items.len() >= cap {
        items.remove(0);
    }
    items.push(item);
}

#[inline]
pub fn lcg_next(seed: &mut u32) -> u32 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    *seed
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum DeterministicRngMode {
    Off,
    Const(f32),
    MsvcLcg,
}

static MSVC_LCG_STATE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

thread_local! {
    static DETERMINISTIC_RNG_TLS: std::cell::Cell<Option<(DeterministicRngMode, u32)>> =
        const { std::cell::Cell::new(None) };
}

/// Thread-local deterministic RNG override for unit tests (avoids racing global state).
pub(crate) struct ScopedDeterministicRng(Option<(DeterministicRngMode, u32)>);

impl ScopedDeterministicRng {
    pub(crate) fn constant(value: i32) -> Self {
        let val = ((value & 0x7fff) as f32) / 32767.0;
        let prev = DETERMINISTIC_RNG_TLS.with(|slot| slot.replace(Some((DeterministicRngMode::Const(val), 0))));
        Self(prev)
    }

    pub(crate) fn lcg(seed: u32) -> Self {
        let prev = DETERMINISTIC_RNG_TLS.with(|slot| slot.replace(Some((DeterministicRngMode::MsvcLcg, seed))));
        Self(prev)
    }
}

impl Drop for ScopedDeterministicRng {
    fn drop(&mut self) {
        let prev = self.0;
        DETERMINISTIC_RNG_TLS.with(|slot| slot.set(prev));
    }
}

/// Optional deterministic RNG override via `SHINE_AI_DETERMINISTIC`:
/// - `1`, `true`, or `const` => `const:16383` (`16383.0 / 32767.0 ≈ 0.499985`), matching
///   `Shine.exe` under `SHINE_DETERMINISTIC_RNG=const:16383`.
/// - `const:<N>` => `((N & 0x7fff) as f32) / 32767.0`.
/// - `lcg` or `lcg:<seed>` => pinned MSVC-compatible LCG (`state * 214013 + 2531011`),
///   matching `src/win32_bridge/deterministic.rs`.
pub(crate) fn deterministic_rng_mode() -> DeterministicRngMode {
    static MODE: std::sync::OnceLock<DeterministicRngMode> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| {
        let Ok(raw) = std::env::var("SHINE_AI_DETERMINISTIC") else {
            return DeterministicRngMode::Off;
        };
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed == "0" || trimmed.eq_ignore_ascii_case("false") {
            return DeterministicRngMode::Off;
        }
        if trimmed == "1"
            || trimmed.eq_ignore_ascii_case("true")
            || trimmed.eq_ignore_ascii_case("const")
        {
            return DeterministicRngMode::Const(16383.0 / 32767.0);
        }
        if let Some(rest) = trimmed
            .strip_prefix("const:")
            .or_else(|| trimmed.strip_prefix("CONST:"))
        {
            if let Ok(val) = rest.trim().parse::<i32>() {
                return DeterministicRngMode::Const(((val & 0x7fff) as f32) / 32767.0);
            }
            return DeterministicRngMode::Off;
        }
        if trimmed.eq_ignore_ascii_case("lcg") {
            MSVC_LCG_STATE.store(1, std::sync::atomic::Ordering::Relaxed);
            return DeterministicRngMode::MsvcLcg;
        }
        if let Some(rest) = trimmed
            .strip_prefix("lcg:")
            .or_else(|| trimmed.strip_prefix("LCG:"))
        {
            let seed = rest.trim().parse::<u32>().unwrap_or(1);
            MSVC_LCG_STATE.store(seed, std::sync::atomic::Ordering::Relaxed);
            return DeterministicRngMode::MsvcLcg;
        }
        DeterministicRngMode::Off
    })
}

fn msvc_lcg_next_i32() -> i32 {
    use std::sync::atomic::Ordering;
    let mut prev = MSVC_LCG_STATE.load(Ordering::Relaxed);
    loop {
        let next = prev.wrapping_mul(214_013).wrapping_add(2_531_011);
        match MSVC_LCG_STATE.compare_exchange_weak(prev, next, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return ((next >> 16) & 0x7fff) as i32,
            Err(actual) => prev = actual,
        }
    }
}

/// Returns an OG `rand()`-compatible integer in `0..=32767` honoring `SHINE_AI_DETERMINISTIC`
/// and thread-local `ScopedDeterministicRng`.
#[inline]
pub(crate) fn lcg_rand_i32(seed: &mut u32) -> i32 {
    let tls_val = DETERMINISTIC_RNG_TLS.with(|slot| match slot.get() {
        Some((DeterministicRngMode::Const(v), _)) => {
            Some(Some((v * 32767.0).round() as i32 & 0x7fff))
        }
        Some((DeterministicRngMode::MsvcLcg, s)) => {
            let next = s.wrapping_mul(214_013).wrapping_add(2_531_011);
            slot.set(Some((DeterministicRngMode::MsvcLcg, next)));
            Some(Some(((next >> 16) & 0x7fff) as i32))
        }
        Some((DeterministicRngMode::Off, _)) => Some(None),
        None => None,
    });
    if let Some(override_val) = tls_val {
        return match override_val {
            Some(v) => v,
            None => ((lcg_next(seed) >> 16) & 0x7fff) as i32,
        };
    }
    match deterministic_rng_mode() {
        DeterministicRngMode::Const(v) => (v * 32767.0).round() as i32 & 0x7fff,
        DeterministicRngMode::MsvcLcg => msvc_lcg_next_i32(),
        DeterministicRngMode::Off => ((lcg_next(seed) >> 16) & 0x7fff) as i32,
    }
}

#[inline]
pub fn lcg_unit_f32(seed: &mut u32) -> f32 {
    let tls_val = DETERMINISTIC_RNG_TLS.with(|slot| match slot.get() {
        Some((DeterministicRngMode::Const(v), _)) => Some(Some(v)),
        Some((DeterministicRngMode::MsvcLcg, s)) => {
            let next = s.wrapping_mul(214_013).wrapping_add(2_531_011);
            slot.set(Some((DeterministicRngMode::MsvcLcg, next)));
            Some(Some(((next >> 16) & 0x7fff) as f32 / 32767.0))
        }
        Some((DeterministicRngMode::Off, _)) => Some(None),
        None => None,
    });
    if let Some(override_val) = tls_val {
        return match override_val {
            Some(v) => v,
            None => ((lcg_next(seed) >> 16) & 0x7fff) as f32 / 32767.0,
        };
    }
    match deterministic_rng_mode() {
        DeterministicRngMode::Const(v) => v,
        DeterministicRngMode::MsvcLcg => msvc_lcg_next_i32() as f32 / 32767.0,
        DeterministicRngMode::Off => ((lcg_next(seed) >> 16) & 0x7fff) as f32 / 32767.0,
    }
}

#[inline]
pub(in crate::frontend::map_view) fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
pub(in crate::frontend::map_view) fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
pub(in crate::frontend::map_view) fn len3(v: [f32; 3]) -> f32 {
    dot3(v, v).sqrt()
}

#[inline]
pub(in crate::frontend::map_view) fn normalize3_or(v: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    let len = len3(v);
    if len > 1e-4 { [v[0] / len, v[1] / len, v[2] / len] } else { fallback }
}

#[cfg(feature = "frontend")]
#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct PolyBlendInstance {
    pub(in crate::frontend::map_view) origin: [f32; 3],
    pub(in crate::frontend::map_view) end_origin: Option<[f32; 3]>,
    pub(in crate::frontend::map_view) spec: PolyBlendSpec,
    pub(in crate::frontend::map_view) frames: Vec<u32>,
    pub(in crate::frontend::map_view) start_time: f32,
    pub(in crate::frontend::map_view) is_sky: bool,
    pub(in crate::frontend::map_view) sky_sun_dir: bool,
    pub(in crate::frontend::map_view) attached_lift: Option<usize>,
    pub(in crate::frontend::map_view) attached_rotator: Option<usize>,
    pub(in crate::frontend::map_view) targetname: Option<String>,
    pub(in crate::frontend::map_view) enabled: bool,
    pub(in crate::frontend::map_view) fade_alpha: std::cell::Cell<f32>,
}

#[cfg(feature = "frontend")]
impl PolyBlendInstance {
    pub(in crate::frontend::map_view) fn simple(origin: [f32; 3], spec: PolyBlendSpec, frames: Vec<u32>, start_time: f32) -> Self {
        Self {
            origin,
            end_origin: None,
            spec,
            frames,
            start_time,
            is_sky: false,
            sky_sun_dir: false,
            attached_lift: None,
            attached_rotator: None,
            targetname: None,
            enabled: true,
            fade_alpha: std::cell::Cell::new(1.0),
        }
    }
}

#[cfg(feature = "frontend")]
pub(in crate::frontend::map_view) unsafe fn draw_poly_blend_instance(
    inst: &PolyBlendInstance,
    cam_pos: [f32; 3],
    right: [f32; 3],
    up: [f32; 3],
    sun_dir: [f32; 3],
    time_sec: f32,
) {
    let base_pos = if inst.is_sky {
        if inst.sky_sun_dir {
            [
                cam_pos[0] + sun_dir[0] * 2000.0,
                cam_pos[1] + sun_dir[1] * 2000.0,
                cam_pos[2] + sun_dir[2] * 2000.0,
            ]
        } else {
            [
                cam_pos[0] + inst.origin[0],
                cam_pos[1] + inst.origin[1],
                cam_pos[2] + inst.origin[2] + 2000.0,
            ]
        }
    } else {
        inst.origin
    };

    let depth_fade = inst.fade_alpha.get();
    if depth_fade <= 0.001 {
        return;
    }
    let mut color = inst.spec.tint;
    if let Some((_, _, dur)) = inst.spec.rgb_decay
        && dur > 0.0
    {
        let c = ((time_sec - inst.start_time) / dur).max(0.0) * 0.988_235;
        color[0] = c;
        color[1] = c;
        color[2] = c;
    }
    if let Some((start_a, end_a, dur)) = inst.spec.alpha_decay
        && dur > 0.0
    {
        let t = ((time_sec - inst.start_time) / dur).clamp(0.0, 1.0);
        color[3] = start_a + (end_a - start_a) * t;
    }

    color[0] *= depth_fade;
    color[1] *= depth_fade;
    color[2] *= depth_fade;

    unsafe {
        glBlendFunc(inst.spec.blend_src, inst.spec.blend_dst);
        if inst.spec.no_depth_test && !inst.is_sky {
            glDisable(GL_DEPTH_TEST);
        }
        glColor4f(
            color[0].clamp(0.0, 1.0),
            color[1].clamp(0.0, 1.0),
            color[2].clamp(0.0, 1.0),
            color[3].clamp(0.0, 1.0),
        );
        glEnable(GL_TEXTURE_2D);

        for (orient_idx, orient) in inst.spec.orients.iter().enumerate() {
            let tex_id = if inst.spec.is_anim
                && inst.frames.len() > 1
                && inst.spec.frame_seconds > 0.0
            {
                // UpdateTextureLayerAnimatedFrame (0x200407c0): ftol((global_time - start_time) / frame_time) + offset.
                let mut raw = ((f64::from(time_sec) - f64::from(inst.start_time))
                    / f64::from(inst.spec.frame_seconds))
                    .trunc() as isize
                    + (orient_idx as isize * 2);
                if raw < 0 {
                    raw = 0;
                }
                if inst.spec.loop_anim {
                    inst.frames[(raw as usize) % inst.frames.len()]
                } else if (raw as usize) < inst.frames.len() {
                    inst.frames[raw as usize]
                } else {
                    continue;
                }
            } else {
                inst.frames[0]
            };
            if tex_id == 0 {
                continue;
            }
            let center = [
                base_pos[0] + orient.offset[0],
                base_pos[1] + orient.offset[1],
                base_pos[2] + orient.offset[2],
            ];
            let dx = center[0] - cam_pos[0];
            let dy = center[1] - cam_pos[1];
            let dz = center[2] - cam_pos[2];
            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
            let (w, h) = if inst.spec.width < 0.0 {
                (dist * (-inst.spec.width) * 0.1, dist * (-inst.spec.height) * 0.1)
            } else if inst.spec.width > 0.0 {
                (inst.spec.width, inst.spec.height)
            } else {
                (10.0, 10.0)
            };
            glBindTexture(GL_TEXTURE_2D, tex_id);
            if inst.spec.is_beam && let Some(end) = inst.end_origin {
                glBegin(GL_QUADS);
                let d = [end[0] - center[0], end[1] - center[1], end[2] - center[2]];
                let d_len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                let dir = if d_len > 1e-6 { [d[0] / d_len, d[1] / d_len, d[2] / d_len] } else { [0.0; 3] };
                let raw_perp = [
                    dir[1] * up[2] - dir[2] * up[1],
                    dir[2] * up[0] - dir[0] * up[2],
                    dir[0] * up[1] - dir[1] * up[0],
                ];
                let plen = (raw_perp[0] * raw_perp[0] + raw_perp[1] * raw_perp[1] + raw_perp[2] * raw_perp[2]).sqrt();
                let perp = if plen > 1e-4 {
                    [raw_perp[0] / plen, raw_perp[1] / plen, raw_perp[2] / plen]
                } else {
                    right
                };
                // `gfx/pulser_ray_side` is a horizontal beam stripe (u along beam length, v across width).
                glTexCoord2f(0.0, 0.0);
                glVertex3f(center[0] + perp[0] * w, center[1] + perp[1] * w, center[2] + perp[2] * w);
                glTexCoord2f(0.0, 1.0);
                glVertex3f(center[0] - perp[0] * w, center[1] - perp[1] * w, center[2] - perp[2] * w);
                glTexCoord2f(1.0, 1.0);
                glVertex3f(end[0] - perp[0] * h, end[1] - perp[1] * h, end[2] - perp[2] * h);
                glTexCoord2f(1.0, 0.0);
                glVertex3f(end[0] + perp[0] * h, end[1] + perp[1] * h, end[2] + perp[2] * h);
                glEnd();
            } else {
                // EmitSpriteQuadVertices (0x2002f950): billboard lateral_axis is left (-cam_right).
                let ax_r = if orient.billboard {
                    [-right[0], -right[1], -right[2]]
                } else {
                    orient.right
                };
                let ax_u = if orient.billboard { up } else { orient.up };
                let rx = [ax_r[0] * w, ax_r[1] * w, ax_r[2] * w];
                let uy = [ax_u[0] * h, ax_u[1] * h, ax_u[2] * h];
                let corners = [
                    (
                        [center[0] + rx[0] + uy[0], center[1] + rx[1] + uy[1], center[2] + rx[2] + uy[2]],
                        (0.0, 0.0),
                    ),
                    (
                        [center[0] - rx[0] + uy[0], center[1] - rx[1] + uy[1], center[2] - rx[2] + uy[2]],
                        (1.0, 0.0),
                    ),
                    (
                        [center[0] - rx[0] - uy[0], center[1] - rx[1] - uy[1], center[2] - rx[2] - uy[2]],
                        (1.0, 1.0),
                    ),
                    (
                        [center[0] + rx[0] - uy[0], center[1] + rx[1] - uy[1], center[2] + rx[2] - uy[2]],
                        (0.0, 1.0),
                    ),
                ];
                // g_anPoly_blend_quad_indices (0x200a0530): [3, 0, 2, 2, 0, 1].
                glBegin(GL_TRIANGLES);
                for idx in [3, 0, 2, 2, 0, 1] {
                    let (v, (u, vt)) = corners[idx];
                    glTexCoord2f(u, vt);
                    glVertex3f(v[0], v[1], v[2]);
                }
                glEnd();
            }
        }

        if inst.spec.no_depth_test && !inst.is_sky {
            glEnable(GL_DEPTH_TEST);
        }
    }
}

#[cfg(feature = "frontend")]
#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct TreeMesh {
    pub(in crate::frontend::map_view) origin: [f32; 3],
    pub(in crate::frontend::map_view) bark_tex: u32,
    pub(in crate::frontend::map_view) leaf_tex: u32,
    pub(in crate::frontend::map_view) bark_tris: Vec<([f32; 3], [f32; 2])>,
    pub(in crate::frontend::map_view) leaf_tris: Vec<([f32; 3], [f32; 2])>,
    pub(in crate::frontend::map_view) attached_lift: Option<usize>,
    pub(in crate::frontend::map_view) attached_rotator: Option<usize>,
}

#[cfg(feature = "frontend")]
pub(in crate::frontend::map_view) fn build_procedural_tree(
    origin: [f32; 3],
    spec: &TreeSpec,
    bark_tex: u32,
    leaf_tex: u32,
    mut seed: u32,
) -> TreeMesh {
    let mut next_f = || -> f32 { (lcg_next(&mut seed) >> 8) as f32 / ((1u32 << 24) as f32) };
    let sample = |range: [f32; 2], r: f32| range[0] + (range[1] - range[0]) * r;

    let tree_scale = sample(spec.scale, next_f()).max(4.0);
    let branch_size = sample(spec.branch_size, next_f()).clamp(0.02, 0.45);
    let spread = sample(spec.spread, next_f()).clamp(0.05, 1.5);
    let twist_step = sample(spec.twist, next_f());
    let balance = sample(spec.balance, next_f());
    let fullness = sample(spec.fullness, next_f()).clamp(0.05, 0.95);
    let min_depth = sample(spec.depth, next_f()).clamp(0.02, 0.6);
    let character = sample(spec.character, next_f()).max(0.25);
    let leaf_size = (sample(spec.leaf_size, next_f()) * (character * 0.25).max(0.5)).max(0.5);
    let max_depth = (sample(spec.tree_depth, next_f()).round() as usize).clamp(2, 8);

    const SIDES: usize = 6;
    let mut bark_tris = Vec::new();
    let mut leaf_tris = Vec::new();

    type Mat4 = [f32; 16];
    pub(in crate::frontend::map_view) fn mat_mul(a: &Mat4, b: &Mat4) -> Mat4 {
        let mut out = [0.0f32; 16];
        for col in 0..4 {
            for row in 0..4 {
                let mut sum = 0.0;
                for k in 0..4 {
                    sum += a[k * 4 + row] * b[col * 4 + k];
                }
                out[col * 4 + row] = sum;
            }
        }
        out
    }
    pub(in crate::frontend::map_view) fn xform_pt(m: &Mat4, p: [f32; 3], origin: [f32; 3], s: f32) -> [f32; 3] {
        [
            origin[0] + (m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12]) * s,
            origin[1] + (m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13]) * s,
            origin[2] + (m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14]) * s,
        ]
    }
    pub(in crate::frontend::map_view) fn rot_axis_scale(ax: [f32; 2], angle_deg: f32, sc: f32) -> Mat4 {
        let len = (ax[0] * ax[0] + ax[1] * ax[1]).sqrt();
        let (ux, uy) = if len > 1e-6 { (ax[0] / len, ax[1] / len) } else { (1.0, 0.0) };
        let half = angle_deg.to_radians() * 0.5;
        let (sh, ch) = half.sin_cos();
        let qx = ux * sh;
        let qy = uy * sh;
        let qw = ch;
        let xx = qx * qx;
        let yy = qy * qy;
        let xy = qx * qy;
        let xw = qx * qw;
        let yw = qy * qw;
        let r = [
            1.0 - 2.0 * yy, 2.0 * xy, -2.0 * yw, 0.0,
            2.0 * xy, 1.0 - 2.0 * xx, 2.0 * xw, 0.0,
            2.0 * yw, -2.0 * xw, 1.0 - 2.0 * (xx + yy), 0.0,
            0.0, 0.0, 0.0, 1.0,
        ];
        let s = [
            sc, 0.0, 0.0, 0.0,
            0.0, sc, 0.0, 0.0,
            0.0, 0.0, sc, 0.0,
            0.0, 0.0, 0.0, 1.0,
        ];
        mat_mul(&r, &s)
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::frontend::map_view) fn emit_ring_quads(
        r0: &[[f32; 3]],
        r1: &[[f32; 3]],
        v0: f32,
        v1: f32,
        bark_tris: &mut Vec<([f32; 3], [f32; 2])>,
    ) {
        for s in 0..SIDES {
            let ns = (s + 1) % SIDES;
            let u0 = s as f32 / SIDES as f32;
            let u1 = (s + 1) as f32 / SIDES as f32;
            bark_tris.push((r0[s], [u0, v0]));
            bark_tris.push((r0[ns], [u1, v0]));
            bark_tris.push((r1[ns], [u1, v1]));
            bark_tris.push((r0[s], [u0, v0]));
            bark_tris.push((r1[ns], [u1, v1]));
            bark_tris.push((r1[s], [u0, v1]));
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::frontend::map_view) fn emit_tip_leaves(
        m: &Mat4,
        origin: [f32; 3],
        tree_scale: f32,
        leaf_size: f32,
        leaf_tris: &mut Vec<([f32; 3], [f32; 2])>,
    ) {
        let p0 = xform_pt(m, [-leaf_size, 0.0, 0.0], origin, tree_scale);
        let p1 = xform_pt(m, [leaf_size, 0.0, 0.0], origin, tree_scale);
        let p2 = xform_pt(m, [leaf_size, 0.0, 2.0 * leaf_size], origin, tree_scale);
        let p3 = xform_pt(m, [-leaf_size, 0.0, 2.0 * leaf_size], origin, tree_scale);
        leaf_tris.push((p0, [0.0, 1.0]));
        leaf_tris.push((p1, [1.0, 1.0]));
        leaf_tris.push((p2, [1.0, 0.0]));
        leaf_tris.push((p0, [0.0, 1.0]));
        leaf_tris.push((p2, [1.0, 0.0]));
        leaf_tris.push((p3, [0.0, 0.0]));

        let q0 = xform_pt(m, [0.0, -leaf_size, 0.0], origin, tree_scale);
        let q1 = xform_pt(m, [0.0, leaf_size, 0.0], origin, tree_scale);
        let q2 = xform_pt(m, [0.0, leaf_size, 2.0 * leaf_size], origin, tree_scale);
        let q3 = xform_pt(m, [0.0, -leaf_size, 2.0 * leaf_size], origin, tree_scale);
        leaf_tris.push((q0, [0.0, 1.0]));
        leaf_tris.push((q1, [1.0, 1.0]));
        leaf_tris.push((q2, [1.0, 0.0]));
        leaf_tris.push((q0, [0.0, 1.0]));
        leaf_tris.push((q2, [1.0, 0.0]));
        leaf_tris.push((q3, [0.0, 0.0]));
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::frontend::map_view) fn build_branch(
        m: &Mat4,
        origin: [f32; 3],
        tree_scale: f32,
        branch_size: f32,
        spread: f32,
        twist_step: f32,
        balance: f32,
        fullness: f32,
        min_depth: f32,
        leaf_size: f32,
        max_depth: usize,
        tex_v: f32,
        twist_acc: f32,
        cur_scale: f32,
        level: usize,
        bark_tris: &mut Vec<([f32; 3], [f32; 2])>,
        leaf_tris: &mut Vec<([f32; 3], [f32; 2])>,
        rng: &mut dyn FnMut() -> f32,
    ) -> Vec<[f32; 3]> {
        let next_twist = twist_acc + twist_step;
        let s0 = ((1.0 - fullness).sqrt() + (rng() * 0.3 - 0.1) * balance).clamp(0.0, 1.0);
        let s1 = (fullness.sqrt() + (rng() * 0.3 - 0.1) * balance).clamp(0.0, 1.0);
        let top_scale = s0.max(s1);

        let mut base_ring = Vec::with_capacity(SIDES);
        let mut top_ring = Vec::with_capacity(SIDES);
        for s in 0..SIDES {
            let a = (s as f32) * std::f32::consts::TAU / (SIDES as f32);
            let (sa, ca) = a.sin_cos();
            base_ring.push(xform_pt(m, [ca * branch_size, sa * branch_size, branch_size], origin, tree_scale));
            top_ring.push(xform_pt(
                m,
                [ca * top_scale * branch_size, sa * top_scale * branch_size, 1.0 - branch_size],
                origin,
                tree_scale,
            ));
        }
        let v_mid = tex_v + (1.0 - 2.0 * branch_size);
        let v_next = v_mid + 2.0 * branch_size;
        emit_ring_quads(&base_ring, &top_ring, tex_v, v_mid, bark_tris);

        let translate_z: Mat4 = [
            1.0, 0.0, 0.0, 0.0,
            0.0, 1.0, 0.0, 0.0,
            0.0, 0.0, 1.0, 0.0,
            0.0, 0.0, 1.0, 1.0,
        ];
        let m_tip = mat_mul(m, &translate_z);
        let (ts, tc) = next_twist.to_radians().sin_cos();
        let next_level = level + 1;

        for (child_s, ang_deg) in [
            (s0, spread * fullness * 90.0),
            (s1, spread * (1.0 - fullness) * -90.0),
        ] {
            let child_m = mat_mul(&m_tip, &rot_axis_scale([tc, ts], ang_deg, child_s));
            if next_level >= max_depth || child_s * cur_scale < min_depth {
                emit_tip_leaves(&child_m, origin, tree_scale, leaf_size, leaf_tris);
            } else {
                let child_base = build_branch(
                    &child_m,
                    origin,
                    tree_scale,
                    branch_size,
                    spread,
                    twist_step,
                    balance,
                    fullness,
                    min_depth,
                    leaf_size,
                    max_depth,
                    v_next,
                    next_twist,
                    child_s * cur_scale,
                    next_level,
                    bark_tris,
                    leaf_tris,
                    rng,
                );
                emit_ring_quads(&top_ring, &child_base, v_mid, v_next, bark_tris);
            }
        }
        base_ring
    }

    let ident: Mat4 = [
        1.0, 0.0, 0.0, 0.0,
        0.0, 1.0, 0.0, 0.0,
        0.0, 0.0, 1.0, 0.0,
        0.0, 0.0, 0.0, 1.0,
    ];
    let root_base = build_branch(
        &ident,
        origin,
        tree_scale,
        branch_size,
        spread,
        twist_step,
        balance,
        fullness,
        min_depth,
        leaf_size,
        max_depth,
        0.0,
        0.0,
        1.0,
        0,
        &mut bark_tris,
        &mut leaf_tris,
        &mut next_f,
    );
    let mut flare_ring = Vec::with_capacity(SIDES);
    for s in 0..SIDES {
        let a = (s as f32) * std::f32::consts::TAU / (SIDES as f32);
        let (sa, ca) = a.sin_cos();
        flare_ring.push([
            origin[0] + ca * branch_size * 1.5 * tree_scale,
            origin[1] + sa * branch_size * 1.5 * tree_scale,
            origin[2],
        ]);
    }
    emit_ring_quads(&flare_ring, &root_base, -branch_size - 0.5, 0.0, &mut bark_tris);

    TreeMesh { origin, bark_tex, leaf_tex, bark_tris, leaf_tris, attached_lift: None, attached_rotator: None }
}

#[cfg(feature = "frontend")]
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::frontend::map_view) struct CoronaOcclusion {
    frame: u64,
    visible: bool,
    transition: f32,
}

#[cfg(feature = "frontend")]
impl CoronaOcclusion {
    // RendOGL 2002bc20 / 20076e10. A missed submission resets visibility.
    pub(in crate::frontend::map_view) fn alpha(&mut self, frame: u64, now: f32, visible: bool, speed: f32) -> f32 {
        if self.frame.wrapping_add(1) != frame || self.frame == 0 || now < self.transition {
            self.visible = false;
            self.transition = now - 2.0;
        }
        self.frame = frame;
        if visible != self.visible {
            self.visible = visible;
            self.transition = now - 0.001;
        }
        let elapsed = (now - self.transition) * speed.max(0.0);
        (if visible { elapsed } else { 1.0 - elapsed }).clamp(0.0, 1.0)
    }
}

#[cfg(feature = "frontend")]
#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct SurfaceFlare {
    pub(in crate::frontend::map_view) texture_id: u32,
    pub(in crate::frontend::map_view) center: [f32; 3],
    pub(in crate::frontend::map_view) normal: [f32; 3],
    pub(in crate::frontend::map_view) offset: f32,
    pub(in crate::frontend::map_view) emit_point: bool,
    pub(in crate::frontend::map_view) scale: f32,
    pub(in crate::frontend::map_view) color: [f32; 3],
    pub(in crate::frontend::map_view) light_style: Option<i32>,
    pub(in crate::frontend::map_view) breakable_light_style: Option<i32>,
    pub(in crate::frontend::map_view) no_break: bool,
    pub(in crate::frontend::map_view) fade_start_time: f32,
    pub(in crate::frontend::map_view) fade_end_time: f32,
    pub(in crate::frontend::map_view) occlusion: std::cell::Cell<CoronaOcclusion>,
    pub(in crate::frontend::map_view) attached_lift: Option<usize>,
    pub(in crate::frontend::map_view) attached_rotator: Option<usize>,
    pub(in crate::frontend::map_view) targetname: Option<String>,
    pub(in crate::frontend::map_view) enabled: bool,
}

#[cfg(feature = "frontend")]
#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct LightStyleState {
    pub(in crate::frontend::map_view) style_index: i32,
    pub(in crate::frontend::map_view) targetname: Option<String>,
    pub(in crate::frontend::map_view) on: bool,
}

#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct TargetSpeaker {
    pub(in crate::frontend::map_view) origin: [f32; 3],
    pub(in crate::frontend::map_view) noises: Vec<String>,
    pub(in crate::frontend::map_view) volume: f32,
    pub(in crate::frontend::map_view) attenuation: f32,
    pub(in crate::frontend::map_view) tradius: f32,
    pub(in crate::frontend::map_view) randomwait: f32,
    pub(in crate::frontend::map_view) spawnflags: u32,
    pub(in crate::frontend::map_view) next_play_time: f32,
    pub(in crate::frontend::map_view) last_index: Option<usize>,
    pub(in crate::frontend::map_view) rng: u32,
    pub(in crate::frontend::map_view) pvs_gated: bool,
    pub(in crate::frontend::map_view) targetname: Option<String>,
    pub(in crate::frontend::map_view) loop_active: bool,
}

#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct BreakableBrush {
    pub(in crate::frontend::map_view) model: usize,
    pub(in crate::frontend::map_view) first_node: i32,
    pub(in crate::frontend::map_view) origin: [f32; 3],
    pub(in crate::frontend::map_view) bounds_min: [f32; 3],
    pub(in crate::frontend::map_view) bounds_max: [f32; 3],
    pub(in crate::frontend::map_view) health: f32,
    pub(in crate::frontend::map_view) max_health: f32,
    pub(in crate::frontend::map_view) respawn_time: f32,
    pub(in crate::frontend::map_view) respawn_timer: f32,
    pub(in crate::frontend::map_view) debris_count: usize,
    pub(in crate::frontend::map_view) target: Option<String>,
    pub(in crate::frontend::map_view) sound_start: Option<String>,
    pub(in crate::frontend::map_view) broken: bool,
}

impl BreakableBrush {
    pub(in crate::frontend::map_view) fn local_point(&self, point: [f32; 3]) -> [f32; 3] {
        std::array::from_fn(|i| point[i] - self.origin[i])
    }

    pub(in crate::frontend::map_view) fn intersects(&self, min: [f32; 3], max: [f32; 3]) -> bool {
        !self.broken && (0..3).all(|i| max[i] >= self.bounds_min[i] && min[i] <= self.bounds_max[i])
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::frontend::map_view) enum DebrisKind {
    Debris {
        base: [f32; 3],
        start: f32,
        born: f32,
        end: f32,
        base_angles: [f32; 3],
        trail_time: f32,
        settled: bool,
        mark_pending: bool,
        replay_only: bool,
    },
    Cartridge {
        base: [f32; 3],
        start: f32,
        born: f32,
        end: f32,
        base_angles: [f32; 3],
        trail_time: f32,
        settled: bool,
        sound_pending: bool,
        advance_rng_on_bounce: bool,
    },
    Gib(usize),
    RobotGib(usize),
}

#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct DebrisFragment {
    pub(in crate::frontend::map_view) kind: DebrisKind,
    pub(in crate::frontend::map_view) pos: [f32; 3],
    pub(in crate::frontend::map_view) vel: [f32; 3],
    pub(in crate::frontend::map_view) angles: [f32; 3],
    pub(in crate::frontend::map_view) avel: [f32; 3],
    pub(in crate::frontend::map_view) ttl: f32,
    pub(in crate::frontend::map_view) trail_accum: f32,
    pub(in crate::frontend::map_view) bounced_once: bool,
    pub(in crate::frontend::map_view) restitution: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::frontend::map_view) enum SmokePuffKind {
    SmokeGrey,    // media 1: smokeGrey0_sp..7_sp (rockets, grenades, brass)
    DebrisTrail,  // media 0x22: smtrail1_sp..8_sp (explosion/breakable debris)
    Bubble,       // media 0x27: waterBubble0
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ReplaySmokeSprite {
    pub(crate) is_debris: bool, // false = media 1 (smokeGrey), true = media 0x22 (smtrail)
    pub(crate) variant: usize,  // 0..7
    pub(crate) pos: [f32; 3],
    pub(crate) radius: f32,
    pub(crate) angle_deg: f32,
    pub(crate) rgba: [u8; 4],
}

#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct SmokeTrailPuff {
    pub(in crate::frontend::map_view) pos: [f32; 3],
    pub(in crate::frontend::map_view) radius: f32,
    pub(in crate::frontend::map_view) grow_per_frame: f32,
    pub(in crate::frontend::map_view) angle_deg: f32,
    pub(in crate::frontend::map_view) start_time: f32,
    pub(in crate::frontend::map_view) end_time: f32,
    pub(in crate::frontend::map_view) inv_duration: f32,
    pub(in crate::frontend::map_view) alpha: f32,
    pub(in crate::frontend::map_view) kind: SmokePuffKind,
    pub(in crate::frontend::map_view) last_step_time: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldEffectKind {
    TeleOut,
    PlayerSpawn,
    ShockWave,
    PulserRibbon,
    BloodTrail,
    OilTrail,
}
