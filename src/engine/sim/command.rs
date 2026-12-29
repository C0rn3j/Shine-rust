//! Per-player command representation and frame-rate-independent input accumulator.

/// Bitmask of discrete/held player action buttons in a [`PlayerCommand`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CommandButtons(u32);

impl CommandButtons {
    pub const ATTACK: Self = Self(1 << 0);
    pub const JUMP: Self = Self(1 << 1);
    pub const CROUCH: Self = Self(1 << 2);
    pub const SPRINT: Self = Self(1 << 3);
    pub const USE_MEDIPACK: Self = Self(1 << 4);
    pub const DISMISS_BRIEFING: Self = Self(1 << 5);
    pub const ZOOM: Self = Self(1 << 6);

    #[inline]
    pub const fn empty() -> Self {
        Self(0)
    }

    #[inline]
    pub const fn from_bits_truncate(bits: u32) -> Self {
        let all: u32 = Self::ATTACK.0
            | Self::JUMP.0
            | Self::CROUCH.0
            | Self::SPRINT.0
            | Self::USE_MEDIPACK.0
            | Self::DISMISS_BRIEFING.0
            | Self::ZOOM.0;
        Self(bits & all)
    }

    #[inline]
    pub const fn bits(self) -> u32 {
        self.0
    }

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[inline]
    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    #[inline]
    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }

    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[inline]
    pub const fn difference(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    #[inline]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// Requested weapon change attached to a [`PlayerCommand`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeaponSelect {
    /// Select a specific weapon slot (`0..=8`).
    Slot(u8),
    /// Relative cycle step (positive = next weapon, negative = previous weapon).
    Cycle(i8),
}

/// One tick's worth of player intent, independent of SDL keycodes and client bindings.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerCommand {
    pub seq: u32,
    pub forward_move: f32,
    pub side_move: f32,
    pub up_move: f32,
    pub aim_yaw_deg: f32,
    pub aim_pitch_deg: f32,
    pub held_buttons: CommandButtons,
    pub pressed_buttons: CommandButtons,
    pub weapon_select: Option<WeaponSelect>,
}

impl PlayerCommand {
    /// True if `btn` is currently held OR was tapped/pressed since the previous tick.
    #[inline]
    pub fn is_active(&self, btn: CommandButtons) -> bool {
        self.held_buttons.contains(btn) || self.pressed_buttons.contains(btn)
    }

    /// True only if `btn` had a rising edge / tap delivered in this tick.
    #[inline]
    pub fn was_pressed(&self, btn: CommandButtons) -> bool {
        self.pressed_buttons.contains(btn)
    }

    /// Normalized world-space XY movement wish vector matching `player_loop.rs` conventions.
    pub fn wish_xy(&self) -> [f32; 2] {
        let yaw_rad = self.aim_yaw_deg.to_radians();
        let fwd_xy = [-yaw_rad.sin(), yaw_rad.cos()];
        let right_xy = [yaw_rad.cos(), yaw_rad.sin()];
        let mut wish = [
            fwd_xy[0] * self.forward_move + right_xy[0] * self.side_move,
            fwd_xy[1] * self.forward_move + right_xy[1] * self.side_move,
        ];
        let len = (wish[0] * wish[0] + wish[1] * wish[1]).sqrt();
        if len > 1e-4 {
            wish[0] /= len;
            wish[1] /= len;
        }
        wish
    }
}

/// Collects client input events between fixed simulation ticks so short taps survive
/// zero-tick frames and fire exactly once even when a frame spans multiple ticks.
#[derive(Clone, Debug, Default)]
pub struct PlayerInputAccumulator {
    next_seq: u32,
    held: CommandButtons,
    latched_presses: CommandButtons,
    pending_weapon: Option<WeaponSelect>,
    forward_move: f32,
    side_move: f32,
    up_move: f32,
    aim_yaw_deg: f32,
    aim_pitch_deg: f32,
}

impl PlayerInputAccumulator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record a button press: sets held state and latches a rising edge for the next tick.
    pub fn press(&mut self, btn: CommandButtons) {
        self.held.insert(btn);
        self.latched_presses.insert(btn);
    }

    /// Record a button release: clears held state while preserving any unconsumed tap latch.
    pub fn release(&mut self, btn: CommandButtons) {
        self.held.remove(btn);
    }

    /// Record an instantaneous action tap without leaving the button held.
    pub fn tap(&mut self, btn: CommandButtons) {
        self.latched_presses.insert(btn);
    }

    /// Reconcile live held button state, latching rising edges into `latched_presses`.
    pub fn sync_held(&mut self, live_held: CommandButtons) {
        let rising = live_held.difference(self.held);
        self.latched_presses.insert(rising);
        self.held = live_held;
    }

    /// Queue a weapon slot selection or relative cycle delta.
    pub fn request_weapon(&mut self, sel: WeaponSelect) {
        self.pending_weapon = match (self.pending_weapon, sel) {
            (_, WeaponSelect::Slot(slot)) => Some(WeaponSelect::Slot(slot)),
            (Some(WeaponSelect::Cycle(prev)), WeaponSelect::Cycle(delta)) => {
                let sum = prev.saturating_add(delta);
                (sum != 0).then_some(WeaponSelect::Cycle(sum))
            }
            (_, WeaponSelect::Cycle(delta)) => (delta != 0).then_some(WeaponSelect::Cycle(delta)),
        };
    }

    /// Update clamped movement axes (`-1.0..=1.0`).
    pub fn set_axes(&mut self, forward: f32, side: f32, up: f32) {
        self.forward_move = forward.clamp(-1.0, 1.0);
        self.side_move = side.clamp(-1.0, 1.0);
        self.up_move = up.clamp(-1.0, 1.0);
    }

    /// Update aim angles in degrees (pitch clamped to `-89.0..=89.0`).
    pub fn set_aim(&mut self, yaw_deg: f32, pitch_deg: f32) {
        self.aim_yaw_deg = yaw_deg;
        self.aim_pitch_deg = pitch_deg.clamp(-89.0, 89.0);
    }

    /// Clear held/latched buttons, weapon selection, and axes while keeping `next_seq` monotonic.
    pub fn clear(&mut self) {
        self.held = CommandButtons::empty();
        self.latched_presses = CommandButtons::empty();
        self.pending_weapon = None;
        self.forward_move = 0.0;
        self.side_move = 0.0;
        self.up_move = 0.0;
    }

    /// Emit the next sequenced [`PlayerCommand`] and consume one-shot press/weapon latches.
    pub fn consume_tick(&mut self) -> PlayerCommand {
        self.next_seq = self.next_seq.wrapping_add(1);
        let cmd = PlayerCommand {
            seq: self.next_seq,
            forward_move: self.forward_move,
            side_move: self.side_move,
            up_move: self.up_move,
            aim_yaw_deg: self.aim_yaw_deg,
            aim_pitch_deg: self.aim_pitch_deg,
            held_buttons: self.held,
            pressed_buttons: self.latched_presses,
            weapon_select: self.pending_weapon.take(),
        };
        self.latched_presses = CommandButtons::empty();
        cmd
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_sequence_numbers_increment_monotonically() {
        let mut acc = PlayerInputAccumulator::new();
        let c1 = acc.consume_tick();
        let c2 = acc.consume_tick();
        acc.clear();
        let c3 = acc.consume_tick();
        assert_eq!((c1.seq, c2.seq, c3.seq), (1, 2, 3));
    }

    #[test]
    fn short_tap_survives_zero_tick_frame_and_fires_once_across_multiple_ticks() {
        let mut acc = PlayerInputAccumulator::new();
        // Press and release before any tick runs (zero-tick render frame).
        acc.press(CommandButtons::ATTACK);
        acc.release(CommandButtons::ATTACK);

        // Next render frame executes 3 simulation ticks.
        let t1 = acc.consume_tick();
        let t2 = acc.consume_tick();
        let t3 = acc.consume_tick();

        assert_eq!(t1.pressed_buttons, CommandButtons::ATTACK);
        assert!(t1.is_active(CommandButtons::ATTACK));
        assert!(!t1.held_buttons.contains(CommandButtons::ATTACK));

        assert!(t2.pressed_buttons.is_empty());
        assert!(!t2.is_active(CommandButtons::ATTACK));

        assert!(t3.pressed_buttons.is_empty());
        assert!(!t3.is_active(CommandButtons::ATTACK));
    }

    #[test]
    fn held_button_reports_pressed_only_on_first_tick_across_multi_tick_frame() {
        let mut acc = PlayerInputAccumulator::new();
        acc.sync_held(CommandButtons::JUMP);

        let t1 = acc.consume_tick();
        let t2 = acc.consume_tick();

        assert!(t1.was_pressed(CommandButtons::JUMP));
        assert!(t1.is_active(CommandButtons::JUMP));
        assert!(t1.held_buttons.contains(CommandButtons::JUMP));

        assert!(!t2.was_pressed(CommandButtons::JUMP));
        assert!(t2.is_active(CommandButtons::JUMP));
        assert!(t2.held_buttons.contains(CommandButtons::JUMP));
    }

    #[test]
    fn weapon_select_slot_and_cycle_accumulation() {
        let mut acc = PlayerInputAccumulator::new();
        acc.request_weapon(WeaponSelect::Cycle(1));
        acc.request_weapon(WeaponSelect::Cycle(1));
        assert_eq!(acc.consume_tick().weapon_select, Some(WeaponSelect::Cycle(2)));
        assert_eq!(acc.consume_tick().weapon_select, None);

        // Opposite cycles cancel out.
        acc.request_weapon(WeaponSelect::Cycle(1));
        acc.request_weapon(WeaponSelect::Cycle(-1));
        assert_eq!(acc.consume_tick().weapon_select, None);

        // Slot overrides previous cycle or slot.
        acc.request_weapon(WeaponSelect::Cycle(2));
        acc.request_weapon(WeaponSelect::Slot(4));
        assert_eq!(acc.consume_tick().weapon_select, Some(WeaponSelect::Slot(4)));
    }

    #[test]
    fn wish_xy_normalizes_diagonal_and_maps_yaw() {
        let cmd = PlayerCommand {
            forward_move: 1.0,
            side_move: 1.0,
            aim_yaw_deg: 0.0,
            ..Default::default()
        };
        let wish = cmd.wish_xy();
        let inv_sqrt2 = std::f32::consts::FRAC_1_SQRT_2;
        assert!((wish[0] - inv_sqrt2).abs() < 1e-5);
        assert!((wish[1] - inv_sqrt2).abs() < 1e-5);

        let turned = PlayerCommand {
            forward_move: 1.0,
            aim_yaw_deg: 90.0,
            ..Default::default()
        };
        let w = turned.wish_xy();
        assert!((w[0] + 1.0).abs() < 1e-5);
        assert!(w[1].abs() < 1e-5);
    }
}
