//! Reuse completed windows within one directed row.
use super::{Bits, Frame, Point};

const SLOTS: usize = 4096;
const WARMUP: usize = 5000;
const LONG_FLOW: usize = 100_000;
const MERGED_DIRECT_FLOW: usize = 500_000;
const LARGE_SLOTS: usize = 16 * SLOTS;

#[derive(Default)]
struct Window {
    generation: usize,
    incoming: usize,
    source: Vec<Point>,
    pass: Vec<Point>,
    possible: Bits,
}

#[derive(Default)]
pub(super) struct Windows {
    visits: usize,
    slots: Vec<Window>,
    merged_direct: bool,
}

fn index(incoming: usize, frame: &Frame, slots: usize, exact: bool) -> usize {
    // Collisions only evict an entry. Always check both polygons in full.
    let mut h = incoming as u64;
    // v51 often reaches the same opening with several alternating masks.
    // Keep those visits in separate slots. v50 looks up subsets before
    // materializing the intersection, so its key stays geometry-only.
    if exact {
        h ^= frame.possible.0.iter().fold(0, |sum, word| sum ^ word);
    }
    for p in frame.source.iter().chain(&frame.pass) {
        h = h.rotate_left(9)
            ^ p[0].to_bits()
            ^ p[1].to_bits().rotate_left(20)
            ^ p[2].to_bits().rotate_left(40);
    }
    (h.wrapping_mul(0x9e3779b97f4a7c15) >> (64 - slots.ilog2())) as usize
}

impl Windows {
    pub(super) fn new(merged_direct: bool) -> Self {
        Self {
            merged_direct,
            ..Self::default()
        }
    }

    fn lookup(&mut self, incoming: usize, candidate: &mut Frame, exact: bool) -> Option<&Window> {
        self.visits += 1;
        if self.visits < WARMUP {
            return None;
        }
        if self.slots.is_empty() {
            self.slots.resize_with(SLOTS, Window::default);
        } else if self.visits == LONG_FLOW {
            // Only the most expensive rows need the larger table. Keep
            // old entries in the first quarter; they can safely be evicted
            // because every hit rechecks the full key and candidate mask.
            self.slots.resize_with(4 * SLOTS, Window::default);
        } else if self.visits == MERGED_DIRECT_FLOW
            && exact
            && self.merged_direct
            // Limit the possible-bit storage in this tier to 64 MiB per
            // worker. The two clipped windings and headers are additional.
            && candidate.possible.0.len() <= 128
        {
            self.slots.resize_with(LARGE_SLOTS, Window::default);
        }
        candidate.window = index(incoming, candidate, self.slots.len(), exact);
        Some(&self.slots[candidate.window])
    }

    // v51's directional separator prefixes depend on which siblings
    // survive pruning. Reuse only a completed visit that added nothing,
    // with identical possible bits and no visible bit added since entry.
    pub(super) fn repeated(&mut self, candidate: &mut Frame) -> bool {
        self.lookup(candidate.incoming, candidate, true)
            .is_some_and(|w| {
                w.generation == candidate.generation
                    && w.incoming == candidate.incoming
                    && w.pass == candidate.pass
                    && w.source == candidate.source
                    && w.possible.0 == candidate.possible.0
            })
    }

    pub(super) fn covered(
        &mut self,
        incoming: usize,
        candidate: &mut Frame,
        parent: &[u64],
        row: &Bits,
    ) -> bool {
        let Some(w) = self.lookup(incoming, candidate, false) else {
            return false;
        };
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
            w.generation = frame.generation;
            w.incoming = frame.incoming;
            std::mem::swap(&mut w.pass, &mut frame.pass);
            std::mem::swap(&mut w.source, &mut frame.source);
            std::mem::swap(&mut w.possible, &mut frame.possible);
        }
    }
}

#[test]
fn largest_cache_is_limited_to_long_merged_direct_rows_with_small_masks() {
    for (merged_direct, exact, words, expected) in [
        (true, true, 128, LARGE_SLOTS),
        (true, true, 129, 4 * SLOTS),
        (false, true, 128, 4 * SLOTS),
        (true, false, 128, 4 * SLOTS),
    ] {
        let mut windows = Windows::new(merged_direct);
        let mut frame = Frame {
            possible: Bits(vec![0; words]),
            ..Default::default()
        };
        for visits in [WARMUP, LONG_FLOW, MERGED_DIRECT_FLOW] {
            windows.visits = visits - 1;
            windows.lookup(1, &mut frame, exact).unwrap();
        }
        assert_eq!(windows.slots.len(), expected);
    }
}

#[test]
fn v51_reuse_requires_unchanged_visibility_and_identical_candidates() {
    let mut windows = Windows {
        visits: WARMUP - 1,
        ..Default::default()
    };
    let make = || Frame {
        generation: 3,
        incoming: 7,
        source: vec![[1., 2., 3.]; 4],
        pass: vec![[4., 5., 6.]; 3],
        possible: Bits(vec![5, 1 << 63]),
        ..Default::default()
    };
    let mut frame = make();
    assert!(!windows.repeated(&mut frame));
    windows.finish(&mut frame);
    let mut candidate = make();
    assert!(windows.repeated(&mut candidate));
    candidate.possible.0[0] = 1;
    assert!(!windows.repeated(&mut candidate));
    windows.finish(&mut candidate);
    // Both masks should survive alternating visits at this opening.
    let mut candidate = make();
    assert!(windows.repeated(&mut candidate));
    // A collision in the XOR fold cannot stand in for mask equality.
    candidate.possible.0[0] ^= 4;
    candidate.possible.0[1] ^= 4;
    assert!(!windows.repeated(&mut candidate));
    let mut candidate = make();
    candidate.generation += 1;
    assert!(!windows.repeated(&mut candidate));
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
