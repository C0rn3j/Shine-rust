#[derive(Debug, Clone, Copy)]
pub(super) enum Notice {
    Item(&'static str),
    Backlog(u32, u32),
}

/// ClientDrawTimedHudAndTeamIndicators (10023e20) consumes one pending
/// handle on the first HUD draw after the previous display has finished.
#[derive(Default, Debug, Clone, Copy)]
pub(super) struct PickupHud {
    pending: Option<&'static str>,
    active: Option<(&'static str, f32)>,
    notices: [Option<(Notice, Option<f32>)>; 5],
}

impl PickupHud {
    pub(super) fn notify(&mut self, icon: &'static str) {
        self.pending = Some(icon);
        self.notices.rotate_left(1);
        self.notices[4] = Some((Notice::Item(icon), None));
    }

    pub(super) fn snapshot_warning(&mut self, latest: u32, processed: u32) {
        self.notices.rotate_left(1);
        self.notices[4] = Some((Notice::Backlog(latest, processed), None));
    }

    // Console pickup messages appear immediately, even when another
    // pickup still owns the two-second icon slot.
    pub(super) fn messages(&mut self, now: f32) -> impl Iterator<Item = Notice> + '_ {
        self.notices.iter_mut().flatten().filter_map(move |(notice, start)| {
            let age = now - *start.get_or_insert(now.floor());
            (0.0..5.0).contains(&age).then_some(*notice)
        })
    }

    pub(super) fn label(icon: &str) -> Option<(&'static str, &'static [u8])> {
            let index = crate::frontend::map_view::SIMPLE_ITEM_ICON_NAMES.iter().position(|name| *name == icon)?;
            const ITEMS: [(&str, &[u8]); 26] = [
                ("PST", b"Pistol"), ("MG", b"Machine gun"), ("SH", b"Shotgun"),
                ("GL", b"Grenade launcher"), ("SN", b"Rifle"), ("RL", b"Rocket launcher"),
                ("HB", b"Hyperblaster"), ("PLS", b"Elektra"), ("SS", b"Sonic"),
                ("MGB", b"Bullets"), ("SHS", b"Shells"), ("GLG", b"Grenades"),
                ("RLR", b"Rockets"), ("HBC", b"Cells"), ("SNB", b"Rifle ammo"),
                ("LKTR", b"Elektra ammo"), ("HN", b"Health"), ("HS", b"Health"),
                ("HL", b"Health"), ("HM", b"Health"), ("HMP", b"Medipack"),
                ("KA", b"Kevlar armor"), ("TA", b"Titanium armor"),
                ("FTLT", b"Fatality"), ("BMRG", b"Boomerang"), ("PRTR", b"Protector"),
            ];
            ITEMS.get(index).copied()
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
    fn pickup_names_stack_and_expire_independently_of_icon() {
        let mut hud = PickupHud::default();
        hud.notify("si_glauncher");
        assert_eq!(hud.messages(15.3).count(), 1);
        hud.snapshot_warning(2122, 880);
        assert_eq!(hud.messages(15.8).count(), 2);
        hud.notify("si_health_s");
        assert_eq!(hud.messages(16.3).count(), 3);
        assert_eq!(hud.messages(19.99).count(), 3);
        assert!(matches!(hud.messages(20.).next(), Some(Notice::Item("si_health_s"))));
        assert_eq!(hud.messages(21.).count(), 0);
        for icon in crate::frontend::map_view::SIMPLE_ITEM_ICON_NAMES {
            assert!(PickupHud::label(icon).is_some());
        }
    }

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
