//! Fixed-tick simulation clock with bounded catch-up for slow frames.

/// Default authoritative simulation tick rate (Hz).
pub const DEFAULT_TICK_HZ: u32 = 60;
/// Default fixed simulation timestep (seconds).
pub const DEFAULT_TICK_DT: f32 = 1.0 / DEFAULT_TICK_HZ as f32;
/// Maximum frame delta accepted into the accumulator (seconds).
pub const DEFAULT_MAX_FRAME_DT: f32 = 0.1;
/// Maximum simulation ticks executed in a single render frame to avoid spiral-of-death catch-up.
pub const DEFAULT_MAX_TICKS_PER_FRAME: u32 = 4;

/// Accumulator-driven fixed-timestep clock shared by headless runners and live clients.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MatchClock {
    tick_dt: f32,
    max_frame_dt: f32,
    max_ticks_per_frame: u32,
    accumulator: f32,
    tick_index: u64,
}

impl Default for MatchClock {
    fn default() -> Self {
        Self::new(DEFAULT_TICK_HZ)
    }
}

impl MatchClock {
    /// Creates a clock with the default frame clamp and catch-up cap.
    pub fn new(tick_hz: u32) -> Self {
        Self::with_limits(tick_hz, DEFAULT_MAX_FRAME_DT, DEFAULT_MAX_TICKS_PER_FRAME)
    }

    /// Creates a clock with explicit tick rate, max frame delta, and max catch-up ticks.
    pub fn with_limits(tick_hz: u32, max_frame_dt: f32, max_ticks_per_frame: u32) -> Self {
        let hz = tick_hz.max(1);
        let max_dt = if max_frame_dt.is_finite() && max_frame_dt > 0.0 {
            max_frame_dt
        } else {
            DEFAULT_MAX_FRAME_DT
        };
        Self {
            tick_dt: 1.0 / hz as f32,
            max_frame_dt: max_dt,
            max_ticks_per_frame: max_ticks_per_frame.max(1),
            accumulator: 0.0,
            tick_index: 0,
        }
    }

    /// Adds a render frame delta (clamped to `[0, max_frame_dt]`; non-finite becomes `0.0`)
    /// and returns the number of fixed ticks to run (`0..=max_ticks_per_frame`).
    ///
    /// If the accumulator still holds a full tick or more after hitting `max_ticks_per_frame`,
    /// the excess backlog is dropped so slow frames cannot spiral.
    pub fn advance_frame(&mut self, frame_dt: f32) -> u32 {
        let clamped = if frame_dt.is_finite() && frame_dt > 0.0 {
            frame_dt.min(self.max_frame_dt)
        } else {
            0.0
        };
        self.accumulator += clamped;
        let eps = self.tick_dt * 1e-4;
        let mut ticks = 0u32;
        while self.accumulator + eps >= self.tick_dt && ticks < self.max_ticks_per_frame {
            self.accumulator = (self.accumulator - self.tick_dt).max(0.0);
            ticks += 1;
        }
        if self.accumulator + eps >= self.tick_dt {
            self.accumulator %= self.tick_dt;
        }
        ticks
    }

    /// Advances the tick counter by 1 and returns `(tick_index, sim_time_sec)`.
    pub fn begin_tick(&mut self) -> (u64, f32) {
        self.tick_index = self.tick_index.saturating_add(1);
        (self.tick_index, self.tick_index as f32 * self.tick_dt)
    }

    /// Interpolation fraction in `[0.0, 1.0)` toward the next tick.
    #[inline]
    pub fn alpha(&self) -> f32 {
        (self.accumulator / self.tick_dt).clamp(0.0, 1.0)
    }

    #[inline]
    pub const fn tick_dt(&self) -> f32 {
        self.tick_dt
    }

    #[inline]
    pub const fn tick_index(&self) -> u64 {
        self.tick_index
    }

    pub fn reset(&mut self) {
        self.accumulator = 0.0;
        self.tick_index = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn match_clock_accumulates_fixed_ticks_across_frame_rates() {
        for fps in [30u32, 60, 144] {
            let mut clock = MatchClock::new(60);
            let dt = 1.0 / fps as f32;
            let mut total_ticks = 0u32;
            for _ in 0..fps {
                total_ticks += clock.advance_frame(dt);
            }
            assert!(
                (59..=60).contains(&total_ticks),
                "expected ~60 ticks in 1s at {fps} FPS, got {total_ticks}"
            );
            assert!((0.0..1.0).contains(&clock.alpha()));
        }
    }

    #[test]
    fn match_clock_bounds_slow_frames_and_rejects_invalid_dt() {
        let mut clock = MatchClock::with_limits(60, 0.1, 4);
        assert_eq!(clock.advance_frame(0.0), 0);
        assert_eq!(clock.advance_frame(-1.0), 0);
        assert_eq!(clock.advance_frame(f32::NAN), 0);
        assert_eq!(clock.advance_frame(f32::INFINITY), 0);
        assert_eq!(clock.advance_frame(5.0), 4, "slow frame must cap at max_ticks_per_frame");
        assert!(
            clock.alpha() < 1.0,
            "excess backlog must be discarded after cap, alpha={}",
            clock.alpha()
        );
        let (t1, s1) = clock.begin_tick();
        assert_eq!(t1, 1);
        assert!((s1 - DEFAULT_TICK_DT).abs() < 1e-6);
        clock.reset();
        assert_eq!(clock.tick_index(), 0);
        assert_eq!(clock.alpha(), 0.0);
    }
}
