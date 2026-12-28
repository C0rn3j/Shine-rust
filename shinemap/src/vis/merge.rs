//! v51 SPRT1 leaf and directed portal merging (0043c070..0043c9a0).
use super::{Graph, Plane, Point, Portal, cross, dot, sphere, sub, unit};

pub(super) struct Boundary {
    plane: Plane,
    points: Vec<Point>,
}

impl Boundary {
    pub(super) fn new(points: Vec<Point>) -> Result<Self, String> {
        // SPRT1 rounding can leave the first three vertices collinear
        // on a valid boundary (customs, cluster 633).
        let plane = super::portal_plane(&points, false)
            .ok_or("degenerate or nonplanar SPRT1 boundary face")?;
        Ok(Self { plane, points })
    }
}

impl Graph {
    fn convex(&self, faces: &[Vec<Boundary>], a: usize, b: usize) -> bool {
        let walls = |id: usize, skip: usize| {
            faces[id]
                .iter()
                .map(|f| (f.plane, f.points.as_slice()))
                .chain(
                    self.outgoing[id]
                        .iter()
                        .map(|&i| &self.portals[i])
                        .filter(move |p| p.to != skip)
                        .map(|p| (p.plane, p.winding.as_slice())),
                )
        };
        // 0043bfd0 tests both directions, excluding the common opening.
        walls(a, b).all(|(pa, wa)| {
            walls(b, a).all(|(pb, wb)| {
                wa.iter().all(|&p| pb.signed(p) <= 0.2) && wb.iter().all(|&p| pa.signed(p) <= 0.2)
            })
        })
    }

    pub(super) fn merge(&mut self, mut faces: Vec<Vec<Boundary>>) -> Result<(), String> {
        loop {
            let mut changed = false;
            for a in 0..self.outgoing.len() {
                let Some(b) = self.outgoing[a]
                    .iter()
                    .map(|&i| &self.portals[i])
                    .filter(|p| !p.hint)
                    .map(|p| p.to)
                    .find(|&b| self.convex(&faces, a, b))
                else {
                    continue;
                };
                // Append the destination's records after the source's. Until
                // coalescing, directed twins are consecutive in the arena.
                let mut links = std::mem::take(&mut self.outgoing[a]);
                links.retain(|&i| self.portals[i].to != b);
                for &i in &links {
                    self.portals[i ^ 1].to = b;
                }
                self.outgoing[b].retain(|&i| self.portals[i].to != a);
                links.append(&mut self.outgoing[b]);
                if links.len() > 128 || faces[a].len() + faces[b].len() > 128 {
                    return Err("merged VIS cluster exceeds 128 portals or boundary faces".into());
                }
                self.outgoing[b] = links;
                let mut combined = std::mem::take(&mut faces[a]);
                combined.append(&mut faces[b]);
                faces[b] = combined;
                self.roots[a] = b;
                changed = true;
            }
            if !changed {
                break;
            }
        }
        // Flatten parent chains without changing the original cluster IDs.
        for id in 0..self.roots.len() {
            let mut root = id;
            while self.roots[root] != root {
                self.roots[root] = self.roots[self.roots[root]];
                root = self.roots[root];
            }
            self.roots[id] = root;
        }
        let mut active = vec![false; self.portals.len()];
        for links in &mut self.outgoing {
            // Restart the scan after every join: an earlier pair can now
            // share a complete edge with the newly extended winding.
            'again: loop {
                for (i, &first) in links.iter().enumerate() {
                    for j in i + 1..links.len() {
                        let second = links[j];
                        let Some(points) = join(&self.portals[first], &self.portals[second]) else {
                            continue;
                        };
                        let hint = self.portals[second].hint;
                        let portal = &mut self.portals[first];
                        portal.hint |= hint;
                        (portal.center, portal.radius) = sphere(&points);
                        portal.winding = points;
                        links.remove(j);
                        continue 'again;
                    }
                }
                break;
            }
            for &i in links.iter() {
                active[i] = true;
            }
        }
        // Preserve the original ordering for equal-sized floods.
        let mut remap = vec![0; active.len()];
        let mut next = 0;
        for (i, &keep) in active.iter().enumerate() {
            remap[i] = next;
            next += usize::from(keep);
        }
        self.active_slots = active;
        let mut keep = self.active_slots.iter().copied();
        self.portals.retain(|_| keep.next().unwrap());
        for id in self.outgoing.iter_mut().flatten() {
            *id = remap[*id];
        }
        Ok(())
    }
}

fn join(a: &Portal, b: &Portal) -> Option<Vec<Point>> {
    if a.to != b.to || dot(a.plane.normal, b.plane.normal) < 0.99999 {
        return None;
    }
    let (u, v) = (&a.winding, &b.winding);
    let same = |p, q| sub(p, q).iter().all(|x| x.abs() <= 0.001);
    for i in 0..u.len() {
        let start = u[i];
        let end = u[(i + 1) % u.len()];
        let Some(j) = (0..v.len()).find(|&j| same(end, v[j]) && same(start, v[(j + 1) % v.len()]))
        else {
            continue;
        };
        // 0043c4a0 takes normal × edge with the directed flow normal.
        // Swapping the operands also joins outward-tapering fragments.
        let side = |edge, delta| {
            unit(cross(a.plane.normal, edge))
                .ok()
                .map(|n| dot(n, delta))
        };
        let left = side(
            sub(start, u[(i + u.len() - 1) % u.len()]),
            sub(v[(j + 2) % v.len()], start),
        )?;
        let right = side(
            sub(u[(i + 2) % u.len()], end),
            sub(v[(j + v.len() - 1) % v.len()], end),
        )?;
        if left > 0.005 || right > 0.005 {
            return None;
        }
        let mut points = Vec::new();
        for (w, k, d) in [(u, i, right), (v, j, left)] {
            for step in (if d < -0.005 { 1 } else { 2 })..w.len() {
                points.push(w[(k + step) % w.len()]);
            }
        }
        return (3..=128).contains(&points.len()).then_some(points);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires SHINEMAP_COMMUNITY_SPRT_DIR with six v51 sidecars"]
    fn community_merge_counts() {
        let dir =
            std::path::PathBuf::from(std::env::var_os("SHINEMAP_COMMUNITY_SPRT_DIR").unwrap());
        // Original v51 logs before the -fast path starts freeing portal rows.
        let mut differences = Vec::new();
        for (name, leaves, active) in [
            ("maxroom", 6, 16),
            ("ht_dm2", 81, 4830),
            ("ruscus58", 112, 5198),
            ("ht_dm1-source-only", 135, 4228),
            ("terzon01", 211, 11880),
            ("customs", 294, 17588),
        ] {
            let text = std::fs::read_to_string(dir.join(format!("{name}.spt"))).unwrap();
            // Earlier sidecars used different winding precision and
            // near-coplanar routing. Keep their original Wine counts.
            let hash = text
                .bytes()
                .filter(|&b| b != b'\r')
                .fold(0xcbf29ce484222325u64, |h, b| {
                    (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
                });
            let (leaves, active) = match (name, hash) {
                ("ruscus58", 0x4fc9cd2702020c7a) => (112, 5192),
                ("terzon01", 0xa77612cd42cb08f6) => (204, 11888),
                ("terzon01", 0x36901a13e7b9ecd3) => (204, 11892),
                ("ht_dm1-source-only", 0xf6dccb3638c6ed05 | 0xdf522bd44be1772d) => (135, 4222),
                _ => (leaves, active),
            };
            let graph = Graph::parse(&text, true).unwrap();
            let merged = graph
                .roots
                .iter()
                .enumerate()
                .filter(|&(i, &root)| i != root)
                .count();
            let result = (merged, graph.portals.len());
            if result != (leaves, active) {
                differences.push((name, result, (leaves, active)));
            }
        }
        assert!(
            differences.is_empty(),
            "actual vs expected: {differences:?}"
        );
    }

    #[test]
    fn boundary_accepts_collinear_leading_edge() {
        let text = "SPRT1 1 0 1
            5 0 (728 200 20)(728 193.001877 20)(728 193 20)(743 193 20)(743 200 20)";
        Graph::parse(text, true).unwrap();
        assert!(Graph::parse("SPRT1 1 0 1 3 0 (0 0 0)(1 0 0)(2 0 0)", true).is_err());
    }

    #[test]
    fn directed_edge_test_keeps_tapered_openings_separate() {
        let graph = Graph::parse(
            "SPRT1 2 2 0
          4 0 1 1 (0 0 0)(0 4 0)(0 4 8)(0 0 8)
          4 0 1 1 (0 4 0)(0 8 1)(0 8 7)(0 4 8)",
            true,
        )
        .unwrap();
        assert_eq!(graph.portals.len(), 4);
    }

    #[test]
    fn shared_edges_join_in_both_directions_and_recompute_spheres() {
        let graph = Graph::parse(
            "SPRT1 2 3 0
          4 0 1 1 (0 0 0)(0 4 0)(0 4 8)(0 0 8)
          4 0 1 1 (0 8 0)(0 12 0)(0 12 8)(0 8 8)
          4 0 1 1 (0 4 0)(0 8 0)(0 8 8)(0 4 8)",
            true,
        )
        .unwrap();
        assert_eq!(graph.portals.len(), 2);
        for p in &graph.portals {
            assert!(p.hint);
            assert_eq!(p.winding.len(), 4);
            assert_eq!(p.center, [0., 6., 4.]);
            assert_eq!(p.radius, f64::from(52f32.sqrt()));
        }
    }

    #[test]
    fn boundary_faces_reject_a_concave_merge() {
        let opening = "4 0 1 0 (0 0 0)(0 4 0)(0 4 8)(0 0 8)";
        for (width, remaining) in [(4., 0), (4.1, 0), (4.3, 2)] {
            let text = format!(
                "SPRT1 2 1 2 {opening}
              4 0 (-8 4 0)(-8 4 8)(0 4 8)(0 4 0)
              4 1 (8 0 0)(8 {width} 0)(8 {width} 8)(8 0 8)"
            );
            let graph = Graph::parse(&text, true).unwrap();
            assert_eq!(graph.portals.len(), remaining);
        }
    }
}
