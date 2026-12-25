//! v51 CreatePassages (0043ad60). Each pair of consecutive directed
//! portals bounds the set of portals reachable farther along that path.
use super::{Bits, EPS, Graph, Point, Portal, Separators, clip_limited};
use crate::Workers;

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
        let masks = graph.passages(&rows, Workers::new(n).unwrap()).unwrap();
        assert_eq!(masks[0][1].members().collect::<Vec<_>>(), [4]);
    }
}

impl Graph {
    pub(super) fn passages(
        &self,
        rows: &[Bits],
        workers: Workers,
    ) -> Result<Vec<Vec<Bits>>, String> {
        let count = self.portals.len();
        let pairs = self
            .portals
            .iter()
            .map(|p| self.outgoing[p.to].len())
            .sum::<usize>();
        let bytes = count.div_ceil(64) * 8 + size_of::<Bits>();
        if pairs > (256 << 20) / bytes {
            return Err("VIS passages exceed 256 MiB; use -nopassage for direct flow".into());
        }
        let mut table = Vec::with_capacity(count);
        workers.ordered(
            count,
            |i| {
                let from = &self.portals[i];
                let mut separators = Separators::default();
                let mut winding = Vec::new();
                let mut scratch = Vec::new();
                let mut masks = Vec::with_capacity(self.outgoing[from.to].len());
                for &j in &self.outgoing[from.to] {
                    // Use both full windings here, independent of clipping in
                    // a particular recursive flow and before publishing exact rows.
                    let to = &self.portals[j];
                    separators.reset();
                    let end = from.winding.len() + to.winding.len();
                    while let Some(plane) =
                        separators.next_until::<true, true>(&from.winding, &to.winding, end)?
                    {
                        separators.planes.push(plane);
                    }
                    let mut mask = Bits::new(count);
                    for k in rows[i].members() {
                        if rows[j].has(k)
                            && separators.admits(&self.portals[k], &mut winding, &mut scratch)?
                        {
                            mask.set(k);
                        }
                    }
                    masks.push(mask);
                }
                Ok(masks)
            },
            |_, masks| {
                table.push(masks);
                Ok(())
            },
        )?;
        Ok(table)
    }
}

impl Separators {
    fn admits(
        &self,
        portal: &Portal,
        winding: &mut Vec<Point>,
        scratch: &mut Vec<Point>,
    ) -> Result<bool, String> {
        for &plane in &self.planes {
            if plane.signed(portal.center) < EPS - portal.radius
                || !portal.winding.iter().any(|&p| plane.signed(p) > EPS)
            {
                return Ok(false);
            }
        }
        // The individual plane tests may pass on different vertices.
        // 0043a7f0 clips the same polygon against every separator.
        winding.clone_from(&portal.winding);
        for &plane in &self.planes {
            clip_limited(winding, plane, scratch, 32)?;
            if winding.is_empty() {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
