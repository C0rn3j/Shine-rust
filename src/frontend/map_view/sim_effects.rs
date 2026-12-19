//! Particle sprays, smoke/water bubbles, casings, corpses, gibs, blood, and surface marks.

use super::types::*;
use super::*;

impl LoadedMap {
    /// Spawn `ParticleSpray` detonation bursts (`partExplRocket*` / `partExplGren*`).
    pub fn spawn_explosion_sprays(&self, pos: [f32; 3], normal: [f32; 3], weapon_idx: usize, time_sec: f32) {
        let list = match weapon_idx {
            5 => &self.impact_anims.rocket_sprays,
            3 => &self.impact_anims.grenade_sprays,
            _ => return,
        };
        if list.is_empty() {
            return;
        }
        let mut sprays = self.particle_sprays.borrow_mut();
        let seed_base = pos[0].to_bits() ^ pos[1].to_bits() ^ pos[2].to_bits() ^ time_sec.to_bits();
        let yaw = normal[1].atan2(normal[0]).to_degrees();
        for (i, (cfg, tex_id)) in list.iter().enumerate() {
            let mut inst = ParticleSprayInstance::new(pos, yaw, cfg.clone(), seed_base.wrapping_add(i as u32 + 1));
            inst.texture_id = *tex_id;
            inst.emit_remaining = Some(0.15);
            inst.dlight_start_time = (i == 0).then_some(time_sec);
            sprays.push(inst);
        }
    }

    /// Spawn ricochet spark spray (`PartGrey0..2.ses`, media ID 3) along the reflected bullet vector,
    /// matching `ClientSpawnEffectsAndContentsTrail` (`0x10017ca0`) + `ClientSpawnEffectObject` (`0x1000a280`, `flags = 0x10`).
    pub fn spawn_bullet_sparks(&self, incident_dir: [f32; 3], impact_pos: [f32; 3], normal: [f32; 3], time_sec: f32) {
        if self.impact_anims.bullet_sparks.is_empty() {
            return;
        }
        let n_len = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        let n = if n_len > 1e-4 {
            [normal[0] / n_len, normal[1] / n_len, normal[2] / n_len]
        } else {
            [0.0, 0.0, 1.0]
        };
        let d_len = (incident_dir[0] * incident_dir[0] + incident_dir[1] * incident_dir[1] + incident_dir[2] * incident_dir[2]).sqrt();
        let d = if d_len > 1e-4 {
            [incident_dir[0] / d_len, incident_dir[1] / d_len, incident_dir[2] / d_len]
        } else {
            [-n[0], -n[1], -n[2]]
        };
        let origin = [
            impact_pos[0] + n[0] * 0.2,
            impact_pos[1] + n[1] * 0.2,
            impact_pos[2] + n[2] * 0.2,
        ];
        // ClipVelocityVector(incident, normal, out, 2.0) = d - 2 * dot(d, n) * n
        let backoff = (d[0] * n[0] + d[1] * n[1] + d[2] * n[2]) * 2.0;
        let rx = d[0] - n[0] * backoff;
        let ry = d[1] - n[1] * backoff;
        let rz = d[2] - n[2] * backoff;
        let r_len = (rx * rx + ry * ry + rz * rz).sqrt();
        let fwd = if r_len > 1e-4 {
            [rx / r_len, ry / r_len, rz / r_len]
        } else {
            n
        };
        let ref_up = if fwd[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
        let ux = ref_up[1] * fwd[2] - ref_up[2] * fwd[1];
        let uy = ref_up[2] * fwd[0] - ref_up[0] * fwd[2];
        let uz = ref_up[0] * fwd[1] - ref_up[1] * fwd[0];
        let u_len = (ux * ux + uy * uy + uz * uz).sqrt().max(1e-4);
        let right = [ux / u_len, uy / u_len, uz / u_len];
        let up = [
            fwd[1] * right[2] - fwd[2] * right[1],
            fwd[2] * right[0] - fwd[0] * right[2],
            fwd[0] * right[1] - fwd[1] * right[0],
        ];
        let seed = impact_pos[0].to_bits() ^ impact_pos[1].to_bits() ^ impact_pos[2].to_bits() ^ time_sec.to_bits();
        let (cfg, tex_id) = &self.impact_anims.bullet_sparks[(seed as usize) % self.impact_anims.bullet_sparks.len()];
        let yaw = fwd[1].atan2(fwd[0]).to_degrees();
        let mut inst = ParticleSprayInstance::new(origin, yaw, cfg.clone(), seed.wrapping_add(1));
        inst.texture_id = *tex_id;
        inst.basis = Some([fwd, right, up]);
        self.particle_sprays.borrow_mut().push(inst);
    }

    /// Emit a `SmokeGrey0_sp` / `smtrail1_sp` trail puff (`ClientSpawnProjectileSmokeTrail` `0x10007ce0`).
    pub fn spawn_smoke_puff(&self, pos: [f32; 3], radius: f32, start_time: f32, lifetime: f32) {
        let mut puffs = self.smoke_puffs.borrow_mut();
        if puffs.len() >= 256 {
            puffs.remove(0);
        }
        let seed = pos[0].to_bits() ^ pos[1].to_bits() ^ pos[2].to_bits() ^ start_time.to_bits();
        let angle_rad = ((seed & 0xfff) as f32 / 4096.0) * std::f32::consts::TAU;
        puffs.push(SmokeTrailPuff {
            pos,
            radius,
            angle_rad,
            start_time,
            end_time: start_time + lifetime,
            alpha: 0.55,
            is_bubble: false,
        });
    }

    /// Emit an underwater `waterBubble0.ses` (`0x27`) trail puff (`ClientSpawnSpriteTrailAlongSegment` `0x10017a00`).
    pub fn spawn_bubble_puff(&self, pos: [f32; 3], start_time: f32) {
        let mut puffs = self.smoke_puffs.borrow_mut();
        if puffs.len() >= 256 {
            puffs.remove(0);
        }
        let seed = pos[0].to_bits() ^ pos[1].to_bits() ^ pos[2].to_bits() ^ start_time.to_bits();
        let unit = ((seed & 0x7fff) as f32) * (1.0 / 32767.0);
        puffs.push(SmokeTrailPuff {
            pos,
            radius: 3.0,
            angle_rad: 0.0,
            start_time,
            end_time: start_time + (unit + 0.2) * 1.2,
            alpha: 0.85,
            is_bubble: true,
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
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let start_off = (((seed >> 16) as u32) % (spacing as u32)) as f32;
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
                let nlen = (hit.normal[0] * hit.normal[0] + hit.normal[1] * hit.normal[1] + hit.normal[2] * hit.normal[2]).sqrt();
                if nlen > 1e-4 {
                    return [hit.normal[0] / nlen, hit.normal[1] / nlen, hit.normal[2] / nlen];
                }
            }
        }
        fallback
    }

    /// Eject a `Cartridge.smd` (`0x42`) shell casing (`ClientMuzzleFlashShotgun` `0x100163d0`,
    /// `ClientMuzzleFlashBulletWeapon` `0x10016810`).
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
        let mut next_signed = || -> f32 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (((seed >> 16) & 0x7fff) as f32 / 16383.5) - 1.0
        };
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
        if frags.len() >= 128 {
            frags.remove(0);
        }
        frags.push(DebrisFragment {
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
        });
        self.break_seed.set(seed);
    }

    pub fn take_brass_sounds(&self) -> Vec<[f32; 3]> {
        std::mem::take(&mut *self.pending_brass_sounds.borrow_mut())
    }

    pub(super) fn spawn_randomized_fragments(&self, origin: [f32; 3], count: usize, mut kind_fn: impl FnMut(usize) -> DebrisKind) {
        let mut frags = self.debris_fragments.borrow_mut();
        let mut seed = self.break_seed.get();
        let mut next_unit = || -> f32 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (((seed >> 16) & 0x7fff) as f32 / 32767.0) - 0.5
        };
        for i in 0..count {
            if frags.len() >= 128 {
                frags.remove(0);
            }
            let z_off = (next_unit() * 4.0) + 3.0;
            let vx = (next_unit() * 2.0) * 400.0;
            let vy = (next_unit() * 2.0) * 400.0;
            let vz = (next_unit() * 2.0) * 400.0 + 300.0;
            let ttl = (next_unit() + 0.5) * 3.0 + 5.0;
            frags.push(DebrisFragment {
                kind: kind_fn(i),
                pos: [origin[0], origin[1], origin[2] + z_off],
                vel: [vx, vy, vz],
                angles: [next_unit() * 360.0, next_unit() * 360.0, next_unit() * 360.0],
                avel: [next_unit() * 360.0, next_unit() * 360.0, next_unit() * 360.0],
                ttl,
                trail_accum: 0.06,
                bounced_once: false,
            });
        }
        self.break_seed.set(seed);
    }

    /// Spawn player gib fragments (`PlayerDie` `0x10116d40`, `ClientSpawnRandomMovingModelsFromList` `0x10011ec0`).
    /// Copy a dead player into the 4-slot `bodyque` ring buffer, matching OG
    /// `InitializeBodyQuePool` (`0x10117010`) and `CopyPlayerToBodyQue` (`0x101175c0`).
    /// `corpse->flDmg` is set to `now + 1.0f` (`DAT_10188aac`), after which `CorpseThink`
    /// (`0x10117240`) calls `ResetPlayerAnimationAndModelState` to despawn the corpse.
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
        const PLAYER_BODYQUE_SIZE: usize = 4;
        const PLAYER_CORPSE_LIFETIME_SEC: f32 = 1.0;
        let slot = self.player_corpse_cursor % PLAYER_BODYQUE_SIZE;
        let corpse = PlayerCorpse {
            feet,
            yaw: cam_yaw + 90.0,
            death_time: time_sec - initial_age,
            despawn_time: time_sec + PLAYER_CORPSE_LIFETIME_SEC,
            death_variant: (self.player_corpse_cursor % 3) as u8,
            health: (raw_health + 60).max(1),
            is_robot,
            gibbed_now: false,
        };
        if slot < self.player_corpses.len() {
            self.player_corpses[slot] = corpse;
        } else {
            self.player_corpses.push(corpse);
        }
        self.player_corpse_cursor = self.player_corpse_cursor.wrapping_add(1);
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
        let is_robot = self.player_corpses[index].is_robot;
        self.player_corpses[index].health -= damage;
        if self.player_corpses[index].health <= 0 {
            self.player_corpses[index].health = 0;
            self.player_corpses[index].gibbed_now = true;
            self.splatter_blood_nearby(hit_pos, dir, is_robot);
        }
        Some((hit_pos, is_robot))
    }

    /// Splash damage against `bodyque` corpses (`CopyPlayerToBodyQue` / `BodyQueDie`).
    pub fn damage_player_corpses_splash(&mut self, origin: [f32; 3], radius: f32, damage: i32) {
        if !radius.is_finite() || radius <= 0.0 || damage <= 0 {
            return;
        }
        let mut splatters = Vec::new();
        for corpse in &mut self.player_corpses {
            if corpse.health <= 0 {
                continue;
            }
            let center = [corpse.feet[0], corpse.feet[1], corpse.feet[2] + PLAYER_HEIGHT * 0.5];
            let delta: [f32; 3] = std::array::from_fn(|i| center[i] - origin[i]);
            let distance = delta.iter().map(|x| x * x).sum::<f32>().sqrt();
            if !distance.is_finite() || distance >= radius {
                continue;
            }
            let falloff = (radius * radius - distance * distance) / (radius * radius);
            let amount = (falloff * damage as f32).ceil() as i32;
            if amount <= 0 {
                continue;
            }
            corpse.health -= amount;
            if corpse.health <= 0 {
                corpse.health = 0;
                corpse.gibbed_now = true;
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
        let mut next_unit = || -> f32 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (((seed >> 16) & 0x7fff) as f32 / 32767.0) - 0.5
        };
        let count = n.min(8);
        for i in 0..count {
            if frags.len() >= 128 {
                frags.remove(0);
            }
            let vx = (next_unit() * 2.0) * 250.0;
            let vy = (next_unit() * 2.0) * 250.0;
            let vz = (next_unit() * 2.0 + 1.0) * 250.0;
            let ttl = (next_unit() + 0.5) * 3.0 + 5.0;
            let kind = if is_robot && !self.robot_gib_models.is_empty() {
                DebrisKind::RobotGib(i % n)
            } else {
                DebrisKind::Gib(i % n)
            };
            frags.push(DebrisFragment {
                kind,
                pos: origin,
                vel: [vx, vy, vz],
                angles: [next_unit() * 360.0, next_unit() * 360.0, next_unit() * 360.0],
                avel: [next_unit() * 360.0, next_unit() * 360.0, next_unit() * 360.0],
                ttl,
                trail_accum: 0.15,
                bounced_once: false,
            });
        }
        self.break_seed.set(seed);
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
            self.project_surface_mark(pos, hit.normal, 18.0, kind, [1.0; 4]);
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
            // P1 = impact + (muzzle - impact) * 0.5, P2 = impact + (muzzle - impact) * 0.25.
            let p1 = [pos[0] + dir[0] * (len * 0.5), pos[1] + dir[1] * (len * 0.5), pos[2] + dir[2] * (len * 0.5)];
            let p2 = [pos[0] + dir[0] * (len * 0.75), pos[1] + dir[1] * (len * 0.75), pos[2] + dir[2] * (len * 0.75)];
            let ref_up = if dir[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
            let rx = dir[1] * ref_up[2] - dir[2] * ref_up[1];
            let ry = dir[2] * ref_up[0] - dir[0] * ref_up[2];
            let rz = dir[0] * ref_up[1] - dir[1] * ref_up[0];
            let rlen = (rx * rx + ry * ry + rz * rz).sqrt().max(1e-4);
            let right = [rx / rlen, ry / rlen, rz / rlen];
            let up = [
                right[1] * dir[2] - right[2] * dir[1],
                right[2] * dir[0] - right[0] * dir[2],
                right[0] * dir[1] - right[1] * dir[0],
            ];
            let mut seed = self.break_seed.get();
            let mut next_u01 = || -> f32 {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                ((seed >> 16) & 0x7fff) as f32 / 32767.0
            };
            let a1 = (next_u01() * 2.0 - 1.0) * std::f32::consts::TAU;
            let a2 = (next_u01() * 2.0 - 1.0) * std::f32::consts::TAU;
            let (s1, c1) = a1.sin_cos();
            let (s2, c2) = a2.sin_cos();
            let n1 = [right[0] * c1 + up[0] * s1, right[1] * c1 + up[1] * s1, right[2] * c1 + up[2] * s1];
            let n2 = [right[0] * c2 + up[0] * s2, right[1] * c2 + up[1] * s2, right[2] * c2 + up[2] * s2];
            let v1 = std::array::from_fn(|i| n1[i] * (next_u01() * 140.0 + 12.0));
            let v2 = std::array::from_fn(|i| n2[i] * (12.0 - next_u01() * 140.0));
            self.break_seed.set(seed);
            let mut curved = self.curved_effects.borrow_mut();
            if curved.len() >= 128 {
                curved.remove(0);
            }
            curved.push(CurvedSpriteEffect {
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
                frames: frames.clone(),
                blend_src: spec.blend_src,
                blend_dst: spec.blend_dst,
                flags: 8,
                u_scale: 1.0,
            });
            return;
        }
        if kind == WorldEffectKind::ShockWave {
            let Some((spec, frames)) = self.impact_anims.shock_wave.as_ref() else { return; };
            let mut effects = self.world_effects.borrow_mut();
            for dir in SHOCKWAVE_DIRS {
                let dlen = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
                if dlen < 1e-4 {
                    continue;
                }
                let vel = [dir[0] / dlen * 1250.0, dir[1] / dlen * 1250.0, dir[2] / dlen * 1250.0];
                if effects.len() >= 256 {
                    effects.remove(0);
                }
                effects.push(MovingWorldEffect {
                    inst: PolyBlendInstance {
                        origin: pos,
                        end_origin: None,
                        spec: spec.clone(),
                        frames: frames.clone(),
                        start_time: time_sec,
                        is_sky: false,
                        sky_sun_dir: false,
                        attached_lift: None,
                        attached_rotator: None,
                        targetname: None,
                        enabled: true,
                        fade_alpha: std::cell::Cell::new(1.0),
                    },
                    vel: Some(vel),
                });
            }
            return;
        }
        let anim = match kind {
            WorldEffectKind::TeleOut => self.impact_anims.tele_out.as_ref(),
            WorldEffectKind::PlayerSpawn => self.impact_anims.player_spawn.as_ref(),
            WorldEffectKind::ShockWave | WorldEffectKind::PulserRibbon => unreachable!(),
            WorldEffectKind::BloodTrail => {
                if self.impact_anims.blood_trail.is_empty() {
                    None
                } else {
                    let idx = (pos[0].to_bits() as usize) % self.impact_anims.blood_trail.len();
                    Some(&self.impact_anims.blood_trail[idx])
                }
            }
        };
        let Some((spec, frames)) = anim else { return; };
        let mut effects = self.world_effects.borrow_mut();
        if effects.len() >= 256 {
            effects.remove(0);
        }
        effects.push(MovingWorldEffect {
            inst: PolyBlendInstance {
                origin: pos,
                end_origin: end_pos,
                spec: spec.clone(),
                frames: frames.clone(),
                start_time: time_sec,
                is_sky: false,
                sky_sun_dir: false,
                attached_lift: None,
                attached_rotator: None,
                targetname: None,
                enabled: true,
                fade_alpha: std::cell::Cell::new(1.0),
            },
            vel: None,
        });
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
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let wall_rad = 10.0 + (((seed >> 16) % 20) as f32);
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let floor_rad = 10.0 + (((seed >> 16) % 20) as f32);
        self.break_seed.set(seed);
        let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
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
    /// duration `0.25s`, start radius `1..5`, growth nibble `7` × `60fps` = `420 u/s`).
    pub fn spawn_hb_exp_wave(&self, origin: [f32; 3], normal: [f32; 3], time_sec: f32) {
        let Some((_, frames)) = self.impact_anims.hb_wave.as_ref() else { return; };
        let Some(&tex_id) = frames.first().filter(|&&id| id != 0) else { return; };
        let mut seed = self.break_seed.get().wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let r0 = (seed >> 16) & 0x7fff;
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let r1 = (seed >> 16) & 0x7fff;
        self.break_seed.set(seed);
        let len = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        let n = if len > 1e-4 {
            [normal[0] / len, normal[1] / len, normal[2] / len]
        } else {
            [0.0, 0.0, 1.0]
        };
        let mut waves = self.hb_waves.borrow_mut();
        if waves.len() >= 128 {
            waves.remove(0);
        }
        waves.push(ExpandingSurfaceWave {
            origin,
            normal: n,
            rot_angle: (r0 as f32 / 32767.0) * std::f32::consts::TAU,
            tex_id,
            start_time: time_sec,
            duration: 0.25,
            start_radius: (r1 as f32 / 32767.0) * 4.0 + 1.0,
            grow_per_sec: 420.0,
            color: [0.988235, 0.988235, 0.988235, 1.0],
        });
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
        let len = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        let n = if len > 1e-4 {
            [normal[0] / len, normal[1] / len, normal[2] / len]
        } else {
            [0.0, 0.0, 1.0]
        };
        let ref_up = if n[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
        let rx = ref_up[1] * n[2] - ref_up[2] * n[1];
        let ry = ref_up[2] * n[0] - ref_up[0] * n[2];
        let rz = ref_up[0] * n[1] - ref_up[1] * n[0];
        let rlen = (rx * rx + ry * ry + rz * rz).sqrt().max(1e-4);
        let base_right = [rx / rlen, ry / rlen, rz / rlen];
        let base_up = [
            n[1] * base_right[2] - n[2] * base_right[1],
            n[2] * base_right[0] - n[0] * base_right[2],
            n[0] * base_right[1] - n[1] * base_right[0],
        ];
        // Rotate tangent basis around normal (ClientProjectSurfaceMark 0x1000ad30).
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
        let extent = [
            right[0].abs() * radius + up[0].abs() * radius + n[0].abs() * 20.0,
            right[1].abs() * radius + up[1].abs() * radius + n[1].abs() * 20.0,
            right[2].abs() * radius + up[2].abs() * radius + n[2].abs() * 20.0,
        ];
        let box_min = [origin[0] - extent[0], origin[1] - extent[1], origin[2] - extent[2]];
        let box_max = [origin[0] + extent[0], origin[1] + extent[1], origin[2] + extent[2]];
        let dot3 = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let planes: [([f32; 3], f32); 6] = [
            (right, dot3(right, origin) - radius),
            ([-right[0], -right[1], -right[2]], -dot3(right, origin) - radius),
            (up, dot3(up, origin) - radius),
            ([-up[0], -up[1], -up[2]], -dot3(up, origin) - radius),
            (n, dot3(n, origin) - 32.0),
            ([-n[0], -n[1], -n[2]], -dot3(n, origin) - 20.0),
        ];
        let clip_poly = |poly: Vec<[f32; 3]>, pn: [f32; 3], pd: f32| -> Vec<[f32; 3]> {
            let mut out = Vec::new();
            let count = poly.len();
            if count < 3 { return out; }
            for i in 0..count {
                let a = poly[i];
                let b = poly[(i + 1) % count];
                let da = dot3(pn, a) - pd;
                let db = dot3(pn, b) - pd;
                if da >= 0.0 {
                    out.push(a);
                }
                if (da >= 0.0) != (db >= 0.0) {
                    let t = (da / (da - db)).clamp(0.0, 1.0);
                    out.push([
                        a[0] + (b[0] - a[0]) * t,
                        a[1] + (b[1] - a[1]) * t,
                        a[2] + (b[2] - a[2]) * t,
                    ]);
                }
            }
            out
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
                let mut v = [p[0] + lift_shift[0], p[1] + lift_shift[1], p[2] + lift_shift[2]];
                if let Some(rot) = surf.rotator.and_then(|ridx| self.rotators.get(ridx)) {
                    let rel = [v[0] - rot.origin[0], v[1] - rot.origin[1], v[2] - rot.origin[2]];
                    let r = rot.rotate_vector(rel, time_now, false);
                    v = [rot.origin[0] + r[0], rot.origin[1] + r[1], rot.origin[2] + r[2]];
                }
                v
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
                    let verts = poly
                        .into_iter()
                        .map(|p| {
                            let d = [p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]];
                            let u = dot3(d, right) * inv_2r + 0.5;
                            let v = dot3(d, up) * inv_2r + 0.5;
                            // Keep exact clipped world positions so adjacent curved-patch facets
                            // stay watertight; z-fighting is handled by GL_POLYGON_OFFSET_FILL.
                            let mut wp = p;
                            if let Some(rot) = rot_ref {
                                let local = rot.local_point(wp, time_now);
                                wp = [rot.origin[0] + local[0], rot.origin[1] + local[1], rot.origin[2] + local[2]];
                            }
                            if surf.mover.is_some() {
                                wp = [wp[0] - lift_shift[0], wp[1] - lift_shift[1], wp[2] - lift_shift[2]];
                            }
                            (wp, [u, v])
                        })
                        .collect();
                    polygons.push(SurfaceMarkPoly {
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
        if radius <= 0.0 {
            return;
        }
        let mut seed = self.break_seed.get();
        let mut next_u32 = || -> u32 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            seed >> 16
        };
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
        let rot_angle = ((next_u32() & 0x7fff) as f32 / 32767.0) * std::f32::consts::TAU;
        self.break_seed.set(seed);
        if tex_id == 0 {
            return;
        }
        let polygons = self.clip_surface_mark_polys(origin, normal, radius, rot_angle);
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
        if marks.len() >= 200 {
            marks.remove(0);
        }
        marks.push(SurfaceMark {
            origin,
            polygons,
            tex_id,
            color,
            spawn_time: self.last_time.get(),
            lifetime: 200.0,
            fade_alpha_only,
        });
    }

}
