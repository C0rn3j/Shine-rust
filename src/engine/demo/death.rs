//! Death events are brief; RF_DEAD_ENTITY persists after the token changes.
use super::snapshot::Snapshot;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeathPose {
    pub variant: usize,
    /// A body or a death first seen after its event holds the last frame.
    pub elapsed: Option<f32>,
}

struct Death {
    identity: (u8, u8, u8),
    variant: usize,
    start: Option<f32>,
}

#[derive(Default)]
pub(super) struct Deaths(BTreeMap<u16, Death>);

impl Deaths {
    pub(super) fn observe(&mut self, snapshot: &Snapshot) {
        self.0.retain(|number, death| {
            snapshot.objects.get(number).is_some_and(|obj| {
                obj.is_dead() && death.identity == (obj.entity_type(), obj.model_index(), obj.spawn_count())
            })
        });
        for obj in snapshot.objects.values().filter(|o| o.is_dead() && matches!(o.entity_type(), 0 | 2)) {
            let kind = obj.entity_type();
            let event = obj.event_id() & 0xff;
            let dying = kind == 2 && event == 67;
            let body = kind == 0 && event == 65;
            let death = self.0.entry(obj.number).or_insert(Death {
                identity: (kind, obj.model_index(), obj.spawn_count()),
                variant: 1, // abdomen hit fallback when the event is unavailable
                start: None,
            });
            if dying {
                death.start.get_or_insert(snapshot.server_time);
            }
            if (dying || body) && obj.event_param() < 6 {
                death.variant = obj.event_param() as usize;
            }
        }
    }

    pub(super) fn pose(&self, number: u16, time: f32) -> Option<DeathPose> {
        let death = self.0.get(&number)?;
        Some(DeathPose {
            variant: death.variant,
            elapsed: death.start.map(|start| (time - start).max(0.0)),
        })
    }
}
