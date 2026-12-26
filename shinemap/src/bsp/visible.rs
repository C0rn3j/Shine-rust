//! Visible brush polygons, second face BSP, cluster and portal output.
use super::{
    Bounds, EPS, Location, Node, Point, Side, SplitFace, World, classify,
    portals::{Flood, Portal},
};
use crate::{
    brush::{cross, dot, sub, unit},
    map::Entity,
};
use std::{collections::BTreeMap, fmt::Write};

pub struct VisibleFace {
    pub brush: usize,
    pub side: usize,
    pub points: Vec<Point>,
}

struct DrawHull {
    face: usize,
    corners: Vec<Point>,
}

pub struct RebuiltWorld {
    pub world: World,
    pub(crate) bounds: Vec<Bounds>,
    pub faces: Vec<VisibleFace>,
    pub portals: Vec<Portal>,
    pub clusters: usize,
    pub areas: usize,
    /// Area portal brush index to adjacent areas, in flood order.
    pub portal_areas: BTreeMap<usize, Vec<usize>>,
}

// Extend the convex outline in winding order, discarding the chain of
// edges visible from the incoming point (including collinear edges).
fn merge(hull: &mut Vec<Point>, points: Vec<Point>, normal: Point) -> Result<(), String> {
    if hull.is_empty() {
        *hull = points;
        return Ok(());
    }
    for point in points {
        let n = hull.len();
        let mut outside = false;
        let mut facing = Vec::with_capacity(n);
        for i in 0..n {
            let edge = sub(hull[(i + 1) % n], hull[i]);
            let outward = cross(normal, unit(edge).unwrap_or([0.; 3]));
            let d = dot(outward, sub(point, hull[i]));
            outside |= d >= EPS;
            facing.push(d >= -EPS);
        }
        if !outside {
            continue;
        }
        let Some(start) = (0..n).find(|&i| !facing[i] && facing[(i + 1) % n]) else {
            continue;
        };
        let mut next = vec![point];
        for step in 0..n {
            let i = (start + 2 + step) % n;
            if !facing[(i + n - 1) % n] || !facing[i] {
                next.push(hull[i]);
            }
        }
        if next.len() > 128 {
            return Err("visible winding exceeds 128 points".into());
        }
        *hull = next;
    }
    Ok(())
}

impl World {
    fn exposed<const DRAW: bool>(&self, side: &Side) -> Result<Vec<Point>, String> {
        let mut hull = Vec::new();
        self.walk_winding::<DRAW>(Some(side.plane_index), side.winding.clone(), |_, points| {
            merge(&mut hull, points, side.plane.normal)
        })?;
        Ok(hull)
    }

    pub(crate) fn visit_winding(
        &self,
        side: Option<u16>,
        polygon: Vec<Point>,
        visit: impl FnMut(usize, Vec<Point>) -> Result<(), String>,
    ) -> Result<(), String> {
        self.walk_winding::<false>(side, polygon, visit)
    }

    fn walk_winding<const DRAW: bool>(
        &self,
        side: Option<u16>,
        polygon: Vec<Point>,
        mut visit: impl FnMut(usize, Vec<Point>) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut pending = vec![(0, polygon)];
        let mut scratch = Vec::new();
        while let Some((id, points)) = pending.pop() {
            match &self.nodes[id] {
                Node::Leaf(leaf) => {
                    if !leaf.opaque {
                        visit(id, points)?;
                    }
                }
                Node::Split { plane, children } => {
                    if let Some(side) = side
                        && *plane == side & !1
                    {
                        pending.push((children[side as usize & 1], points));
                        continue;
                    }
                    // SplitWindingByPlane (004506e0) sends a winding with no
                    // front points to the back, including entirely on-plane cuts.
                    match classify(self.planes.planes()[*plane as usize], &points) {
                        Location::Front => pending.push((children[0], points)),
                        Location::Back | Location::On => pending.push((children[1], points)),
                        Location::Crossing => {
                            for child in [1, 0] {
                                let mut part = points.clone();
                                let index = *plane as usize ^ (1 - child);
                                let cut = if DRAW {
                                    self.planes.stored_plane(index)
                                } else {
                                    self.planes.planes()[index]
                                };
                                cut.clip_precision::<DRAW>(&mut part, &mut scratch, EPS)?;
                                if part.len() >= 3 {
                                    pending.push((children[child], part));
                                }
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn visible_faces(&self) -> Result<(Vec<VisibleFace>, Vec<DrawHull>), String> {
        let mut faces = Vec::new();
        let mut draw = Vec::new();
        for (brush, b) in self.brushes.iter().enumerate() {
            if self.contents[brush] & (0x30000 | 0x100) != 0 {
                continue;
            }
            // The original clips the stored brush polygon. Near a shared
            // apex its two intersections can snap to the same corner.
            let stored = b
                .sides
                .iter()
                .any(|s| s.source.is_some() && s.plane.kind() >= 3)
                .then(|| b.stored_sides(&self.planes))
                .transpose()?;
            for (side, s) in b.sides.iter().enumerate().rev() {
                let Some(k) = s.source else { continue };
                let s = stored.as_ref().map_or(s, |sides| &sides[k]);
                let points = self.exposed::<false>(s)?;
                if points.len() >= 3 {
                    // Keep the precise hull for tree construction and portal
                    // bounds. SplitWindingByPlane (0046c460) reads stored
                    // planes and spills intersections before draw snapping.
                    if points != s.winding {
                        let corners = self.exposed::<true>(s)?;
                        if corners.len() >= 3 && corners != points {
                            draw.push(DrawHull {
                                face: faces.len(),
                                corners,
                            });
                        }
                    }
                    faces.push(VisibleFace {
                        brush,
                        side,
                        points,
                    });
                }
            }
        }
        Ok((faces, draw))
    }

    fn rebuild(
        &mut self,
        visible: &[VisibleFace],
        source: &[Vec<crate::map::Face<'_>>],
        v51: bool,
    ) -> Result<(), String> {
        let mut bounds = Bounds::empty();
        let mut faces = Vec::new();
        for face in visible {
            if self.contents[face.brush] & 0x0800_0000 != 0 {
                continue;
            }
            for p in &face.points {
                bounds.include(*p);
            }
            let side = &self.brushes[face.brush].sides[face.side];
            // 0042d7f0: both classes mark portals, only 0x20 raises the score.
            let flags = if v51 {
                side.source
                    .and_then(|i| source[face.brush][i].overrides)
                    .unwrap_or_default()[1]
            } else {
                0
            };
            faces.push(SplitFace {
                index: side.plane_index & !1,
                hint: flags & 0x120 != 0,
                priority: if flags & 0x20 != 0 { 1000 } else { 0 },
                points: face.points.clone(),
            });
        }
        if faces.is_empty() {
            return Err("no exposed structural faces".into());
        }
        self.nodes.clear();
        self.hint_nodes.clear();
        self.structural_bounds = Some(bounds);
        self.build_tree(bounds, faces, v51)?;
        for i in 0..self.brushes.len() {
            let contents = self.contents[i];
            if super::detail(contents) || contents & 0x100 != 0 {
                continue;
            }
            self.filter(i, contents, self.brushes[i].clone(), v51)?;
        }
        Ok(())
    }

    fn number_clusters(&mut self) -> Vec<usize> {
        let mut order = Vec::new();
        let mut stack = vec![0];
        while let Some(id) = stack.pop() {
            match &mut self.nodes[id] {
                Node::Split { children, .. } => stack.extend([children[1], children[0]]),
                Node::Leaf(l) if !l.opaque => {
                    l.cluster = Some(order.len());
                    order.push(id);
                }
                _ => (),
            }
        }
        order
    }

    fn assign_areas(
        &mut self,
        order: &[usize],
        portals: &[Portal],
    ) -> Result<(usize, BTreeMap<usize, Vec<usize>>), String> {
        let mut portal_areas = BTreeMap::<usize, Vec<usize>>::new();
        let mut links = vec![Vec::new(); self.nodes.len()];
        for p in portals {
            let [a, b] = p.leaves;
            links[a].push(b);
            links[b].push(a);
        }
        let mut count = 0;
        for &seed in order {
            if !matches!(&self.nodes[seed],Node::Leaf(l) if !l.area_portal && l.area.is_none()) {
                continue;
            }
            let mut stack = vec![seed];
            while let Some(id) = stack.pop() {
                let Node::Leaf(l) = &mut self.nodes[id] else {
                    continue;
                };
                if l.area_portal {
                    l.area.get_or_insert(count);
                    for &brush in &l.brushes {
                        if self.contents[brush] & 0x8000 == 0 {
                            continue;
                        }
                        let adjacent = portal_areas.entry(brush).or_default();
                        if !adjacent.contains(&count) {
                            if adjacent.len() == 2 {
                                return Err(format!(
                                    "area portal brush {brush} touches more than two areas"
                                ));
                            }
                            adjacent.push(count);
                        }
                    }
                    continue;
                }
                if l.area.is_some() {
                    continue;
                }
                l.area = Some(count);
                stack.extend(&links[id]);
            }
            count += 1;
        }
        Ok((count, portal_areas))
    }
}

#[test]
fn near_coplanar_winding_visits_only_the_back_leaf() {
    let mut world = World::default();
    let (plane, _) = world
        .planes
        .intern(crate::brush::Plane {
            normal: [1., 0., 0.],
            distance: 0.,
        })
        .unwrap();
    world.nodes = vec![
        Node::Split {
            plane,
            children: [1, 2],
        },
        Node::Leaf(Default::default()),
        Node::Leaf(Default::default()),
    ];
    let (plane_index, plane) = world
        .planes
        .intern(crate::brush::Plane {
            normal: [0., 0., 1.],
            distance: 0.,
        })
        .unwrap();
    let side = Side {
        plane_index,
        plane,
        source: Some(0),
        winding: vec![[-0.05, 0., 0.], [0.05, 8., 0.], [0.05, 0., 0.]],
    };
    let mut visits = Vec::new();
    world
        .visit_winding(
            Some(side.plane_index),
            side.winding.clone(),
            |id, points| {
                visits.push((id, points));
                Ok(())
            },
        )
        .unwrap();
    assert_eq!(visits, [(2, side.winding)]);
}

impl RebuiltWorld {
    pub fn build(entities: &[Entity<'_>]) -> Result<Self, String> {
        Self::build_version(entities, false)
    }

    pub fn build_v51(entities: &[Entity<'_>]) -> Result<Self, String> {
        Self::build_version(entities, true)
    }

    fn build_version(entities: &[Entity<'_>], v51: bool) -> Result<Self, String> {
        let world = World::build_with_planes(
            &entities.first().ok_or("missing worldspawn")?.brushes,
            crate::brush::PlaneTable::for_version(v51),
            |faces| super::brush_contents(faces, false, v51),
            v51,
            vec![],
        )?;
        Self::from_initial(world, entities, false, false, v51, |_| {})
    }

    pub(crate) fn from_initial(
        mut world: World,
        entities: &[Entity<'_>],
        ignore_leak: bool,
        allow_initial_tree: bool,
        v51: bool,
        observe: impl FnOnce(&Flood),
    ) -> Result<Self, String> {
        let initial = world.portals()?;
        let flood = world.flood_with_options(&initial, entities, ignore_leak)?;
        observe(&flood);
        let rebuild = match flood {
            Flood::Sealed { .. } => true,
            Flood::NoSeed | Flood::Leak { .. } if allow_initial_tree => {
                // 00432650 clips against the first BSP and skips both
                // FillOutside and the second tree. It writes no portal file.
                eprintln!("ShineMap: flood failed; retaining unsealed initial BSP in legacy mode");
                false
            }
            Flood::NoSeed => return Err("no usable entity origin in open space".into()),
            Flood::Leak { entity, .. } => {
                return Err(format!("leak from entity {entity}; use --check-leaks"));
            }
        };
        let (mut faces, draw) = world.visible_faces()?;
        drop(initial);
        if rebuild {
            world.rebuild(&faces, &entities[0].brushes, v51)?;
        }
        for hull in draw {
            faces[hull.face].points = hull.corners;
        }
        let order = world.number_clusters();
        let clusters = order.len();
        if clusters == 0 {
            return Err("rebuilt world has no open clusters".into());
        }
        let mut rendered = vec![false; world.planes.planes().len()];
        if rebuild {
            for face in &faces {
                let side = &world.brushes[face.brush].sides[face.side];
                // NoDraw sides never reach ComputePlaneBasisVectors. Their
                // tiny normal components still affect second-pass portals.
                let Some(k) = side.source else { continue };
                let source = &entities[0].brushes[face.brush][k];
                if source.overrides.unwrap_or_default()[1] & 0x80 == 0 {
                    rendered[side.plane_index as usize] = true;
                }
            }
        }
        let (ordered, bounds) = world.ordered_portals(Some(&rendered))?;
        let mut portals = Vec::new();
        let mut boundaries = Vec::new();
        for mut portal in ordered {
            let clusters = portal.leaves.map(|id| match world.nodes.get(id) {
                Some(Node::Leaf(l)) => l.cluster,
                // SPRT1 includes exterior walls touching an open cluster.
                None if id == world.nodes.len() => None,
                _ => unreachable!(),
            });
            let cluster = match clusters {
                [Some(_), Some(_)] => {
                    portals.push(portal);
                    continue;
                }
                [Some(id), None] if v51 => id,
                [None, Some(id)] if v51 => {
                    // 00434530 reverses the second endpoint's winding.
                    portal.points.reverse();
                    id
                }
                _ => continue,
            };
            boundaries.push((cluster, portal.points));
        }
        if v51 {
            boundaries.sort_by_key(|(id, _)| *id);
            world.boundary_faces = Some(boundaries);
        }
        let (areas, portal_areas) = world.assign_areas(&order, &portals)?;
        for i in 0..world.brushes.len() {
            let contents = world.contents[i];
            if super::detail(contents) && contents & 0x100 == 0 {
                world.filter(i, contents, world.brushes[i].clone(), v51)?;
            }
        }
        Ok(Self {
            world,
            bounds,
            faces,
            portals,
            clusters,
            areas,
            portal_areas,
        })
    }

    pub fn portal_file(&self) -> Result<String, String> {
        self.write_portals(false)
    }

    /// Export v51 SPRT1, including open-to-solid boundary windings.
    pub fn sprt_file(&self) -> Result<String, String> {
        self.write_portals(true)
    }

    fn write_portals(&self, extended: bool) -> Result<String, String> {
        let mut text = if extended {
            format!("SPRT1\n{}\n{}\n", self.clusters, self.portals.len())
        } else {
            format!("PRT1\n{}\n{}\n", self.clusters, self.portals.len())
        };
        let boundaries = if extended {
            let boundaries = self
                .world
                .boundary_faces
                .as_deref()
                .ok_or("SPRT1 requires a v51 world")?;
            if boundaries.len() > 0x20000 {
                return Err("too many SPRT1 boundary faces".into());
            }
            writeln!(text, "{}", boundaries.len()).unwrap();
            boundaries
        } else {
            &[]
        };
        let mut degree = vec![0; self.clusters];
        let cluster = |id: usize| match &self.world.nodes[id] {
            Node::Leaf(l) => l.cluster.unwrap(),
            _ => unreachable!(),
        };
        let mut ordered: Vec<_> = self.portals.iter().collect();
        ordered.sort_by_key(|p| cluster(p.leaves[0]));
        for portal in ordered {
            let mut ends = portal.leaves.map(cluster);
            for id in ends {
                degree[id] += 1;
                if degree[id] > 128 {
                    return Err(format!("cluster {id} exceeds 128 portals"));
                }
            }
            let points = &portal.points;
            let normal = unit(cross(sub(points[2], points[0]), sub(points[1], points[0])))?;
            let Node::Split { plane, .. } = self.world.nodes[portal.split.unwrap()] else {
                unreachable!()
            };
            if dot(normal, self.world.planes.planes()[plane as usize].normal) < 0.99 {
                ends.swap(0, 1);
            }
            write!(text, "{} {} {} ", points.len(), ends[0], ends[1]).unwrap();
            if extended {
                if points.len() > 31 {
                    return Err("SPRT1 portal exceeds 31 vertices".into());
                }
                let hint = self.world.hint_nodes.contains(&portal.split.unwrap());
                write!(text, "{} ", u8::from(hint)).unwrap();
            }
            write_winding(&mut text, points);
        }
        for (cluster, points) in boundaries {
            write!(text, "{} {cluster} ", points.len()).unwrap();
            write_winding(&mut text, points);
        }
        Ok(text)
    }
}

#[test]
fn portal_decimal_ties_round_away_from_zero() {
    let mut text = String::new();
    write_winding(&mut text, &[[728.7265625, -728.7265625, -0.]]);
    assert_eq!(text, "(728.726563 -728.726563 0 ) \n");
    for v in [0.00099, -0.00101, 1.0009765625, -1.001953125, 728.7265625] {
        let mut line = String::new();
        write_winding(&mut line, &[[v, 0., 0.]]);
        let printed: f64 = line[1..]
            .split_whitespace()
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(portal_coordinate(v), f64::from(printed as f32));
    }
}

// MSVCRT rounds half a millionth away from zero. The scaled f32
// coordinate is exact in f64. Return the value in millionths and
// whether the writer selected the integer form.
fn portal_decimal(value: f64) -> (i64, bool) {
    let v = f64::from(value as f32);
    let rounded = (v + 0.5).floor();
    if (v - rounded).abs() < 0.001 {
        (rounded as i64 * 1_000_000, true)
    } else {
        ((v * 1_000_000.).round() as i64, false)
    }
}

pub(crate) fn portal_coordinate(value: f64) -> f64 {
    f64::from((portal_decimal(value).0 as f64 / 1_000_000.) as f32)
}

fn write_winding(text: &mut String, points: &[Point]) {
    for point in points {
        text.push('(');
        for &v in point {
            let (micro, integer) = portal_decimal(v);
            if integer {
                write!(text, "{} ", micro / 1_000_000).unwrap();
            } else {
                if micro < 0 {
                    text.push('-');
                }
                let micro = micro.unsigned_abs();
                write!(text, "{}.{:06} ", micro / 1_000_000, micro % 1_000_000).unwrap();
            }
        }
        text.push_str(") ");
    }
    text.push('\n');
}
