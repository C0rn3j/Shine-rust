use super::{PLAYER_EYE_HEIGHT, Projectile, WEAPONS, WeaponRulesOverrides, camera_axes};

type Vec3 = [f32; 3];

impl Projectile {
    pub(super) fn from_motion(
        weapon_idx: usize,
        pos: Vec3,
        vel: Vec3,
        spawn_time: f32,
        owner_bot: Option<usize>,
    ) -> Self {
        Self::from_motion_with_ttl(
            weapon_idx,
            pos,
            vel,
            Self::initial_lifetime(weapon_idx),
            spawn_time,
            owner_bot,
        )
    }

    pub(super) fn from_motion_with_ttl(
        weapon_idx: usize,
        pos: Vec3,
        vel: Vec3,
        ttl: f32,
        spawn_time: f32,
        owner_bot: Option<usize>,
    ) -> Self {
        let weapon = &WEAPONS[weapon_idx];
        Self {
            id: Default::default(),
            clock: Default::default(),
            weapon_idx,
            pos,
            vel,
            gravity: weapon.projectile_gravity,
            bounce: weapon_idx == 3,
            color: weapon.color,
            ttl,
            in_water: false,
            spawn_time,
            next_trail_time: spawn_time + 0.05,
            owner_actor: None,
            owner_bot,
            launch_angles: None,
        }
    }

    pub(super) fn launch(
        weapon_idx: usize,
        muzzle: Vec3,
        dir: Vec3,
        up: Vec3,
        sonic_speed: f32,
        now: f32,
        owner: Option<usize>,
    ) -> Self {
        let (pos, vel) = if weapon_idx == 8 {
            (
                muzzle.map(f32::round),
                dir.map(|x| (x * sonic_speed).round()),
            )
        } else {
            // InitializeGrenadeProjectile (0x1005e9e0): loft along the shooter's up axis.
            let loft = if weapon_idx == 3 { 100.0 } else { 0.0 };
            let speed = WEAPONS[weapon_idx].projectile_speed;
            (
                muzzle.map(f32::round),
                std::array::from_fn(|i| dir[i] * speed + up[i] * loft),
            )
        };
        let mut proj = Self::from_motion(weapon_idx, pos, vel, now, owner);
        if weapon_idx == 3 {
            // VectorToPitchYawAngles runs on input dir before adding the +100 upward loft.
            let horiz = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt();
            let pitch = (-dir[2]).atan2(horiz.max(1e-4)).to_degrees().round();
            let yaw = dir[1].atan2(dir[0]).to_degrees().round();
            proj.launch_angles = Some([pitch, yaw]);
        }
        proj
    }

    pub(crate) fn fire_player_with_rules(
        weapon_idx: usize,
        eye: Vec3,
        (dir, right, up): (Vec3, Vec3, Vec3),
        hand: f32,
        rules: &WeaponRulesOverrides,
        now: f32,
    ) -> Self {
        let mut proj = Self::fire_player(weapon_idx, eye, (dir, right, up), hand, rules.sonic_speed, now);
        let speed = match weapon_idx {
            3 => rules.grenade_speed,
            5 => rules.missile_speed,
            6 => rules.blaster_speed,
            8 => rules.sonic_speed,
            _ => WEAPONS[weapon_idx].projectile_speed,
        };
        if weapon_idx == 3 {
            proj.vel = std::array::from_fn(|i| dir[i] * speed + up[i] * 100.0);
            proj.ttl = rules.grenade_delay.max(0.01);
        } else if weapon_idx == 5 || weapon_idx == 6 {
            proj.vel = std::array::from_fn(|i| dir[i] * speed);
        } else if weapon_idx == 8 {
            proj.vel = dir.map(|x| (x * speed).round());
            proj.ttl = rules.sonic_life_time.max(0.01);
        }
        proj
    }

    pub(crate) fn fire_player(
        weapon_idx: usize,
        eye: Vec3,
        (dir, right, up): (Vec3, Vec3, Vec3),
        hand: f32,
        sonic_speed: f32,
        now: f32,
    ) -> Self {
        let muzzle = match weapon_idx {
            3 => [
                eye[0] + dir[0] * 2.0 + right[0] * (7.0 * hand),
                eye[1] + dir[1] * 2.0 + right[1] * (7.0 * hand),
                eye[2] + dir[2] * 2.0 - 15.0,
            ],
            6 => std::array::from_fn(|i| {
                (eye[i] + right[i] * (6.0 * hand) - if i == 2 { 8.0 } else { 0.0 }).round()
            }),
            8 => [
                eye[0] + right[0] * (7.0 * hand),
                eye[1] + right[1] * (7.0 * hand),
                eye[2] - 8.0,
            ],
            _ => eye,
        };
        Self::launch(weapon_idx, muzzle, dir, up, sonic_speed, now, None)
    }
}

pub(super) fn scenario(line: &str) -> Option<(i64, Projectile)> {
    let mut fields = line.split_whitespace();
    let id = fields.next()?.parse().ok()?;
    let first = fields.next()?;
    let fire = first == "fire";
    let kind = if fire { fields.next()? } else { first };
    let weapon = match kind {
        "grenade" => 3,
        "rocket" => 5,
        "blaster" => 6,
        "sonic" => 8,
        _ => return None,
    };
    let mut number = || {
        let x = fields.next()?.parse::<f32>().ok()?;
        x.is_finite().then_some(x)
    };
    let mut pos = [number()?, number()?, number()?];
    let shot = if fire {
        pos[2] += PLAYER_EYE_HEIGHT;
        // Scenario yaw starts at +X; the camera starts at +Y and pitches down.
        let axes = camera_axes(number()? - 90., -number()?);
        Projectile::fire_player(weapon, pos, axes, 1., WEAPONS[8].projectile_speed, 0.)
    } else {
        Projectile::from_motion(weapon, pos, [number()?, number()?, number()?], 0., None)
    };
    fields.next().is_none().then_some((id, shot))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fire_uses_player_muzzle_and_velocity() {
        for (kind, pos, vel) in [
            ("grenade", [2., -7., 40.], [700., 0., 100.]),
            ("rocket", [0., 0., 55.], [950., 0., 0.]),
            ("blaster", [0., -6., 47.], [1400., 0., 0.]),
            ("sonic", [0., -7., 47.], [500., 0., 0.]),
        ] {
            let (_, shot) = scenario(&format!("1 fire {kind} 0 0 0 0 0")).unwrap();
            for i in 0..3 {
                assert!((shot.pos[i] - pos[i]).abs() < 0.001);
                assert!((shot.vel[i] - vel[i]).abs() < 0.001);
            }
        }
        let (_, shot) = scenario("2 fire sonic 10.4 20.6 30 90 30").unwrap();
        assert_eq!(shot.pos, [17., 21., 77.]);
        assert_eq!(shot.vel, [0., 433., 250.]);
        assert!(scenario("2 fire rocket 1 2 3 90 NaN").is_none());
        assert!(scenario("2 fire grenade 1 2 3 90 0 0").is_none());
    }
}
