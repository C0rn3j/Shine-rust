//! Convex portals between first-pass BSP leaves and the exterior.
use super::{Bounds, Node, Plane, Point, World, tiny};
use crate::map::Entity;
use std::{array::from_fn, fmt::Write};

const SPLIT_EPS: f64 = 0.001;

#[derive(Debug)]
pub struct Portal {
    /// Front and back endpoints. The exterior has index world.nodes.len().
    pub leaves: [usize; 2],
    pub split: Option<usize>,
    pub points: Vec<Point>,
}

#[derive(Debug)]
pub enum Flood {
    NoSeed,
    Leak { entity: usize, trail: Vec<Point> },
    Sealed { inside: usize, filled: usize },
}

pub fn line_file(trail: &[Point]) -> String {
    let mut text = String::new();
    for [x, y, z] in trail {
        writeln!(text, "{x:.6} {y:.6} {z:.6}").unwrap();
    }
    text
}

const PORTAL_PADDING: f64 = 8.;

fn boundary(bounds: Bounds) -> [Plane; 6] {
    from_fn(|i| {
        let axis = i / 2;
        let mut normal = [0.; 3];
        let distance = if i % 2 == 0 {
            normal[axis] = -1.;
            -bounds.min[axis] + PORTAL_PADDING
        } else {
            normal[axis] = 1.;
            bounds.max[axis] + PORTAL_PADDING
        };
        // The exterior portal plane stores the padded extent as a float.
        // Subsequent axial clips copy this distance directly into vertices.
        Plane {
            normal,
            distance: f64::from(distance as f32),
        }
    })
}

// 00430d20 / 00432cb0 split both fragments at the same intersections.
// If only one survives the tiny-winding test it inherits the uncut polygon.
fn split_portal(points: Vec<Point>, plane: Plane) -> Result<[Vec<Point>; 2], String> {
    const EPS: f32 = SPLIT_EPS as f32;
    let whole = |back: bool, points| {
        if back {
            [vec![], points]
        } else {
            [points, vec![]]
        }
    };
    let mut front = false;
    let mut back = false;
    for &p in &points {
        let d = plane.signed(p) as f32;
        front |= d > EPS;
        back |= d < -EPS;
        if front && back {
            break;
        }
    }
    if !front || !back {
        return Ok(whole(!front, points));
    }
    let mut halves = [
        Vec::with_capacity(points.len() + 1),
        Vec::with_capacity(points.len() + 1),
    ];
    let mut a = points[0];
    let mut da = plane.signed(a) as f32;
    for &b in points[1..].iter().chain(&points[..1]) {
        let db = plane.signed(b) as f32;
        if da >= -EPS {
            halves[0].push(a);
        }
        if da <= EPS {
            halves[1].push(a);
        }
        if (da < -EPS && db > EPS) || (da > EPS && db < -EPS) {
            let (da, db) = (f64::from(da), f64::from(db));
            let t = f64::from((da / (da - db)) as f32);
            let mid = from_fn(|k| {
                if plane.normal[k].abs() == 1. {
                    plane.normal[k] * plane.distance
                } else {
                    f64::from((a[k] + t * (b[k] - a[k])) as f32)
                }
            });
            halves[0].push(mid);
            halves[1].push(mid);
        }
        a = b;
        da = db;
    }
    if halves.iter().any(|h| h.len() > 128) {
        return Err("clipped face exceeds 128 points".into());
    }
    Ok(match halves.each_ref().map(|h| tiny(h)) {
        [false, false] => halves,
        [true, true] => [vec![], vec![]],
        [first, _] => whole(first, points),
    })
}

impl World {
    // The root node snapshots the six outer portals before the first
    // split. Undo the padding once. SNodes truncates fractional bounds,
    // but usually preserves this box much better than all brush extents.
    pub(crate) fn restore_portal_bounds(&mut self, root: Bounds) {
        let min = root.min.map(|v| v + PORTAL_PADDING);
        let max = root.max.map(|v| v - PORTAL_PADDING);
        if (0..3).all(|i| min[i] < max[i] && min[i] >= -65536. && max[i] <= 65536.) {
            self.structural_bounds = Some(Bounds { min, max });
        }
    }

    // 004310d0 / 00433100 visit the front subtree first. Each split prepends the new
    // separator, then detaches and prepends inherited fragments at BOTH
    // endpoints. The opposite endpoint may already be a finished leaf.
    pub(crate) fn ordered_portals(
        &self,
        rendered: Option<&[bool]>,
    ) -> Result<(Vec<Portal>, Vec<Bounds>), String> {
        // ComputePlaneBasisVectors runs before the second portal pass.
        // It clears tiny components only on the rendered orientation.
        // Both children use the same split normal with opposite signs.
        let split_plane = |index: u16| {
            let mut plane = self.planes.stored_plane((index & !1) as usize);
            if rendered.is_some_and(|r| r[(index & !1) as usize]) {
                for n in &mut plane.normal {
                    if n.abs() < 1e-6 {
                        *n = 0.;
                    }
                }
            }
            if index & 1 != 0 {
                plane.normal = plane.normal.map(|x| -x);
                plane.distance = -plane.distance;
            }
            plane
        };
        // Fall back to the world brushes for archives lacking usable
        // root bounds. Exterior fragments are discarded.
        let walls = boundary(
            self.structural_bounds
                .or_else(|| {
                    let mut bounds = Bounds::empty();
                    for b in &self.brushes {
                        bounds.include(b.mins);
                        bounds.include(b.maxs);
                    }
                    (!self.brushes.is_empty()).then_some(bounds)
                })
                .ok_or("no structural world brushes")?,
        );
        let mut lists = vec![Vec::<usize>::new(); self.nodes.len()];
        let mut records = Vec::<Option<(Portal, Plane)>>::new();
        let mut parents = vec![None; self.nodes.len()];
        let mut scratch = Vec::new();
        // Keep exterior fragments for cell bounds. The outside endpoint
        // is never split, so it needs no adjacency list.
        for (i, wall) in walls.iter().enumerate() {
            // 00430900 seeds inward-facing windings. It links min/max
            // pairs per axis, but clips against all minima before maxima.
            let inward = Plane {
                normal: wall.normal.map(|x| -x),
                distance: -wall.distance,
            };
            let mut points = inward.seed_winding::<true>()?;
            for j in [0, 2, 4, 1, 3, 5] {
                if i != j {
                    walls[j].clip_precision::<true>(&mut points, &mut scratch, 0.1)?;
                }
            }
            lists[0].push(records.len());
            records.push(Some((
                Portal {
                    leaves: [0, self.nodes.len()],
                    split: None,
                    points,
                },
                inward,
            )));
        }
        let mut stack = vec![0usize];
        let mut bounds = vec![
            Bounds::empty();
            if rendered.is_some() {
                self.nodes.len()
            } else {
                0
            }
        ];
        // During the initial flood pass, a portal whose two endpoints
        // are leaves will never move again. Record its last insertion
        // immediately, including exterior walls, to avoid a global sort.
        let terminal =
            |id| rendered.is_none() && !matches!(self.nodes.get(id), Some(Node::Split { .. }));
        let mut result = Vec::new();
        if terminal(0) {
            result.extend(records.drain(..).flatten().map(|(p, _)| p));
        }
        while let Some(id) = stack.pop() {
            // 004310d0 / 00433100 snapshot the inherited portal vertices
            // before splitting. Later cuts can move a bound across an
            // integer, including at the already visited opposite endpoint.
            if let Some(cell) = bounds.get_mut(id) {
                for &index in &lists[id] {
                    for &p in &records[index].as_ref().unwrap().0.points {
                        cell.include(p);
                    }
                }
            }
            let Node::Split { plane, children } = self.nodes[id] else {
                continue;
            };
            parents[children[0]] = Some((id, plane ^ 1));
            parents[children[1]] = Some((id, plane));
            stack.extend([children[1], children[0]]);
            let cut = split_plane(plane);
            let mut points = cut.seed_winding::<true>()?;
            let mut current = id;
            while let Some((parent, clip)) = parents[current] {
                split_plane(clip).clip_precision::<true>(&mut points, &mut scratch, SPLIT_EPS)?;
                current = parent;
            }
            // 00430b80 clips to the planes still linked at this node.
            for &index in lists[id].iter().rev() {
                let (portal, generator) = records[index].as_ref().unwrap();
                let mut clip = *generator;
                if portal.leaves[0] == id {
                    clip.normal = clip.normal.map(|x| -x);
                    clip.distance = -clip.distance;
                }
                clip.clip_precision::<true>(&mut points, &mut scratch, 0.1)?;
            }
            if !tiny(&points) {
                let separator = Portal {
                    leaves: children,
                    split: Some(id),
                    points,
                };
                if children.into_iter().all(terminal) {
                    result.push(separator);
                } else {
                    for child in children {
                        if !terminal(child) {
                            lists[child].push(records.len());
                        }
                    }
                    records.push(Some((separator, cut)));
                }
            }
            for index in std::mem::take(&mut lists[id]).into_iter().rev() {
                let (portal, generator) = records[index].take().unwrap();
                let end = usize::from(portal.leaves[1] == id);
                let other = portal.leaves[1 - end];
                if !terminal(other)
                    && let Some(list) = lists.get_mut(other)
                {
                    list.retain(|&i| i != index);
                }
                let fragments = split_portal(portal.points, cut)?;
                let mut free = Some(index);
                for (i, points) in fragments.into_iter().enumerate() {
                    if points.is_empty() {
                        continue;
                    }
                    let mut leaves = portal.leaves;
                    leaves[end] = children[i];
                    let fragment = Portal {
                        leaves,
                        split: portal.split,
                        points,
                    };
                    if leaves.into_iter().all(terminal) {
                        if result.len() >= 1_000_000 {
                            return Err("too many BSP portals".into());
                        }
                        result.push(fragment);
                        continue;
                    }
                    let slot = if let Some(index) = free.take() {
                        index
                    } else {
                        if records.len() >= 1_000_000 {
                            return Err("too many BSP portals".into());
                        }
                        records.push(None);
                        records.len() - 1
                    };
                    records[slot] = Some((fragment, generator));
                    for leaf in leaves {
                        if !terminal(leaf)
                            && let Some(list) = lists.get_mut(leaf)
                        {
                            list.push(slot);
                        }
                    }
                }
            }
        }
        if rendered.is_none() {
            result.reverse();
            return Ok((result, bounds));
        }
        for (id, list) in lists.into_iter().enumerate() {
            if !matches!(&self.nodes[id],Node::Leaf(l) if l.cluster.is_some()) {
                continue;
            }
            for index in list.into_iter().rev() {
                if let Some((p, _)) = &records[index]
                    && (p.leaves[0] == id
                        || matches!(&self.nodes[p.leaves[0]],Node::Leaf(l) if l.cluster.is_none()))
                {
                    result.push(records[index].take().unwrap().0);
                }
            }
        }
        Ok((result, bounds))
    }

    /// First-pass portals in newest-first order at both endpoints.
    pub fn portals(&self) -> Result<Vec<Portal>, String> {
        Ok(self.ordered_portals(None)?.0)
    }

    /// Fill unoccupied leaves only after confirming the outside is unreachable.
    pub fn flood(&mut self, portals: &[Portal], entities: &[Entity<'_>]) -> Result<Flood, String> {
        self.flood_with_options(portals, entities, false)
    }

    pub(super) fn flood_with_options(
        &mut self,
        portals: &[Portal],
        entities: &[Entity<'_>],
        ignore_leak: bool,
    ) -> Result<Flood, String> {
        let outside = self.nodes.len();
        let mut links = vec![Vec::new(); outside + 1];
        for (i, p) in portals.iter().enumerate() {
            for &id in &p.leaves {
                if id > outside
                    || matches!(self.nodes.get(id), Some(Node::Split { .. }))
                    || p.points.len() < 3
                {
                    return Err("invalid portal endpoints or winding".into());
                }
                links[id].push(i);
            }
        }
        let mut stack = Vec::new();
        let mut depth = vec![0usize; outside + 1];
        let mut seeds = vec![None; outside + 1];
        let opposite = |id, edge: usize| {
            let [a, b] = portals[edge].leaves;
            if a == id { b } else { a }
        };
        for (i, entity) in entities.iter().enumerate().skip(1) {
            let get = |key: &[u8]| {
                entity
                    .properties
                    .iter()
                    .rev()
                    .find(|p| p.0 == key)
                    .map(|p| p.1)
            };
            if get(b"classname").is_some_and(|s| s.eq_ignore_ascii_case(b"planet")) {
                continue;
            }
            let origin = if let Some(pivot) = crate::objects::brush_origin(i, entity)? {
                pivot.map(f64::from)
            } else {
                let Some(raw) = get(b"origin") else { continue };
                let mut fields = std::str::from_utf8(raw)
                    .unwrap_or("")
                    .split_ascii_whitespace();
                let origin: Point = from_fn(|_| {
                    fields
                        .next()
                        .and_then(|s| s.parse::<f32>().ok())
                        .map(f64::from)
                        .unwrap_or(f64::NAN)
                });
                if !origin.iter().all(|n| n.is_finite()) || fields.next().is_some() {
                    return Err(format!("entity {i}: invalid origin"));
                }
                origin
            };
            if origin.iter().all(|n| n.abs() <= 0.001) {
                continue;
            }
            let mut sample = origin;
            sample[2] += 1.;
            let id = self.leaf_id(sample).ok_or("missing BSP leaf")?;
            if matches!(&self.nodes[id],Node::Leaf(l) if l.opaque) {
                continue;
            }
            // 00431410 updates the occupant even on a previously flooded leaf.
            seeds[id] = Some((i, origin));
            if depth[id] != 0 {
                continue;
            }
            depth[id] = 1;
            stack.push((id, 0usize));
            // Resume each parent at its next link, as in 004313b0.
            while let Some((at, slot)) = stack.last_mut() {
                let at = *at;
                let Some(&edge) = links[at].get(*slot) else {
                    stack.pop();
                    continue;
                };
                *slot += 1;
                let next = opposite(at, edge);
                if depth[next] == 0
                    && !matches!(self.nodes.get(next),Some(Node::Leaf(l)) if l.opaque)
                {
                    depth[next] = depth[at] + 1;
                    stack.push((next, 0));
                }
            }
        }
        if !depth.contains(&1) {
            return Ok(Flood::NoSeed);
        }
        if depth[outside] != 0 && !ignore_leak {
            // 0042e8d0 / 0042fc80 take the shallowest flooded neighbor,
            // keeping the first portal on ties. This can skip DFS ancestors.
            let mut at = outside;
            let mut trail = Vec::new();
            while depth[at] > 1 {
                let (next, edge) = links[at]
                    .iter()
                    .map(|&e| (opposite(at, e), e))
                    .filter(|&(n, _)| depth[n] > 0 && depth[n] < depth[at])
                    .min_by_key(|&(n, _)| depth[n])
                    .ok_or("missing flood predecessor")?;
                let points = &portals[edge].points;
                trail.push(from_fn(|k| {
                    let sum: f32 = points.iter().map(|p| p[k] as f32).sum();
                    f64::from(sum / points.len() as f32)
                }));
                at = next;
            }
            let (entity, origin) = seeds[at].ok_or("missing flood origin")?;
            trail.push(origin);
            return Ok(Flood::Leak { entity, trail });
        }
        let mut inside = 0;
        let mut filled = 0;
        for (id, node) in self.nodes.iter_mut().enumerate() {
            let Node::Leaf(leaf) = node else { continue };
            if depth[id] != 0 {
                inside += 1;
            } else if !leaf.opaque {
                leaf.opaque = true;
                filled += 1;
            }
        }
        Ok(Flood::Sealed { inside, filled })
    }
}
