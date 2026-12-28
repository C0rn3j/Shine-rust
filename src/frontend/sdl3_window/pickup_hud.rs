/// ClientDrawTimedHudAndTeamIndicators (10023e20) consumes one pending
/// handle on the first HUD draw after the previous display has finished.
#[derive(Default, Debug, Clone, Copy)]
pub(super) struct PickupHud {
    pending: Option<&'static str>,
    active: Option<(&'static str, f32)>,
}

impl PickupHud {
    pub(super) fn notify(&mut self, icon: &'static str) {
        self.pending = Some(icon);
    }

    pub(super) fn sample(&mut self, now: f32) -> Option<(&'static str, f32)> {
        if self.active.is_none() {
            self.active = Some((self.pending.take()?, now));
        }
        let (icon, start) = self.active?;
        let age = now - start;
        if !(0.0..2.0).contains(&age) {
            self.active = None;
            return None;
        }
        // 10023ec6 submits 1-age after one second. The renderer packs
        // this into a byte, wrapping negative intensities through 255.
        let value = if age < 1.0 { age } else { 1.0 - age };
        let byte = (value * 255.0) as i32 as u8;
        (byte != 0).then_some((icon, f32::from(byte) / 255.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pickup_hud_reserves_two_seconds_and_keeps_only_latest_pending() {
        let mut hud = PickupHud::default();
        hud.notify("si_health_s");
        assert_eq!(hud.sample(10.), None);
        hud.notify("si_armor_1");
        assert_eq!(hud.sample(10.5), Some(("si_health_s", 127./255.)));
        assert_eq!(hud.sample(11.), None);
        hud.notify("si_shotgun");
        assert_eq!(hud.sample(11.75), Some(("si_health_s", 65./255.)));
        assert_eq!(hud.sample(12.), None);
        assert_eq!(hud.sample(12.25), None);
        assert_eq!(hud.sample(12.5), Some(("si_shotgun", 63./255.)));
    }
}
