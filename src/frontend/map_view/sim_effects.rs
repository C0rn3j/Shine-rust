//! Particle sprays, smoke/water bubbles, casings, corpses, gibs, blood, and surface marks.

use super::types::*;
use super::*;

#[path = "sonic_visuals.rs"]
mod sonic_visuals;
pub(super) use sonic_visuals::RING;

fn mark_visibility_point(poly: &[[f32; 3]], normal: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| poly.iter().map(|p| p[i]).sum::<f32>() / poly.len() as f32 + normal[i])
}

fn expired_mark_groups(groups: impl DoubleEndedIterator<Item = usize> + ExactSizeIterator, mut used: usize) -> usize {
    for (index, count) in groups.enumerate().rev() {
        used += count;
        if used > 200 { return index + 1; }
    }
    0
}

#[test]
fn mark_fragments_use_exposed_centres_and_evict_whole_groups() {
    let wall = [[4., 1., 1.], [4., 7., 1.], [4., 1., 7.]];
    assert_eq!(mark_visibility_point(&wall, [-1., 0., 0.]), [3., 3., 3.]);
    assert_eq!(expired_mark_groups([3, 5, 190].into_iter(), 2), 0);
    assert_eq!(expired_mark_groups([3, 5, 190].into_iter(), 3), 1);
    assert_eq!(expired_mark_groups([3, 5, 190].into_iter(), 6), 2);
}

// VectorConstructPerpendicular (0x101492b0) projects the least aligned
// coordinate axis onto the plane. ClientProjectSurfaceMark (0x1000ad30)
// rotates that vector for V, then derives U from normal × V.
fn mark_axes(n: [f32; 3], degrees: f32) -> ([f32; 3], [f32; 3]) {
    mark_axes_from_rotation(n, super::render_surfaces::axis_sin_cos(degrees))
}

fn mark_axes_from_rotation(n: [f32; 3], (s, c): (f32, f32)) -> ([f32; 3], [f32; 3]) {
    let mut axis = 0;
    for i in 1..3 {
        if n[i].abs() < n[axis].abs() { axis = i; }
    }
    let mut perpendicular = n.map(|v| -v * n[axis]);
    perpendicular[axis] += 1.0;
    let tangent = normalize3_or(perpendicular, [1.0, 0.0, 0.0]);
    let bitangent = cross3(n, tangent);
    let (sf, cf) = (f64::from(s), f64::from(c));
    let v: [f32; 3] = std::array::from_fn(|i| {
        (f64::from(tangent[i]) * cf + f64::from(bitangent[i]) * sf) as f32
    });
    let u = [
        (f64::from(n[1]) * f64::from(v[2]) - f64::from(n[2]) * f64::from(v[1])) as f32,
        (f64::from(n[2]) * f64::from(v[0]) - f64::from(n[0]) * f64::from(v[2])) as f32,
        (f64::from(n[0]) * f64::from(v[1]) - f64::from(n[1]) * f64::from(v[0])) as f32,
    ];
    (u, v)
}

fn mark_clip_planes(
    origin: [f32; 3],
    n: [f32; 3],
    radius: f32,
    right: [f32; 3],
    up: [f32; 3],
) -> [([f32; 3], f32); 6] {
    let mut quad = [[0.0f32; 3]; 4];
    let r = f64::from(radius);
    for i in 0..3 {
        let o = f64::from(origin[i]);
        let u = f64::from(right[i]);
        let v = f64::from(up[i]);
        let ru = r * u;
        let f15 = f64::from((o - ru) as f32);
        let f18 = f64::from((r * v) as f32);
        quad[0][i] = (f15 - f18) as f32;
        quad[1][i] = ((ru + o) - f18) as f32;
        quad[2][i] = ((u + v) * r + o) as f32;
        quad[3][i] = (f18 + f15) as f32;
    }
    let proj_dir = n.map(|v| v * -20.0);
    let side_plane = |a: [f32; 3], b: [f32; 3]| -> ([f32; 3], f32) {
        let e: [f64; 3] = std::array::from_fn(|k| f64::from(b[k]) - f64::from(a[k]));
        let neg_p: [f64; 3] = std::array::from_fn(|k| {
            let ak = f64::from(a[k]);
            ak - (ak + f64::from(proj_dir[k]))
        });
        let raw = [
            (e[1] * neg_p[2] - e[2] * neg_p[1]) as f32,
            (e[2] * neg_p[0] - e[0] * neg_p[2]) as f32,
            (e[0] * neg_p[1] - e[1] * neg_p[0]) as f32,
        ];
        // ProjectClippedDecalOntoWorld (10128f9c..10128fc9) keeps both
        // the length and reciprocal on x87 until storing each component.
        let len = (f64::from(raw[0]).powi(2) + f64::from(raw[1]).powi(2) + f64::from(raw[2]).powi(2))
            .sqrt();
        let pn = if len != 0.0 {
            let inv = 1.0 / len;
            raw.map(|x| (f64::from(x) * inv) as f32)
        } else {
            raw
        };
        let pd = (f64::from(pn[0]) * f64::from(a[0])
            + f64::from(pn[1]) * f64::from(a[1])
            + f64::from(pn[2]) * f64::from(a[2])) as f32;
        (pn, pd)
    };
    let nn = [-n[0], -n[1], -n[2]];
    [
        side_plane(quad[0], quad[1]),
        side_plane(quad[1], quad[2]),
        side_plane(quad[2], quad[3]),
        side_plane(quad[3], quad[0]),
        (n, dot3(n, quad[0]) - 32.0),
        (nn, dot3(nn, quad[0]) - 20.0),
    ]
}

fn clip_mark_poly_x87(poly: Vec<[f32; 3]>, pn: [f32; 3], pd: f32) -> Vec<[f32; 3]> {
    let mut out = Vec::new();
    let count = poly.len();
    if count < 3 { return out; }
    let dists: Vec<f32> = poly
        .iter()
        .map(|p| {
            (f64::from(p[0]) * f64::from(pn[0])
                + f64::from(p[1]) * f64::from(pn[1])
                + f64::from(p[2]) * f64::from(pn[2])
                - f64::from(pd)) as f32
        })
        .collect();
    for i in 0..count {
        let j = (i + 1) % count;
        let a = poly[i];
        let b = poly[j];
        let da = dists[i];
        let db = dists[j];
        if da >= 0.0 {
            out.push(a);
        }
        if (da >= 0.0) != (db >= 0.0) {
            let denom = f64::from(da) - f64::from(db);
            let t = if denom == 0.0 { 0.0 } else { f64::from(da) / denom };
            out.push(std::array::from_fn(|k| {
                ((f64::from(b[k]) - f64::from(a[k])) * t + f64::from(a[k])) as f32
            }));
        }
    }
    out
}

#[test]
fn rocket_burn_mark_keeps_plane_normalization_wide() {
    // Projectiles05: rounding the reciprocal early shifts the second plane by one ULP.
    let normal = [0., -1., 0.];
    let (u, v) = mark_axes(normal, 119.974365);
    let planes = mark_clip_planes([-1232., 2803.9875, 96.], normal, 50., u, v);
    assert_eq!(planes[1].0.map(f32::to_bits), [0x3f5d_c27b, 0, 0x3eff_cd44]);
}

#[test]
fn pulser_mark_keeps_radians_wide_until_sine() {
    // Projectiles09, frame 18: the mark's V axis follows the rotated X axis.
    let (_, v) = mark_axes([0., 0., 1.], 182.51045);
    assert_eq!(v[1].to_bits(), 0xbd33_6959);
}

#[test]
fn zero_angle_mark_uses_first_perpendicular_axis_for_v() {
    let x = [1.0, 0.0, 0.0];
    assert_eq!(mark_axes([0.0, -1.0, 0.0], 0.0), ([0.0, 0.0, 1.0], x));
    assert_eq!(mark_axes([0.0, 0.0, 1.0], 0.0), ([0.0, 1.0, 0.0], x));
}

#[test]
fn mark_clip_planes_and_x87_clip_produce_consistent_quad_winding() {
    let origin = [2850.0, 2210.0, 0.0];
    let n = [0.0, 0.0, 1.0];
    let radius = 34.0;
    let (u, v) = mark_axes(n, 0.6_f32.to_degrees());
    let planes = mark_clip_planes(origin, n, radius, u, v);
    // Side planes should be unit length and parallel to Z=0; top/bottom planes face +/-n.
    for &(pn, _) in &planes[..4] {
        let len = (pn[0] * pn[0] + pn[1] * pn[1] + pn[2] * pn[2]).sqrt();
        assert!((len - 1.0).abs() < 1e-5, "non-unit side normal {pn:?}");
        assert!(pn[2].abs() < 1e-5, "expected vertical side plane {pn:?}");
    }
    assert_eq!(planes[4].0, n);
    assert_eq!(planes[5].0, [-0.0, -0.0, -1.0]);
    let mut poly = vec![
        [2800.0, 2150.0, 0.0],
        [2900.0, 2150.0, 0.0],
        [2900.0, 2260.0, 0.0],
        [2800.0, 2260.0, 0.0],
    ];
    for (pn, pd) in planes {
        poly = clip_mark_poly_x87(poly, pn, pd);
    }
    assert_eq!(poly.len(), 4);
    for p in &poly {
        assert_eq!(p[2], 0.0);
        assert!(p[0] > 2800.0 && p[0] < 2900.0);
        assert!(p[1] > 2150.0 && p[1] < 2260.0);
    }
}

impl LoadedMap {
    pub(crate) fn set_spray_replay_draws(&mut self, name: &[u8], draws: u32) {
        for spray in self.particle_sprays.get_mut() {
            if spray.client_effect.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(name)) {
                spray.replay_draws = Some(draws);
            }
        }
    }
    pub(crate) fn set_spray_replay_seed(&mut self, name: &[u8], seed: u32) {
        for spray in self.particle_sprays.get_mut() {
            if spray.client_effect.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(name)) {
                spray.replay_seed = Some(seed);
            }
        }
    }
    /// SpawnMiscEffectorEntity (1011e360) links client_effect as type 9.
    /// During playback the server's visible objects supply the instances.
    pub(crate) fn prepare_demo_sprays(&mut self) {
        let rng = self.spray_rng.get_mut();
        // Account for the shared CRT stream in a fresh deterministic run.
        // 2006f5f0 initializes 256 noise floats and permutation bytes;
        // 200037b0 then fills the shared procedural random byte table.
        for _ in 0..256 {
            rng.next_value();
            rng.next_value();
        }
        for _ in 0..512 { rng.next_value(); }
        // 1001daa4: the reference installation takes the track-selection
        // branch on context load. This only models its effect on rand().
        rng.next_value();
        // 10055dd7: choosing the intermission view consumes one draw even
        // if there is only one possible starting position.
        if self.has_intermission_candidates { rng.next_value(); }
        self.particle_sprays.get_mut().retain_mut(|spray| {
            let Some(name) = spray.client_effect.take() else { return true };
            self.demo_spray_templates.entry(name)
                .or_insert_with(|| (spray.config.clone(), spray.texture_id));
            false
        });
    }

    pub(crate) fn update_demo_sprays<'a>(&self, objects: impl Iterator<Item = (u16, u8, u8, &'a [u8], [f32; 3], f32)>) {
        if self.demo_spray_templates.is_empty() { return; }
        let mut sprays = self.particle_sprays.borrow_mut();
        for spray in sprays.iter_mut().filter(|s| s.demo_object.is_some()) {
            spray.enabled = false;
        }
        for (number, spawn, index, name, origin, yaw) in objects {
            if !origin.iter().all(|v| v.is_finite()) || !yaw.is_finite() { continue; }
            let key = Some((number, spawn, index));
            // The renderer reuses an effector's pool at the next submission,
            // even if it is now attached to a different snapshot entity.
            if let Some(spray) = sprays.iter_mut().find(|s| !s.enabled &&
                s.demo_object.is_some_and(|(id, generation, effect)| effect == index &&
                    (id != number || generation == spawn))) {
                spray.demo_object = key;
                spray.enabled = true;
                spray.emitter_origin = origin;
                spray.entity_yaw_deg = yaw;
            } else if let Some((cfg, texture)) = self.demo_spray_templates.get(&name.to_ascii_lowercase()) {
                sprays.retain(|s| s.enabled || s.demo_object.is_none_or(|(id, _, _)| id != number));
                if sprays.len() >= 512 { continue; }
                let mut spray = ParticleSprayInstance::new(origin, yaw, cfg.clone());
                spray.demo_object = key;
                spray.texture_id = *texture;
                sprays.push(spray);
            }
        }
        // A PVS exit suspends the emitter; a new generation replaces it.
        sprays.sort_by_key(|s| if s.player_spawn || s.follows_demo_player {
            0
        } else {
            s.demo_object.map_or(u16::MAX, |(number, _, _)| number)
        });
    }

    #[cfg(test)]
    pub(crate) fn player_burst_count(&self) -> usize {
        self.particle_sprays.borrow().iter().filter(|s| s.player_spawn).count()
    }

    pub(crate) fn demo_shadow_roll(&self, feet: [f32; 3], eye: [f32; 3]) {
        // ClientProjectObjectShadowMark (1000f5d0) draws a variant only
        // on contact. Native gameplay lifts can be absent in a recording.
        let end = [eye[0], eye[1], eye[2] - 183.];
        let hit = self.collision.trace_world_brushes(feet, end, [-15., -15., 0.], [15., 15., 2.], self.first_node, 0x103);
        if hit.is_ok_and(|hit| hit.fraction < 1.) { self.advance_effect_rng(1); }
    }

    pub(crate) fn effect_rolls<const N: usize>(&self) -> [u32; N] {
        let mut rng = self.spray_rng.borrow_mut();
        std::array::from_fn(|_| rng.next_value())
    }

    pub(crate) fn advance_effect_rng(&self, count: usize) {
        let mut rng = self.spray_rng.borrow_mut();
        for _ in 0..count { rng.next_value(); }
    }

    pub(crate) fn demo_local_burst(&self, origin: [f32; 3], kind: WorldEffectKind) {
        let count = self.particle_sprays.borrow().len();
        self.spawn_world_effect(kind, origin, None, self.last_flare_time.get());
        if let Some(spray) = self.particle_sprays.borrow_mut().get_mut(count) {
            spray.follows_demo_player = true;
        }
    }

    pub(crate) fn move_demo_burst(&self, feet: [f32; 3]) {
        for spray in self.particle_sprays.borrow_mut().iter_mut().filter(|s| s.follows_demo_player) {
            spray.emitter_origin = feet;
        }
    }

    pub fn spawn_player_burst(&self, feet: [f32; 3]) {
        self.spawn_world_effect(WorldEffectKind::PlayerSpawn, feet, None, self.last_flare_time.get());
    }

    pub(crate) fn replay_spawn_spray(&mut self, origin: [f32; 3], draws: u32, initial: bool) {
        if initial {
            self.spawn_player_burst(origin);
        }
        if let Some(spray) = self.particle_sprays.get_mut().iter_mut().find(|s| s.player_spawn) {
            spray.emitter_origin = origin;
            spray.replay_draws = Some(draws);
        }
    }

    /// Spawn `ParticleSpray` detonation bursts (`partExplRocketSpark0` / `partExplGren*`).
    /// Neither `SNAP_EVENT_ROCKET_MARK` nor `SNAP_EVENT_GRENADE_MARK` sets `dwEffects = 0x100`
    /// (`0x10008e40`), and all four sprays are one-shot bursts (`Life = -1`, `TotalParticles = Emits`).
    pub fn spawn_explosion_sprays(&self, pos: [f32; 3], _normal: [f32; 3], weapon_idx: usize, _time_sec: f32) {
        let list = match weapon_idx {
            5 => &self.impact_anims.rocket_sprays,
            3 => &self.impact_anims.grenade_sprays,
            _ => return,
        };
        if list.is_empty() {
            return;
        }
        let mut sprays = self.particle_sprays.borrow_mut();
        // ClientSpawnEffectObject (0x1000a280) leaves angles zero when
        // neither the reflection nor the normal-alignment bit is set.
        let names: &[&[u8]] = if weapon_idx == 5 {
            &[b"partExplRocketSpark0"]
        } else {
            &[b"partExplGrenFire0", b"partExplGrenSmoke0", b"partExplGrenSpark0"]
        };
        for ((cfg, tex_id), name) in list.iter().zip(names) {
            let mut inst = ParticleSprayInstance::new(pos, 0., cfg.clone());
            inst.client_effect = Some(name.to_vec());
            inst.texture_id = *tex_id;
            inst.max_total_emits = Some(cfg.total_particles);
            sprays.push(inst);
        }
    }

    /// Spawn ricochet spark spray (`PartGrey0..2.ses`, media ID 3) along the reflected bullet vector,
    /// matching `ClientSpawnEffectsAndContentsTrail` (`0x10017ca0`) + `ClientSpawnEffectObject` (`0x1000a280`, `flags = 0x10`).
    pub(crate) fn bullet_impact(&self, incident: [f32; 3], hit: [f32; 3], normal: [f32; 3],
        time: f32, marks: bool, sparks: bool) -> ([f32; 3], u32) {
        // ClientDispatchSnapshotEvent and ClientSpawnEffectsAndContentsTrail:
        // rotate the decal on the surface; lift both effects off the plane.
        let [rotation, smoke, spark, _mark] = self.effect_rolls();
        let n = normalize3_or(normal, [0., 0., 1.]);
        let origin = std::array::from_fn(|i| hit[i] + n[i] * 0.2);
        if sparks && self.particle_sprays.borrow().len() < 512 {
            self.spawn_bullet_spark_variant(incident, origin, n, spark);
        }
        if marks {
            self.project_resolved_mark(hit, n, 8., SurfaceMarkKind::Bullet, [1.; 4],
                time, self.impact_anims.mark_bullet, rotation as f32 * 0.010986663);
        }
        (origin, smoke)
    }

    fn spawn_bullet_spark_variant(&self, incident_dir: [f32; 3], origin: [f32; 3], n: [f32; 3], seed: u32) {
        if self.impact_anims.bullet_sparks.is_empty() {
            return;
        }
        let d = normalize3_or(incident_dir, [-n[0], -n[1], -n[2]]);
        // ClipVelocityVector(incident, normal, out, 2.0) = d - 2 * dot(d, n) * n
        let backoff = dot3(d, n) * 2.0;
        let refl = [d[0] - n[0] * backoff, d[1] - n[1] * backoff, d[2] - n[2] * backoff];
        let fwd = normalize3_or(refl, n);
        let ref_up = if fwd[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
        let right = normalize3_or(cross3(ref_up, fwd), [1.0, 0.0, 0.0]);
        let up = cross3(fwd, right);
        let (cfg, tex_id) = &self.impact_anims.bullet_sparks[(seed as usize) % self.impact_anims.bullet_sparks.len()];
        let yaw = fwd[1].atan2(fwd[0]).to_degrees();
        let mut inst = ParticleSprayInstance::new(origin, yaw, cfg.clone());
        inst.texture_id = *tex_id;
        inst.basis = Some([fwd, right, up]);
        self.particle_sprays.borrow_mut().push(inst);
    }

    /// Random base angle from `ClientCreateTimedMediaEffect` (`0x10007bb0`, `0x10007bf3..0x10007c1a`).
    pub(in crate::frontend::map_view) fn timed_media_random_angle_deg(rand_val: u32) -> f32 {
        let f = f64::from((rand_val & 0x7fff) as i32) * f64::from(3.051_851e-5_f32) - 0.5_f64;
        ((f + f) * 360.0_f64) as f32
    }

    pub(in crate::frontend::map_view) fn smoke_inv_duration(start_time: f32, lifetime: f32) -> (f32, f32) {
        let end_time = start_time + lifetime;
        let inv_duration = (1.0_f64 / f64::from(end_time - start_time)) as f32;
        (end_time, inv_duration)
    }

    /// Emit a `SmokeGrey0_sp..7_sp` (`media 1`) trail puff (`ClientSpawnProjectileSmokeTrail` `0x10007ce0`).
    pub fn spawn_smoke_puff(&self, pos: [f32; 3], radius: f32, start_time: f32, lifetime: f32) {
        let seed = pos[0].to_bits() ^ pos[1].to_bits() ^ pos[2].to_bits() ^ start_time.to_bits();
        let angle_deg = Self::timed_media_random_angle_deg(seed);
        let (end_time, inv_duration) = Self::smoke_inv_duration(start_time, lifetime);
        push_capped(&mut self.smoke_puffs.borrow_mut(), 256, SmokeTrailPuff {
            pos,
            radius,
            grow_per_frame: 1.0, // flags = 0x212: growth nibble 1
            angle_deg,
            start_time,
            end_time,
            inv_duration,
            alpha: 1.0, // ClientSpawnProjectileSmokeTrail (0x10007ce0): color = [1, 1, 1, 1]
            kind: SmokePuffKind::SmokeGrey,
            last_step_time: None,
        });
    }

    /// Emit an underwater `waterBubble0.ses` (`0x27`) trail puff (`ClientSpawnSpriteTrailAlongSegment` `0x10017a00`).
    pub fn spawn_bubble_puff(&self, pos: [f32; 3], start_time: f32) {
        let seed = pos[0].to_bits() ^ pos[1].to_bits() ^ pos[2].to_bits() ^ start_time.to_bits();
        let unit = ((seed & 0x7fff) as f32) * (1.0 / 32767.0);
        let lifetime = (unit + 0.2) * 1.2;
        let (end_time, inv_duration) = Self::smoke_inv_duration(start_time, lifetime);
        push_capped(&mut self.smoke_puffs.borrow_mut(), 256, SmokeTrailPuff {
            pos,
            radius: 3.0,
            grow_per_frame: 0.0, // flags = 0xa00: growth nibble 0
            angle_deg: 0.0,
            start_time,
            end_time,
            inv_duration,
            alpha: 0.85,
            kind: SmokePuffKind::Bubble,
            last_step_time: None,
        });
    }

    /// Spawn underwater `waterBubble0.ses` (`0x27`) bubbles along the submerged portion of a ray
    /// (`ClientSpawnEffectsAndContentsTrail` `0x10017ca0`, `ClientSpawnSpriteTrailAlongSegment` `0x10017a00`).
    pub fn spawn_bullet_water_bubbles(&self, start: [f32; 3], end: [f32; 3], start_time: f32) {
        self.spawn_water_bubbles_along_segment(start, end, 32.0, start_time);
    }

    /// Spawn underwater `waterBubble0.ses` (`0x27`) bubbles along the submerged portion of a segment
    /// with the given spacing (`ClientSpawnSpriteTrailAlongSegment` `0x10017a00`).
    pub fn spawn_water_bubbles_along_segment(
        &self,
        start: [f32; 3],
        end: [f32; 3],
        spacing: f32,
        start_time: f32,
    ) {
        let start_in = (self.point_contents(start) & CONTENTS_WATER) != 0;
        let end_in = (self.point_contents(end) & CONTENTS_WATER) != 0;
        if !start_in && !end_in {
            return;
        }
        let lerp3 = |a: [f32; 3], b: [f32; 3], t: f32| -> [f32; 3] {
            [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
        };
        let (seg_a, seg_b) = if start_in && end_in {
            (start, end)
        } else {
            // Binary search water surface boundary between submerged and dry endpoints.
            let mut in_p = if start_in { start } else { end };
            let mut out_p = if start_in { end } else { start };
            for _ in 0..16 {
                let mid = lerp3(in_p, out_p, 0.5);
                if (self.point_contents(mid) & CONTENTS_WATER) != 0 {
                    in_p = mid;
                } else {
                    out_p = mid;
                }
            }
            if start_in { (start, in_p) } else { (in_p, end) }
        };
        let dx = seg_b[0] - seg_a[0];
        let dy = seg_b[1] - seg_a[1];
        let dz = seg_b[2] - seg_a[2];
        let len = (dx * dx + dy * dy + dz * dz).sqrt();
        let spacing_i = (spacing as u32).max(1);
        if len < 1.0 || spacing <= 0.0 {
            return;
        }
        let mut seed = self.break_seed.get().wrapping_add(1);
        let start_off = ((lcg_next(&mut seed) >> 16) % spacing_i) as f32;
        self.break_seed.set(seed);
        let mut dist = start_off;
        while dist < len {
            let t = dist / len;
            self.spawn_bubble_puff(lerp3(seg_a, seg_b, t), start_time);
            dist += spacing;
        }
    }

    /// Eject a `Cartridge.smd` (`0x42`) shell casing for both live gameplay and demo playback,
    /// matching `ClientEjectBulletShellCasing` (`0x10016810`, weapons `0 | 1 | 4`)
    /// and `ClientEjectShotgunShellCasing` (`0x100163d0`, weapon `2`).
    /// Draws directly from `spray_rng` (11 draws for bullet, 8 for shotgun) and
    /// does not mutate `break_seed`.
    pub fn spawn_shell_casing(
        &self,
        owner_origin: [f32; 3],
        owner_angles: [f32; 3],
        now: f32,
        case_time: f32,
        is_shotgun: bool,
        advance_rng_on_bounce: bool,
    ) {
        if case_time <= 0.0 || !owner_origin.iter().chain(owner_angles.iter()).all(|v| v.is_finite()) {
            return;
        }
        let mut rng = self.spray_rng.borrow_mut();
        let unit = |v: u32| (v & 0x7fff) as f32 * 3.051851e-5;
        let signed = |v: u32| {
            let f = unit(v) - 0.5;
            f + f
        };
        let (fwd, right, up) = crate::frontend::map_view::render_surfaces::portal_angles_to_basis(owner_angles);
        let neg_right = right.map(|v| -v);
        let (pos, vel, start, end, base_angles, avel, restitution) = if is_shotgun {
            let fwd_spd = (signed(rng.next_value()) + 1.0) * 60.0;
            let lat_spd = signed(rng.next_value()) * 10.0 + 40.0;
            let up_spd = signed(rng.next_value()) * 50.0 + 100.0;
            let end = now + case_time * 3.0 + unit(rng.next_value()) * case_time;
            let pos = std::array::from_fn(|k| owner_origin[k] + fwd[k] * 8.0 + up[k] * 42.0);
            let water_scale = if (self.point_contents(pos) & CONTENTS_WATER) != 0 { 0.1 } else { 1.0 };
            let vel = std::array::from_fn(|k| {
                (fwd[k] * fwd_spd + neg_right[k] * lat_spd + up[k] * up_spd) * water_scale
            });
            let _media = rng.next_value();
            let base_angles = std::array::from_fn(|_| (rng.next_value() & 0x1f) as f32);
            (pos, vel, now, end, base_angles, [30.0, 5.0, 0.0], 0.6)
        } else {
            let lat_spd = signed(rng.next_value()) * 40.0 - 50.0;
            let up_spd = signed(rng.next_value()) * 50.0 + 100.0;
            let end = now + case_time + case_time * 0.25 * unit(rng.next_value());
            let start = now - (rng.next_value() & 0xf) as f32 * 0.001;
            let pos = std::array::from_fn(|k| {
                owner_origin[k] + fwd[k] * 8.0 + up[k] * 42.0 - neg_right[k] * 4.0
            });
            let water_scale = if (self.point_contents(pos) & CONTENTS_WATER) != 0 { 0.1 } else { 1.0 };
            let vel = std::array::from_fn(|k| (neg_right[k] * lat_spd + up[k] * up_spd) * water_scale);
            let _media = rng.next_value();
            let base_angles = std::array::from_fn(|_| (rng.next_value() & 0x1f) as f32);
            let avel = [
                signed(rng.next_value()) * 180.0 + 40.0,
                signed(rng.next_value()) * 180.0 + 20.0,
                signed(rng.next_value()) * 180.0 + 150.0,
            ];
            (pos, vel, start, end, base_angles, avel, 0.4 * water_scale)
        };
        drop(rng);
        let mut frags = self.debris_fragments.borrow_mut();
        push_capped(&mut frags, 128, DebrisFragment {
            kind: DebrisKind::Cartridge {
                base: pos,
                start,
                born: now,
                end,
                base_angles,
                trail_time: now,
                settled: false,
                sound_pending: true,
                advance_rng_on_bounce,
            },
            pos,
            vel,
            angles: base_angles,
            avel,
            ttl: (end - now).max(0.0),
            trail_accum: 0.0,
            bounced_once: false,
            restitution,
        });
    }

    /// Advance shell casings matching `ClientUpdateBouncingModelObject` (`0x10017480`),
    /// `ClientReflectObjectTrajectoryOnCollision` (`0x1000dad0`),
    /// `ClientPlayObjectCollisionSound` (`0x100173d0`), and
    /// `ClientUpdateTrajectoryTrailEffects` (`0x10007f60`).
    pub fn step_shell_casings(&self, now: f32, dt: f32, brass_trail: bool, smoke_trails: bool) {
        let mut frags = self.debris_fragments.borrow_mut();
        let mut i = 0;
        while i < frags.len() {
            let frag = &mut frags[i];
            let DebrisKind::Cartridge {
                base,
                start,
                born,
                end,
                base_angles,
                trail_time,
                settled,
                sound_pending,
                advance_rng_on_bounce,
            } = &mut frag.kind
            else {
                i += 1;
                continue;
            };
            if now >= *end {
                frags.swap_remove(i);
                continue;
            }
            if *settled {
                let rem = *end - now;
                if rem < 1.0 {
                    frag.pos[2] = base[2] - (1.0 - rem) * 16.0;
                }
                i += 1;
                continue;
            }
            let age = now - *start;
            let mut next = std::array::from_fn(|k| base[k] + age * frag.vel[k]);
            next[2] -= 0.5 * self.gravity * age * age;
            let hit = self.trace_world_box(frag.pos, next, [-2.0; 3], [2.0; 3]);
            if let Ok(hit) = hit && hit.fraction < 1.0 {
                if now - *born > 0.2 && *sound_pending {
                    *sound_pending = false;
                    let hit_pos = std::array::from_fn(|k| frag.pos[k] + (next[k] - frag.pos[k]) * hit.fraction);
                    self.pending_brass_sounds.borrow_mut().push(hit_pos);
                    if *advance_rng_on_bounce {
                        self.advance_effect_rng(1);
                    }
                }
                let step_dt = dt.max(0.0);
                let hit_t = (age - step_dt + hit.fraction * step_dt).max(0.0);
                let mut hit_vel = frag.vel;
                hit_vel[2] -= self.gravity * hit_t;
                let dot = dot3(hit_vel, hit.normal);
                let restitution = frag.restitution;
                for k in 0..3 {
                    base[k] = frag.pos[k] + (next[k] - frag.pos[k]) * hit.fraction;
                    frag.vel[k] = (hit_vel[k] - 2.0 * dot * hit.normal[k]) * restitution;
                }
                *start = now;
                if hit.all_solid || (hit.normal[2] > 0.0 && frag.vel[2] < 40.0) {
                    *settled = true;
                    *base = frag.pos;
                    frag.vel = [0.0; 3];
                }
            } else {
                frag.pos = next;
                let tumble_age = now - *born;
                frag.angles = std::array::from_fn(|k| base_angles[k] + tumble_age * frag.avel[k]);
                if *sound_pending && brass_trail && *trail_time <= now {
                    let mut puffs = self.smoke_puffs.borrow_mut();
                    let mut t = *trail_time;
                    while t <= now {
                        if smoke_trails {
                            let ta = t - *start;
                            let mut p = std::array::from_fn(|k| base[k] + ta * frag.vel[k]);
                            p[2] -= 0.5 * self.gravity * ta * ta;
                            // ClientCreateTimedMediaEffect (0x10007bb0) with flags=0x212 draws rand() for base angle.
                            let angle_deg = Self::timed_media_random_angle_deg(self.spray_rng.borrow_mut().next_value());
                            let (end_time, inv_duration) = Self::smoke_inv_duration(t, 0.5);
                            push_capped(&mut puffs, 384, SmokeTrailPuff {
                                pos: p,
                                radius: 5.0,
                                grow_per_frame: 1.0,
                                angle_deg,
                                start_time: t,
                                end_time,
                                inv_duration,
                                alpha: 0.4,
                                kind: SmokePuffKind::SmokeGrey,
                                last_step_time: None,
                            });
                        }
                        t += 0.06;
                    }
                    *trail_time = t;
                }
            }
            i += 1;
        }
    }

    #[cfg(test)]
    pub(crate) fn shell_casing_count(&self) -> usize {
        self.debris_fragments
            .borrow()
            .iter()
            .filter(|f| matches!(f.kind, DebrisKind::Cartridge { .. }))
            .count()
    }

    #[cfg(test)]
    pub(crate) fn smoke_grey_puff_count(&self) -> usize {
        self.smoke_puffs
            .borrow()
            .iter()
            .filter(|p| p.kind == SmokePuffKind::SmokeGrey)
            .count()
    }

    #[cfg(test)]
    pub(crate) fn debris_fragment_count(&self) -> usize {
        self.debris_fragments
            .borrow()
            .iter()
            .filter(|f| matches!(f.kind, DebrisKind::Debris { .. }))
            .count()
    }

    #[cfg(test)]
    pub(crate) fn debris_smoke_puff_count(&self) -> usize {
        self.smoke_puffs
            .borrow()
            .iter()
            .filter(|p| p.kind == SmokePuffKind::DebrisTrail)
            .count()
    }

    pub(crate) fn replay_explosion_sprays(&mut self, draws: &[u32]) {
        let sprays = self.particle_sprays.get_mut().iter_mut()
            .filter(|s| s.client_effect.as_deref().is_some_and(|name| name.starts_with(b"partExpl")));
        for (spray, &roll) in sprays.zip(draws) {
            spray.replay_draws = Some(roll);
        }
    }

    /// Push `GrenadeDebris.smd` fragments matching `ClientSpawnRandomizedModelFragments`
    /// (`0x100178f0`) + `ClientSpawnType6ModelFragment` (`0x100176b0`).
    fn push_og_debris_fragments(
        &self,
        origin: [f32; 3],
        normal: [f32; 3],
        count: usize,
        now: f32,
        replay_only: bool,
        rng: &mut crate::engine::runtime::MsvcrtRandom,
    ) {
        let mut frags = self.debris_fragments.borrow_mut();
        for _ in 0..count {
            let mut signed = || (rng.next_value() & 0x7fff) as f32 * 3.051851e-5 - 0.5;
            let offset = signed() * 4.0 + 3.0;
            let pos = std::array::from_fn(|i| origin[i] + normal[i] * offset);
            let vel = [signed() * 800.0, signed() * 800.0, signed() * 800.0 + 300.0];
            rng.next_value(); // GrenadeDebris media variant
            let ttl = (rng.next_value() & 0x7fff) as f32 * 3.051851e-5 * 3.0 + 5.0;
            let angles = std::array::from_fn(|_| (rng.next_value() & 31) as f32);
            let mut angular = || (rng.next_value() & 0x7fff) as f32 * 3.051851e-5 * 2.0 - 1.0;
            let avel = [angular(), angular(), 0.0];
            let end = if now.is_nan() { f32::NAN } else { now + ttl };
            push_capped(&mut frags, 128, DebrisFragment {
                kind: DebrisKind::Debris {
                    base: pos,
                    start: now,
                    born: now,
                    end,
                    base_angles: angles,
                    trail_time: now,
                    settled: false,
                    mark_pending: true,
                    replay_only,
                },
                pos,
                vel,
                angles,
                avel,
                ttl,
                trail_accum: 0.0,
                bounced_once: false,
                restitution: 0.3,
            });
        }
    }

    /// ClientDispatchSnapshotEvent (0x10008e40) rolls the decal, then selects
    /// each effect's media before ClientSpawnRandomizedModelFragments (0x100178f0).
    pub(crate) fn replay_explosion(&self, origin: [f32; 3], normal: [f32; 3], weapon: usize, time: f32, draws: usize) {
        self.spawn_explosion_sprays(origin, normal, weapon, time);
        let mut rng = crate::engine::runtime::MsvcrtRandom::seeded(1);
        for _ in 0..draws { rng.next_value(); }
        let angle = rng.next_value() as f32 * f32::from_bits(0x3c34_0168);
        let (radius, effects, count) = if weapon == 5 { (50., 2, 8) } else { (30., 3, 5) };
        self.project_resolved_mark(origin, normal, radius, SurfaceMarkKind::Burn,
            [1.; 4], time, self.impact_anims.mark_burn, angle);
        for _ in 0..effects { rng.next_value(); }
        self.push_og_debris_fragments(origin, normal, count, time, true, &mut rng);
    }

    /// Advance a single unified `DebrisKind::Debris` fragment matching
    /// `UpdateBouncingModelObject` (`0x10017480`),
    /// `ClientReflectObjectTrajectoryOnCollision` (`0x1000dad0`),
    /// `ClientProjectObjectCollisionMark` (`0x100172b0`), and
    /// `ClientUpdateTrajectoryTrailEffects` (`0x10007f60`).
    /// Returns `false` when the fragment has expired.
    fn step_one_debris_fragment(
        &self,
        frag: &mut DebrisFragment,
        now: f32,
        dt: f32,
        smoke_trails: bool,
        bullet_marks: bool,
    ) -> bool {
        let DebrisKind::Debris {
            base,
            start,
            born,
            end,
            base_angles,
            trail_time,
            settled,
            mark_pending,
            replay_only,
        } = &mut frag.kind
        else {
            return true;
        };
        if born.is_nan() {
            *born = now;
            *start = now;
            *end = now + frag.ttl;
            *trail_time = now;
        }
        if now >= *end {
            return false;
        }
        if *settled {
            let rem = *end - now;
            if rem < 1.0 {
                frag.pos[2] = base[2] - (1.0 - rem) * 16.0;
            }
            return true;
        }
        let age = now - *start;
        let mut next = std::array::from_fn(|k| base[k] + age * frag.vel[k]);
        next[2] -= 0.5 * self.gravity * age * age;
        if let Ok(hit) = self.trace_world_box(frag.pos, next, [-2.0; 3], [2.0; 3]) && hit.fraction < 1.0 {
            let hit_pos: [f32; 3] = std::array::from_fn(|k| frag.pos[k] + (next[k] - frag.pos[k]) * hit.fraction);
            if !*replay_only && now - *born > 0.2 && *mark_pending {
                *mark_pending = false;
                if bullet_marks {
                    let (size, angle) = {
                        let mut rng = self.spray_rng.borrow_mut();
                        // ClientProjectObjectCollisionMark (0x100172b0): markSize + (rand() & 31)
                        let size = 16.0 + (rng.next_value() & 31) as f32;
                        let _media = rng.next_value(); // ClientLookupMedia(21)
                        let angle = (rng.next_value() & 0x7fff) as f32 * (360.0 / 32767.0);
                        (size, angle)
                    };
                    self.project_resolved_mark(
                        hit_pos,
                        hit.normal,
                        size,
                        SurfaceMarkKind::Burn,
                        [1.0; 4],
                        now,
                        self.impact_anims.mark_burn,
                        angle,
                    );
                }
            }
            let step_dt = dt.max(0.0);
            let hit_t = (age - step_dt + hit.fraction * step_dt).max(0.0);
            let mut hit_vel = frag.vel;
            hit_vel[2] -= self.gravity * hit_t;
            let dot = dot3(hit_vel, hit.normal);
            let restitution = frag.restitution;
            for k in 0..3 {
                base[k] = hit_pos[k];
                frag.vel[k] = (hit_vel[k] - 2.0 * dot * hit.normal[k]) * restitution;
            }
            *start = now;
            if hit.all_solid || (hit.normal[2] > 0.0 && frag.vel[2] < 40.0) {
                *settled = true;
                *base = frag.pos;
                frag.vel = [0.0; 3];
            }
        } else {
            frag.pos = next;
            let tumble_age = now - *born;
            frag.angles = std::array::from_fn(|k| base_angles[k] + tumble_age * frag.avel[k]);
            if !*replay_only && *mark_pending && *trail_time <= now {
                let mut puffs = self.smoke_puffs.borrow_mut();
                let mut t = *trail_time;
                while t <= now {
                    if smoke_trails {
                        let ta = t - *start;
                        let mut p = std::array::from_fn(|k| base[k] + ta * frag.vel[k]);
                        p[2] -= 0.5 * self.gravity * ta * ta;
                        // ClientUpdateTrajectoryTrailEffects (0x10007f60):
                        // debris uses media 0x22 (smtrail1_sp..8_sp), flags=0x242 (growth nibble 4).
                        let angle_deg = Self::timed_media_random_angle_deg(self.spray_rng.borrow_mut().next_value());
                        let (end_time, inv_duration) = Self::smoke_inv_duration(t, 0.4);
                        push_capped(&mut puffs, 384, SmokeTrailPuff {
                            pos: p,
                            radius: 30.0,
                            grow_per_frame: 4.0,
                            angle_deg,
                            start_time: t,
                            end_time,
                            inv_duration,
                            alpha: 0.4,
                            kind: SmokePuffKind::DebrisTrail,
                            last_step_time: None,
                        });
                    }
                    t += 0.06;
                }
                *trail_time = t;
            }
        }
        true
    }

    /// Advance all non-replay `DebrisKind::Debris` fragments on their simulation/demo clock.
    pub fn step_debris_fragments(&self, now: f32, dt: f32, smoke_trails: bool, bullet_marks: bool) {
        let mut frags = self.debris_fragments.borrow_mut();
        let mut i = 0;
        while i < frags.len() {
            if matches!(frags[i].kind, DebrisKind::Debris { replay_only: false, .. })
                && !self.step_one_debris_fragment(&mut frags[i], now, dt, smoke_trails, bullet_marks)
            {
                frags.swap_remove(i);
                continue;
            }
            i += 1;
        }
    }

    /// Advance a single EffectLab `replay_only: true` debris fragment (frozen `replay_smoke` sprites
    /// and decals are replayed separately, so live smoke and bounce marks are suppressed).
    pub(super) fn step_replay_debris_fragment(&self, frag: &mut DebrisFragment, now: f32, dt: f32) -> bool {
        self.step_one_debris_fragment(frag, now, dt, false, false)
    }

    pub fn spawn_explosion_debris(&self, origin: [f32; 3], normal: [f32; 3], weapon_idx: usize, now: f32) {
        let count = match weapon_idx {
            3 => 5,
            5 => 8,
            _ => return,
        };
        let n = normalize3_or(normal, [0.0, 0.0, 1.0]);
        let mut rng = self.spray_rng.borrow_mut();
        self.push_og_debris_fragments(origin, n, count, now, false, &mut rng);
    }

    pub(super) fn spawn_breakable_debris(&self, origin: [f32; 3], count: usize) {
        let mut rng = self.spray_rng.borrow_mut();
        self.push_og_debris_fragments(origin, [0.0, 0.0, 1.0], count, f32::NAN, false, &mut rng);
    }

    pub fn take_brass_sounds(&self) -> Vec<[f32; 3]> {
        std::mem::take(&mut *self.pending_brass_sounds.borrow_mut())
    }

    pub fn take_gib_sounds(&self) -> Vec<[f32; 3]> {
        std::mem::take(&mut *self.pending_gib_sounds.borrow_mut())
    }

    /// Spawn player gib fragments (`PlayerDie` `0x10116d40`, `ClientSpawnRandomMovingModelsFromList` `0x10011ec0`).
    /// Copy a dead player into the 4-slot `bodyque` ring buffer, matching OG
    pub fn spawn_player_gibs(&self, feet: [f32; 3]) {
        self.spawn_player_gibs_ex(feet, false);
    }

    /// Spawn human (`is_robot = false`) or `players/lr300` robot (`is_robot = true`) gib fragments.
    /// Matches `ClientSpawnRandomMovingModelsFromList` (`0x10011ec0`) and `g_aClient_gib_media_ids` (`0x1016da98`):
    /// up to 8 fragments from `feet + (0, 0, 8)`, velocity `(±250, ±250, 0..500)`, lifetime `5..8s`.
    pub fn spawn_player_gibs_ex(&self, feet: [f32; 3], is_robot: bool) {
        let models = if is_robot && !self.robot_gib_models.is_empty() {
            &self.robot_gib_models
        } else {
            &self.gib_models
        };
        let n = models.len();
        if n == 0 {
            return;
        }
        let origin = [feet[0], feet[1], feet[2] + 8.0];
        let mut frags = self.debris_fragments.borrow_mut();
        let mut seed = self.break_seed.get();
        let mut next_unit = || lcg_unit_f32(&mut seed) - 0.5;
        let count = n.min(8);
        for i in 0..count {
            let vx = (next_unit() * 2.0) * 250.0;
            let vy = (next_unit() * 2.0) * 250.0;
            let vz = (next_unit() * 2.0 + 1.0) * 250.0;
            let ttl = (next_unit() + 0.5) * 3.0 + 5.0;
            let kind = if is_robot && !self.robot_gib_models.is_empty() {
                DebrisKind::RobotGib(i % n)
            } else {
                DebrisKind::Gib(i % n)
            };
            push_capped(&mut frags, 128, DebrisFragment {
                kind,
                pos: origin,
                vel: [vx, vy, vz],
                angles: [next_unit() * 360.0, next_unit() * 360.0, next_unit() * 360.0],
                avel: [next_unit() * 360.0, next_unit() * 360.0, next_unit() * 360.0],
                ttl,
                trail_accum: BloodTrail::INTERVAL,
                bounced_once: false,
                restitution: 0.3,
            });
        }
        self.break_seed.set(seed);
    }

    /// CorpseThink (0x10117240) emits one flow event on grounded contact.
    pub(crate) fn emit_corpse_flows(&mut self, enabled: bool) {
        for i in 0..self.player_corpses.len() {
            let corpse = &mut self.player_corpses[i];
            if !corpse.flow_pending || !corpse.on_ground || corpse.health <= 0 {
                continue;
            }
            corpse.flow_pending = false;
            let (feet, oil) = (corpse.feet, corpse.is_robot);
            if enabled {
                self.spawn_blood_flow(feet, oil);
            }
        }
    }

    /// Spawn a corpse `BloodFlow` (`0x12`, `markBloodFlow0.ses`) or `OilFlow` (`0x63`, `markOilFlow0.ses`)
    /// pool on the floor under `feet` (`CorpseThink` `0x10117240`, `ClientSpawnVectorSpriteEffect` `0x10011860`).
    pub fn spawn_blood_flow(&self, feet: [f32; 3], is_oil: bool) {
        let kind = if is_oil { SurfaceMarkKind::OilFlow } else { SurfaceMarkKind::BloodFlow };
        let start = [feet[0], feet[1], feet[2] + 8.0];
        let end = [feet[0], feet[1], feet[2] - 20.0];
        if let Ok(hit) = self.trace_world_box(start, end, [0.0; 3], [0.0; 3])
            && hit.fraction < 1.0
            && !hit.start_solid
        {
            let pos = std::array::from_fn(|i| start[i] + (end[i] - start[i]) * hit.fraction);
            self.project_surface_mark(pos, hit.normal, PoolGrowth::INITIAL_RADIUS, kind, [1.0; 4]);
        }
    }

    /// Spawn `PulserRibbon` curved sprite and project media `0x14` surface mark (`radius = 16.0`)
    /// when `frame % 3 != 0`, matching `ClientSpawnRandomCurvedSpriteAndMark` (`0x10017ef0`).
    pub fn spawn_pulser_ribbon_and_mark(
        &mut self,
        start: [f32; 3],
        end: [f32; 3],
        normal: [f32; 3],
        time_sec: f32,
    ) {
        self.replay_pulser(start, end, normal, time_sec, None);
    }

    pub(crate) fn replay_pulser(&mut self, start: [f32; 3], end: [f32; 3], normal: [f32; 3],
        time_sec: f32, rolls: Option<(usize, usize)>) {
        if let Some((draws, count)) = rolls {
            let mut rng = crate::engine::runtime::MsvcrtRandom::seeded(1);
            for _ in 0..draws { rng.next_value(); }
            self.spawn_world_effect_with_rng(WorldEffectKind::PulserRibbon, start, Some(end), time_sec, Some(&mut rng));
            // 10018243 skips the mark every third client frame. When present
            // the ninth draw selects the projection angle (10018284).
            if count > 8 {
                let degrees = rng.next_value() as f32 * f32::from_bits(0x3c34_0168);
                self.project_resolved_mark(end, normal, 16., SurfaceMarkKind::Bullet, [1.; 4],
                    time_sec, self.impact_anims.mark_bullet, degrees);
            }
            return;
        }
        self.spawn_world_effect(WorldEffectKind::PulserRibbon, start, Some(end), time_sec);
        let counter = self.break_seed.get().wrapping_add(1);
        self.break_seed.set(counter);
        if counter % 3 != 0 {
            self.project_surface_mark(end, normal, 16.0, SurfaceMarkKind::Bullet, [1.0; 4]);
        }
    }

    /// Spawn a precached world effector (`tele_out`, `player_spawn`, `ShockWave`, `PulserRibbon`, `BloodTrail0/1`).
    pub fn spawn_world_effect(
        &self,
        kind: WorldEffectKind,
        pos: [f32; 3],
        end_pos: Option<[f32; 3]>,
        time_sec: f32,
    ) {
        self.spawn_world_effect_with_rng(kind, pos, end_pos, time_sec, None);
    }

    fn spawn_world_effect_with_rng(&self, kind: WorldEffectKind, pos: [f32; 3],
        end_pos: Option<[f32; 3]>, time_sec: f32, mut replay: Option<&mut crate::engine::runtime::MsvcrtRandom>) {
        if kind == WorldEffectKind::PulserRibbon {
            let Some(end) = end_pos else { return; };
            let Some((spec, frames)) = self.impact_anims.pulser_ribbon.as_ref() else { return; };
            let dx = end[0] - pos[0];
            let dy = end[1] - pos[1];
            let dz = end[2] - pos[2];
            let len = (f64::from(dx) * f64::from(dx) + f64::from(dy) * f64::from(dy) + f64::from(dz) * f64::from(dz)).sqrt();
            if len <= 1e-4 {
                return;
            }
            let inv_len = 1.0 / len;
            let dir: [f32; 3] = [
                (f64::from(dx) * inv_len) as f32,
                (f64::from(dy) * inv_len) as f32,
                (f64::from(dz) * inv_len) as f32,
            ];
            // Matches ClientSpawnRandomCurvedSpriteAndMark (0x10017ef0):
            // P1 = start + dir * (len * 0.5) (_DAT_10156454),
            // P2 = start + dir * (len * 0.25) (_DAT_10156440).
            let half_len = f64::from(len as f32) * 0.5;
            let quarter_len = f64::from(len as f32) * 0.25;
            let p1: [f32; 3] = std::array::from_fn(|k| (f64::from(pos[k]) + f64::from(dir[k]) * half_len) as f32);
            let p2: [f32; 3] = std::array::from_fn(|k| (f64::from(pos[k]) + f64::from(dir[k]) * quarter_len) as f32);
            let mut seed = self.break_seed.get();
            let mut next_rand = || match &mut replay {
                Some(rng) => rng.next_value(),
                None => (lcg_next(&mut seed) >> 16) & 0x7fff,
            };
            let pitch_yaw = |v: [f32; 3]| -> (f32, f32) {
                let vx = f64::from(v[0]);
                let vy = f64::from(v[1]);
                let vz = f64::from(v[2]);
                let horiz = (vx * vx + vy * vy).sqrt();
                let pitch = if horiz < 1e-6 {
                    if vz > 0.0 { -90.0 } else { 90.0 }
                } else {
                    (-vz).atan2(horiz).to_degrees() as f32
                };
                let yaw = vy.atan2(vx).to_degrees() as f32;
                (pitch, yaw)
            };
            let angles_to_up = |pitch_deg: f32, yaw_deg: f32, roll_deg: f32| -> [f32; 3] {
                let (sp, cp) = super::render_surfaces::axis_sin_cos(pitch_deg);
                let (sy, cy) = super::render_surfaces::axis_sin_cos(yaw_deg);
                let (sr, cr) = super::render_surfaces::axis_sin_cos(roll_deg);
                let (sp, cp) = (f64::from(sp), f64::from(cp));
                let (sy, cy) = (f64::from(sy), f64::from(cy));
                let (sr, cr) = (f64::from(sr), f64::from(cr));
                [
                    (cr * sp * cy - sr * (-sy)) as f32,
                    (cr * sp * sy - sr * cy) as f32,
                    (cr * cp) as f32,
                ]
            };
            let inv_32767 = f64::from(f32::from_bits(0x3800_0100));
            let speed_scale = f64::from(f32::from_bits(0x3b8c_0118));
            let (base_pitch, base_yaw) = pitch_yaw(dir);
            let roll1 = {
                let t = (f64::from(next_rand()) * inv_32767 - 0.5) as f32;
                ((f64::from(t) + f64::from(t)) * 360.0) as f32
            };
            let n1 = angles_to_up(base_pitch, base_yaw, roll1);
            let roll2 = {
                let t = (f64::from(next_rand()) * inv_32767 - 0.5) as f32;
                ((f64::from(t) + f64::from(t)) * 360.0) as f32
            };
            let n2 = angles_to_up(base_pitch, base_yaw, roll2);
            let v1 = [
                ((f64::from(next_rand()) * speed_scale + 12.0) * f64::from(n1[0])) as f32,
                ((f64::from(next_rand()) * speed_scale + 12.0) * f64::from(n1[1])) as f32,
                ((f64::from(next_rand()) * speed_scale + 12.0) * f64::from(n1[2])) as f32,
            ];
            let v2 = [
                ((12.0 - f64::from(next_rand()) * speed_scale) * f64::from(n2[0])) as f32,
                ((12.0 - f64::from(next_rand()) * speed_scale) * f64::from(n2[1])) as f32,
                ((12.0 - f64::from(next_rand()) * speed_scale) * f64::from(n2[2])) as f32,
            ];
            self.break_seed.set(seed);
            let mut curved = self.curved_effects.borrow_mut();
            push_capped(&mut curved, 128, CurvedSpriteEffect {
                // EffectLab fixes the engine timestep. Client time is rounded
                // separately and only controls color interpolation and expiry.
                fixed_step: replay.is_some().then_some(0.05),
                p0: pos,
                p3: end,
                p1,
                p2,
                v1,
                v2,
                start_time: time_sec,
                duration: 0.15,
                radius: 1.5,
                radius_rate: 1.5,
                color: [0.988_235, 0.988_235, 0.988_235, 1.0],
                alt_color: [0.0, 0.0, 1.0, 1.0],
                u_start: 1.0,
                u_end: 1.0,
                last_step_time: None,
                frames: frames.clone(),
                blend_src: spec.blend_src,
                blend_dst: spec.blend_dst,
                flags: 8,
                u_scale: 1.0,
            });
            return;
        }
        if kind == WorldEffectKind::ShockWave {
            if self.impact_anims.shock_wave.is_none() { return; }
            let mut effects = self.world_effects.borrow_mut();
            for dir in SHOCKWAVE_DIRS {
                let Some(wave) = ShockWave::new(pos, dir, time_sec) else { break };
                push_capped(&mut effects, 256, MovingWorldEffect::ShockWave(wave));
            }
            return;
        }
        match kind {
            WorldEffectKind::TeleOut | WorldEffectKind::PlayerSpawn => {
                let player_spawn = kind == WorldEffectKind::PlayerSpawn;
                let asset = if player_spawn { &self.impact_anims.player_spawn } else { &self.impact_anims.tele_out };
                let Some((cfg, texture)) = asset else { return };
                let mut sprays = self.particle_sprays.borrow_mut();
                if sprays.len() >= 512 || *texture == 0 { return; }
                if player_spawn {
                    // 1000fc60 requests both MEDIA_SPAWN_SOUND and
                    // MEDIA_PLAYER_SPAWN through ClientMediaGetVariant
                    // (1000b389), even for a single available variant.
                    let mut rng = self.spray_rng.borrow_mut();
                    rng.next_value();
                    rng.next_value();
                }
                let mut spray = ParticleSprayInstance::new(pos, 0.0, cfg.clone());
                spray.player_spawn = player_spawn;
                spray.texture_id = *texture;
                spray.max_total_emits = Some(cfg.total_particles);
                sprays.push(spray);
                return;
            }
            WorldEffectKind::ShockWave | WorldEffectKind::PulserRibbon => unreachable!(),
            WorldEffectKind::BloodTrail | WorldEffectKind::OilTrail => {
                let oil = kind == WorldEffectKind::OilTrail;
                self.spawn_blood_trail(pos, time_sec, oil, None);
            }
        }
    }

    pub(crate) fn spawn_blood_trail(&self, origin: [f32; 3], start: f32, oil: bool, angle_deg: Option<f32>) {
        if self.impact_anims.blood_trail[usize::from(oil)].is_none() { return; }
        let seed = self.break_seed.get();
        let mut next = seed;
        self.break_seed.set(lcg_next(&mut next));
        let mut sprite = AirBloodSprite::default();
        sprite.angle_deg = angle_deg;
        push_capped(&mut self.world_effects.borrow_mut(), 256,
            MovingWorldEffect::BloodTrail(BloodTrail { origin, start, oil, seed, sprite }));
    }

    /// Trigger the `ScreenBlood0.ses` (`0x16`) fullscreen hit overlay.
    pub fn trigger_screen_blood(&self, time_sec: f32) {
        self.trigger_screen_blood_ex(time_sec, 7.0, [0.0, 0.0]);
    }

    /// Trigger the `ScreenBlood0.ses` (`0x16`) directional hit overlay (`ClientComputeDirectionalViewResponse`
    /// `0x100118f0`, `ClientEmitScreenBloodEffect` `0x10011b50`).
    pub fn trigger_screen_blood_ex(&self, time_sec: f32, amount: f32, offset: [f32; 2]) {
        if self.impact_anims.screen_blood.is_some() {
            self.screen_blood_until.set(time_sec + 0.5);
            self.screen_blood_amount.set(amount.clamp(5.0, 10.0));
            self.screen_blood_offset.set(offset);
        }
    }

    /// Project a surface decal onto world BSP faces (`ClientProjectSurfaceMark` `0x1000ad30`,
    /// `ProjectClippedDecalOntoWorld` `0x10128cd0`).
    /// Project blood/oil splatter decals onto nearby walls behind `origin` along `dir` (84u,
    /// matching `ServerFireHitscanAndSpawnImpact` `0x1011b060`) and onto the floor below.
    pub fn splatter_blood_nearby(&mut self, origin: [f32; 3], dir: [f32; 3], is_oil: bool) {
        let kind = if is_oil { SurfaceMarkKind::Oil } else { SurfaceMarkKind::Blood };
        let mut seed = self.break_seed.get();
        let wall_rad = 10.0 + (((lcg_next(&mut seed) >> 16) % 20) as f32);
        let floor_rad = 10.0 + (((lcg_next(&mut seed) >> 16) % 20) as f32);
        self.break_seed.set(seed);
        let len = len3(dir);
        if len > 1e-4 {
            let ndir = [dir[0] / len, dir[1] / len, dir[2] / len];
            let wall_end = [origin[0] + ndir[0] * 84.0, origin[1] + ndir[1] * 84.0, origin[2] + ndir[2] * 84.0];
            if let Ok(hit) = self.trace_world_box(origin, wall_end, [0.0; 3], [0.0; 3])
                && hit.fraction < 1.0
                && !hit.start_solid
            {
                let wall_hit = std::array::from_fn(|i| origin[i] + (wall_end[i] - origin[i]) * hit.fraction);
                self.project_surface_mark(wall_hit, hit.normal, wall_rad, kind, [1.0; 4]);
            }
        }
        let floor_end = [origin[0], origin[1], origin[2] - 84.0];
        if let Ok(hit) = self.trace_world_box(origin, floor_end, [0.0; 3], [0.0; 3])
            && hit.fraction < 1.0
            && !hit.start_solid
        {
            let floor_hit = std::array::from_fn(|i| origin[i] + (floor_end[i] - origin[i]) * hit.fraction);
            self.project_surface_mark(floor_hit, hit.normal, floor_rad, kind, [1.0; 4]);
        }
    }

    /// Spawn an expanding surface-aligned `HBExpWave.ses` ring on HyperBlaster impact
    /// (`ClientSpawnSpriteEffectAndSound` `0x10017e20`: flags `0x272`, `nSprite_kind = 2`,
    /// duration `0.25s`, start radius `1..5`, growth nibble `7` = `+7.0` per client frame).
    pub fn spawn_hb_exp_wave(&self, origin: [f32; 3], normal: [f32; 3], time_sec: f32) {
        let mut seed = self.break_seed.get();
        let r0 = (lcg_next(&mut seed) >> 16) & 0x7fff;
        let r1 = (lcg_next(&mut seed) >> 16) & 0x7fff;
        self.break_seed.set(seed);
        self.push_hb_wave(origin, normal, time_sec, r0, r1);
    }

    pub(crate) fn replay_hb_impact(&self, origin: [f32; 3], normal: [f32; 3], time_sec: f32, draws: usize) {
        let mut rng = crate::engine::runtime::MsvcrtRandom::seeded(1);
        for _ in 0..draws { rng.next_value(); }
        // Client event 100091b6 rolls the decal, then 10017e52 selects
        // the radius before 10013f37 chooses the wave's base angle.
        let degrees = rng.next_value() as f32 * f32::from_bits(0x3c34_0168);
        let radius_roll = rng.next_value();
        self.push_hb_wave(origin, normal, time_sec, rng.next_value(), radius_roll);
        self.project_resolved_mark(origin, normal, 16., SurfaceMarkKind::HyperBlaster,
            [1.; 4], time_sec, self.impact_anims.mark_hb, degrees);
    }

    fn push_hb_wave(&self, origin: [f32; 3], normal: [f32; 3], time_sec: f32, r0: u32, r1: u32) {
        let Some((_, frames)) = self.impact_anims.hb_wave.as_ref() else { return; };
        let Some(&tex_id) = frames.first().filter(|&&id| id != 0) else { return; };
        let n = normalize3_or(normal, [0.0, 0.0, 1.0]);
        let mut waves = self.hb_waves.borrow_mut();
        push_capped(&mut waves, 128, ExpandingSurfaceWave {
            origin,
            normal: n,
            // Store degrees so render uses axis_sin_cos (f64 radians/trig) per 0x1000ad30.
            rot_angle: r0 as f32 * f32::from_bits(0x3bb4_0168),
            tex_id,
            start_time: time_sec,
            duration: 0.25,
            radius: (r1 as f32 * 3.051_851e-5) * 4.0 + 1.0,
            grow_per_frame: 7.0,
            last_step_time: None,
            color: [0.988_235, 0.988_235, 0.988_235, 1.0],
        });
    }

    pub(super) fn clip_surface_mark_polys_exact(
        &self,
        origin: [f32; 3],
        normal: [f32; 3],
        radius: f32,
        rotation: (f32, f32),
    ) -> Vec<SurfaceMarkPoly> {
        if radius <= 0.0 {
            return Vec::new();
        }
        let n = normalize3_or(normal, [0.0, 0.0, 1.0]);
        let (u, v) = mark_axes_from_rotation(n, rotation);
        self.clip_mark_in_basis(origin, n, radius, u, v)
    }

    /// Clip a rotated projection box around `(origin, normal, radius)` against opaque world BSP
    /// surfaces (`ClientProjectSurfaceMark` `0x1000ad30`), returning decal polygons in local mover/
    /// rotator space so marks and animated `nSprite_kind = 2` waves never extend into open air.
    pub(super) fn clip_surface_mark_polys(
        &self,
        origin: [f32; 3],
        normal: [f32; 3],
        radius: f32,
        rot_angle: f32,
    ) -> Vec<SurfaceMarkPoly> {
        if radius <= 0.0 {
            return Vec::new();
        }
        let n = normalize3_or(normal, [0.0, 0.0, 1.0]);
        let ref_up = if n[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
        let base_right = normalize3_or(cross3(ref_up, n), [1.0, 0.0, 0.0]);
        let base_up = cross3(n, base_right);
        // Existing random sprite and wake angles are relative to base_right.
        let (rs, rc) = rot_angle.sin_cos();
        let right = [
            base_right[0] * rc + base_up[0] * rs,
            base_right[1] * rc + base_up[1] * rs,
            base_right[2] * rc + base_up[2] * rs,
        ];
        let up = [
            base_up[0] * rc - base_right[0] * rs,
            base_up[1] * rc - base_right[1] * rs,
            base_up[2] * rc - base_right[2] * rs,
        ];
        self.clip_mark_in_basis(origin, n, radius, right, up)
    }

    fn clip_mark_in_basis(
        &self, origin: [f32; 3], n: [f32; 3], radius: f32, right: [f32; 3], up: [f32; 3],
    ) -> Vec<SurfaceMarkPoly> {
        let extent = [
            right[0].abs() * radius + up[0].abs() * radius + n[0].abs() * 20.0,
            right[1].abs() * radius + up[1].abs() * radius + n[1].abs() * 20.0,
            right[2].abs() * radius + up[2].abs() * radius + n[2].abs() * 20.0,
        ];
        let box_min = [origin[0] - extent[0], origin[1] - extent[1], origin[2] - extent[2]];
        let box_max = [origin[0] + extent[0], origin[1] + extent[1], origin[2] + extent[2]];
        // ClientProjectSurfaceMark (1000ae99..1000aeea) builds the 4 quad corners
        // from (-U,-V), (+U,-V), (+U,+V), (-U,+V), keeping r*U[i] on the x87 stack
        // for corner 1. ProjectClippedDecalOntoWorld (10128cd0) derives each side
        // plane via cross(edge, -proj_dir) with x87 intermediates spilled to f32,
        // and BuildClippedBrushWinding (10128a50..10128bbe) clips with x87 dot/t.
        let planes = mark_clip_planes(origin, n, radius, right, up);
        let clip_poly = |poly: Vec<[f32; 3]>, pn: [f32; 3], pd: f32| -> Vec<[f32; 3]> {
            clip_mark_poly_x87(poly, pn, pd)
        };
        let inv_2r = 0.5 / radius;
        let mut polygons: Vec<SurfaceMarkPoly> = Vec::new();
        let time_now = self.last_time.get();
        for surf in &self.surfaces {
            if surf.blend != SurfaceBlend::Opaque {
                continue;
            }
            if let Some(bidx) = surf.breakable
                && self.breakables.get(bidx).is_none_or(|b| b.broken)
            {
                continue;
            }
            let lift_shift = surf.mover.and_then(|midx| self.lifts.get(midx))
                .map_or([0.0; 3], Lift::translation);
            if surf.rotator.is_none() {
                let smin = [surf.bounds_min[0] + lift_shift[0], surf.bounds_min[1] + lift_shift[1], surf.bounds_min[2] + lift_shift[2]];
                let smax = [surf.bounds_max[0] + lift_shift[0], surf.bounds_max[1] + lift_shift[1], surf.bounds_max[2] + lift_shift[2]];
                if smax[0] < box_min[0] || smin[0] > box_max[0]
                    || smax[1] < box_min[1] || smin[1] > box_max[1]
                    || smax[2] < box_min[2] || smin[2] > box_max[2]
                {
                    continue;
                }
            }
            let xform_pos = |p: [f32; 3]| -> [f32; 3] {
                // Rotator surface vertices are already stored in rotator-local space
                // (render.rs translates by rot.origin and rotates with no -rot.origin).
                let mut v = p;
                if let Some(rot) = surf.rotator.and_then(|ridx| self.rotators.get(ridx)) {
                    let r = rot.rotate_vector(v, time_now, false);
                    v = [rot.origin[0] + r[0], rot.origin[1] + r[1], rot.origin[2] + r[2]];
                }
                [v[0] + lift_shift[0], v[1] + lift_shift[1], v[2] + lift_shift[2]]
            };
            for tri in surf.indices.chunks_exact(3) {
                let p0 = xform_pos(surf.vertices[tri[0] as usize].position);
                let p1 = xform_pos(surf.vertices[tri[1] as usize].position);
                let p2 = xform_pos(surf.vertices[tri[2] as usize].position);
                let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
                let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
                // SLV surface indices are wound clockwise, so e2 x e1 points outward.
                let nx = e2[1] * e1[2] - e2[2] * e1[1];
                let ny = e2[2] * e1[0] - e2[0] * e1[2];
                let nz = e2[0] * e1[1] - e2[1] * e1[0];
                let nlen = (nx * nx + ny * ny + nz * nz).sqrt();
                if nlen <= 1e-4 { continue; }
                let fnm = [nx / nlen, ny / nlen, nz / nlen];
                if dot3(fnm, n) < 0.1 { continue; }
                let mut poly = vec![p0, p1, p2];
                for &(pn, pd) in &planes {
                    poly = clip_poly(poly, pn, pd);
                    if poly.len() < 3 { break; }
                }
                if poly.len() >= 3 {
                    poly.truncate(10);
                    let rot_ref = surf.rotator.and_then(|ridx| self.rotators.get(ridx));
                    // ClientProjectSurfaceMark (1000b0ff..1000b180) samples
                    // the world-space fragment centroid one unit off the wall.
                    let sample = mark_visibility_point(&poly, n);
                    let verts = poly
                        .into_iter()
                        .map(|p| {
                            let inv_2r_f64 = f64::from(inv_2r);
                            let u = (((f64::from(p[0]) - f64::from(origin[0])) * f64::from(right[0])
                                + (f64::from(p[1]) - f64::from(origin[1])) * f64::from(right[1])
                                + (f64::from(p[2]) - f64::from(origin[2])) * f64::from(right[2]))
                                * inv_2r_f64
                                + 0.5) as f32;
                            let v = (((f64::from(p[0]) - f64::from(origin[0])) * f64::from(up[0])
                                + (f64::from(p[1]) - f64::from(origin[1])) * f64::from(up[1])
                                + (f64::from(p[2]) - f64::from(origin[2])) * f64::from(up[2]))
                                * inv_2r_f64
                                + 0.5) as f32;
                            // Keep exact clipped world positions so adjacent curved-patch facets
                            // stay watertight; z-fighting is handled by GL_POLYGON_OFFSET_FILL.
                            let mut wp = p;
                            if surf.mover.is_some() {
                                wp = [wp[0] - lift_shift[0], wp[1] - lift_shift[1], wp[2] - lift_shift[2]];
                            }
                            if let Some(rot) = rot_ref {
                                let local = rot.local_point(wp, time_now);
                                wp = [rot.origin[0] + local[0], rot.origin[1] + local[1], rot.origin[2] + local[2]];
                            }
                            (wp, [u, v])
                        })
                        .collect();
                    polygons.push(SurfaceMarkPoly {
                        cluster: self.raw_point_leaf(sample).map(|(cluster, _)| cluster),
                        mover: surf.mover,
                        rotator: surf.rotator,
                        verts,
                    });
                }
            }
        }
        polygons
    }

    pub fn project_surface_mark(
        &self,
        origin: [f32; 3],
        normal: [f32; 3],
        radius: f32,
        kind: SurfaceMarkKind,
        color: [f32; 4],
    ) {
        self.project_surface_mark_at(origin, normal, radius, kind, color, self.last_time.get());
    }

    #[cfg(test)]
    pub(crate) fn demo_mark_count(&self) -> usize {
        self.surface_marks.borrow().len()
    }


    pub(crate) fn project_surface_mark_at(
        &self,
        origin: [f32; 3],
        normal: [f32; 3],
        radius: f32,
        kind: SurfaceMarkKind,
        color: [f32; 4],
        spawn_time: f32,
    ) {
        if radius <= 0.0 {
            return;
        }
        let mut seed = self.break_seed.get();
        let mut next_u32 = || lcg_next(&mut seed) >> 16;
        let tex_id = match kind {
            SurfaceMarkKind::Bullet => self.impact_anims.mark_bullet,
            SurfaceMarkKind::Burn => self.impact_anims.mark_burn,
            SurfaceMarkKind::Blood => {
                if self.impact_anims.mark_blood.is_empty() { 0 }
                else { self.impact_anims.mark_blood[(next_u32() as usize) % self.impact_anims.mark_blood.len()] }
            }
            SurfaceMarkKind::Oil => {
                if self.impact_anims.mark_oil.is_empty() { 0 }
                else { self.impact_anims.mark_oil[(next_u32() as usize) % self.impact_anims.mark_oil.len()] }
            }
            SurfaceMarkKind::BloodFlow => self.impact_anims.mark_blood_flow,
            SurfaceMarkKind::OilFlow => {
                if self.impact_anims.mark_oil_flow != 0 {
                    self.impact_anims.mark_oil_flow
                } else {
                    self.impact_anims.mark_oil.first().copied().unwrap_or(0)
                }
            }
            SurfaceMarkKind::HyperBlaster => self.impact_anims.mark_hb,
        };
        let roll = next_u32() & 0x7fff;
        let rot_angle = if matches!(kind, SurfaceMarkKind::BloodFlow | SurfaceMarkKind::OilFlow) {
            pool_angle(roll)
        } else {
            roll as f32 * f32::from_bits(0x3c34_0168)
        };
        self.break_seed.set(seed);
        self.project_resolved_mark(origin, normal, radius, kind, color, spawn_time, tex_id, rot_angle);
    }

    /// Replay an explicitly selected blood decal without consuming random draws.
    pub(crate) fn project_blood_mark(
        &self, origin: [f32; 3], normal: [f32; 3], radius: f32, variant: usize, angle_deg: f32,
    ) {
        if let Some(&tex_id) = self.impact_anims.mark_blood.get(variant) {
            self.project_resolved_mark(origin, normal, radius, SurfaceMarkKind::Blood, [1.0; 4],
                self.last_time.get(), tex_id, angle_deg);
        }
    }

    pub(crate) fn project_blood_pool(&self, origin: [f32; 3], roll: u32) {
        self.project_resolved_mark(origin, [0., 0., 1.], PoolGrowth::INITIAL_RADIUS,
            SurfaceMarkKind::BloodFlow, [1.; 4], self.last_time.get(),
            self.impact_anims.mark_blood_flow, pool_angle(roll));
    }

    fn project_resolved_mark(
        &self, origin: [f32; 3], normal: [f32; 3], radius: f32, kind: SurfaceMarkKind,
        color: [f32; 4], spawn_time: f32, tex_id: u32, rot_angle: f32,
    ) {
        if tex_id == 0 || radius <= 0.0 || self.mark_time <= 0.0 {
            return;
        }
        let flow = matches!(kind, SurfaceMarkKind::BloodFlow | SurfaceMarkKind::OilFlow)
            .then_some(PoolGrowth {
                normal,
                angle: rot_angle,
                radius: PoolGrowth::INITIAL_RADIUS,
                last_time: None,
            });
        let polygons = if flow.is_some() || matches!(kind, SurfaceMarkKind::Blood | SurfaceMarkKind::Oil | SurfaceMarkKind::Bullet | SurfaceMarkKind::HyperBlaster | SurfaceMarkKind::Burn) {
            let n = normalize3_or(normal, [0.0, 0.0, 1.0]);
            let (u, v) = mark_axes(n, rot_angle);
            self.clip_mark_in_basis(origin, n, radius, u, v)
        } else {
            self.clip_surface_mark_polys(origin, normal, radius, rot_angle.to_radians())
        };
        if polygons.is_empty() {
            return;
        }
        // Alpha-fade decals (BloodMark0, OilMark0, BloodFlow, OilFlow) use SRC_ALPHA ONE_MINUS_SRC_ALPHA
        // (dwFlags & 1 != 0); burn/bullet/HB marks use ZERO ONE_MINUS_SRC_COLOR and fade RGB.
        let fade_alpha_only = matches!(
            kind,
            SurfaceMarkKind::Blood
                | SurfaceMarkKind::Oil
                | SurfaceMarkKind::BloodFlow
                | SurfaceMarkKind::OilFlow
        );
        let mut marks = self.surface_marks.borrow_mut();
        // ClientAllocateMarkObject allocates one slot per clipped fragment
        // and evicts the oldest group together when the pool fills.
        let drop_count = expired_mark_groups(marks.iter().map(|m| m.polygons.len()), polygons.len());
        marks.drain(..drop_count);
        marks.push(SurfaceMark {
            flow,
            origin,
            polygons,
            tex_id,
            // FromClient truncates the vector sprite's 0.988235 to byte 251.
            color: if flow.is_some() { [251./255., 251./255., 251./255., 1.] } else { color },
            spawn_time,
            lifetime: self.mark_time + if flow.is_some() { PoolGrowth::DURATION } else { 0.0 },
            fade_alpha_only,
        });
    }

    pub(super) fn update_pool_geometry(&self, mark: &mut SurfaceMark, now: f32) {
        let Some(ref mut flow) = mark.flow else { return };
        let age = now - mark.spawn_time;
        let radius = flow.step(now);
        let (normal, angle) = (flow.normal, flow.angle);
        if age >= PoolGrowth::DURATION {
            // Keep the last clipped geometry as the persistent decal.
            mark.flow = None;
        }
        let n = normalize3_or(normal, [0., 0., 1.]);
        let (u, v) = mark_axes(n, angle);
        mark.polygons = self.clip_mark_in_basis(mark.origin, n, radius, u, v);
    }

}

// ShineEng 0x10013f31 stores rand() * 0x3bb40168 as degrees.
fn pool_angle(roll: u32) -> f32 {
    roll as f32 * f32::from_bits(0x3bb4_0168)
}
