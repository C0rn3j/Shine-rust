//! Convex portals between first-pass BSP leaves and the exterior.
use super::{Bounds, Node, Plane, Point, World, tiny};
use crate::map::Entity;
use std::{array::from_fn, collections::VecDeque, fmt::Write};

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

fn boundary(bounds: Bounds) -> [Plane; 6] {
    from_fn(|i| {
        let axis = i / 2;
        let mut normal = [0.; 3];
        let distance = if i % 2 == 0 {
            normal[axis] = -1.;
            -bounds.min[axis] + 8.
        } else {
            normal[axis] = 1.;
            bounds.max[axis] + 8.
        };
        Plane { normal, distance }
    })
}

impl World {
    // 004310d0 / 00433100 visit the front subtree first. Each split prepends the new
    // separator, then detaches and prepends inherited fragments at BOTH
    // endpoints. The opposite endpoint may already be a finished leaf.
    pub(super) fn ordered_portals(
        &self,
        rendered: &[bool],
    ) -> Result<(Vec<Portal>, Vec<Bounds>), String> {
        // ComputePlaneBasisVectors runs before the second portal pass.
        // It clears tiny components only on the rendered orientation.
        // Both children use the same split normal with opposite signs.
        let split_plane = |index: u16| {
            let mut plane = self.planes.stored_plane((index & !1) as usize);
            if rendered[(index & !1) as usize] {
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
        let walls = boundary(
            self.structural_bounds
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
        let mut bounds = vec![Bounds::empty(); self.nodes.len()];
        while let Some(id) = stack.pop() {
            // 004310d0 / 00433100 snapshot the inherited portal vertices
            // before splitting. Later cuts can move a bound across an
            // integer, including at the already visited opposite endpoint.
            for &index in &lists[id] {
                for &p in &records[index].as_ref().unwrap().0.points {
                    bounds[id].include(p);
                }
            }
            let Node::Split { plane, children } = self.nodes[id] else {
                continue;
            };
            parents[children[0]] = Some((id, plane ^ 1));
            parents[children[1]] = Some((id, plane));
            stack.extend([children[1], children[0]]);
            let mut points = split_plane(plane).seed_winding::<true>()?;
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
                for child in children {
                    lists[child].push(records.len());
                }
                records.push(Some((
                    Portal {
                        leaves: children,
                        split: Some(id),
                        points,
                    },
                    split_plane(plane),
                )));
            }
            for index in std::mem::take(&mut lists[id]).into_iter().rev() {
                let (portal, generator) = records[index].take().unwrap();
                let end = usize::from(portal.leaves[1] == id);
                let other = portal.leaves[1 - end];
                if let Some(list) = lists.get_mut(other) {
                    list.retain(|&i| i != index);
                }
                let mut fragments = [portal.points.clone(), portal.points.clone()];
                for (i, points) in fragments.iter_mut().enumerate() {
                    split_plane(plane ^ (1 - i as u16)).clip_precision::<true>(
                        points,
                        &mut scratch,
                        SPLIT_EPS,
                    )?;
                }
                let keep = fragments.each_ref().map(|points| !tiny(points));
                for (i, mut points) in fragments.into_iter().enumerate() {
                    if !keep[i] {
                        continue;
                    }
                    // 00430d20 / 00432cb0 retain the uncut winding for a one-sided split.
                    if !keep[1 - i] {
                        points.clone_from(&portal.points);
                    }
                    let mut leaves = portal.leaves;
                    leaves[end] = children[i];
                    let slot = if i == 0 || !keep[0] {
                        index
                    } else {
                        if records.len() >= 1_000_000 {
                            return Err("too many BSP portals".into());
                        }
                        records.push(None);
                        records.len() - 1
                    };
                    records[slot] = Some((
                        Portal {
                            leaves,
                            split: portal.split,
                            points,
                        },
                        generator,
                    ));
                    for leaf in leaves {
                        if let Some(list) = lists.get_mut(leaf) {
                            list.push(slot);
                        }
                    }
                }
            }
        }
        let mut result = Vec::new();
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

    /// Clip each generator to its cell, then route both endpoints down their
    /// subtrees. This avoids mutable doubly-linked lists of shared portals.
    pub fn portals(&self) -> Result<Vec<Portal>, String> {
        let walls = boundary(
            self.structural_bounds
                .ok_or("no structural world brushes")?,
        );
        let mut portals = Vec::new();
        let mut scratch = Vec::new();
        let mut parents = vec![None; self.nodes.len()];
        for (i, wall) in walls.iter().enumerate() {
            let mut points = wall.base_winding()?;
            for (j, other) in walls.iter().enumerate() {
                if i != j {
                    other.clip(&mut points, &mut scratch, 0.1)?;
                }
            }
            self.route_portal(
                Portal {
                    leaves: [self.nodes.len(), 0],
                    split: None,
                    points,
                },
                &mut portals,
            )?;
        }
        // Parents always precede their children in the node arena.
        for (id, node) in self.nodes.iter().enumerate() {
            let Node::Split { plane, children } = *node else {
                continue;
            };
            parents[children[0]] = Some((id, plane ^ 1));
            parents[children[1]] = Some((id, plane));
            let mut points = self.planes.planes()[plane as usize].base_winding()?;
            let mut current = id;
            while let Some((parent, clip)) = parents[current] {
                self.planes.planes()[clip as usize].clip(&mut points, &mut scratch, SPLIT_EPS)?;
                current = parent;
            }
            for wall in walls {
                wall.clip(&mut points, &mut scratch, 0.1)?;
            }
            self.route_portal(
                Portal {
                    leaves: children,
                    split: Some(id),
                    points,
                },
                &mut portals,
            )?;
        }
        Ok(portals)
    }

    fn route_portal(&self, portal: Portal, result: &mut Vec<Portal>) -> Result<(), String> {
        let mut stack = vec![portal];
        let mut scratch = Vec::new();
        while let Some(p) = stack.pop() {
            if tiny(&p.points) {
                continue;
            }
            let split =
                p.leaves
                    .iter()
                    .enumerate()
                    .find_map(|(end, &id)| match self.nodes.get(id) {
                        Some(Node::Split { plane, children }) => Some((end, *plane, *children)),
                        _ => None,
                    });
            let Some((end, plane, children)) = split else {
                if result.len() >= 1_000_000 {
                    return Err("too many BSP portals".into());
                }
                result.push(p);
                continue;
            };
            for (child, id) in children.into_iter().enumerate() {
                let mut leaves = p.leaves;
                leaves[end] = id;
                let mut points = p.points.clone();
                self.planes.planes()[plane as usize ^ (1 - child)].clip(
                    &mut points,
                    &mut scratch,
                    SPLIT_EPS,
                )?;
                if !points.is_empty() {
                    stack.push(Portal {
                        leaves,
                        points,
                        split: p.split,
                    });
                }
            }
        }
        Ok(())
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
        let mut queue = VecDeque::new();
        let mut visited = vec![false; outside + 1];
        let mut parent = vec![None; outside + 1];
        let mut seeds = vec![None; outside + 1];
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
                        .and_then(|s| s.parse().ok())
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
            if visited[id] || matches!(&self.nodes[id],Node::Leaf(l) if l.opaque) {
                continue;
            }
            visited[id] = true;
            seeds[id] = Some((i, origin));
            queue.push_back(id);
        }
        if queue.is_empty() {
            return Ok(Flood::NoSeed);
        }
        while let Some(id) = queue.pop_front() {
            for &edge in &links[id] {
                let [a, b] = portals[edge].leaves;
                let next = if a == id { b } else { a };
                if visited[next] || matches!(self.nodes.get(next),Some(Node::Leaf(l)) if l.opaque) {
                    continue;
                }
                visited[next] = true;
                parent[next] = Some((id, edge));
                // With -ignoreleak, finish the flood through the exterior
                // node before filling any remaining isolated pockets.
                if next == outside && !ignore_leak {
                    let mut trail = Vec::new();
                    let mut at = outside;
                    while let Some((prev, index)) = parent[at] {
                        let points = &portals[index].points;
                        trail.push(from_fn(|k| {
                            points.iter().map(|p| p[k]).sum::<f64>() / points.len() as f64
                        }));
                        at = prev;
                    }
                    let (entity, origin) = seeds[at].ok_or("missing flood origin")?;
                    trail.push(origin);
                    return Ok(Flood::Leak { entity, trail });
                }
                queue.push_back(next);
            }
        }
        let mut inside = 0;
        let mut filled = 0;
        for (id, node) in self.nodes.iter_mut().enumerate() {
            let Node::Leaf(leaf) = node else { continue };
            if visited[id] {
                inside += 1;
            } else if !leaf.opaque {
                leaf.opaque = true;
                filled += 1;
            }
        }
        Ok(Flood::Sealed { inside, filled })
    }
}
