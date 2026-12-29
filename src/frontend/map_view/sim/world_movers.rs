//! Contents, speakers, PVS, triggers, light grid/dlights, lifts, breakables, and surface flares.

use super::*;
use super::super::types::*;
use super::super::*;

impl LoadedMap {

    pub fn point_contents(&self, point: [f32; 3]) -> u32 {
        let contents_at = |p, node| self.collision.find_point_leaf(p, node).ok()
            .and_then(|leaf| self.collision.point_contents_in_leaf(leaf, p).ok()).unwrap_or(0);
        let mut contents = contents_at(point, self.first_node);
        for lift in &self.lifts {
            let local = std::array::from_fn(|i| point[i] - lift.direction[i] * lift.offset);
            if (0..3).all(|i| local[i] >= lift.bounds_min[i] && local[i] <= lift.bounds_max[i]) {
                contents |= contents_at(local, lift.first_node);
            }
        }
        for rot in &self.rotators {
            let local = rot.local_point(point, self.rotator_time);
            if (0..3).all(|i| local[i] >= rot.bounds_min[i] && local[i] <= rot.bounds_max[i]) {
                contents |= contents_at(local, rot.first_node);
            }
        }
        contents
    }

    pub fn point_in_liquid(&self, point: [f32; 3]) -> bool {
        (self.point_contents(point) & CONTENTS_LIQUID_MASK) != 0
    }

    /// Liquid immersion level matching `EntityUpdateWaterContentsAndTransitionSound` (`0x1004b6b0`):
    /// `0` = dry, `1` = feet, `2` = waist, `3` = eyes submerged.
    pub fn player_water_level(&self, feet: [f32; 3]) -> u8 {
        if !self.point_in_liquid([feet[0], feet[1], feet[2] + 1.0]) {
            return 0;
        }
        // CheckPlayerWaterLevel (101220a0) samples half the view height.
        if !self.point_in_liquid([feet[0], feet[1], feet[2] + PLAYER_EYE_HEIGHT * 0.5]) {
            return 1;
        }
        if !self.point_in_liquid([feet[0], feet[1], feet[2] + PLAYER_EYE_HEIGHT]) {
            return 2;
        }
        3
    }

    pub fn player_eyes_in_water(&self, feet: [f32; 3]) -> bool {
        (self.point_contents([feet[0], feet[1], feet[2] + PLAYER_EYE_HEIGHT]) & CONTENTS_WATER) != 0
    }

    pub fn player_on_ladder(&self, feet: [f32; 3]) -> bool {
        (self.box_contents(feet, PLAYER_RADIUS + 4.0, PLAYER_HEIGHT) & CONTENTS_LADDER) != 0
    }

    pub fn take_last_break_sound(&mut self) -> Option<String> {
        self.last_break_sound.take()
    }

    pub fn take_powerup_respawned(&mut self) -> bool {
        std::mem::take(&mut self.powerup_respawned)
    }

    pub fn take_due_thunder(&self, time: f32) -> Option<f32> {
        let lightning = self.sky.as_ref()?.lightning.as_ref()?;
        let mut rt = lightning.borrow_mut();
        let idx = rt.pending_thunder.iter().position(|&(t, _)| t <= time)?;
        Some(rt.pending_thunder.remove(idx).1)
    }

    /// Step `target_speaker` (`CSSoundEmitter`) entities matching `SoundEmitterInitOnSpawn`
    /// (`0x1014b500`), `SoundEmitterThink` (`0x1014b6b0`), and `SoundEmitterSelectWeightedSound` (`0x1014b720`).
    pub fn step_target_speakers(&mut self, listener: [f32; 3], dt: f32) -> (Vec<SpeakerSoundEvent>, Vec<SpeakerSoundEvent>) {
        let (one_shots, mut active_loops) = step_target_speaker_list(&mut self.target_speakers, listener, dt);
        for (noise, gain, pos_opt) in &mut active_loops {
            let Some(pos) = *pos_opt else { continue; };
            let is_pvs_gated = self.target_speakers.iter().any(|s| {
                s.pvs_gated && s.origin == pos && s.noises.first().is_some_and(|n| n.eq_ignore_ascii_case(noise))
            });
            if !is_pvs_gated {
                continue;
            }
            if !self.clusters_visible(listener, pos) {
                *gain = 0.0;
                continue;
            }
            let d = [pos[0] - listener[0], pos[1] - listener[1], pos[2] - listener[2]];
            let dist = len3(d);
            if dist > 128.0 {
                let dir = [d[0] / dist, d[1] / dist, d[2] / dist];
                if self.trace_ray(listener, dir, dist - 8.0).is_some() {
                    *gain = if dist > 384.0 { 0.0 } else { *gain * 0.25 };
                }
            }
        }
        active_loops.retain(|(_, g, _)| *g > 0.01);
        (one_shots, active_loops)
    }

    /// True BSP cluster + area portal visibility check (`SVisibility` PVS bitset + `WorldAreAreasConnected`).
    pub fn clusters_visible(&self, from_pos: [f32; 3], to_pos: [f32; 3]) -> bool {
        self.clusters_visible_with_portals(from_pos, to_pos, true)
    }

    pub fn clusters_visible_with_portals(&self, from_pos: [f32; 3], to_pos: [f32; 3], use_portals: bool) -> bool {
        let Some(vis) = &self.visibility else { return true; };
        let Ok(leaf1) = self.collision.find_point_leaf(from_pos, self.first_node) else { return true; };
        let Ok(leaf2) = self.collision.find_point_leaf(to_pos, self.first_node) else { return true; };
        let (Some(l1), Some(l2)) = (self.collision.leaves.get(leaf1), self.collision.leaves.get(leaf2)) else {
            return true;
        };
        vis.is_visible(l1.cluster, l2.cluster) && (!use_portals || self.area_portals.areas_connected(l1.area, l2.area))
    }

    /// Resolve `(cluster, area)` once for a PVS origin point; `None` means no visibility culling.
    pub(in crate::frontend::map_view) fn pvs_source_leaf(&self, from_pos: [f32; 3]) -> Option<(i32, i32)> {
        self.visibility.as_ref()?;
        let leaf = self.collision.find_point_leaf(from_pos, self.first_node).ok()?;
        let l = self.collision.leaves.get(leaf)?;
        if l.cluster < 0 {
            return None;
        }
        Some((l.cluster, l.area))
    }

    /// Resolve raw `(cluster, area)` including negative clusters, matching `clusters_visible_with_portals`.
    pub(in crate::frontend::map_view) fn raw_point_leaf(&self, from_pos: [f32; 3]) -> Option<(i32, i32)> {
        self.visibility.as_ref()?;
        let leaf = self.collision.find_point_leaf(from_pos, self.first_node).ok()?;
        let l = self.collision.leaves.get(leaf)?;
        Some((l.cluster, l.area))
    }

    /// PVS + area-portal check against a pre-resolved raw `(cluster, area)` leaf.
    pub(in crate::frontend::map_view) fn point_visible_from_raw_leaf(
        &self,
        src: Option<(i32, i32)>,
        to_pos: [f32; 3],
        use_portals: bool,
    ) -> bool {
        let (Some((src_cluster, src_area)), Some(vis)) = (src, self.visibility.as_ref()) else {
            return true;
        };
        let Ok(leaf) = self.collision.find_point_leaf(to_pos, self.first_node) else {
            return true;
        };
        let Some(l) = self.collision.leaves.get(leaf) else {
            return true;
        };
        vis.is_visible(src_cluster, l.cluster) && (!use_portals || self.area_portals.areas_connected(src_area, l.area))
    }

    /// Fast PVS + area-portal check against a pre-resolved `(cluster, area)` source leaf.
    pub(in crate::frontend::map_view) fn point_visible_from_leaf(&self, src: Option<(i32, i32)>, to_pos: [f32; 3], use_portals: bool) -> bool {
        let (Some((src_cluster, src_area)), Some(vis)) = (src, self.visibility.as_ref()) else {
            return true;
        };
        let Ok(leaf) = self.collision.find_point_leaf(to_pos, self.first_node) else {
            return true;
        };
        let Some(l) = self.collision.leaves.get(leaf) else {
            return true;
        };
        vis.is_visible(src_cluster, l.cluster) && (!use_portals || self.area_portals.areas_connected(src_area, l.area))
    }

    /// Check whether a world-space surface (center + sampled vertices nudged along `normal`)
    /// has any sample in a PVS-visible cluster/area. Solid samples (`cluster < 0`) are ignored
    /// if at least one air sample exists; if no air sample exists, conservatively returns `true`.
    pub(in crate::frontend::map_view) fn surface_pvs_visible_from_leaf(
        &self,
        src: Option<(i32, i32)>,
        surf: &LoadedSurface,
        world_normal: [f32; 3],
        rotator: Option<&RotatingBrush>,
        lift_translation: [f32; 3],
        time_sec: f32,
        use_portals: bool,
    ) -> bool {
        let (Some((src_cluster, src_area)), Some(vis)) = (src, self.visibility.as_ref()) else {
            return true;
        };
        let nudge = [world_normal[0] * 2.0, world_normal[1] * 2.0, world_normal[2] * 2.0];
        let mut saw_air_sample = false;
        let check = |mut p: [f32; 3], saw_air: &mut bool| -> bool {
            if let Some(rot) = rotator {
                p = rot.transform_point(p, time_sec);
            }
            p[0] += lift_translation[0] + nudge[0];
            p[1] += lift_translation[1] + nudge[1];
            p[2] += lift_translation[2] + nudge[2];
            let Ok(leaf) = self.collision.find_point_leaf(p, self.first_node) else {
                return true;
            };
            let Some(l) = self.collision.leaves.get(leaf) else {
                return true;
            };
            if l.cluster < 0 {
                return false;
            }
            *saw_air = true;
            vis.is_visible(src_cluster, l.cluster) && (!use_portals || self.area_portals.areas_connected(src_area, l.area))
        };
        if check(surf.center, &mut saw_air_sample) {
            return true;
        }
        let vcount = surf.vertices.len();
        if vcount > 0 {
            let step = (vcount / 8).max(1);
            let mut i = 0;
            while i < vcount {
                if check(surf.vertices[i].position, &mut saw_air_sample) {
                    return true;
                }
                i += step;
            }
        }
        !saw_air_sample
    }

    pub fn trigger_sonic_preshot(&self, time_sec: f32) {
        self.sonic_preshot_start.set(Some(time_sec));
    }

    /// Toggle `client_effect` / `map_effect` instances matching `targetname` (`TriggerTargetEntitiesUse` `0x10112500`).
    pub fn trigger_targets(&mut self, target: &str) {
        self.trigger_targets_depth(target, 0);
    }

    pub(in crate::frontend::map_view) fn trigger_targets_depth(&mut self, target: &str, depth: u8) {
        if depth >= 8 {
            return;
        }
        let key = target.to_ascii_lowercase();
        for pb in &mut self.poly_blends {
            if pb.targetname.as_deref() == Some(key.as_str()) {
                pb.enabled = !pb.enabled;
            }
        }
        for flare in &mut self.map_effect_flares {
            if flare.targetname.as_deref() == Some(key.as_str()) {
                flare.enabled = !flare.enabled;
            }
        }
        for spray in self.particle_sprays.borrow_mut().iter_mut() {
            if spray.targetname.as_deref() == Some(key.as_str()) {
                spray.enabled = !spray.enabled;
            }
        }
        let mut toggled_light = false;
        for style in &mut self.light_styles {
            if style.targetname.as_deref() == Some(key.as_str()) {
                style.on = !style.on;
                toggled_light = true;
            }
        }
        for hurt in &mut self.hurts {
            if hurt.targetname.as_deref() == Some(key.as_str()) {
                hurt.active = !hurt.active;
                if !hurt.toggleable {
                    hurt.targetname = None;
                }
            }
        }
        for lift in &mut self.lifts {
            if lift.targetname.as_deref() == Some(key.as_str()) {
                match lift.phase {
                    LiftPhase::Bottom | LiftPhase::Down => {
                        let was_bottom = lift.phase == LiftPhase::Bottom;
                        lift.phase = LiftPhase::Up;
                        if was_bottom && let Some(path) = &lift.sounds.sound_start {
                            let center = std::array::from_fn(|i| {
                                (lift.bounds_min[i] + lift.bounds_max[i]) * 0.5 + lift.direction[i] * lift.offset
                            });
                            self.rotator_one_shots.push((path.clone(), center));
                        }
                    }
                    LiftPhase::Waiting(_) => lift.phase = LiftPhase::Waiting(3.0),
                    LiftPhase::Up => {}
                }
            }
        }
        for rot in &mut self.rotators {
            if rot.targetname.as_deref() != Some(key.as_str()) {
                continue;
            }
            if rot.door_target_angle.is_some() {
                // DoorOnUse (0x10070260) -> StartDoorMotionTowardSecondEndpoint (0x10070500).
                match rot.door_phase {
                    LiftPhase::Bottom | LiftPhase::Down => {
                        let was_bottom = rot.door_phase == LiftPhase::Bottom;
                        rot.door_phase = LiftPhase::Up;
                        rot.active = true;
                        if was_bottom && let Some(path) = &rot.sounds.sound_start {
                            self.rotator_one_shots.push((path.clone(), rot.origin));
                        }
                    }
                    LiftPhase::Waiting(_) if rot.door_wait >= 0.0 => {
                        rot.door_phase = LiftPhase::Waiting(rot.door_wait);
                    }
                    _ => {}
                }
            }
        }
        if toggled_light {
            self.lightmaps_dirty.set(true);
        }
        for spk in &mut self.target_speakers {
            if spk.targetname.as_deref() == Some(key.as_str()) {
                // `SoundEmitterPlayOrToggle` (0x1014b460):
                // - non-looping (`spawnflags & 3 == 0`): fire weighted one-shot immediately
                // - looping (`spawnflags & 3 != 0`): toggle active loop state
                if (spk.spawnflags & 3) == 0 {
                    spk.next_play_time = 0.0;
                } else {
                    spk.loop_active = !spk.loop_active;
                }
            }
        }
        let mut relay_targets = Vec::new();
        for relay in &self.trigger_relays {
            if relay.targetname == key {
                if relay.delay > 0.0 {
                    self.pending_triggers.push(PendingTrigger {
                        target: relay.target.clone(),
                        fire_time: self.rotator_time + relay.delay,
                    });
                } else {
                    relay_targets.push(relay.target.clone());
                }
            }
        }
        for next in relay_targets {
            self.trigger_targets_depth(&next, depth + 1);
        }
    }

    /// Sample `SLightGrid` + active `dlights` in `0..255` float space matching
    /// `SampleWorldAndDynamicLightingAtPoint` (`0x20049420`). Ambient is clamped to
    /// `nIdentity_light_byte` (`255.0`); direct stays unclamped for per-vertex shading.
    pub(in crate::frontend::map_view) fn sample_light_grid_and_dlights_255(
        &self,
        pos: [f32; 3],
        dlights: &[([f32; 3], f32, [f32; 3])],
        ambient_scale: f32,
        direct_scale: f32,
    ) -> ([f32; 3], [f32; 3], [f32; 3]) {
        let (mut amb, mut dir_col, mut ldir) = if let Some(grid) = &self.light_grid {
            let mut idx = [0usize; 3];
            let mut step = [1usize; 3];
            let mut frac = [0.0f32; 3];
            for i in 0..3 {
                let v = (pos[i] - grid.origin[i]) * grid.inv_size[i];
                let fl = v.floor() as isize;
                frac[i] = (v - fl as f32).clamp(0.0, 1.0);
                if fl < 0 {
                    idx[i] = 0;
                    step[i] = if grid.dims[i] > 1 { 1 } else { 0 };
                } else if fl as usize >= grid.dims[i].saturating_sub(1) {
                    idx[i] = grid.dims[i].saturating_sub(1);
                    step[i] = 0;
                } else {
                    idx[i] = fl as usize;
                }
            }
            let sy = grid.dims[0];
            let sz = grid.dims[0] * grid.dims[1];
            let mut a = [0.0f32; 3];
            let mut d = [0.0f32; 3];
            let mut dv = [0.0f64; 3];
            let mut total_w = 0.0f64;
            for corner in 0..8usize {
                let mut w = 1.0f64;
                let mut ci = idx[0] + idx[1] * sy + idx[2] * sz;
                for (axis, &f) in frac.iter().enumerate() {
                    if (corner & (1 << axis)) != 0 {
                        w *= f64::from(f);
                        ci += match axis { 0 => step[0], 1 => step[1] * sy, _ => step[2] * sz };
                    } else {
                        w *= 1.0_f64 - f64::from(f);
                    }
                }
                if let Some(p) = grid.points.get(ci)
                    && (p[0] as u16 + p[1] as u16 + p[2] as u16) != 0
                {
                    total_w += w;
                    for k in 0..3 {
                        a[k] = (f64::from(p[k]) * w + f64::from(a[k])) as f32;
                        d[k] = (f64::from(p[k + 3]) * w + f64::from(d[k])) as f32;
                    }
                    // SampleWorldAndDynamicLightingAtPoint (20049420) advances
                    // 256 slots for cosine, wrapping at the table boundary.
                    // Keep dx on x87 f64 while spilling dy to f32 (0x200496a2..0x200496dc).
                    let lat = usize::from(p[6]) * 4;
                    let lng = usize::from(p[7]) * 4;
                    let sin = &super::super::WAVE_SINE;
                    let dx = f64::from(sin[(lng + 256) & 1023]) * f64::from(sin[lat]);
                    let dy = (f64::from(sin[lng]) * f64::from(sin[lat])) as f32;
                    let dz = sin[(lat + 256) & 1023];
                    dv[0] += dx * w;
                    dv[1] += f64::from(dy) * w;
                    dv[2] += f64::from(dz) * w;
                }
            }
            if total_w > 0.0 && total_w < 0.99 {
                let inv = 1.0_f64 / total_w;
                for k in 0..3 {
                    a[k] = (inv * f64::from(a[k])) as f32;
                    d[k] = (inv * f64::from(d[k])) as f32;
                }
            }
            // r_AmbientLightScale, r_DirectLightScale.
            for k in 0..3 {
                a[k] *= ambient_scale;
                d[k] *= direct_scale;
            }
            let dv_len = ((dv[0] * dv[0] + dv[1] * dv[1]) + dv[2] * dv[2]).sqrt();
            let dir_n = if dv_len == 0.0 {
                [0.0; 3]
            } else {
                // 0x20049802..0x20049823: spill inv to f32 without rounding st(0).
                let inv_f64 = 1.0_f64 / dv_len;
                let inv_f32 = inv_f64 as f32;
                [
                    (inv_f64 * dv[0]) as f32,
                    (f64::from(inv_f32) * dv[1]) as f32,
                    (f64::from(inv_f32) * dv[2]) as f32,
                ]
            };
            (a, d, dir_n)
        } else {
            // SampleWorldAndDynamicLightingAtPoint (0x20049420) fallback when nLight_grid_point_count == 0:
            // ambient = 150.0 * flIdentity_light (+ 32.0 floor below), direct = 150.0 * flIdentity_light.
            ([150.0; 3], [150.0; 3], self.sun_dir)
        };
        for k in 0..3 {
            amb[k] += 32.0;
        }
        let d_mag = ((f64::from(dir_col[0]) * f64::from(dir_col[0])
            + f64::from(dir_col[1]) * f64::from(dir_col[1]))
            + f64::from(dir_col[2]) * f64::from(dir_col[2]))
            .sqrt();
        let mut w0 = (d_mag * f64::from(ldir[0])) as f32;
        let mut w1 = (d_mag * f64::from(ldir[1])) as f32;
        let mut w2 = d_mag * f64::from(ldir[2]);
        for &(lpos, lrad, lcol) in dlights {
            let mut dx = lpos[0] - pos[0];
            let mut dy = lpos[1] - pos[1];
            let mut dz = lpos[2] - pos[2];
            let mut dist = (dx * dx + dy * dy + dz * dz).sqrt();
            if dist != 0.0 {
                let inv_dist = 1.0 / dist;
                dx *= inv_dist;
                dy *= inv_dist;
                dz *= inv_dist;
            }
            if dist < 16.0 {
                dist = 16.0;
            }
            let contrib = (lrad * lrad * 16.0) / (dist * dist);
            dir_col[0] = contrib * lcol[0] + dir_col[0];
            dir_col[1] = contrib * lcol[1] + dir_col[1];
            dir_col[2] = contrib * lcol[2] + dir_col[2];
            w0 = dx * contrib + w0;
            w1 = dy * contrib + w1;
            w2 = f64::from(dz * contrib + w2 as f32);
        }
        // OG clamps only ambient to nIdentity_light_byte (255); direct stays unclamped
        // until ambient + max(0, dot(N, L)) * direct is clamped per vertex in ComputeDirectionalVertexColor.
        for k in 0..3 {
            amb[k] = amb[k].min(255.0);
        }
        // SampleWorldAndDynamicLightingAtPoint (0x20049bc2..0x20049c24): keep w2 and inv_f64 on x87.
        let wlen = (w2 * w2 + f64::from(w1) * f64::from(w1) + f64::from(w0) * f64::from(w0)).sqrt();
        ldir = if wlen == 0.0 {
            [0.0; 3]
        } else {
            let inv = 1.0_f64 / wlen;
            [
                (inv * f64::from(w0)) as f32,
                (inv * f64::from(w1)) as f32,
                (inv * w2) as f32,
            ]
        };
        (amb, dir_col, ldir)
    }

    /// Sample `SLightGrid` + active `dlights` (`SampleWorldAndDynamicLightingAtPoint` `0x20049420`).
    pub(in crate::frontend::map_view) fn sample_light_grid_and_dlights_scaled(
        &self,
        pos: [f32; 3],
        dlights: &[([f32; 3], f32, [f32; 3])],
        ambient_scale: f32,
        direct_scale: f32,
    ) -> ([f32; 3], [f32; 3], [f32; 3]) {
        let (amb, dir_col, ldir) = self.sample_light_grid_and_dlights_255(pos, dlights, ambient_scale, direct_scale);
        (amb.map(|v| (v / 255.0).max(0.0)), dir_col.map(|v| (v / 255.0).max(0.0)), ldir)
    }

    pub fn gravity(&self) -> f32 {
        self.gravity
    }

    pub fn ground_surface_info(&self, feet: [f32; 3]) -> ([f32; 3], u32, Option<SurfaceMaterial>) {
        let start = [feet[0], feet[1], feet[2] + 2.0];
        let end = [feet[0], feet[1], feet[2] - 24.0];
        let min = [-PLAYER_RADIUS, -PLAYER_RADIUS, 0.0];
        let max = [PLAYER_RADIUS, PLAYER_RADIUS, 4.0];
        let mut best_frac = 1.0f32;
        let mut best_tex = None;
        let mut best_normal = [0.0, 0.0, 1.0];
        if let Ok((hit, tex)) = self.collision.trace_world_brush_texture_info(
            start, end, min, max, self.first_node, CONTENTS_SOLID_MASK,
        ) {
            if hit.fraction < best_frac {
                best_frac = hit.fraction;
                best_tex = tex;
                best_normal = hit.normal;
            }
        }
        for patch in &self.patch_collision {
            if let Some(hit) = patch.trace_box(start, end, min, max)
                && hit.fraction < best_frac
            {
                best_frac = hit.fraction;
                best_tex = None;
                best_normal = hit.normal;
            }
        }
        for lift in &self.lifts {
            let shift = lift.translation();
            let ls = std::array::from_fn(|i| start[i] - shift[i]);
            let le = std::array::from_fn(|i| end[i] - shift[i]);
            if let Ok((hit, tex)) = self.collision.trace_world_brush_texture_info(
                ls, le, min, max, lift.first_node, CONTENTS_SOLID_MASK,
            ) {
                if hit.fraction < best_frac {
                    best_frac = hit.fraction;
                    best_tex = tex;
                    best_normal = hit.normal;
                }
            }
        }
        let tex_idx = best_tex.and_then(|ti| usize::try_from(ti).ok());
        let flags = tex_idx
            .and_then(|idx| self.surface_flags.get(idx).copied())
            .unwrap_or(0);
        let mat = tex_idx.and_then(|idx| self.surface_materials.get(idx).copied().flatten());
        (best_normal, flags, mat)
    }

    pub fn ground_surface_material(&self, feet: [f32; 3]) -> Option<SurfaceMaterial> {
        self.ground_surface_info(feet).2
    }

    pub fn ground_surface_sounds(&self, feet: [f32; 3]) -> Option<&SurfaceMaterialSounds> {
        let start = [feet[0], feet[1], feet[2] + 2.0];
        let end = [feet[0], feet[1], feet[2] - 24.0];
        let min = [-PLAYER_RADIUS, -PLAYER_RADIUS, 0.0];
        let max = [PLAYER_RADIUS, PLAYER_RADIUS, 4.0];
        let mut best_frac = 1.0f32;
        let mut best_tex = None;
        if let Ok((hit, tex)) = self.collision.trace_world_brush_texture_info(
            start, end, min, max, self.first_node, CONTENTS_SOLID_MASK,
        ) && hit.fraction < best_frac {
            best_frac = hit.fraction;
            best_tex = tex;
        }
        for patch in &self.patch_collision {
            if let Some(hit) = patch.trace_box(start, end, min, max)
                && hit.fraction < best_frac
            {
                best_frac = hit.fraction;
                best_tex = None;
            }
        }
        for lift in &self.lifts {
            let shift = lift.translation();
            let ls = std::array::from_fn(|i| start[i] - shift[i]);
            let le = std::array::from_fn(|i| end[i] - shift[i]);
            if let Ok((hit, tex)) = self.collision.trace_world_brush_texture_info(
                ls, le, min, max, lift.first_node, CONTENTS_SOLID_MASK,
            ) && hit.fraction < best_frac {
                best_frac = hit.fraction;
                best_tex = tex;
            }
        }
        let tex_idx = best_tex.and_then(|ti| usize::try_from(ti).ok())?;
        self.surface_material_sounds.get(tex_idx)?.as_ref()
    }

    pub fn take_rotator_sounds(&mut self) -> (Vec<RotatorSoundEvent>, Vec<RotatorSoundEvent>) {
        let one_shots = std::mem::take(&mut self.rotator_one_shots);
        let loops = self.rotators.iter().filter_map(|rot| {
            let path = if rot.active {
                rot.sounds.sound_run.as_ref()
            } else {
                rot.sounds.sound_idle.as_ref()
            }?;
            Some((path.clone(), rot.origin))
        }).collect();
        (one_shots, loops)
    }

    // Dedicated level clock starts at 1.0; initial corner lookup and departure
    // each schedule a 0.1 s think (100723d0, 100728c0). No player triggers.
    pub(in crate::frontend::map_view) fn warm_trace_lifts(&mut self, time: f32, dt: f64) -> Result<(), &'static str> {
        if self.lifts.is_empty() { return Ok(()); }
        let frames = ((time as f64 - 1.2) / dt).round().max(0.);
        if frames > 1_000_000. {
            return Err("launch time requires too many mover frames");
        }
        for _ in 0..frames as u32 {
            self.step_lifts(&mut [1e6; 3], &mut [0.0; 3], dt as f32);
        }
        Ok(())
    }

    pub fn step_brush_frame(&mut self, feet: &mut [f32; 3], velocity: &mut [f32; 3],
        time: f32, dt: f32) -> DoorSounds {
        self.set_brush_server_time(time);
        let elapsed = (time - 1.2).clamp(0.0, dt);
        let elapsed = if elapsed > dt - 1e-5 { dt } else { elapsed };
        self.advance_lifts(feet, velocity, dt, elapsed)
    }

    /// Multi-player lift/door/train step: advances each mover once across all living human
    /// actors (`(feet, velocity, alive)`) plus bots. Returns `(DoorSounds, per_actor_crush_damage)`.
    pub fn step_brush_frame_multi(
        &mut self,
        actors: &mut [([f32; 3], [f32; 3], bool)],
        time: f32,
        dt: f32,
    ) -> (DoorSounds, Vec<i32>) {
        self.set_brush_server_time(time);
        let elapsed = (time - 1.2).clamp(0.0, dt);
        let elapsed = if elapsed > dt - 1e-5 { dt } else { elapsed };
        if !dt.is_finite() || dt <= 0.0 {
            return (DoorSounds::default(), vec![0; actors.len()]);
        }
        // Trigger pass checks all living actors and bots.
        let living_feet: Vec<[f32; 3]> = actors
            .iter()
            .filter(|(_, _, alive)| *alive)
            .map(|(f, _, _)| *f)
            .collect();
        self.activate_lift_triggers_multi(&living_feet);

        // Motion pass: advance once with a representative slice of living actors.
        let mut per_actor = vec![0i32; actors.len()];
        let sounds = if let Some(first_idx) = actors.iter().position(|(_, _, alive)| *alive) {
            let (mut f0, mut v0, _) = actors[first_idx];
            // Step once using the first living actor to preserve exact single-player lift dynamics,
            // then apply carry/crush checks to any additional living actors.
            let prev_offsets: Vec<f32> = self.lifts.iter().map(|l| l.offset).collect();
            let prev_phases: Vec<LiftPhase> = self.lifts.iter().map(|l| l.phase).collect();
            let s = self.advance_lifts_motion(&mut f0, &mut v0, dt, elapsed, true);
            actors[first_idx].0 = f0;
            actors[first_idx].1 = v0;
            if s.crush_damage > 0 {
                per_actor[first_idx] = s.crush_damage;
            }
            for (idx, (feet, vel, alive)) in actors.iter_mut().enumerate() {
                if !*alive || idx == first_idx {
                    continue;
                }
                for (li, lift) in self.lifts.iter().enumerate() {
                    if !lift.waypoints.is_empty() {
                        continue;
                    }
                    let delta_off = lift.offset - prev_offsets[li];
                    if delta_off.abs() <= 1e-5 && lift.phase == prev_phases[li] {
                        continue;
                    }
                    let prev_top = lift.bounds_max[2] - 1.0 + prev_offsets[li];
                    let new_top = lift.bounds_max[2] - 1.0 + lift.offset;
                    let overlaps_xy = feet[0] + PLAYER_RADIUS > lift.bounds_min[0]
                        && feet[0] - PLAYER_RADIUS < lift.bounds_max[0]
                        && feet[1] + PLAYER_RADIUS > lift.bounds_min[1]
                        && feet[1] - PLAYER_RADIUS < lift.bounds_max[1];
                    if overlaps_xy && vel[2] <= 0.0 && feet[2] >= prev_top - 2.0 && feet[2] <= prev_top + 1.0 {
                        feet[2] = new_top;
                    } else if overlaps_xy
                        && feet[2] < lift.bounds_max[2] + lift.offset
                        && feet[2] + PLAYER_HEIGHT > lift.bounds_min[2] + lift.offset
                        && lift.damage > 0.0
                    {
                        per_actor[idx] = per_actor[idx].max(lift.damage.round() as i32);
                    }
                }
            }
            s
        } else {
            // Zero living human actors: still advance lifts/trains/doors and bots once!
            let mut sentinel_feet = [1e9f32; 3];
            let mut sentinel_vel = [0.0f32; 3];
            self.advance_lifts_motion(&mut sentinel_feet, &mut sentinel_vel, dt, elapsed, true)
        };
        (sounds, per_actor)
    }

    fn activate_lift_triggers_multi(&mut self, human_feet: &[[f32; 3]]) {
        const ABSBOX_PAD: f32 = 2.0;
        let in_box = |feet: [f32; 3], tmin: [f32; 3], tmax: [f32; 3]| {
            feet[0] + PLAYER_RADIUS + ABSBOX_PAD >= tmin[0]
                && feet[0] - PLAYER_RADIUS - ABSBOX_PAD <= tmax[0]
                && feet[1] + PLAYER_RADIUS + ABSBOX_PAD >= tmin[1]
                && feet[1] - PLAYER_RADIUS - ABSBOX_PAD <= tmax[1]
                && feet[2] - ABSBOX_PAD <= tmax[2]
                && feet[2] + PLAYER_HEIGHT + ABSBOX_PAD >= tmin[2]
        };
        let bot_positions: Vec<[f32; 3]> = self.bots.iter()
            .filter(|b| b.health > 0)
            .map(|b| b.feet)
            .collect();
        for lift in &mut self.lifts {
            if !lift.waypoints.is_empty() {
                continue;
            }
            let now = lift.door_time;
            if now + 1e-5 < lift.trigger_cooldown_until {
                continue;
            }
            let triggered = human_feet
                .iter()
                .copied()
                .chain(bot_positions.iter().copied())
                .any(|f| {
                    in_box(f, lift.trigger_min, lift.trigger_max)
                        || lift.extra_triggers.iter().any(|&(tmin, tmax)| in_box(f, tmin, tmax))
                });
            if !triggered {
                continue;
            }
            lift.trigger_cooldown_until = now + lift.trigger_cooldown_sec;
            let wait_time = if lift.wait < 0.0 || (lift.spawnflags & 0x20 != 0) {
                f32::INFINITY
            } else {
                lift.wait
            };
            match lift.phase {
                LiftPhase::Bottom | LiftPhase::Down => {
                    lift.phase = LiftPhase::Up;
                    lift.door_correction = None;
                    lift.door_leg = Some((now + (lift.distance - lift.offset) / lift.speed, lift.offset));
                }
                LiftPhase::Waiting(_) => {
                    if wait_time.is_finite() {
                        lift.phase = LiftPhase::Waiting(wait_time);
                        lift.door_leg = Some((now + wait_time, lift.distance));
                    }
                }
                LiftPhase::Up => {}
            }
        }
    }

    /// Advance each lift once, triggered by and carrying all living actors.
    pub fn step_lifts(&mut self, feet: &mut [f32; 3], velocity: &mut [f32; 3], dt: f32) -> DoorSounds {
        self.activate_lift_triggers(*feet);
        self.advance_lifts_motion(feet, velocity, dt, dt, true)
    }

    /// Synchronize each lift's `door_time` clock to the simulation start time.
    pub fn set_lift_time(&mut self, time: f32) {
        if time.is_finite() && time >= 0.0 {
            for lift in &mut self.lifts {
                lift.door_time = time;
            }
        }
    }

    /// OG frame-order motion pass (runs before player movement).
    pub fn step_lifts_og_motion(&mut self, feet: &mut [f32; 3], velocity: &mut [f32; 3], dt: f32) -> DoorSounds {
        self.advance_lifts_motion(feet, velocity, dt, dt, false)
    }

    /// OG frame-order trigger pass (runs after player movement).
    pub fn step_lifts_og_triggers(&mut self, feet: [f32; 3]) {
        self.activate_lift_triggers(feet);
    }

    fn activate_lift_triggers(&mut self, player_feet: [f32; 3]) {
        // ServerWorldLinkObject (0x10059c40) expands every entity's absbox by ±1.0, and
        // ServerWorldCollectAreaObjectsRecursive (0x10059230) compares both expanded boxes
        // inclusively (2.0 total padding per axis).
        const ABSBOX_PAD: f32 = 2.0;
        let in_box = |feet: [f32; 3], tmin: [f32; 3], tmax: [f32; 3]| {
            feet[0] + PLAYER_RADIUS + ABSBOX_PAD >= tmin[0]
                && feet[0] - PLAYER_RADIUS - ABSBOX_PAD <= tmax[0]
                && feet[1] + PLAYER_RADIUS + ABSBOX_PAD >= tmin[1]
                && feet[1] - PLAYER_RADIUS - ABSBOX_PAD <= tmax[1]
                && feet[2] - ABSBOX_PAD <= tmax[2]
                && feet[2] + PLAYER_HEIGHT + ABSBOX_PAD >= tmin[2]
        };
        let bot_positions: Vec<[f32; 3]> = self.bots.iter()
            .filter(|b| b.health > 0)
            .map(|b| b.feet)
            .collect();
        for lift in &mut self.lifts {
            if !lift.waypoints.is_empty() {
                continue;
            }
            let now = lift.door_time;
            if now + 1e-5 < lift.trigger_cooldown_until {
                continue;
            }
            let triggered = std::iter::once(player_feet)
                .chain(bot_positions.iter().copied())
                .any(|f| {
                    in_box(f, lift.trigger_min, lift.trigger_max)
                        || lift.extra_triggers.iter().any(|&(tmin, tmax)| in_box(f, tmin, tmax))
                });
            if !triggered {
                continue;
            }
            lift.trigger_cooldown_until = now + lift.trigger_cooldown_sec;
            let wait_time = if lift.wait < 0.0 || (lift.spawnflags & 0x20 != 0) {
                f32::INFINITY
            } else {
                lift.wait
            };
            // DoorOnUse (0x10070260) -> StartDoorMotionTowardSecondEndpoint (0x10070500).
            match lift.phase {
                LiftPhase::Bottom | LiftPhase::Down => {
                    lift.phase = LiftPhase::Up;
                    lift.door_correction = None;
                    lift.door_leg = Some((now + (lift.distance - lift.offset) / lift.speed, lift.offset));
                }
                LiftPhase::Waiting(_) => {
                    if wait_time.is_finite() {
                        lift.phase = LiftPhase::Waiting(wait_time);
                        lift.door_leg = Some((now + wait_time, lift.distance));
                    }
                }
                LiftPhase::Up => {}
            }
        }
    }

    fn advance_lifts(&mut self, feet: &mut [f32; 3], velocity: &mut [f32; 3], dt: f32, train_dt: f32) -> DoorSounds {
        self.activate_lift_triggers(*feet);
        self.advance_lifts_motion(feet, velocity, dt, train_dt, true)
    }

    fn advance_lifts_motion(&mut self, feet: &mut [f32; 3], velocity: &mut [f32; 3], dt: f32, train_dt: f32, _pre_triggered: bool) -> DoorSounds {
        if !dt.is_finite() || dt <= 0.0 { return DoorSounds::default(); }
        let collision = &self.collision;
        let patch_collision = &self.patch_collision;
        let first_node = self.first_node;
        let mut actors: Vec<(&mut [f32; 3], &mut [f32; 3])> = vec![(feet, velocity)];
        actors.extend(self.bots.iter_mut().filter(|bot| bot.health > 0)
            .map(|bot| (&mut bot.feet, &mut bot.velocity)));
        let mut sounds = DoorSounds::default();
        let mut triggered_targets: Vec<String> = Vec::new();
        for lift in &mut self.lifts {
            if !lift.waypoints.is_empty() {
                let dt = train_dt;
                if dt <= 1e-6 { continue; }
                lift.damage_cooldown = (lift.damage_cooldown - dt).max(0.0);
                let prev_bounds_min = lift.bounds_min;
                let prev_bounds_max = lift.bounds_max;
                let prev_distance = lift.distance;
                let prev_direction = lift.direction;
                let prev_offset = lift.offset;
                let prev_waypoint_idx = lift.waypoint_idx;
                let prev_waypoint_wait = lift.waypoint_wait;
                let prev_leg = lift.train_leg;
                let prev_correction = lift.correction;
                let now = lift.train_time;
                lift.train_time += dt;
                let old_translation = lift.translation();
                let old_cur_max: [f32; 3] = std::array::from_fn(|i| prev_bounds_max[i] + prev_direction[i] * prev_offset);
                let set_leg_from = |lift: &mut Lift| {
                    let after_idx = (lift.waypoint_idx + 1) % lift.waypoints.len();
                    let cur_wp = lift.waypoints[lift.waypoint_idx].pos;
                    let next_wp = lift.waypoints[after_idx].pos;
                    let delta = [next_wp[0] - cur_wp[0], next_wp[1] - cur_wp[1], next_wp[2] - cur_wp[2]];
                    let dist = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt().max(1.0);
                    lift.direction = [delta[0] / dist, delta[1] / dist, delta[2] / dist];
                    lift.distance = dist;
                    lift.offset = 0.0;
                };
                let depart_from_current = |lift: &mut Lift| {
                    let prev_idx = lift.waypoint_idx;
                    let next_idx = (prev_idx + 1) % lift.waypoints.len();
                    if lift.waypoints[next_idx].teleport {
                        let tp = lift.waypoints[next_idx].pos;
                        let step_delta = [
                            tp[0] - lift.waypoints[prev_idx].pos[0],
                            tp[1] - lift.waypoints[prev_idx].pos[1],
                            tp[2] - lift.waypoints[prev_idx].pos[2],
                        ];
                        lift.bounds_min = std::array::from_fn(|i| lift.bounds_min[i] + step_delta[i]);
                        lift.bounds_max = std::array::from_fn(|i| lift.bounds_max[i] + step_delta[i]);
                        lift.waypoint_idx = next_idx;
                    }
                    set_leg_from(lift);
                };
                let mut teleported = false;
                let center = [
                    (lift.bounds_min[0] + lift.bounds_max[0]) * 0.5 + lift.direction[0] * lift.offset,
                    (lift.bounds_min[1] + lift.bounds_max[1]) * 0.5 + lift.direction[1] * lift.offset,
                    (lift.bounds_min[2] + lift.bounds_max[2]) * 0.5 + lift.direction[2] * lift.offset,
                ];
                if lift.waypoint_wait > 0.0 {
                    let deadline = lift.train_leg.map_or(now + lift.waypoint_wait, |leg| leg.0);
                    if let Some((until, speed)) = lift.correction {
                        if lift.train_time + 0.001 >= until {
                            lift.correction = None;
                            lift.offset = 0.;
                        } else {
                            lift.offset += speed * dt;
                        }
                    }
                    lift.waypoint_wait = (deadline - lift.train_time).max(0.);
                    if lift.waypoint_wait <= 0.001 {
                        lift.waypoint_wait = 0.0;
                        let prev_idx = lift.waypoint_idx;
                        let next_idx = (prev_idx + 1) % lift.waypoints.len();
                        teleported = lift.waypoints[next_idx].teleport;
                        depart_from_current(lift);
                        let start = deadline.max(now).min(lift.train_time);
                        lift.offset = (lift.train_time - start) * lift.speed;
                        lift.train_leg = Some((start + lift.distance / lift.speed, lift.translation()));
                        if let Some(path) = &lift.sounds.sound_start {
                            sounds.one_shots.push((path.clone(), center));
                        }
                    } else if let Some(path) = &lift.sounds.sound_idle {
                        sounds.active_loops.push((path.clone(), center));
                    }
                } else {
                    let old = lift.offset;
                    // StepMoverTowardTarget (10073870) schedules a final
                    // tenth of a second only if integration left a residual.
                    // Track the origin separately: accumulating displacement
                    // from zero loses float rounding at the model origin.
                    let (deadline, mut origin) = lift.train_leg.unwrap_or_else(|| {
                        (now + (lift.distance - old) / lift.speed, lift.translation())
                    });
                    let excess = (lift.train_time - deadline).clamp(0., dt);
                    let elapsed = dt - excess;
                    for i in 0..3 { origin[i] += lift.direction[i] * lift.speed * elapsed; }
                    lift.train_leg = Some((deadline, origin));
                    lift.offset = (old + lift.speed * elapsed).min(lift.distance);
                    if lift.train_time + 0.001 >= deadline {
                        let prev_idx = lift.waypoint_idx;
                        let dest_idx = (prev_idx + 1) % lift.waypoints.len();
                        let step_delta = [
                            lift.waypoints[dest_idx].pos[0] - lift.waypoints[prev_idx].pos[0],
                            lift.waypoints[dest_idx].pos[1] - lift.waypoints[prev_idx].pos[1],
                            lift.waypoints[dest_idx].pos[2] - lift.waypoints[prev_idx].pos[2],
                        ];
                        lift.bounds_min = std::array::from_fn(|i| lift.bounds_min[i] + step_delta[i]);
                        lift.bounds_max = std::array::from_fn(|i| lift.bounds_max[i] + step_delta[i]);
                        lift.waypoint_idx = dest_idx;
                        lift.train_leg = None;
                        let wait = lift.waypoints[dest_idx].wait;
                        if wait > 0.0 {
                            lift.offset = 0.0;
                            let exact = (0..3).all(|i| origin[i] == lift.bounds_min[i] - lift.initial_bounds_min[i]);
                            let arrival = lift.train_time.min(deadline);
                            let until = arrival + if exact { 0. } else { 0.1 };
                            if !exact {
                                let residual = (0..3).map(|i| (lift.bounds_min[i] - lift.initial_bounds_min[i] - origin[i]) * lift.direction[i]).sum::<f32>();
                                lift.correction = Some((until, residual * 10.));
                                lift.offset = -residual + excess * residual * 10.;
                            }
                            lift.train_leg = Some((until + wait, origin));
                            lift.waypoint_wait = until + wait - lift.train_time;
                            if let Some(path) = &lift.sounds.sound_stop {
                                sounds.one_shots.push((path.clone(), center));
                            }
                        } else {
                            let next_idx = (dest_idx + 1) % lift.waypoints.len();
                            teleported = lift.waypoints[next_idx].teleport;
                            depart_from_current(lift);
                            if let Some(path) = &lift.sounds.sound_start {
                                sounds.one_shots.push((path.clone(), center));
                            }
                        }
                    } else if let Some(path) = &lift.sounds.sound_run {
                        sounds.active_loops.push((path.clone(), center));
                    }
                }
                // Match OG EntityMovePusherChain (0x1004b3c0) + EntityTryPushMoveWithRollback (0x1004aec0)
                // + HandleTrainBlockedDamage (0x10072970):
                // push actors caught by or riding on the moving train; if blocked against solid world
                // geometry (or unable to clear the train), roll back and apply dmg every 0.5s.
                let new_translation = lift.translation();
                let delta_move: [f32; 3] = std::array::from_fn(|i| new_translation[i] - old_translation[i]);
                let moved = !teleported && delta_move.iter().any(|v| v.abs() > 1e-5);
                if moved {
                    let cur_min: [f32; 3] = std::array::from_fn(|i| lift.bounds_min[i] + lift.direction[i] * lift.offset);
                    let cur_max: [f32; 3] = std::array::from_fn(|i| lift.bounds_max[i] + lift.direction[i] * lift.offset);
                    let prev_cur_min: [f32; 3] = std::array::from_fn(|i| prev_bounds_min[i] + prev_direction[i] * prev_offset);
                    let mut saved_actors: Vec<(usize, [f32; 3])> = Vec::new();
                    let mut blocked = false;
                    let world_solid_at = |f: [f32; 3]| -> bool {
                        let wmin = [f[0] - PLAYER_RADIUS, f[1] - PLAYER_RADIUS, f[2] + 1.0];
                        let wmax = [f[0] + PLAYER_RADIUS, f[1] + PLAYER_RADIUS, f[2] + PLAYER_HEIGHT - 1.0];
                        (collision.box_contents(wmin, wmax, first_node).unwrap_or(0) & CONTENTS_SOLID_MASK != 0)
                            || patch_collision.iter().any(|p| p.overlaps(wmin, wmax))
                    };
                    let train_solid_at = |f: [f32; 3], shift: [f32; 3], bmin: [f32; 3], bmax: [f32; 3]| -> bool {
                        let wmin = [f[0] - PLAYER_RADIUS, f[1] - PLAYER_RADIUS, f[2] + 1.0];
                        let wmax = [f[0] + PLAYER_RADIUS, f[1] + PLAYER_RADIUS, f[2] + PLAYER_HEIGHT - 1.0];
                        if !(0..3).all(|i| wmax[i] > bmin[i] && wmin[i] < bmax[i]) {
                            return false;
                        }
                        let lmin: [f32; 3] = std::array::from_fn(|i| wmin[i] - shift[i]);
                        let lmax: [f32; 3] = std::array::from_fn(|i| wmax[i] - shift[i]);
                        collision.box_contents(lmin, lmax, lift.first_node).unwrap_or(0) & CONTENTS_SOLID_MASK != 0
                    };
                    for idx in 0..actors.len() {
                        let feet = *actors[idx].0;
                        let overlaps_old_xy = feet[0] + PLAYER_RADIUS > prev_cur_min[0]
                            && feet[0] - PLAYER_RADIUS < old_cur_max[0]
                            && feet[1] + PLAYER_RADIUS > prev_cur_min[1]
                            && feet[1] - PLAYER_RADIUS < old_cur_max[1];
                        let riding = overlaps_old_xy
                            && actors[idx].1[2] <= 0.0
                            && feet[2] >= old_cur_max[2] - 2.0
                            && feet[2] <= old_cur_max[2] + 1.0;
                        let hit_by_moved = train_solid_at(feet, new_translation, cur_min, cur_max);
                        if !riding && !hit_by_moved {
                            continue;
                        }
                        let pushed: [f32; 3] = std::array::from_fn(|i| feet[i] + delta_move[i]);
                        if world_solid_at(pushed) || train_solid_at(pushed, new_translation, cur_min, cur_max) {
                            blocked = true;
                            break;
                        }
                        saved_actors.push((idx, feet));
                        *actors[idx].0 = pushed;
                    }
                    if blocked {
                        for (idx, old_feet) in saved_actors.into_iter().rev() {
                            *actors[idx].0 = old_feet;
                        }
                        lift.bounds_min = prev_bounds_min;
                        lift.bounds_max = prev_bounds_max;
                        lift.distance = prev_distance;
                        lift.direction = prev_direction;
                        lift.offset = prev_offset;
                        lift.waypoint_idx = prev_waypoint_idx;
                        lift.waypoint_wait = prev_waypoint_wait;
                        lift.train_leg = prev_leg;
                        lift.correction = prev_correction;
                        lift.train_time = now;
                        if lift.damage > 0.0 && lift.damage_cooldown <= 0.0 {
                            lift.damage_cooldown = 0.5;
                            sounds.crush_damage = sounds.crush_damage.max(lift.damage.round() as i32);
                        }
                    }
                }
                continue;
            }
            let top = lift.bounds_max[2] - 1.0 + lift.offset;
            let wait_time = if lift.wait < 0.0 || (lift.spawnflags & 0x20 != 0) {
                f32::INFINITY
            } else {
                lift.wait
            };
            let prev_time = lift.door_time;
            lift.door_time += dt;
            let waiting = matches!(lift.phase, LiftPhase::Waiting(_));
            let previous_phase = lift.phase;
            let old = lift.offset;
            match lift.phase {
                LiftPhase::Bottom => {}
                LiftPhase::Up => {
                    if let Some((until, corr_speed)) = lift.door_correction {
                        if lift.door_time + 0.001 >= until {
                            lift.door_correction = None;
                            lift.offset = lift.distance;
                            lift.phase = LiftPhase::Waiting(wait_time);
                            lift.door_leg = wait_time.is_finite().then_some((until + wait_time, lift.distance));
                        } else {
                            lift.offset += corr_speed * dt;
                        }
                    } else {
                        let (deadline, mut origin) = lift.door_leg.unwrap_or_else(|| {
                            (prev_time + (lift.distance - old) / lift.speed, old)
                        });
                        let excess = (lift.door_time - deadline).clamp(0.0, dt);
                        let elapsed = dt - excess;
                        origin += lift.speed * elapsed;
                        lift.door_leg = Some((deadline, origin));
                        lift.offset = origin.min(lift.distance);
                        if lift.door_time + 0.001 >= deadline {
                            let residual = lift.distance - origin;
                            let arrival = lift.door_time.min(deadline);
                            let residual_eps = (lift.distance * 1e-7).max(1e-6);
                            if residual.abs() > residual_eps && dt < 0.25 {
                                let until = arrival + 0.1;
                                let corr_speed = residual * 10.0;
                                lift.door_correction = Some((until, corr_speed));
                                lift.offset = origin + excess * corr_speed;
                            } else {
                                lift.offset = lift.distance;
                                lift.door_correction = None;
                                lift.phase = LiftPhase::Waiting(wait_time);
                                lift.door_leg = wait_time.is_finite().then_some((arrival + wait_time, lift.distance));
                            }
                        }
                    }
                }
                LiftPhase::Waiting(rem) => {
                    if wait_time.is_finite() {
                        let deadline = lift.door_leg.map_or(prev_time + rem, |l| l.0);
                        if lift.door_time + 0.001 >= deadline {
                            lift.phase = LiftPhase::Down;
                            let start = deadline.max(prev_time).min(lift.door_time);
                            let rem_dt = lift.door_time - start;
                            lift.offset = (lift.distance - lift.speed * rem_dt).max(0.0);
                            lift.door_leg = Some((start + lift.distance / lift.speed, lift.offset));
                            lift.door_correction = None;
                            if rem_dt * lift.speed >= lift.distance {
                                lift.offset = 0.0;
                                lift.phase = LiftPhase::Bottom;
                                lift.door_leg = None;
                            }
                        } else {
                            lift.phase = LiftPhase::Waiting((deadline - lift.door_time).max(0.0));
                        }
                    }
                }
                LiftPhase::Down => {
                    if let Some((until, corr_speed)) = lift.door_correction {
                        if lift.door_time + 0.001 >= until {
                            lift.door_correction = None;
                            lift.offset = 0.0;
                            lift.phase = LiftPhase::Bottom;
                            lift.door_leg = None;
                        } else {
                            lift.offset += corr_speed * dt;
                        }
                    } else {
                        let (deadline, mut origin) = lift.door_leg.unwrap_or_else(|| {
                            (prev_time + old / lift.speed, old)
                        });
                        let excess = (lift.door_time - deadline).clamp(0.0, dt);
                        let elapsed = dt - excess;
                        origin -= lift.speed * elapsed;
                        lift.door_leg = Some((deadline, origin));
                        lift.offset = origin.max(0.0);
                        if lift.door_time + 0.001 >= deadline {
                            let residual = -origin;
                            let arrival = lift.door_time.min(deadline);
                            let residual_eps = (lift.distance * 1e-7).max(1e-6);
                            if residual.abs() > residual_eps && dt < 0.25 {
                                let until = arrival + 0.1;
                                let corr_speed = residual * 10.0;
                                lift.door_correction = Some((until, corr_speed));
                                lift.offset = origin + excess * corr_speed;
                            } else {
                                lift.offset = 0.0;
                                lift.door_correction = None;
                                lift.phase = LiftPhase::Bottom;
                                lift.door_leg = None;
                            }
                        }
                    }
                }
            }
            let (bounds_min, bounds_max, direction) = (lift.bounds_min, lift.bounds_max, lift.direction);
            let pmin = [-PLAYER_RADIUS, -PLAYER_RADIUS, 0.0];
            let pmax = [PLAYER_RADIUS, PLAYER_RADIUS, PLAYER_HEIGHT];
            let base_shift: [f32; 3] = std::array::from_fn(|i| lift.bounds_min[i] - lift.initial_bounds_min[i]);
            let motion = |feet: &[f32; 3], velocity: &[f32; 3], offset: f32| {
                let overlaps = feet[0] + PLAYER_RADIUS >= bounds_min[0]
                    && feet[0] - PLAYER_RADIUS <= bounds_max[0]
                    && feet[1] + PLAYER_RADIUS >= bounds_min[1]
                    && feet[1] - PLAYER_RADIUS <= bounds_max[1];
                let on_recessed_floor = || -> bool {
                    if feet[2] < bounds_min[2] + old || feet[2] >= top - 2.0 {
                        return false;
                    }
                    let local_start: [f32; 3] = std::array::from_fn(|i| feet[i] - (base_shift[i] + direction[i] * old));
                    let local_end = [local_start[0], local_start[1], local_start[2] - 0.25];
                    collision
                        .trace_world_brushes(local_start, local_end, pmin, pmax, lift.first_node, CONTENTS_SOLID_MASK)
                        .is_ok_and(|hit| !hit.start_solid && hit.fraction < 1.0 && hit.normal[2] >= 0.7)
                };
                // Allow small positive 1.001 clip overbounce residual (<= 1.0) while riding.
                let riding = direction == [0.0, 0.0, 1.0] && overlaps && velocity[2] <= 1.0
                    && ((feet[2] >= top - 2.0 && feet[2] <= top + 0.25) || on_recessed_floor());
                let caught = !riding && direction == [0.0, 0.0, 1.0] && overlaps && offset > old
                    && feet[2] >= bounds_min[2] + old && feet[2] < top + offset - old
                    && {
                        let local: [f32; 3] = std::array::from_fn(|i| feet[i] - (base_shift[i] + direction[i] * offset));
                        collision
                            .trace_world_brushes(local, local, pmin, pmax, lift.first_node, CONTENTS_SOLID_MASK)
                            .map_or(true, |hit| hit.start_solid || hit.all_solid)
                    };
                // EntityTryPushMoveWithRollback (0x1004aec0) translates pushed entities by full delta_move.
                let z = feet[2] + offset - old;
                (riding, caught, z)
            };
            // Match OG EntityMovePusherChain (0x1004b3c0) + EntityTryPushMoveWithRollback
            // (0x1004aec0) + DoorOnBlocked (0x10070980) / HandleMoverBlockedEntity (0x10071240):
            // do not carry or crush an actor into static world geometry. Roll back, apply door
            // dmg (default 2.0 on func_door), and reverse direction unless spawnflags & 4.
            let mut blocked = false;
            if lift.offset > old {
                blocked = actors.iter().any(|(feet, velocity)| {
                    let (riding, caught, carried_z) = motion(feet, velocity, lift.offset);
                    let carried = riding || caught;
                    carried && [-PLAYER_RADIUS, 0.0, PLAYER_RADIUS].into_iter().any(|dx|
                    [-PLAYER_RADIUS, 0.0, PLAYER_RADIUS].into_iter().any(|dy| {
                        let point = [feet[0] + dx, feet[1] + dy, carried_z + PLAYER_HEIGHT - 1.0];
                        collision.find_point_leaf(point, first_node).ok()
                            .and_then(|leaf| collision.point_contents_in_leaf(leaf, point).ok())
                            .is_some_and(|contents| contents & CONTENTS_SOLID_MASK != 0)
                    }))
                });
            }
            if !blocked && lift.offset != old {
                let delta_move: [f32; 3] = std::array::from_fn(|i| direction[i] * (lift.offset - old));
                let new_translation = lift.translation();
                let cur_min: [f32; 3] = std::array::from_fn(|i| bounds_min[i] + direction[i] * lift.offset);
                let cur_max: [f32; 3] = std::array::from_fn(|i| bounds_max[i] + direction[i] * lift.offset);
                let world_solid_at = |f: [f32; 3]| -> bool {
                    let wmin = [f[0] - PLAYER_RADIUS, f[1] - PLAYER_RADIUS, f[2] + 1.0];
                    let wmax = [f[0] + PLAYER_RADIUS, f[1] + PLAYER_RADIUS, f[2] + PLAYER_HEIGHT - 1.0];
                    (collision.box_contents(wmin, wmax, first_node).unwrap_or(0) & CONTENTS_SOLID_MASK != 0)
                        || patch_collision.iter().any(|p| p.overlaps(wmin, wmax))
                };
                let mover_solid_at = |f: [f32; 3], shift: [f32; 3]| -> bool {
                    let wmin = [f[0] - PLAYER_RADIUS, f[1] - PLAYER_RADIUS, f[2] + 1.0];
                    let wmax = [f[0] + PLAYER_RADIUS, f[1] + PLAYER_RADIUS, f[2] + PLAYER_HEIGHT - 1.0];
                    if !(0..3).all(|i| wmax[i] > cur_min[i] && wmin[i] < cur_max[i]) {
                        return false;
                    }
                    let lmin: [f32; 3] = std::array::from_fn(|i| wmin[i] - shift[i]);
                    let lmax: [f32; 3] = std::array::from_fn(|i| wmax[i] - shift[i]);
                    collision.box_contents(lmin, lmax, lift.first_node).unwrap_or(0) & CONTENTS_SOLID_MASK != 0
                };
                blocked = actors.iter().any(|(feet, velocity)| {
                    let (riding, caught, _) = motion(feet, velocity, lift.offset);
                    let carried = riding || caught;
                    if carried {
                        return false;
                    }
                    if !mover_solid_at(**feet, new_translation) {
                        return false;
                    }
                    let pushed: [f32; 3] = std::array::from_fn(|i| feet[i] + delta_move[i]);
                    world_solid_at(pushed) || mover_solid_at(pushed, new_translation)
                });
            }
            if blocked {
                lift.offset = old;
                if lift.damage > 0.0 {
                    sounds.crush_damage = sounds.crush_damage.max(lift.damage.round() as i32);
                }
                if lift.spawnflags & 4 == 0 {
                    match lift.phase {
                        LiftPhase::Up => lift.phase = LiftPhase::Down,
                        LiftPhase::Down => lift.phase = LiftPhase::Up,
                        _ => {}
                    }
                }
            }
            // EntityTryPushMoveWithRollback (0x1004aec0) never modifies velocity on pushed entities.
            for (feet, velocity) in &mut actors {
                let (riding, caught, carried_z) = motion(feet, velocity, lift.offset);
                if riding || caught {
                    feet[2] = carried_z;
                }
            }
            let center = std::array::from_fn(|i| {
                (lift.bounds_min[i] + lift.bounds_max[i]) * 0.5 + lift.direction[i] * lift.offset
            });
            let was_moving = matches!(previous_phase, LiftPhase::Up | LiftPhase::Down);
            let moving = matches!(lift.phase, LiftPhase::Up | LiftPhase::Down);
            let moved = lift.offset != old;
            // Automatic sliding doors dispatch start on opening from Bottom and stop on closing to Bottom.
            // Triggered elevators/platforms (!lift.automatic) also dispatch start/stop at the top endpoint.
            let started_now = (previous_phase == LiftPhase::Bottom && (moving || moved))
                || (!lift.automatic && waiting && matches!(lift.phase, LiftPhase::Down))
                || (_pre_triggered && previous_phase == LiftPhase::Up && old == 0.0 && moved);
            let stopped_now = (lift.phase == LiftPhase::Bottom && (was_moving || moved))
                || (!lift.automatic && previous_phase == LiftPhase::Up && matches!(lift.phase, LiftPhase::Waiting(_)));
            sounds.started |= started_now;
            sounds.moving |= moving;
            sounds.stopped |= stopped_now;
            if started_now {
                if let Some(path) = &lift.sounds.sound_start {
                    sounds.one_shots.push((path.clone(), center));
                }
            }
            if stopped_now {
                if let Some(path) = &lift.sounds.sound_stop {
                    sounds.one_shots.push((path.clone(), center));
                }
            }
            let loop_sound = if moving {
                lift.sounds.sound_run.as_ref()
            } else {
                lift.sounds.sound_idle.as_ref()
            };
            if let Some(path) = loop_sound {
                sounds.active_loops.push((path.clone(), center));
            }
            let door_open = match lift.phase {
                LiftPhase::Bottom => (lift.spawnflags & 1) != 0,
                _ => true,
            };
            if door_open != lift.portal_open {
                lift.portal_open = door_open;
                if let Some((a1, a2)) = lift.portal_areas {
                    self.area_portals.set_portal(a1, a2, door_open);
                }
            }
            if let Some(target) = &lift.target {
                // Exact OG CSMGMDoorObject endpoint trigger bits:
                // 0x4000 = start opening (10070500), 0x1000 = finish opening / TOP (100706e0),
                // 0x8000 = start closing (10070330), 0x2000 = finish closing / BOTTOM (10070850).
                // Keep `(sf & 0xf000 == 0)` on open start for func_button / default triggers.
                let sf = lift.spawnflags;
                let open_started = (previous_phase == LiftPhase::Bottom && lift.phase == LiftPhase::Up)
                    || (_pre_triggered && previous_phase == LiftPhase::Up && old == 0.0 && moved);
                let close_started = waiting && lift.phase == LiftPhase::Down;
                let open_ended = previous_phase == LiftPhase::Up && matches!(lift.phase, LiftPhase::Waiting(_));
                let close_ended = previous_phase == LiftPhase::Down && lift.phase == LiftPhase::Bottom;
                let fire_open_start = open_started && ((sf & 0x4000 != 0) || (sf & 0xf000 == 0));
                let fire_close_start = close_started && (sf & 0x8000 != 0);
                let fire_open_end = open_ended && (sf & 0x1000 != 0);
                let fire_close_end = close_ended && (sf & 0x2000 != 0);
                if fire_open_start || fire_close_start || fire_open_end || fire_close_end {
                    triggered_targets.push(target.clone());
                }
            }
        }
        for target in triggered_targets {
            self.trigger_targets(&target);
        }
        sounds
    }

    pub fn point_solid(&self, point: [f32; 3]) -> bool {
        (self.point_contents(point) & CONTENTS_SOLID_MASK) != 0
    }

    /// Trace against unbroken `func_breakable` brushes along a ray, returning `(index, dist, hit_pos)`.
    pub fn trace_breakable_ray(
        &self,
        start: [f32; 3],
        dir: [f32; 3],
        max_dist: f32,
    ) -> Option<(usize, f32, [f32; 3])> {
        let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
        if !len.is_finite() || len < 1e-6 || !max_dist.is_finite() || max_dist <= 0.0 {
            return None;
        }
        let ndir = [dir[0] / len, dir[1] / len, dir[2] / len];
        let mut best: Option<(usize, f32)> = None;
        for (idx, brk) in self.breakables.iter().enumerate() {
            if brk.broken { continue; }
            let mut tmin = 0.0f32;
            let mut tmax = max_dist;
            let mut hit = true;
            for axis in 0..3 {
                if ndir[axis].abs() < 1e-6 {
                    if start[axis] < brk.bounds_min[axis] || start[axis] > brk.bounds_max[axis] {
                        hit = false;
                        break;
                    }
                } else {
                    let inv = 1.0 / ndir[axis];
                    let mut t1 = (brk.bounds_min[axis] - start[axis]) * inv;
                    let mut t2 = (brk.bounds_max[axis] - start[axis]) * inv;
                    if t1 > t2 { std::mem::swap(&mut t1, &mut t2); }
                    tmin = tmin.max(t1);
                    tmax = tmax.min(t2);
                    if tmin > tmax {
                        hit = false;
                        break;
                    }
                }
            }
            if hit && best.is_none_or(|(_, bt)| tmin < bt) {
                best = Some((idx, tmin));
            }
        }
        let (idx, t) = best?;
        if self.trace_ray(start, ndir, t).is_some() {
            return None;
        }
        let hit_pos = [start[0] + ndir[0] * t, start[1] + ndir[1] * t, start[2] + ndir[2] * t];
        Some((idx, t, hit_pos))
    }

    pub(in crate::frontend::map_view) fn apply_breakable_damage(
        &mut self,
        idx: usize,
        hit_pos: [f32; 3],
        dir: [f32; 3],
        damage: f32,
    ) -> bool {
        // ApplyEntityDamageAndKnockback (0x101131e0):
        // - `damage == 0.0` becomes `0.1` (`0x1011325e`).
        // - `0.0 < flHealth < 1.0` snaps to `0.0` (`0x101139a6`, `_DAT_10156420 = 1.0`).
        let dmg = if damage == 0.0 { 0.1 } else { damage };
        let brk = &mut self.breakables[idx];
        brk.health -= dmg;
        if brk.health > 0.0 && brk.health < 1.0 {
            brk.health = 0.0;
        }
        let broke_now = brk.health <= 0.0;
        let center = [
            (brk.bounds_min[0] + brk.bounds_max[0]) * 0.5,
            (brk.bounds_min[1] + brk.bounds_max[1]) * 0.5,
            (brk.bounds_min[2] + brk.bounds_max[2]) * 0.5,
        ];
        let debris_count = brk.debris_count.min(16);
        let mut break_target: Option<String> = None;
        if broke_now {
            brk.broken = true;
            brk.respawn_timer = brk.respawn_time;
            self.last_break_sound = brk.sound_start.clone();
            break_target = brk.target.clone();
        }
        if broke_now && debris_count > 0 {
            let spawn_origin = if self.point_solid(center) {
                [hit_pos[0] - dir[0] * 4.0, hit_pos[1] - dir[1] * 4.0, hit_pos[2] - dir[2] * 4.0]
            } else {
                center
            };
            // ClientSpawnRandomizedModelFragments (0x100178f0) + ClientSpawnType6ModelFragment (0x100176b0).
            self.spawn_randomized_fragments(spawn_origin, debris_count, |_| DebrisKind::Debris);
        }
        if let Some(target) = break_target {
            self.trigger_targets(&target);
        }
        broke_now
    }

    /// Damage an unbroken `func_breakable` along a ray, toggling any targeted `light` styles on break.
    pub fn damage_breakable_ray(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max_dist: f32,
        damage: i32,
    ) -> Option<([f32; 3], bool)> {
        if damage <= 0 {
            return None;
        }
        let (idx, _t, hit_pos) = self.trace_breakable_ray(start, dir, max_dist)?;
        let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt().max(1e-6);
        let ndir = [dir[0] / len, dir[1] / len, dir[2] / len];
        let broke_now = self.apply_breakable_damage(idx, hit_pos, ndir, damage as f32);
        Some((hit_pos, broke_now))
    }

    /// Damage an unbroken `func_breakable` along a hitscan ray using `ServerFireHitscanAndSpawnImpact`
    /// (`0x1011b060`) distance falloff for lead weapons (`Pistol`, `Shotgun`).
    pub fn damage_breakable_ray_weapon(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max_dist: f32,
        base_damage: i32,
        weapon_idx: usize,
        rules: &WeaponRulesOverrides,
    ) -> Option<([f32; 3], bool)> {
        if base_damage < 0 {
            return None;
        }
        let (idx, dist, hit_pos) = self.trace_breakable_ray(start, dir, max_dist)?;
        let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt().max(1e-6);
        let ndir = [dir[0] / len, dir[1] / len, dir[2] / len];
        let (dmg, _) = hitscan_damage_and_knockback(weapon_idx, dist, base_damage, 0, rules);
        let broke_now = self.apply_breakable_damage(idx, hit_pos, ndir, dmg as f32);
        Some((hit_pos, broke_now))
    }

    /// Apply explosion radius damage to unbroken `func_breakable` brushes matching
    /// `ApplyRadiusDamageToEntities` (`0x10113e50`). Returns the centers of broken brushes.
    pub fn damage_breakables_splash(
        &mut self,
        origin: [f32; 3],
        radius: f32,
        damage: i32,
    ) -> Vec<[f32; 3]> {
        if !radius.is_finite() || radius <= 0.0 || damage <= 0 {
            return Vec::new();
        }
        let rad_sq = radius * radius;
        let inv_rad_sq = 1.0 / rad_sq;
        let mut hits = Vec::new();
        for (idx, brk) in self.breakables.iter().enumerate() {
            if brk.broken { continue; }
            let (center, closest, dist_sq) = aabb_closest_point(origin, brk.bounds_min, brk.bounds_max);
            let raw = (rad_sq - dist_sq) * inv_rad_sq * damage as f32;
            if raw <= 0.0 {
                continue;
            }
            let cdelta = [closest[0] - origin[0], closest[1] - origin[1], closest[2] - origin[2]];
            let cdist = (cdelta[0] * cdelta[0] + cdelta[1] * cdelta[1] + cdelta[2] * cdelta[2]).sqrt();
            let delta = [center[0] - origin[0], center[1] - origin[1], center[2] - origin[2]];
            let dist = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
            let dir = if dist > 1e-4 {
                [delta[0] / dist, delta[1] / dist, delta[2] / dist]
            } else {
                [0.0, 0.0, 1.0]
            };
            if cdist > 1.0 {
                // Trace to the closest face point (stopping 1u short) so thick breakable brushes
                // cannot self-occlude when checking splash visibility.
                let cdir = [cdelta[0] / cdist, cdelta[1] / cdist, cdelta[2] / cdist];
                if self.trace_ray(origin, cdir, cdist - 1.0).is_some() {
                    continue;
                }
            }
            hits.push((idx, center, dir, (raw as i32) as f32));
        }
        let mut broken_positions = Vec::new();
        for (idx, center, dir, dmg) in hits {
            if self.apply_breakable_damage(idx, center, dir, dmg) {
                broken_positions.push(center);
            }
        }
        broken_positions
    }

    /// Trace against shootable `func_button` brushes (`health > 0`), returning `(index, dist, hit_pos)`.
    pub fn trace_button_ray(
        &self,
        start: [f32; 3],
        dir: [f32; 3],
        max_dist: f32,
    ) -> Option<(usize, f32, [f32; 3])> {
        let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
        if !len.is_finite() || len < 1e-6 || !max_dist.is_finite() || max_dist <= 0.0 {
            return None;
        }
        let ndir = [dir[0] / len, dir[1] / len, dir[2] / len];
        let mut best: Option<(usize, f32)> = None;
        for (idx, trig) in self.effect_triggers.iter().enumerate() {
            if !trig.is_button || trig.max_health <= 0.0 {
                continue;
            }
            if trig.once && trig.fired {
                continue;
            }
            let mut tmin = 0.0f32;
            let mut tmax = max_dist;
            let mut hit = true;
            for axis in 0..3 {
                if ndir[axis].abs() < 1e-6 {
                    if start[axis] < trig.bounds_min[axis] || start[axis] > trig.bounds_max[axis] {
                        hit = false;
                        break;
                    }
                } else {
                    let inv = 1.0 / ndir[axis];
                    let mut t1 = (trig.bounds_min[axis] - start[axis]) * inv;
                    let mut t2 = (trig.bounds_max[axis] - start[axis]) * inv;
                    if t1 > t2 { std::mem::swap(&mut t1, &mut t2); }
                    tmin = tmin.max(t1);
                    tmax = tmax.min(t2);
                    if tmin > tmax {
                        hit = false;
                        break;
                    }
                }
            }
            if hit && best.is_none_or(|(_, bt)| tmin < bt) {
                best = Some((idx, tmin));
            }
        }
        let (idx, t) = best?;
        if self.trace_ray(start, ndir, t).is_some() {
            return None;
        }
        let hit_pos = [start[0] + ndir[0] * t, start[1] + ndir[1] * t, start[2] + ndir[2] * t];
        Some((idx, t, hit_pos))
    }

    pub(in crate::frontend::map_view) fn apply_button_damage(&mut self, idx: usize, damage: f32) {
        let dmg = if damage == 0.0 { 0.1 } else { damage };
        let now = self.rotator_time;
        let trig = &mut self.effect_triggers[idx];
        trig.health -= dmg;
        if trig.health > 0.0 && trig.health < 1.0 {
            trig.health = 0.0;
        }
        if trig.health <= 0.0 {
            trig.health = trig.max_health;
            if now >= trig.next_fire_time {
                if trig.once {
                    trig.fired = true;
                } else {
                    trig.next_fire_time = now + trig.wait;
                }
                let target = trig.target.clone();
                let delay = trig.delay;
                let button_lift = trig.button_lift;
                if let Some(lift_idx) = button_lift
                    && let Some(lift) = self.lifts.get_mut(lift_idx)
                    && matches!(lift.phase, LiftPhase::Bottom | LiftPhase::Down)
                {
                    lift.phase = LiftPhase::Up;
                }
                if delay > 0.0 {
                    self.pending_triggers.push(PendingTrigger {
                        target,
                        fire_time: now + delay,
                    });
                } else {
                    self.trigger_targets(&target);
                }
            }
        }
    }

    /// Damage a shootable `func_button` (`health > 0`) along a ray (`ButtonKilledCallback` `0x1006d190`).
    pub fn damage_button_ray(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max_dist: f32,
        damage: i32,
    ) -> Option<[f32; 3]> {
        if damage <= 0 {
            return None;
        }
        let (idx, _t, hit_pos) = self.trace_button_ray(start, dir, max_dist)?;
        self.apply_button_damage(idx, damage as f32);
        Some(hit_pos)
    }

    /// Damage a shootable `func_button` along a hitscan ray using lead-weapon distance falloff.
    pub fn damage_button_ray_weapon(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max_dist: f32,
        base_damage: i32,
        weapon_idx: usize,
        rules: &WeaponRulesOverrides,
    ) -> Option<[f32; 3]> {
        if base_damage < 0 {
            return None;
        }
        let (idx, dist, hit_pos) = self.trace_button_ray(start, dir, max_dist)?;
        let (dmg, _) = hitscan_damage_and_knockback(weapon_idx, dist, base_damage, 0, rules);
        let eff_dmg = if dmg == 0 { 0.1 } else { dmg as f32 };
        self.apply_button_damage(idx, eff_dmg);
        Some(hit_pos)
    }

    /// Apply explosion radius damage to shootable `func_button` brushes
    /// (`ApplyRadiusDamageToEntities` `0x10113e50`).
    pub fn damage_buttons_splash(&mut self, origin: [f32; 3], radius: f32, damage: i32) {
        if !radius.is_finite() || radius <= 0.0 || damage <= 0 {
            return;
        }
        let rad_sq = radius * radius;
        let inv_rad_sq = 1.0 / rad_sq;
        let mut hits = Vec::new();
        for (idx, trig) in self.effect_triggers.iter().enumerate() {
            if !trig.is_button || trig.max_health <= 0.0 || (trig.once && trig.fired) {
                continue;
            }
            let (_, closest, dist_sq) = aabb_closest_point(origin, trig.bounds_min, trig.bounds_max);
            let raw = (rad_sq - dist_sq) * inv_rad_sq * damage as f32;
            if raw <= 0.0 {
                continue;
            }
            let cdelta = [closest[0] - origin[0], closest[1] - origin[1], closest[2] - origin[2]];
            let cdist = (cdelta[0] * cdelta[0] + cdelta[1] * cdelta[1] + cdelta[2] * cdelta[2]).sqrt();
            if cdist > 1.0 {
                let cdir = [cdelta[0] / cdist, cdelta[1] / cdist, cdelta[2] / cdist];
                if self.trace_ray(origin, cdir, cdist - 1.0).is_some() {
                    continue;
                }
            }
            hits.push((idx, (raw as i32) as f32));
        }
        for (idx, dmg) in hits {
            self.apply_button_damage(idx, dmg);
        }
    }

    /// Direct `SOLID_BSP` impact damage applied after detonation by Rocket (`0x1005f5f0`)
    /// and HyperBlaster (`0x1005e680`) when the struck breakable is still alive.
    pub fn damage_breakable_direct_if_alive(&mut self, idx: usize, origin: [f32; 3], damage: i32) -> Option<[f32; 3]> {
        let brk = self.breakables.get(idx)?;
        if brk.broken || brk.health <= 0.0 || damage <= 0 {
            return None;
        }
        let center = [
            (brk.bounds_min[0] + brk.bounds_max[0]) * 0.5,
            (brk.bounds_min[1] + brk.bounds_max[1]) * 0.5,
            (brk.bounds_min[2] + brk.bounds_max[2]) * 0.5,
        ];
        let delta = [center[0] - origin[0], center[1] - origin[1], center[2] - origin[2]];
        let len = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt().max(1e-6);
        let dir = [delta[0] / len, delta[1] / len, delta[2] / len];
        self.apply_breakable_damage(idx, center, dir, damage as f32).then_some(center)
    }

    /// Direct `SOLID_BSP` impact damage applied after detonation by Rocket (`0x1005f5f0`)
    /// and HyperBlaster (`0x1005e680`) when the struck shootable button is still alive.
    pub fn damage_button_direct_if_alive(&mut self, idx: usize, damage: i32) {
        let Some(trig) = self.effect_triggers.get(idx) else { return };
        if !trig.is_button || trig.max_health <= 0.0 || (trig.once && trig.fired) || trig.health <= 0.0 || damage <= 0 {
            return;
        }
        self.apply_button_damage(idx, damage as f32);
    }

    /// World-space `BarrelEnd` tag origin on the active first-person viewmodel (`0x26`/`0x53`),
    /// falling back to the standard forward-and-down muzzle offset if no `BarrelEnd` bone exists.
    pub fn view_weapon_barrel_world_pos(
        &self,
        active_weapon: usize,
        basis: CameraBasis,
        pose: ViewWeaponPose,
    ) -> [f32; 3] {
        let CameraBasis { eye: eye_pos, fwd: cam_fwd, right: cam_right, up: cam_up, fov, aspect } = basis;
        let ViewWeaponPose { fire_elapsed, release_elapsed, shotgun_reload } = pose;
        if let Some(Some(hand)) = self.hand_models.get(active_weapon)
            && let Some(view) = &hand.view
            && let Some(skel) = &view.mesh.skeleton
            && let Some(idx) = skel.bone_names.iter().position(|n| n.eq_ignore_ascii_case(b"BarrelEnd"))
                .or_else(|| {
                    let fallback: &[u8] = match active_weapon {
                        7 | 8 => b"Basebone2",
                        1 => b"Gun_bone2",
                        _ => return None,
                    };
                    skel.bone_names.iter().position(|n| n.eq_ignore_ascii_case(fallback))
                })
        {
            let posed_local = view_weapon_posed_matrices(view, active_weapon, fire_elapsed, release_elapsed, shotgun_reload)
                .and_then(|matrices| matrices.get(idx).map(|m| [m[12], m[13], m[14]]));
            if let Some(local) = posed_local.or_else(|| skel.positions.get(idx).copied()) {
                let vx = -local[1];
                let vy = local[0];
                let vz = local[2] + view_weapon_fov_drop(fov, aspect);
                return [
                    eye_pos[0] + cam_right[0] * vx + cam_fwd[0] * vy + cam_up[0] * vz,
                    eye_pos[1] + cam_right[1] * vx + cam_fwd[1] * vy + cam_up[1] * vz,
                    eye_pos[2] + cam_right[2] * vx + cam_fwd[2] * vy + cam_up[2] * vz,
                ];
            }
        }
        [
            eye_pos[0] + cam_fwd[0] * 14.0 - cam_up[0] * 4.0,
            eye_pos[1] + cam_fwd[1] * 14.0 - cam_up[1] * 4.0,
            eye_pos[2] + cam_fwd[2] * 14.0 - cam_up[2] * 4.0,
        ]
    }

    pub fn step_breakables(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        for brk in &mut self.breakables {
            if brk.broken && brk.respawn_time > 0.0 {
                brk.respawn_timer -= dt;
                if brk.respawn_timer <= 0.0 {
                    brk.broken = false;
                    brk.health = brk.max_health;
                    brk.respawn_timer = 0.0;
                }
            }
        }
    }

    /// Break a shootable flare surface near `hit_pos` for 20 seconds, matching
    /// `ClientTriggerSurfaceEffectAtPoint` (`0x1000ab60`).
    pub fn trigger_surface_flare_at_point(&mut self, hit_pos: [f32; 3], radius: f32, time_sec: f32) -> bool {
        if !radius.is_finite() || radius <= 0.0 || !time_sec.is_finite() {
            return false;
        }
        let max_dist_sq = (radius * 2.0) * (radius * 2.0);
        let mut hit_any = false;
        for (surf_idx, surf) in self.surfaces.iter_mut().enumerate() {
            let _ = surf_idx;
            if surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken)) {
                continue;
            }
            let Some(flare) = &mut surf.flare else { continue };
            if flare.no_break {
                continue;
            }
            if flare.fade_start_time > 0.0 && time_sec >= flare.fade_start_time && time_sec < flare.fade_end_time {
                continue;
            }
            let dx = flare.center[0] - hit_pos[0];
            let dy = flare.center[1] - hit_pos[1];
            let dz = flare.center[2] - hit_pos[2];
            if dx * dx + dy * dy + dz * dz < max_dist_sq {
                flare.fade_start_time = time_sec;
                flare.fade_end_time = time_sec + 20.0;
                self.lightmaps_dirty.set(true);
                hit_any = true;

                let mut pos = flare.center;
                for i in 0..3 { pos[i] += flare.normal[i] * flare.offset; }
                self.break_flashes.borrow_mut().push(BreakFlash {
                    texture_id: flare.texture_id,
                    center: pos,
                    color: flare.color,
                    scale: flare.scale,
                    start_time: time_sec,
                });
                if let Some((cfg, tex)) = &self.break_spray {
                    let n = flare.normal;
                    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
                    let f = [n[0] / len, n[1] / len, n[2] / len];
                    let mut r = [-f[1], f[0], 0.0];
                    let rl = (r[0] * r[0] + r[1] * r[1]).sqrt();
                    r = if rl < 1e-4 { [0.0, 1.0, 0.0] } else { [r[0] / rl, r[1] / rl, 0.0] };
                    let u = [f[1] * r[2] - f[2] * r[1], f[2] * r[0] - f[0] * r[2], f[0] * r[1] - f[1] * r[0]];
                    let mut spray = ParticleSprayInstance::new(pos, 0.0, cfg.clone());
                    spray.texture_id = *tex;
                    spray.basis = Some([f, r, u]);
                    spray.dlight_start_time = Some(time_sec);
                    self.particle_sprays.borrow_mut().push(spray);
                }
            }
        }
        hit_any
    }

    /// Advance 20-second flare break/recovery fades and mark lightmaps dirty while transitioning.
    pub fn step_surface_flares(&mut self, time_sec: f32) {
        if !time_sec.is_finite() {
            return;
        }
        for surf in &mut self.surfaces {
            let Some(flare) = &mut surf.flare else { continue };
            if flare.fade_start_time <= 0.0 {
                continue;
            }
            if time_sec >= flare.fade_end_time {
                flare.fade_start_time = 0.0;
                flare.fade_end_time = 0.0;
                self.lightmaps_dirty.set(true);
            }
        }
    }
}
