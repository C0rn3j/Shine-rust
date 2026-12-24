//! Recorded shot timing for rendering only. Never run local weapon simulation.
use super::snapshot::Snapshot;
use std::collections::BTreeMap;

const WEAPON_FIRE: u16 = 72;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub time: f32,
    pub weapon: u8,
    burst_start: f32,
}

impl Shot {
    pub fn age(self, now: f64) -> f32 {
        (now - f64::from(self.time)).max(0.0) as f32
    }

    /// Keep looping weapons moving across successive shots, but never let
    /// the held-fire animation loop indefinitely after the last event.
    pub fn view_elapsed(self, now: f64) -> Option<f32> {
        if matches!(self.weapon, 1 | 6 | 7) {
            (self.age(now) < 0.2).then_some((now - f64::from(self.burst_start)).max(0.0) as f32)
        } else {
            // The individual weapon tracks return to idle at their own ends.
            Some(self.age(now))
        }
    }
}

#[derive(Default)]
struct Track {
    token: u16,
    shot: Option<Shot>,
}

impl Track {
    fn update(&mut self, time: f32, token: u16, weapon: u8) -> bool {
        self.shot = self.shot.filter(|s| s.weapon == weapon && time >= s.time && time - s.time < 5.0);
        // Compare all ten bits first: consecutive shots can differ only in
        // bits 8..9, while a delta can retain one event across many snapshots.
        let fired = token != self.token && token & 0xff == WEAPON_FIRE;
        if fired {
            let burst_start = self.shot.filter(|s| time - s.time < 0.2).map_or(time, |s| s.burst_start);
            self.shot = Some(Shot { time, weapon, burst_start });
        }
        self.token = token;
        fired
    }
}

#[derive(Default)]
pub struct FireState {
    client: Option<u16>,
    local: Track,
    actors: BTreeMap<u16, (u8, u8, Track)>,
}

impl FireState {
    /// Report each changed fire token once, including multiple shots at
    /// the same timestamp. `None` denotes the local player-state stream;
    /// `Some(number)` denotes a type-2 object in the snapshot.
    pub fn observe(&mut self, snapshot: &Snapshot, mut on_fire: impl FnMut(Option<u16>, i16)) {
        let player = &snapshot.player;
        let client = player.client_entity_index();
        if self.client != Some(client) {
            self.local = Track::default();
            self.client = Some(client);
        }
        if self.local.update(snapshot.server_time, player.external_event(), player.active_weapon() as u8) {
            on_fire(None, player.active_weapon());
        }
        if player.is_dead() { self.local.shot = None; }
        self.actors.retain(|number, (model, spawn, _)| {
            snapshot.objects.get(number).is_some_and(|o| {
                o.entity_type() == 2 && o.model_index() == *model && o.spawn_count() == *spawn
            })
        });
        for obj in snapshot.objects.values().filter(|o| o.entity_type() == 2) {
            let (_, _, track) = self.actors.entry(obj.number)
                .or_insert_with(|| (obj.model_index(), obj.spawn_count(), Track::default()));
            if track.update(snapshot.server_time, obj.event_id() as u16, obj.weapon()) {
                on_fire(Some(obj.number), i16::from(obj.weapon()));
            }
            if obj.is_dead() { track.shot = None; }
        }
    }

    pub(super) fn local(&self) -> Option<Shot> { self.local.shot }

    pub(super) fn actor(&self, number: u16) -> Option<Shot> {
        self.actors.get(&number)?.2.shot
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inherited_tokens_do_not_restart_fire_but_sequence_bits_do() {
        let mut track = Track::default();
        track.update(1.0, 328, 1);
        track.update(1.05, 328, 1);
        assert_eq!(track.shot.unwrap().time, 1.0);
        track.update(1.1, 584, 1);
        let shot = track.shot.unwrap();
        assert_eq!(shot.time, 1.1);
        assert_eq!(shot.view_elapsed(1.25), Some(0.25));
        assert_eq!(shot.view_elapsed(1.4), None);
        track.update(1.5, 32, 1);
        track.update(2.0, 584, 1);
        assert_eq!(track.shot.unwrap().view_elapsed(2.0), Some(0.0));
        track.update(2.1, 584, 2);
        assert!(track.shot.is_none());
    }
}
