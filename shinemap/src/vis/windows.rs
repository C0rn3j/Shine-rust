//! Reuse completed v50 windows within one directed row.
use super::{Bits, Frame, Point};

const SLOTS: usize = 4096;
const WARMUP: usize = 5000;
const LONG_FLOW: usize = 100_000;

#[derive(Default)]
struct Window {
    incoming: usize,
    source: Vec<Point>,
    pass: Vec<Point>,
    possible: Bits,
}

#[derive(Default)]
pub(super) struct Windows {
    visits: usize,
    slots: Vec<Window>,
}

fn index(incoming: usize, frame: &Frame, slots: usize) -> usize {
    // Collisions only evict an entry. Always check both polygons in full.
    let mut h = incoming as u64;
    for p in frame.source.iter().chain(&frame.pass) {
        h = h.rotate_left(9)
            ^ p[0].to_bits()
            ^ p[1].to_bits().rotate_left(20)
            ^ p[2].to_bits().rotate_left(40);
    }
    (h.wrapping_mul(0x9e3779b97f4a7c15) >> (64 - slots.ilog2())) as usize
}

impl Windows {
    pub(super) fn covered(
        &mut self,
        incoming: usize,
        candidate: &mut Frame,
        parent: &[u64],
        row: &Bits,
    ) -> bool {
        self.visits += 1;
        if self.visits < WARMUP {
            return false;
        }
        if self.slots.is_empty() {
            self.slots.resize_with(SLOTS, Window::default);
        } else if self.visits == LONG_FLOW {
            // Only the most expensive rows need the larger table. Keep
            // old entries in the first quarter; they can safely be evicted
            // because every hit rechecks the full key and candidate mask.
            self.slots.resize_with(4 * SLOTS, Window::default);
        }
        candidate.window = index(incoming, candidate, self.slots.len());
        let w = &self.slots[candidate.window];
        // The source row fixes all rank-dependent pruning rows. With the
        // same two windings, clipping is identical and a smaller possible
        // set can only remove paths. A previously skipped branch had no
        // unseen bits; the visible set has only grown since then.
        w.incoming == incoming
            && w.pass == candidate.pass
            && w.source == candidate.source
            && parent
                .iter()
                .zip(&row.0)
                .zip(&w.possible.0)
                .all(|((a, b), c)| a & b & !c == 0)
    }

    pub(super) fn finish(&mut self, frame: &mut Frame) {
        if let Some(w) = self.slots.get_mut(frame.window) {
            w.incoming = frame.incoming;
            std::mem::swap(&mut w.pass, &mut frame.pass);
            std::mem::swap(&mut w.source, &mut frame.source);
            std::mem::swap(&mut w.possible, &mut frame.possible);
        }
    }
}

#[test]
fn reuse_requires_both_windings_and_a_subset_of_the_finished_mask() {
    let mut windows = Windows {
        visits: WARMUP - 1,
        ..Default::default()
    };
    let make = || Frame {
        incoming: 7,
        source: vec![[1., 2., 3.]; 4],
        pass: vec![[4., 5., 6.]; 3],
        possible: Bits(vec![5, 1 << 63]),
        ..Default::default()
    };
    let mut frame = make();
    let row = Bits(vec![7, u64::MAX]);
    let subset = [9, 1 << 63];
    assert!(!windows.covered(7, &mut frame, &subset, &row));
    let slot = frame.window;
    windows.finish(&mut frame);
    let mut candidate = make();
    assert!(windows.covered(7, &mut candidate, &subset, &row));
    assert!(!windows.covered(7, &mut candidate, &[9, 1], &row));
    assert!(!windows.covered(7, &mut candidate, &[3, 0], &row));
    // Force collisions to exercise the equality checks independently of hashing.
    windows.slots[slot].source[1][0] += 1.;
    assert!(!windows.covered(7, &mut candidate, &subset, &row));
    windows.slots[slot].source = candidate.source.clone();
    windows.slots[slot].pass[2][1] += 1.;
    assert!(!windows.covered(7, &mut candidate, &subset, &row));
    windows.slots[slot].pass = candidate.pass.clone();
    windows.slots[slot].incoming = 9;
    assert!(!windows.covered(7, &mut candidate, &subset, &row));
}
