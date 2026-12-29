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
fn mark_axes(n: [f32; 3], angle: f32) -> ([f32; 3], [f32; 3]) {
    mark_axes_from_rotation(n, angle.sin_cos())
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
    let v = std::array::from_fn(|i| tangent[i] * c + bitangent[i] * s);
    (cross3(n, v), v)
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
        let len = (f64::from(raw[0]).powi(2) + f64::from(raw[1]).powi(2) + f64::from(raw[2]).powi(2))
            .sqrt() as f32;
        let pn = if len != 0.0 {
            let inv = (1.0 / f64::from(len)) as f32;
            raw.map(|x| (f64::from(x) * f64::from(inv)) as f32)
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
    let (u, v) = mark_axes(n, 0.6);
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
                time, self.impact_anims.mark_bullet, (rotation as f32 * 0.010986663).to_radians());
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

    /// Spawn underwater `waterBubble0.ses` (`0x27`) bubbles along the submerged portion of a bullet
    /// ray (`ClientSpawnEffectsAndContentsTrail` `0x10017ca0`, `ClientSpawnSpriteTrailAlongSegment` `0x10017a00`).
    pub fn spawn_bullet_water_bubbles(&self, start: [f32; 3], end: [f32; 3], start_time: f32) {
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
        if len < 1.0 {
            return;
        }
        let spacing = 32.0f32;
        let mut seed = self.break_seed.get().wrapping_add(1);
        let start_off = ((lcg_next(&mut seed) >> 16) % (spacing as u32)) as f32;
        self.break_seed.set(seed);
        let mut dist = start_off;
        while dist < len {
            let t = dist / len;
            self.spawn_bubble_puff(lerp3(seg_a, seg_b, t), start_time);
            dist += spacing;
        }
    }

    /// Return the actual BSP impact surface normal between `start` and `end`, falling back to
    /// `fallback` if the trace does not intersect world geometry.
    pub fn surface_normal_at_hit(&self, start: [f32; 3], end: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
        let dx = end[0] - start[0];
        let dy = end[1] - start[1];
        let dz = end[2] - start[2];
        let len = (dx * dx + dy * dy + dz * dz).sqrt();
        if len > 1e-3 {
            let ext = [
                end[0] + dx / len * 4.0,
                end[1] + dy / len * 4.0,
                end[2] + dz / len * 4.0,
            ];
            if let Ok(hit) = self.trace_world_box(start, ext, [0.0; 3], [0.0; 3])
                && hit.fraction < 1.0
                && !hit.start_solid
            {
                return normalize3_or(hit.normal, fallback);
            }
        }
        fallback
    }

    /// Eject a `Cartridge.smd` (`0x42`) shell casing (`ClientMuzzleFlashShotgun` `0x100163d0`,
    /// `ClientMuzzleFlashBulletWeapon` `0x10016810`).
    /// Eject a `Cartridge.smd` (`0x42`) shell casing during demo playback,
    /// matching `ClientEjectBulletShellCasing` (`0x10016810`, weapons `0 | 1 | 4`)
    /// and `ClientEjectShotgunShellCasing` (`0x100163d0`, weapon `2`).
    /// Draws directly from `spray_rng` (11 draws for bullet, 8 for shotgun) and
    /// does not mutate `break_seed`.
    pub fn spawn_demo_shell_casing(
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
            kind: DebrisKind::DemoCartridge {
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

    /// Advance demo shell casings matching `ClientUpdateBouncingModelObject` (`0x10017480`),
    /// `ClientReflectObjectTrajectoryOnCollision` (`0x1000dad0`),
    /// `ClientPlayObjectCollisionSound` (`0x100173d0`), and
    /// `ClientUpdateTrajectoryTrailEffects` (`0x10007f60`).
    pub fn step_demo_casings(&self, now: f32, dt: f32, brass_trail: bool, smoke_trails: bool) {
        let mut frags = self.debris_fragments.borrow_mut();
        let mut i = 0;
        while i < frags.len() {
            let frag = &mut frags[i];
            let DebrisKind::DemoCartridge {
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
                            puffs.push(SmokeTrailPuff {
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

    pub fn spawn_shell_casing(
        &self,
        origin: [f32; 3],
        forward: [f32; 3],
        right: [f32; 3],
        up: [f32; 3],
        is_shotgun: bool,
    ) {
        if self.cartridge_model.is_none() {
            return;
        }
        let mut seed = self.break_seed.get().wrapping_add(1);
        let mut next_signed = || lcg_unit_f32(&mut seed) * 2.0 - 1.0;
        let pos = [
            origin[0] + forward[0] * 8.0 + up[0] * -4.0 + right[0] * if is_shotgun { 0.0 } else { 4.0 },
            origin[1] + forward[1] * 8.0 + up[1] * -4.0 + right[1] * if is_shotgun { 0.0 } else { 4.0 },
            origin[2] + forward[2] * 8.0 + up[2] * -4.0 + right[2] * if is_shotgun { 0.0 } else { 4.0 },
        ];
        let water_scale = if (self.point_contents(pos) & CONTENTS_WATER) != 0 { 0.1 } else { 1.0 };
        let fwd_spd = if is_shotgun { (next_signed() + 1.0) * 60.0 } else { 0.0 };
        let right_spd = if is_shotgun { next_signed() * 10.0 + 40.0 } else { next_signed() * 40.0 + 50.0 };
        let up_spd = next_signed() * 50.0 + 100.0;
        let vel = [
            (forward[0] * fwd_spd + right[0] * right_spd + up[0] * up_spd) * water_scale,
            (forward[1] * fwd_spd + right[1] * right_spd + up[1] * up_spd) * water_scale,
            (forward[2] * fwd_spd + right[2] * right_spd + up[2] * up_spd) * water_scale,
        ];
        let mut frags = self.debris_fragments.borrow_mut();
        push_capped(&mut frags, 128, DebrisFragment {
            kind: DebrisKind::Cartridge,
            pos,
            vel,
            angles: [next_signed() * 30.0, next_signed() * 30.0, next_signed() * 30.0],
            avel: [
                next_signed() * 180.0 + 40.0,
                next_signed() * 180.0 + 20.0,
                next_signed() * 180.0 + 150.0,
            ],
            ttl: 2.5 + (next_signed() + 1.0) * 0.5,
            trail_accum: 0.0,
            bounced_once: false,
            restitution: if is_shotgun { 0.6 } else { 0.4 * water_scale },
        });
        self.break_seed.set(seed);
    }

    pub(crate) fn replay_explosion_sprays(&mut self, draws: &[u32]) {
        let sprays = self.particle_sprays.get_mut().iter_mut()
            .filter(|s| s.client_effect.as_deref().is_some_and(|name| name.starts_with(b"partExpl")));
        for (spray, &roll) in sprays.zip(draws) {
            spray.replay_draws = Some(roll);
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
            [1.; 4], time, self.impact_anims.mark_burn, angle.to_radians());
        for _ in 0..effects { rng.next_value(); }
        let mut frags = self.debris_fragments.borrow_mut();
        for _ in 0..count {
            let mut signed = || rng.next_value() as f32 * 3.051851e-5 - 0.5;
            let offset = signed() * 4. + 3.;
            let pos = std::array::from_fn(|i| origin[i] + normal[i] * offset);
            let vel = [signed() * 800., signed() * 800., signed() * 800. + 300.];
            rng.next_value(); // GrenadeDebris media variant
            let ttl = rng.next_value() as f32 * 3.051851e-5 * 3. + 5.;
            let angles = std::array::from_fn(|_| (rng.next_value() & 31) as f32);
            let mut angular = || rng.next_value() as f32 * 3.051851e-5 * 2. - 1.;
            let avel = [angular(), angular(), 0.];
            push_capped(&mut frags, 128, DebrisFragment {
                kind: DebrisKind::Explosion { base: pos, start: time, born: time, angles },
                pos, vel, angles, avel, ttl,
                trail_accum: 0., bounced_once: false, restitution: 0.3,
            });
        }
    }

    // ClientUpdateBouncingModelObject (0x10017480) only updates the render
    // pose on unobstructed ticks. A collision restarts the trajectory at
    // the hit point, preserving the previous pose for the current draw.
    pub(super) fn step_explosion_fragment(&self, f: &mut DebrisFragment, now: f32, dt: f32) {
        let DebrisKind::Explosion { base, start, born, angles } = &mut f.kind else { return };
        if f.vel == [0.; 3] { return; }
        let age = now - *start;
        let mut next = std::array::from_fn(|k| base[k] + age * f.vel[k]);
        next[2] -= 0.5 * self.gravity * age * age;
        if let Ok(hit) = self.trace_world_box(f.pos, next, [-2.; 3], [2.; 3]) && hit.fraction < 1. {
            f.vel[2] -= self.gravity * (age - dt + dt * hit.fraction);
            let dot = dot3(f.vel, hit.normal);
            for k in 0..3 {
                base[k] = f.pos[k] + (next[k] - f.pos[k]) * hit.fraction;
                f.vel[k] = (f.vel[k] - 2. * dot * hit.normal[k]) * f.restitution;
            }
            *start = now;
            if hit.all_solid || (hit.normal[2] > 0. && f.vel[2] < 40.) {
                f.vel = [0.; 3];
            }
        } else {
            f.pos = next;
            f.angles = std::array::from_fn(|k| angles[k] + (now - *born) * f.avel[k]);
        }
    }

    pub fn spawn_explosion_debris(&self, origin: [f32; 3], normal: [f32; 3], weapon_idx: usize) {
        let count = match weapon_idx {
            3 => 5,
            5 => 8,
            _ => return,
        };
        let n = normalize3_or(normal, [0.0, 0.0, 1.0]);
        self.spawn_randomized_fragments_along_normal(origin, n, count, |_| DebrisKind::Debris);
    }

    pub fn take_brass_sounds(&self) -> Vec<[f32; 3]> {
        std::mem::take(&mut *self.pending_brass_sounds.borrow_mut())
    }

    pub fn take_gib_sounds(&self) -> Vec<[f32; 3]> {
        std::mem::take(&mut *self.pending_gib_sounds.borrow_mut())
    }

    pub(super) fn spawn_randomized_fragments(&self, origin: [f32; 3], count: usize, kind_fn: impl FnMut(usize) -> DebrisKind) {
        self.spawn_randomized_fragments_along_normal(origin, [0.0, 0.0, 1.0], count, kind_fn);
    }

    pub(super) fn spawn_randomized_fragments_along_normal(
        &self,
        origin: [f32; 3],
        normal: [f32; 3],
        count: usize,
        mut kind_fn: impl FnMut(usize) -> DebrisKind,
    ) {
        let mut frags = self.debris_fragments.borrow_mut();
        let mut seed = self.break_seed.get();
        let mut next_unit = || lcg_unit_f32(&mut seed) - 0.5;
        for i in 0..count {
            let n_off = (next_unit() * 4.0) + 3.0;
            let vx = (next_unit() * 2.0) * 400.0;
            let vy = (next_unit() * 2.0) * 400.0;
            let vz = (next_unit() * 2.0) * 400.0 + 300.0;
            let ttl = (next_unit() + 0.5) * 3.0 + 5.0;
            push_capped(&mut frags, 128, DebrisFragment {
                kind: kind_fn(i),
                pos: [
                    origin[0] + normal[0] * n_off,
                    origin[1] + normal[1] * n_off,
                    origin[2] + normal[2] * n_off,
                ],
                vel: [vx, vy, vz],
                angles: [next_unit() * 360.0, next_unit() * 360.0, next_unit() * 360.0],
                avel: [next_unit() * 360.0, next_unit() * 360.0, next_unit() * 360.0],
                ttl,
                trail_accum: 0.06,
                bounced_once: false,
                restitution: 0.3,
            });
        }
        self.break_seed.set(seed);
    }

    /// Spawn player gib fragments (`PlayerDie` `0x10116d40`, `ClientSpawnRandomMovingModelsFromList` `0x10011ec0`).
    /// Copy a dead player into the 4-slot `bodyque` ring buffer, matching OG
    /// `InitializeBodyQuePool` (`0x10117010`) and `CopyPlayerToBodyQue` (`0x101175c0`).
    /// `corpse->flDmg` is set to `now + g_cvar_bodyque_time.numeric_value` (`10.0f` default;
    /// static `.data` at `0x10188aac` is `1.0f` before `ConsoleVariableRegister` parses `"10"`),
    /// after which `CorpseThink` (`0x10117240`) calls `ResetPlayerAnimationAndModelState`.
    pub fn spawn_player_corpse(&mut self, feet: [f32; 3], cam_yaw: f32, time_sec: f32, initial_age: f32) {
        self.spawn_player_corpse_with_health(feet, cam_yaw, time_sec, initial_age, 0, false);
    }

    /// Copy a dead player into the 4-slot `bodyque` ring buffer with `body->flHealth = raw_health + 60`,
    /// matching `CopyPlayerToBodyQue` (`0x101175c0`).
    pub fn spawn_player_corpse_with_health(
        &mut self,
        feet: [f32; 3],
        cam_yaw: f32,
        time_sec: f32,
        initial_age: f32,
        raw_health: i32,
        is_robot: bool,
    ) {
        let variant = (self.player_corpse_cursor % 6) as u8;
        self.spawn_player_corpse_with_health_and_variant(
            feet, cam_yaw, time_sec, initial_age, variant, raw_health, is_robot,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn spawn_player_corpse_with_health_and_variant(
        &mut self,
        feet: [f32; 3],
        cam_yaw: f32,
        time_sec: f32,
        initial_age: f32,
        death_variant: u8,
        raw_health: i32,
        is_robot: bool,
    ) {
        self.push_bodyque_corpse(
            feet, [0.0; 3], false, cam_yaw + 90.0, time_sec, initial_age,
            death_variant % 6, raw_health, is_robot, None, [0; 8], None,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn spawn_player_corpse_with_state(
        &mut self,
        feet: [f32; 3],
        velocity: [f32; 3],
        on_ground: bool,
        cam_yaw: f32,
        time_sec: f32,
        initial_age: f32,
        death_variant: u8,
        raw_health: i32,
        is_robot: bool,
        body_group_levels: [u8; 8],
        weapon: usize,
    ) {
        self.push_bodyque_corpse(
            feet, velocity, on_ground, cam_yaw + 90.0, time_sec, initial_age,
            death_variant % 6, raw_health, is_robot, None, body_group_levels, Some(weapon),
        );
    }

    /// Insert a dead player or bot entity into the 4-slot `bodyque` ring buffer
    /// (`CopyPlayerToBodyQue` `0x101175c0`, `g_cvar_bodyque_time` default `10.0s`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn push_bodyque_corpse(
        &mut self,
        feet: [f32; 3],
        velocity: [f32; 3],
        on_ground: bool,
        entity_yaw: f32,
        time_sec: f32,
        initial_age: f32,
        death_variant: u8,
        raw_health: i32,
        is_robot: bool,
        bot_model_index: Option<usize>,
        body_group_levels: [u8; 8],
        weapon: Option<usize>,
    ) {
        const PLAYER_BODYQUE_SIZE: usize = 4;
        const PLAYER_CORPSE_LIFETIME_SEC: f32 = 10.0;
        let slot = self.player_corpse_cursor % PLAYER_BODYQUE_SIZE;
        let corpse = PlayerCorpse {
            weapon,
            // Local deaths already start the pool in the death camera.
            flow_pending: bot_model_index.is_some(),
            feet,
            velocity,
            on_ground,
            yaw: entity_yaw,
            death_time: time_sec - initial_age,
            despawn_time: time_sec + PLAYER_CORPSE_LIFETIME_SEC,
            death_variant,
            health: (raw_health + 60).max(1),
            is_robot,
            gibbed_now: false,
            bot_model_index,
            body_group_levels,
        };
        if slot < self.player_corpses.len() {
            self.player_corpses[slot] = corpse;
        } else {
            self.player_corpses.push(corpse);
        }
        self.player_corpse_cursor = self.player_corpse_cursor.wrapping_add(1);
    }

    /// Step `bodyque` corpse toss physics matching OG `EntityMoveWithGravityAndCollision`
    /// (`0x1004b720`, `bMovement_type == 6`), `ApplyEntityVerticalGravityStep` (`0x1004ad00`),
    /// and `CorpseTouch` (`0x10117160` `SURF_SKY` removal).
    pub(super) fn step_player_corpses(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 || self.player_corpses.is_empty() {
            return;
        }
        let gravity = self.gravity;
        let mut remove_indices = Vec::new();
        for i in 0..self.player_corpses.len() {
            let (start, v0, on_ground) = {
                let c = &self.player_corpses[i];
                (c.feet, c.velocity, c.on_ground)
            };
            if on_ground {
                continue;
            }
            let mut v1 = v0;
            v1[2] -= gravity * dt;
            let delta = [
                dt * (v0[0] + v1[0]) * 0.5,
                dt * (v0[1] + v1[1]) * 0.5,
                dt * (v0[2] + v1[2]) * 0.5,
            ];
            let mut end = [start[0] + delta[0], start[1] + delta[1], start[2] + delta[2]];
            let Ok(mut hit) = self.trace_player_box(start, end, &[]) else {
                continue;
            };
            if hit.fraction == 0.0 {
                let retry_end = [start[0] + dt * v0[0], start[1] + dt * v0[1], start[2] + dt * v0[2]];
                if let Ok(retry_hit) = self.trace_player_box(start, retry_end, &[]) {
                    if retry_hit.fraction == 1.0 {
                        let c = &mut self.player_corpses[i];
                        c.feet = retry_end;
                        c.velocity = v1;
                        continue;
                    }
                    hit = retry_hit;
                    end = retry_end;
                }
            }
            let new_feet = [
                start[0] + (end[0] - start[0]) * hit.fraction,
                start[1] + (end[1] - start[1]) * hit.fraction,
                start[2] + (end[2] - start[2]) * hit.fraction,
            ];
            if hit.fraction < 1.0 {
                // CorpseTouch (0x10117160): SURF_SKY immediately frees the corpse.
                if self.trace_world_sky_hit(start, end) {
                    remove_indices.push(i);
                    continue;
                }
                // ClipVelocityVector (0x1011f980) with overbounce = 1.0 for bMovement_type == 6:
                // only clip when velocity moves into the plane (dot(vel, normal) < 0.0).
                let n = hit.normal;
                let backoff = v1[0] * n[0] + v1[1] * n[1] + v1[2] * n[2];
                let mut clipped = if backoff < 0.0 {
                    [
                        v1[0] - n[0] * backoff,
                        v1[1] - n[1] * backoff,
                        v1[2] - n[2] * backoff,
                    ]
                } else {
                    v1
                };
                for axis in &mut clipped {
                    if axis.abs() < 0.1 {
                        *axis = 0.0;
                    }
                }
                let mut landed = false;
                if n[2] > 0.7 {
                    let vn = clipped[0] * n[0] + clipped[1] * n[1] + clipped[2] * n[2];
                    if n[2] == 1.0 || vn / n[2] < 60.0 {
                        landed = true;
                        clipped = [0.0; 3];
                    }
                }
                let c = &mut self.player_corpses[i];
                c.feet = new_feet;
                c.velocity = clipped;
                c.on_ground = landed;
            } else {
                let c = &mut self.player_corpses[i];
                c.feet = new_feet;
                c.velocity = v1;
            }
        }
        for i in remove_indices.into_iter().rev() {
            self.player_corpses.remove(i);
        }
    }

    /// Hitscan damage against `bodyque` corpses (`bSolid_type = 2`, `flTakedamage = 2.0`).
    /// Reducing `corpse.health <= 0` triggers `SpawnPlayerCorpseAndResetModel` (`BodyQueDie`, `0x10117560`).
    pub fn damage_player_corpses_ray(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max: f32,
        damage: i32,
    ) -> Option<([f32; 3], bool)> {
        self.damage_player_corpses_ray_ex(start, dir, max, damage).map(|(hit, is_robot, _)| (hit, is_robot))
    }

    pub(super) fn apply_corpse_ray_damage(
        &mut self,
        index: usize,
        hit_pos: [f32; 3],
        dir: [f32; 3],
        damage: i32,
    ) -> (bool, bool) {
        let is_robot = self.player_corpses[index].is_robot;
        self.player_corpses[index].health -= damage;
        let gibbed = if self.player_corpses[index].health <= 0 {
            self.player_corpses[index].health = 0;
            self.player_corpses[index].gibbed_now = true;
            self.splatter_blood_nearby(hit_pos, dir, is_robot);
            true
        } else {
            false
        };
        (is_robot, gibbed)
    }

    /// Hitscan damage against `bodyque` corpses returning `(hit_pos, is_robot, gibbed_now)`.
    pub(super) fn damage_player_corpses_ray_ex(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max: f32,
        damage: i32,
    ) -> Option<([f32; 3], bool, bool)> {
        let length = dir.iter().map(|x| x * x).sum::<f32>().sqrt();
        if !length.is_finite() || length < 1e-6 || max <= 0.0 || damage <= 0 {
            return None;
        }
        let dir = dir.map(|x| x / length);
        let wall = self.trace_ray(start, dir, max).map(|p| {
            (0..3).map(|i| (p[i] - start[i]).powi(2)).sum::<f32>().sqrt()
        }).unwrap_or(max);
        let (index, distance) = self.player_corpses.iter().enumerate()
            .filter(|(_, c)| c.health > 0)
            .filter_map(|(i, c)| player_ray_distance(start, dir, c.feet, wall).map(|d| (i, d)))
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        let hit_pos = std::array::from_fn(|i| start[i] + dir[i] * distance);
        let (is_robot, gibbed) = self.apply_corpse_ray_damage(index, hit_pos, dir, damage);
        Some((hit_pos, is_robot, gibbed))
    }

    /// Splash damage against `bodyque` corpses (`CopyPlayerToBodyQue` / `BodyQueDie`).
    pub fn damage_player_corpses_splash(&mut self, origin: [f32; 3], radius: f32, damage: i32) {
        if !radius.is_finite() || radius <= 0.0 || damage <= 0 {
            return;
        }
        let rad_sq = radius * radius;
        let inv_rad_sq = 1.0 / rad_sq;
        let mut hits = Vec::new();
        for (idx, corpse) in self.player_corpses.iter().enumerate() {
            if corpse.health <= 0 {
                continue;
            }
            let mins = [corpse.feet[0] - 16.0, corpse.feet[1] - 16.0, corpse.feet[2]];
            let maxs = [corpse.feet[0] + 16.0, corpse.feet[1] + 16.0, corpse.feet[2] + PLAYER_HEIGHT];
            let (center, dist_sq) = super::sim::aabb_closest_point_dist_sq(origin, mins, maxs);
            if !dist_sq.is_finite() || dist_sq >= rad_sq {
                continue;
            }
            let amount = ((rad_sq - dist_sq) * inv_rad_sq * damage as f32) as i32;
            if amount <= 0 {
                continue;
            }
            if !self.check_damage_trace_to_actor(origin, mins, maxs) {
                continue;
            }
            hits.push((idx, center, amount));
        }
        let mut splatters = Vec::new();
        for (idx, center, amount) in hits {
            let corpse = &mut self.player_corpses[idx];
            corpse.health -= amount;
            if corpse.health <= 0 {
                corpse.health = 0;
                corpse.gibbed_now = true;
                let delta: [f32; 3] = std::array::from_fn(|i| center[i] - origin[i]);
                let distance = delta.iter().map(|x| x * x).sum::<f32>().sqrt();
                let dir = if distance > 1e-4 { delta.map(|v| v / distance) } else { [0.0, 0.0, 1.0] };
                splatters.push((center, dir, corpse.is_robot));
            }
        }
        for (center, dir, is_robot) in splatters {
            self.splatter_blood_nearby(center, dir, is_robot);
        }
    }

    /// Telefrag overlapping `bodyque` corpses (`KillEntitiesInTeleporterBox` `0x10119ca0`, 1000 dmg).
    pub fn telefrag_player_corpses_at(&mut self, feet: [f32; 3]) {
        let mut splatters = Vec::new();
        for corpse in &mut self.player_corpses {
            if corpse.health <= 0 {
                continue;
            }
            let overlap_xy = (corpse.feet[0] - feet[0]).abs() < PLAYER_RADIUS * 2.0
                && (corpse.feet[1] - feet[1]).abs() < PLAYER_RADIUS * 2.0;
            let overlap_z = corpse.feet[2] < feet[2] + PLAYER_HEIGHT && corpse.feet[2] + PLAYER_HEIGHT > feet[2];
            if overlap_xy && overlap_z {
                corpse.health = 0;
                corpse.gibbed_now = true;
                splatters.push((corpse.feet, corpse.is_robot));
            }
        }
        for (cfeet, is_robot) in splatters {
            self.splatter_blood_nearby([cfeet[0], cfeet[1], cfeet[2] + PLAYER_HEIGHT * 0.5], [0.0, 0.0, -1.0], is_robot);
        }
    }

    /// Remove and return `(feet, is_robot)` for `bodyque` corpses gibbed since the last poll
    /// (`SpawnPlayerCorpseAndResetModel` calls `ResetPlayerAnimationAndModelState`).
    pub fn take_gibbed_corpses(&mut self) -> Vec<([f32; 3], bool)> {
        let mut gibbed = Vec::new();
        self.player_corpses.retain(|c| {
            if c.gibbed_now {
                gibbed.push((c.feet, c.is_robot));
                false
            } else {
                true
            }
        });
        gibbed
    }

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
                    time_sec, self.impact_anims.mark_bullet, degrees.to_radians());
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
            let len = (dx * dx + dy * dy + dz * dz).sqrt();
            if len <= 1e-4 {
                return;
            }
            let dir = [dx / len, dy / len, dz / len];
            // Matches ClientSpawnRandomCurvedSpriteAndMark (0x10017ef0):
            // P1 = start + dir * (len * 0.5) (_DAT_10156454),
            // P2 = start + dir * (len * 0.25) (_DAT_10156440).
            let p1 = [pos[0] + dir[0] * (len * 0.5), pos[1] + dir[1] * (len * 0.5), pos[2] + dir[2] * (len * 0.5)];
            let p2 = [pos[0] + dir[0] * (len * 0.25), pos[1] + dir[1] * (len * 0.25), pos[2] + dir[2] * (len * 0.25)];
            let mut seed = self.break_seed.get();
            let mut next_rand = || match &mut replay {
                Some(rng) => rng.next_value(),
                None => (lcg_next(&mut seed) >> 16) & 0x7fff,
            };
            let pitch_yaw = |v: [f32; 3]| -> (f32, f32) {
                let horiz = (v[0] * v[0] + v[1] * v[1]).sqrt();
                let pitch = if horiz < 1e-6 {
                    if v[2] > 0.0 { -90.0 } else { 90.0 }
                } else {
                    (-v[2]).atan2(horiz).to_degrees()
                };
                let yaw = v[1].atan2(v[0]).to_degrees();
                (pitch, yaw)
            };
            let angles_to_up = |pitch_deg: f32, yaw_deg: f32, roll_deg: f32| -> [f32; 3] {
                let (sp, cp) = pitch_deg.to_radians().sin_cos();
                let (sy, cy) = yaw_deg.to_radians().sin_cos();
                let (sr, cr) = roll_deg.to_radians().sin_cos();
                [
                    cr * sp * cy - sr * (-sy),
                    cr * sp * sy - sr * cy,
                    cr * cp,
                ]
            };
            let (base_pitch, base_yaw) = pitch_yaw(dir);
            let roll1 = ((next_rand() as f32) * 3.051_851e-5 - 0.5) * 2.0 * 360.0;
            let n1 = angles_to_up(base_pitch, base_yaw, roll1);
            let roll2 = ((next_rand() as f32) * 3.051_851e-5 - 0.5) * 2.0 * 360.0;
            let n2 = angles_to_up(base_pitch, base_yaw, roll2);
            let v1 = [
                ((next_rand() as f32) * 0.004_272_591_3 + 12.0) * n1[0],
                ((next_rand() as f32) * 0.004_272_591_3 + 12.0) * n1[1],
                ((next_rand() as f32) * 0.004_272_591_3 + 12.0) * n1[2],
            ];
            let v2 = [
                (12.0 - (next_rand() as f32) * 0.004_272_591_3) * n2[0],
                (12.0 - (next_rand() as f32) * 0.004_272_591_3) * n2[1],
                (12.0 - (next_rand() as f32) * 0.004_272_591_3) * n2[2],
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
            [1.; 4], time_sec, self.impact_anims.mark_hb, degrees.to_radians());
    }

    fn push_hb_wave(&self, origin: [f32; 3], normal: [f32; 3], time_sec: f32, r0: u32, r1: u32) {
        let Some((_, frames)) = self.impact_anims.hb_wave.as_ref() else { return; };
        let Some(&tex_id) = frames.first().filter(|&&id| id != 0) else { return; };
        let n = normalize3_or(normal, [0.0, 0.0, 1.0]);
        let mut waves = self.hb_waves.borrow_mut();
        push_capped(&mut waves, 128, ExpandingSurfaceWave {
            origin,
            normal: n,
            rot_angle: pool_angle(r0),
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
                            let d = [p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]];
                            let u = dot3(d, right) * inv_2r + 0.5;
                            let v = dot3(d, up) * inv_2r + 0.5;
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
            (roll as f32 / 32767.0) * std::f32::consts::TAU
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
                self.last_time.get(), tex_id, angle_deg.to_radians());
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
        if tex_id == 0 || radius <= 0.0 {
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
            self.clip_surface_mark_polys(origin, normal, radius, rot_angle)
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
            lifetime: 200.0 + if flow.is_some() { PoolGrowth::DURATION } else { 0.0 },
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
    (roll as f32 * f32::from_bits(0x3bb4_0168)).to_radians()
}
