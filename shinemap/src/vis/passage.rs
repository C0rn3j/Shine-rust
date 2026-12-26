//! v51 CreatePassages (0043ad60). Each pair of consecutive directed
//! portals bounds the set of portals reachable farther along that path.
use super::{Bits, EPS, Graph, Point, Portal, Separators, clip_limited};
use crate::Workers;

// Most pairs have very few surviving destinations. Keep dense words
// when indices would cost more than the zero words they replace.
pub(super) enum Mask {
    Dense(Bits),
    Sparse(Box<[(u16, u64)]>),
}

impl Mask {
    fn pack(bits: Bits) -> Self {
        let count = bits.0.iter().filter(|&&w| w != 0).count();
        if count * size_of::<(u16, u64)>() >= bits.0.len() * 8 {
            return Self::Dense(bits);
        }
        let mut words = Vec::with_capacity(count);
        for (i, word) in bits.0.into_iter().enumerate() {
            if word != 0 {
                // At most 32768 directed portals, or 512 words.
                words.push((i as u16, word));
            }
        }
        Self::Sparse(words.into_boxed_slice())
    }

    fn bytes(&self) -> usize {
        match self {
            Self::Dense(bits) => bits.0.capacity() * 8,
            Self::Sparse(words) => size_of_val(&**words),
        }
    }
}

#[test]
fn sparse_passages_keep_high_portal_indices() {
    // Independent chains keep the destination set tiny even though the
    // graph spans several words. The last chain starts at portal 192.
    let mut text = String::from("SPRT1 132 99 0\n");
    for chain in 0..33 {
        for step in 0..3 {
            let a = chain * 4 + step;
            let x = step * 32;
            text.push_str(&format!(
                "4 {a} {} 0 ({x} 0 0)({x} 8 0)({x} 8 8)({x} 0 8)\n",
                a + 1
            ));
        }
    }
    let graph = Graph::parse(&text, false).unwrap();
    let rows: Vec<_> = graph.portals.iter().map(|p| graph.reachable(p)).collect();
    let masks = graph.passages(&rows, Workers::default(), None).unwrap();
    let Mask::Sparse(words) = &masks[192][1] else {
        panic!("expected sparse passage")
    };
    assert_eq!(&**words, &[(3, 1 << 4)]);
    // Resume only the first forward row of the last chain. Its second
    // opening already has a finished row but still needs a passage mask.
    let mut needed = rows[192].clone();
    needed.set(192);
    let partial = graph
        .passages(&rows, Workers::default(), Some(&needed))
        .unwrap();
    assert!(partial[..192].iter().all(Vec::is_empty));
    assert!(!partial[194].is_empty());
    let Mask::Sparse(saved) = &partial[192][1] else {
        panic!("missing resumed passage")
    };
    assert_eq!(saved, words);
    let vis = graph
        .visibility(super::VisOptions::default(), &text, None)
        .unwrap();
    assert_eq!(vis[128].members().collect::<Vec<_>>(), [128, 129, 130, 131]);
}

#[test]
fn passage_masks_reject_offset_windows_before_flow() {
    let graph = Graph::parse(
        "SPRT1 5 4 0
        4 0 1 0 (0 0 0)(0 8 0)(0 8 8)(0 0 8)
        4 1 2 0 (32 0 0)(32 8 0)(32 8 8)(32 0 8)
        4 2 3 0 (64 0 0)(64 8 0)(64 8 8)(64 0 8)
        4 2 4 0 (64 24 0)(64 32 0)(64 32 8)(64 24 8)",
        false,
    )
    .unwrap();
    let rows: Vec<_> = graph.portals.iter().map(|p| graph.reachable(p)).collect();
    assert!(rows[0].has(6) && rows[2].has(6));
    for n in [1, 4] {
        let masks = graph
            .passages(&rows, Workers::new(n).unwrap(), None)
            .unwrap();
        let Mask::Dense(bits) = &masks[0][1] else {
            panic!("one nonzero word")
        };
        assert_eq!(bits.members().collect::<Vec<_>>(), [4]);
    }
}

impl Graph {
    pub(super) fn passages(
        &self,
        rows: &[Bits],
        workers: Workers,
        needed: Option<&Bits>,
    ) -> Result<Vec<Vec<Mask>>, String> {
        let count = self.portals.len();
        let required = |i| needed.is_none_or(|set| set.has(i));
        let pairs = self
            .portals
            .iter()
            .enumerate()
            .filter(|&(i, _)| required(i))
            .map(|(_, p)| self.outgoing[p.to].len())
            .sum::<usize>();
        const LIMIT: usize = 256 << 20;
        const ERROR: &str = "VIS passages exceed 256 MiB; use -nopassage for direct flow";
        use std::sync::atomic::{AtomicUsize, Ordering};
        let overhead = pairs * size_of::<Mask>() + count * size_of::<Vec<Mask>>();
        if overhead > LIMIT {
            return Err(ERROR.into());
        }
        let used = AtomicUsize::new(overhead);
        let table = workers.table(count, |i| {
            if !required(i) || used.load(Ordering::Relaxed) > LIMIT {
                return Vec::new();
            }
            let from = &self.portals[i];
            let mut separators = Separators::default();
            let mut tests = Vec::new();
            let mut winding = Vec::new();
            let mut scratch = Vec::new();
            let mut masks = Vec::with_capacity(self.outgoing[from.to].len());
            for &j in &self.outgoing[from.to] {
                // The incoming row is always part of frame.possible.
                if !rows[i].has(j) || !required(j) {
                    masks.push(Mask::Sparse(Box::default()));
                    continue;
                }
                // Use both full windings here, independent of clipping in
                // a particular recursive flow and before publishing exact rows.
                let to = &self.portals[j];
                separators.reset();
                let end = from.winding.len() + to.winding.len();
                while let Some(plane) =
                    separators.next_until::<true>(&from.winding, &to.winding, end)
                {
                    separators.planes.push(plane);
                }
                let mut mask = Bits::new(count);
                tests.clone_from(&separators.planes);
                for (word, (&a, &b)) in rows[i].0.iter().zip(&rows[j].0).enumerate() {
                    let mut candidates = a & b;
                    while candidates != 0 {
                        let k = word * 64 + candidates.trailing_zeros() as usize;
                        candidates &= candidates - 1;
                        if separators.admits(
                            &self.portals[k],
                            &mut winding,
                            &mut scratch,
                            &mut tests,
                        ) {
                            mask.set(k);
                        }
                    }
                }
                masks.push(Mask::pack(mask));
            }
            // Charge before retaining a finished row. At most one
            // uncharged row per worker can be under construction.
            let bytes = masks.iter().map(Mask::bytes).sum::<usize>();
            if used.fetch_add(bytes, Ordering::Relaxed) + bytes > LIMIT {
                return Vec::new();
            }
            masks
        })?;
        if used.into_inner() > LIMIT {
            return Err(ERROR.into());
        }
        Ok(table)
    }
}

impl Separators {
    fn admits(
        &self,
        portal: &Portal,
        winding: &mut Vec<Point>,
        scratch: &mut Vec<Point>,
        tests: &mut [super::Plane],
    ) -> bool {
        let (&first, rest) = portal.winding.split_first().unwrap();
        let mut first_survives = true;
        // Nearby openings often fail the same plane. Reorder only the
        // independent tests; clipping still uses the original plane order.
        for (i, &plane) in tests.iter().enumerate() {
            if plane.signed(portal.center) < EPS - portal.radius {
                tests.swap(0, i);
                return false;
            }
            if plane.signed(first) > EPS {
                continue;
            }
            first_survives = false;
            if !rest.iter().any(|&p| plane.signed(p) > EPS) {
                tests.swap(0, i);
                return false;
            }
        }
        // Every split retains a strictly front vertex, even when the
        // winding limit forces the clipper to keep its original input.
        if first_survives {
            return true;
        }
        // The individual plane tests may pass on different vertices.
        // 0043a7f0 clips the same polygon against every separator.
        winding.clone_from(&portal.winding);
        for &plane in &self.planes {
            clip_limited(winding, plane, scratch, 32);
            if winding.is_empty() {
                return false;
            }
        }
        true
    }
}

#[test]
fn passage_requires_a_common_surviving_region() {
    use super::Plane;
    let graph = Graph::parse("SPRT1 2 1 0\n4 0 1 0 (0 0 0)(0 8 0)(0 8 8)(0 0 8)", false).unwrap();
    let portal = &graph.portals[0];
    let mut winding = Vec::new();
    let mut scratch = Vec::new();
    let mut test = |lo: f64, hi: f64| {
        let separators = Separators {
            planes: vec![
                Plane {
                    normal: [0., 1., 0.],
                    distance: lo,
                },
                Plane {
                    normal: [0., -1., 0.],
                    distance: -hi,
                },
            ],
            ..Default::default()
        };
        let mut tests = separators.planes.clone();
        let result = separators.admits(portal, &mut winding, &mut scratch, &mut tests);
        if hi == EPS {
            assert_eq!(tests[0].normal, [0., -1., 0.]);
            assert_eq!(separators.planes[0].normal, [0., 1., 0.]);
        }
        tests.reverse();
        assert_eq!(
            result,
            separators.admits(portal, &mut winding, &mut scratch, &mut tests)
        );
        result
    };
    assert!(test(-1., 9.));
    // Both planes have front vertices, but no single corner is in the strip.
    assert!(test(3., 5.));
    assert!(!test(5., 3.));
    assert!(!test(-1., EPS));
}
