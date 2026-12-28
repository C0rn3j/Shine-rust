//! Temporary event objects carry the event in their kind, often with eEvent = 0.
use super::snapshot::Snapshot;

/// Local respawn counter (1000e160), actor spawn count (1000df10) and
/// explicit spawn events (10008e40). An actor may have several signals.
pub fn player_spawns(previous: Option<&Snapshot>, current: &Snapshot) -> Vec<[f32; 3]> {
    let Some(previous) = previous else { return Vec::new() };
    let mut actors = std::collections::BTreeSet::new();
    let local = current.player.client_entity_index();
    if current.player.persistent[5] != previous.player.persistent[5] {
        actors.insert(local);
    }
    for obj in current.objects.values() {
        let old = previous.objects.get(&obj.number);
        let fresh = old.is_none_or(|o| o.spawn_count() != obj.spawn_count());
        if obj.entity_type() == 2 && fresh && old.is_some_and(|o| o.entity_type() == 2) {
            actors.insert(obj.number);
        }
        let explicit = if obj.entity_type() > 32 {
            obj.entity_type() == 69 && (fresh || old.is_some_and(|o| o.entity_type() <= 32))
        } else {
            obj.event_id() as u8 == 69 && (fresh || old.is_some_and(|o| o.event_id() != obj.event_id()))
        };
        if explicit {
            actors.insert(obj.event_param() as u16);
        }
    }
    actors.into_iter().filter_map(|id| {
        if id == local {
            Some(current.player.pose().origin)
        } else {
            current.objects.get(&id)?.position_at(current.server_time)
        }
    }).filter(|pos| pos.iter().all(|v| v.is_finite())).collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    TeleOut,
    Bullet,
    Grenade,
    Rocket,
    Blaster,
    SonicCloud,
    SonicBurst,
    Splatter { oil: bool },
    Flow { oil: bool },
    Gibs { oil: bool },
    Spray { oil: bool },
}

#[derive(Debug, Clone, Copy)]
pub struct Impact {
    pub kind: Kind,
    pub origin: [f32; 3],
    pub normal: [f32; 3],
    pub incident: [f32; 3],
}

/// ClientDispatchChangedSnapshotEvent (10008dd0) and ClientDispatchSnapshotEvent
/// (10008e40). Compare consecutive delivered snapshots, including those skipped
/// by the renderer. Reused object numbers may have a new spawn count.
pub fn impacts<'a>(
    previous: Option<&'a Snapshot>,
    current: &'a Snapshot,
    is_oil_model: impl Fn(u8) -> bool + 'a,
) -> impl Iterator<Item = Impact> + 'a {
    current.objects.values().filter_map(move |obj| {
        let old = previous.and_then(|s| s.objects.get(&obj.number))
            .filter(|o| o.spawn_count() == obj.spawn_count());
        let event = if obj.entity_type() > 32 {
            if old.is_some_and(|o| o.entity_type() > 32) { return None; }
            obj.entity_type()
        } else {
            if old.is_some_and(|o| o.event_id() == obj.event_id()) { return None; }
            obj.event_id() as u8
        };
        let param = obj.event_param();
        let oil = |number: u16| current.objects.get(&number)
            .is_some_and(|actor| is_oil_model(actor.model_index()));
        let kind = match event {
            66 => Kind::TeleOut,
            33 | 39 => Kind::Bullet,
            34 => Kind::Grenade,
            35 => Kind::Rocket,
            40 => Kind::Blaster,
            0x49 => Kind::SonicBurst,
            0x52 => Kind::SonicCloud,
            44 | 88 if param != u32::from(current.player.client_entity_index()) =>
                Kind::Spray { oil: event == 88 || oil(param as u16) },
            45 | 89 => Kind::Splatter { oil: event == 89 || oil(obj.fields[46] as u16) },
            46 => Kind::Flow { oil: is_oil_model(obj.model_index()) },
            47 => Kind::Gibs { oil: param != 0 },
            _ => return None,
        };
        let origin = obj.position_at(current.server_time)?;
        if matches!(kind, Kind::TeleOut | Kind::SonicCloud | Kind::SonicBurst | Kind::Gibs { .. }) {
            return Some(Impact { kind, origin, normal: [0.; 3], incident: [0.; 3] });
        }
        let normal = if matches!(kind, Kind::Spray { .. }) { [0.0; 3] } else { normal(param)? };
        let incident = std::array::from_fn(|i| origin[i] - f32::from_bits(obj.fields[22 + i]));
        if !incident.iter().all(|v| v.is_finite()) { return None; }
        Some(Impact { kind, origin, normal, incident })
    })
}

/// Protocol normal indices (10148bc0, table 10199b08). Signed component
/// indices encode the symmetries of the 162 directions with 21 magnitudes.
fn normal(index: u32) -> Option<[f32; 3]> {
    const V: [f32; 21] = [
        0.0, 0.147621, 0.162460, 0.238856, 0.262866, 0.295242, 0.309017,
        0.425325, 0.442863, 0.5, 0.525731, 0.587785, 0.681718, 0.688191,
        0.716567, 0.809017, 0.850651, 0.864188, 0.951056, 0.955423, 1.0,
    ];
    #[rustfmt::skip]
    const XYZ: [[i8; 3]; 162] = [
        [-10,0,16],[-8,3,17],[-5,0,19],[-6,9,15],[-2,4,18],[0,0,20],[0,16,10],[-1,14,12],[1,14,12],
        [0,10,16],[6,9,15],[10,0,16],[5,0,19],[8,3,17],[2,4,18],[-12,1,14],[-15,6,9],[-11,7,13],
        [-16,10,0],[-17,8,3],[-14,12,1],[-13,11,7],[-9,15,6],[-3,17,8],[-7,13,11],[-14,12,-1],[-9,15,-6],
        [-10,16,0],[0,16,-10],[-3,17,-8],[0,19,-5],[-4,18,-2],[0,20,0],[0,19,5],[-4,18,2],[3,17,8],
        [4,18,2],[9,15,6],[3,17,-8],[4,18,-2],[9,15,-6],[16,10,0],[14,12,1],[14,12,-1],[10,16,0],
        [7,13,11],[17,8,3],[13,11,7],[15,6,9],[12,1,14],[11,7,13],[19,5,0],[20,0,0],[18,2,4],
        [16,-10,0],[19,-5,0],[17,-8,3],[18,-2,4],[15,-6,9],[12,-1,14],[16,0,10],[17,8,-3],[15,6,-9],
        [18,2,-4],[10,0,-16],[12,1,-14],[12,-1,-14],[16,0,-10],[15,-6,-9],[17,-8,-3],[18,-2,-4],[1,14,-12],
        [6,9,-15],[7,13,-11],[8,3,-17],[11,7,-13],[13,11,-7],[-1,14,-12],[-6,9,-15],[0,10,-16],[-10,0,-16],
        [-8,3,-17],[-5,0,-19],[-2,4,-18],[0,0,-20],[5,0,-19],[2,4,-18],[-8,-3,-17],[-6,-9,-15],[-2,-4,-18],
        [0,-16,-10],[-1,-14,-12],[1,-14,-12],[0,-10,-16],[6,-9,-15],[8,-3,-17],[2,-4,-18],[3,-17,-8],[9,-15,-6],
        [7,-13,-11],[14,-12,-1],[13,-11,-7],[11,-7,-13],[0,-19,-5],[0,-20,0],[4,-18,-2],[0,-16,10],[0,-19,5],
        [3,-17,8],[4,-18,2],[9,-15,6],[14,-12,1],[10,-16,0],[-3,-17,-8],[-9,-15,-6],[-4,-18,-2],[-16,-10,0],
        [-14,-12,-1],[-14,-12,1],[-10,-16,0],[-9,-15,6],[-3,-17,8],[-4,-18,2],[-17,-8,3],[-15,-6,9],[-13,-11,7],
        [-12,-1,14],[-8,-3,17],[-11,-7,13],[-6,-9,15],[-1,-14,12],[-7,-13,11],[-2,-4,18],[8,-3,17],[2,-4,18],
        [6,-9,15],[1,-14,12],[0,-10,16],[7,-13,11],[11,-7,13],[13,-11,7],[-19,5,0],[-18,2,4],[-20,0,0],
        [-16,0,10],[-19,-5,0],[-18,-2,4],[-17,8,-3],[-18,2,-4],[-15,6,-9],[-17,-8,-3],[-18,-2,-4],[-15,-6,-9],
        [-12,1,-14],[-12,-1,-14],[-16,0,-10],[-13,11,-7],[-11,7,-13],[-7,13,-11],[-7,-13,-11],[-11,-7,-13],[-13,-11,-7],
    ];
    Some(XYZ.get(index as usize)?.map(|i| V[i.unsigned_abs() as usize] * i.signum() as f32))
}

#[cfg(test)]
mod tests {
    #[test]
    fn supplied_demo_spawn_events() {
        use crate::engine::demo::{DemoPlayer, PlaybackEvent};
        let file = std::fs::File::open("demos/enter-sp-2bots.sdm").unwrap();
        let mut player = DemoPlayer::new(std::io::BufReader::new(file)).unwrap();
        let mut previous = None;
        let mut spawns = Vec::new();
        for frame in 0..=32 {
            for event in player.advance_timedemo(frame).unwrap().0 {
                if let PlaybackEvent::Snapshot(s) = event {
                    spawns.extend(player_spawns(previous.as_ref(), &s).into_iter().map(|pos| (frame, pos)));
                    previous = Some(s);
                }
            }
        }
        assert_eq!(spawns, [(29, [224.0, -1568.0, 33.0])]);
    }
    use super::*;
    use crate::engine::demo::object_state::ObjectState;

    #[test]
    fn sonic_events_fire_once_and_do_not_need_a_surface_normal() {
        let mut cloud = snapshot(1, u32::MAX);
        cloud.objects.get_mut(&7).unwrap().fields[48] = 0x52;
        let mut burst = cloud.clone();
        burst.objects.get_mut(&7).unwrap().fields[48] = 0x49;
        assert_eq!(impacts(None, &cloud, |_| false).next().unwrap().kind, Kind::SonicCloud);
        assert_eq!(impacts(Some(&cloud), &burst, |_| false).next().unwrap().kind, Kind::SonicBurst);
        assert_eq!(impacts(Some(&burst), &burst, |_| false).count(), 0);
    }

    fn snapshot(kind: u8, param: u32) -> Snapshot {
        let mut obj = ObjectState { number: 7, fields: [0; 54] };
        obj.fields[0] = kind.into();
        obj.fields[49] = param;
        Snapshot {
            sequence: 1, server_time: 2.0, flags: 0, delta_base: None,
            objects: [(7, obj)].into(), player: Default::default(), areas: vec![],
        }
    }

    #[test]
    fn teleport_events_and_local_flag_transitions_are_distinct() {
        let sound = snapshot(62, 32);
        assert!(impacts(None, &sound, |_| false).next().is_none());
        let exit = snapshot(66, u32::MAX);
        assert_eq!(impacts(None, &exit, |_| false).next().unwrap().kind, Kind::TeleOut);
        assert!(impacts(Some(&exit), &exit, |_| false).next().is_none());
        let mut next = sound.player.clone();
        next.fields[49] ^= 0x40000;
        assert!(next.teleported_from(&sound.player));
        assert!(sound.player.teleported_from(&next));
        assert!(!next.teleported_from(&next));
    }

    #[test]
    fn temporary_impacts_fire_once_per_spawn_and_regular_events_use_sequence_bits() {
        let first = snapshot(33, 5);
        let hit = impacts(None, &first, |_| false).next().unwrap();
        assert_eq!(hit.kind, Kind::Bullet);
        assert_eq!(hit.normal, [0.0, 0.0, 1.0]);
        assert_eq!(impacts(Some(&first), &first, |_| false).count(), 0);
        let mut next = first.clone();
        next.objects.get_mut(&7).unwrap().fields[51] = 1;
        assert_eq!(impacts(Some(&first), &next, |_| false).count(), 1);
        let mut actor = snapshot(1, 5);
        actor.objects.get_mut(&7).unwrap().fields[48] = 0x123;
        let mut repeated = actor.clone();
        repeated.objects.get_mut(&7).unwrap().fields[48] = 0x223;
        assert_eq!(impacts(Some(&actor), &actor, |_| false).count(), 0);
        assert_eq!(impacts(Some(&actor), &repeated, |_| false).next().unwrap().kind, Kind::Rocket);
    }

    #[test]
    fn gib_event_selects_fragment_trail_once() {
        for param in [0, 1] {
            let snap = snapshot(47, param);
            assert_eq!(impacts(None, &snap, |_| false).next().unwrap().kind, Kind::Gibs { oil: param != 0 });
            assert_eq!(impacts(Some(&snap), &snap, |_| false).count(), 0);
        }
    }

    #[test]
    fn corpse_flow_uses_own_model_and_normal_once() {
        let mut corpse = snapshot(1, 5);
        corpse.objects.get_mut(&7).unwrap().fields[48] = 46;
        let hit = impacts(None, &corpse, |_| true).next().unwrap();
        assert_eq!(hit.kind, Kind::Flow { oil: true });
        assert_eq!(hit.normal, [0.0, 0.0, 1.0]);
        assert_eq!(impacts(Some(&corpse), &corpse, |_| false).count(), 0);
        assert_eq!(impacts(None, &corpse, |_| false).next().unwrap().kind, Kind::Flow { oil: false });
    }

    #[test]
    fn spray_uses_actor_number_instead_of_normal_and_skips_first_person() {
        let kind = |s: &Snapshot| impacts(None, s, |i| i == 0).next().map(|h| h.kind);
        assert_eq!(kind(&snapshot(44, 0)), None);
        assert_eq!(kind(&snapshot(44, 462)), Some(Kind::Spray { oil: false }));
        assert_eq!(kind(&snapshot(44, 7)), Some(Kind::Spray { oil: true }));
        assert_eq!(kind(&snapshot(88, 462)), Some(Kind::Spray { oil: true }));
        assert_eq!(kind(&snapshot(89, 84)), Some(Kind::Splatter { oil: true }));
        assert_eq!(kind(&snapshot(33, 162)), None);
        for i in 0..162 {
            let n = normal(i).unwrap();
            assert!((n.iter().map(|x| x*x).sum::<f32>() - 1.0).abs() < 0.000003);
        }
    }

    #[test]
    fn impact_position_uses_recorded_gravity_and_clamped_motion() {
        let mut s = snapshot(34, 5);
        let obj = s.objects.get_mut(&7).unwrap();
        obj.fields[2] = 6;
        obj.fields[3] = 1f32.to_bits();
        obj.fields[4] = 0.5f32.to_bits();
        obj.fields[10] = 30f32.to_bits();
        obj.fields[50] = 80f32.to_bits();
        assert_eq!(obj.position_at(2.0), Some([0.0, 0.0, -10.0]));
        obj.fields[2] = 4;
        assert_eq!(obj.position_at(2.0), Some([0.0, 0.0, 15.0]));
        obj.fields[4] = f32::NAN.to_bits();
        assert_eq!(obj.position_at(2.0), None);
    }
}
