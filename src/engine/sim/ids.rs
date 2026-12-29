//! Stable generational identifiers for players, dynamic entities, and actors.
//!
//! Slot reuse always increments the generation counter (skipping `0`, reserved for
//! invalid/unassigned IDs), so stale owners, projectiles, or delayed events can never
//! accidentally resolve to a newly spawned occupant of the same slot.

/// Generational identifier for a connected human player slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PlayerId {
    slot: u16,
    generation: u32,
}

impl PlayerId {
    /// Sentinel value that never matches any live slot.
    pub const INVALID: Self = Self { slot: u16::MAX, generation: 0 };

    #[inline]
    pub const fn from_raw(slot: u16, generation: u32) -> Self {
        Self { slot, generation }
    }

    #[inline]
    pub const fn slot(self) -> usize {
        self.slot as usize
    }

    #[inline]
    pub const fn slot_u16(self) -> u16 {
        self.slot
    }

    #[inline]
    pub const fn generation(self) -> u32 {
        self.generation
    }

    #[inline]
    pub const fn is_valid(self) -> bool {
        self.generation != 0
    }
}

impl Default for PlayerId {
    fn default() -> Self {
        Self::INVALID
    }
}

/// Generational identifier for a dynamic world entity (bot, projectile, sonic cloud, etc.).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EntityId {
    slot: u16,
    generation: u32,
}

impl EntityId {
    /// Sentinel value that never matches any live entity.
    pub const INVALID: Self = Self { slot: u16::MAX, generation: 0 };

    #[inline]
    pub const fn from_raw(slot: u16, generation: u32) -> Self {
        Self { slot, generation }
    }

    #[inline]
    pub const fn slot(self) -> usize {
        self.slot as usize
    }

    #[inline]
    pub const fn slot_u16(self) -> u16 {
        self.slot
    }

    #[inline]
    pub const fn generation(self) -> u32 {
        self.generation
    }

    #[inline]
    pub const fn is_valid(self) -> bool {
        self.generation != 0
    }
}

impl Default for EntityId {
    fn default() -> Self {
        Self::INVALID
    }
}

/// Unified combat/scoring actor identity across human players and bots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ActorId {
    Player(PlayerId),
    Bot(EntityId),
}

#[inline]
fn next_generation(generation: u32) -> u32 {
    let next = generation.wrapping_add(1);
    if next == 0 { 1 } else { next }
}

/// Generational slot allocator for dynamic world entities (no payload stored inside).
#[derive(Clone, Debug, Default)]
pub struct EntityIdAllocator {
    /// `(generation, occupied)`. Valid generations are always `>= 1`.
    slots: Vec<(u32, bool)>,
    live_count: usize,
}

impl EntityIdAllocator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Allocates the lowest vacant slot with a freshly incremented generation.
    pub fn allocate(&mut self) -> EntityId {
        if let Some((idx, entry)) = self.slots.iter_mut().enumerate().find(|(_, (_, occ))| !*occ) {
            entry.0 = next_generation(entry.0);
            entry.1 = true;
            self.live_count += 1;
            EntityId::from_raw(idx as u16, entry.0)
        } else {
            let idx = self.slots.len();
            assert!(idx < u16::MAX as usize, "EntityIdAllocator slot table exhausted");
            self.slots.push((1, true));
            self.live_count += 1;
            EntityId::from_raw(idx as u16, 1)
        }
    }

    /// Releases `id` if it is currently live. Stale or double-free calls are ignored and return `false`.
    pub fn free(&mut self, id: EntityId) -> bool {
        if !id.is_valid() {
            return false;
        }
        let Some(entry) = self.slots.get_mut(id.slot()) else {
            return false;
        };
        if entry.1 && entry.0 == id.generation() {
            entry.1 = false;
            self.live_count -= 1;
            true
        } else {
            false
        }
    }

    /// Returns `true` only if `id` refers to a currently live allocation of the exact same generation.
    pub fn is_live(&self, id: EntityId) -> bool {
        id.is_valid()
            && self
                .slots
                .get(id.slot())
                .is_some_and(|&(generation, occ)| occ && generation == id.generation())
    }

    pub fn len(&self) -> usize {
        self.live_count
    }

    pub fn is_empty(&self) -> bool {
        self.live_count == 0
    }
}

/// Generational slot container for connected human players.
#[derive(Clone, Debug)]
pub struct PlayerSlots<T> {
    slots: Vec<(u32, Option<T>)>,
    live_count: usize,
}

impl<T> Default for PlayerSlots<T> {
    fn default() -> Self {
        Self { slots: Vec::new(), live_count: 0 }
    }
}

impl<T> PlayerSlots<T> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts `value` into the lowest vacant slot, bumping its generation.
    pub fn insert(&mut self, value: T) -> PlayerId {
        if let Some((idx, entry)) = self.slots.iter_mut().enumerate().find(|(_, (_, v))| v.is_none()) {
            entry.0 = next_generation(entry.0);
            entry.1 = Some(value);
            self.live_count += 1;
            PlayerId::from_raw(idx as u16, entry.0)
        } else {
            let idx = self.slots.len();
            assert!(idx < u16::MAX as usize, "PlayerSlots table exhausted");
            self.slots.push((1, Some(value)));
            self.live_count += 1;
            PlayerId::from_raw(idx as u16, 1)
        }
    }

    /// Removes and returns the occupant only if `id` matches the live generation.
    pub fn remove(&mut self, id: PlayerId) -> Option<T> {
        if !id.is_valid() {
            return None;
        }
        let entry = self.slots.get_mut(id.slot())?;
        if entry.0 == id.generation() && entry.1.is_some() {
            self.live_count -= 1;
            entry.1.take()
        } else {
            None
        }
    }

    /// Returns a shared reference only if `id` matches the live generation.
    pub fn get(&self, id: PlayerId) -> Option<&T> {
        if !id.is_valid() {
            return None;
        }
        let entry = self.slots.get(id.slot())?;
        if entry.0 == id.generation() {
            entry.1.as_ref()
        } else {
            None
        }
    }

    /// Returns a mutable reference only if `id` matches the live generation.
    pub fn get_mut(&mut self, id: PlayerId) -> Option<&mut T> {
        if !id.is_valid() {
            return None;
        }
        let entry = self.slots.get_mut(id.slot())?;
        if entry.0 == id.generation() {
            entry.1.as_mut()
        } else {
            None
        }
    }

    /// Iterates live `(PlayerId, &T)` pairs in deterministic slot order.
    pub fn iter(&self) -> impl Iterator<Item = (PlayerId, &T)> {
        self.slots.iter().enumerate().filter_map(|(idx, (generation, val))| {
            val.as_ref().map(|v| (PlayerId::from_raw(idx as u16, *generation), v))
        })
    }

    /// Iterates live `(PlayerId, &mut T)` pairs in deterministic slot order.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (PlayerId, &mut T)> {
        self.slots.iter_mut().enumerate().filter_map(|(idx, (generation, val))| {
            val.as_mut().map(|v| (PlayerId::from_raw(idx as u16, *generation), v))
        })
    }

    /// Returns all currently live [`PlayerId`]s in deterministic slot order.
    pub fn ids(&self) -> Vec<PlayerId> {
        self.iter().map(|(id, _)| id).collect()
    }

    pub fn len(&self) -> usize {
        self.live_count
    }

    pub fn is_empty(&self) -> bool {
        self.live_count == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_slots_reuse_increments_generation_and_rejects_stale_id() {
        let mut slots = PlayerSlots::new();
        let p1 = slots.insert("alice");
        assert_eq!(p1.slot(), 0);
        assert_eq!(p1.generation(), 1);
        assert_eq!(slots.get(p1), Some(&"alice"));

        assert_eq!(slots.remove(p1), Some("alice"));
        assert!(slots.is_empty());
        assert_eq!(slots.get(p1), None);
        assert_eq!(slots.remove(p1), None);

        let p2 = slots.insert("bob");
        assert_eq!(p2.slot(), 0);
        assert_eq!(p2.generation(), 2);
        assert_ne!(p1, p2);

        // Stale handle cannot read, mutate, or remove the new occupant.
        assert_eq!(slots.get(p1), None);
        assert_eq!(slots.get_mut(p1), None);
        assert_eq!(slots.remove(p1), None);
        assert_eq!(slots.get(p2), Some(&"bob"));
        assert_eq!(slots.len(), 1);

        // Invalid sentinel never resolves.
        assert_eq!(slots.get(PlayerId::INVALID), None);
        assert_eq!(slots.get_mut(PlayerId::INVALID), None);
        assert_eq!(slots.remove(PlayerId::INVALID), None);
    }

    #[test]
    fn entity_id_allocator_rejects_stale_and_double_free() {
        let mut alloc = EntityIdAllocator::new();
        let e1 = alloc.allocate();
        let e2 = alloc.allocate();
        assert_eq!((e1.slot(), e1.generation()), (0, 1));
        assert_eq!((e2.slot(), e2.generation()), (1, 1));
        assert!(alloc.is_live(e1));
        assert!(alloc.is_live(e2));

        assert!(alloc.free(e1));
        assert!(!alloc.free(e1));
        assert!(!alloc.is_live(e1));

        let e3 = alloc.allocate();
        assert_eq!((e3.slot(), e3.generation()), (0, 2));
        assert!(!alloc.is_live(e1));
        assert!(alloc.is_live(e3));
        assert!(!alloc.free(e1));
        assert!(alloc.is_live(e3));
        assert!(!alloc.is_live(EntityId::INVALID));
    }

    #[test]
    fn generation_wrap_skips_zero() {
        let mut slots = PlayerSlots::new();
        let id = slots.insert(1);
        slots.slots[0].0 = u32::MAX;
        assert!(slots.remove(PlayerId::from_raw(0, u32::MAX)).is_some());
        let wrapped = slots.insert(2);
        assert_eq!(wrapped.slot(), id.slot());
        assert_eq!(wrapped.generation(), 1);
        assert!(wrapped.is_valid());
    }
}
