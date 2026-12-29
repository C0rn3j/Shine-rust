//! Deterministic gameplay RNG separated from cosmetic/audio randomness.

/// Default seed used for deterministic headless gameplay sessions.
pub const DEFAULT_GAMEPLAY_SEED: u32 = 0x9e37_79b9;

/// Portable deterministic LCG matching MSVCRT `rand()` / `lcg_unit_f32`.
///
/// Gameplay logic (weapon spread, respawn tie-breaks, combat rolls) uses this RNG
/// exclusively so cosmetic effects, particles, and audio variation can never affect
/// simulation outcomes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SimRng {
    state: u32,
}

impl Default for SimRng {
    fn default() -> Self {
        Self::new(DEFAULT_GAMEPLAY_SEED)
    }
}

impl SimRng {
    #[inline]
    pub const fn new(seed: u32) -> Self {
        Self { state: seed }
    }

    /// Returns the current internal seed/state for repeatable snapshots and test assertions.
    #[inline]
    pub const fn seed(&self) -> u32 {
        self.state
    }

    /// Mutable access for interop with existing `lcg_unit_f32(&mut u32)` helpers.
    #[inline]
    pub fn state_mut(&mut self) -> &mut u32 {
        &mut self.state
    }

    /// Advances the LCG and returns a 15-bit value in `0..=32767` (matching MSVCRT `rand()`).
    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        self.state = self.state.wrapping_mul(214_013).wrapping_add(2_531_011);
        (self.state >> 16) & 0x7fff
    }

    /// Returns a deterministic float in `[0.0, 1.0]`.
    #[inline]
    pub fn unit_f32(&mut self) -> f32 {
        self.next_u32() as f32 / 32_767.0
    }

    /// Returns a deterministic index in `0..len` (returns `0` when `len == 0`).
    #[inline]
    pub fn next_index(&mut self, len: usize) -> usize {
        if len == 0 {
            0
        } else {
            (self.next_u32() as usize) % len
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sim_rng_is_repeatable_and_bounded() {
        let mut a = SimRng::new(0x1234_5678);
        let mut b = SimRng::new(0x1234_5678);
        for _ in 0..64 {
            let va = a.next_u32();
            let vb = b.next_u32();
            assert_eq!(va, vb);
            assert!(va <= 0x7fff);
        }
        assert_eq!(a.seed(), b.seed());

        let mut c = SimRng::new(DEFAULT_GAMEPLAY_SEED);
        for _ in 0..32 {
            let u = c.unit_f32();
            assert!((0.0..=1.0).contains(&u));
            assert!(c.next_index(5) < 5);
        }
        assert_eq!(c.next_index(0), 0);
    }
}
