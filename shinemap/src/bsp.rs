//! First world face BSP and structural brush filtering.
pub mod portals;
pub mod visible;
use crate::brush::{Brush, Plane, PlaneTable, Point, Side, bounds};
use crate::map::Face;
use std::collections::HashSet;

const EPS: f64 = 0.1;

#[derive(Debug, Default)]
pub struct Leaf {
    pub cluster: Option<usize>,
    pub area: Option<usize>,
    pub opaque: bool,
    pub area_portal: bool,
    pub brushes: Vec<usize>,
}

#[derive(Debug)]
pub enum Node {
    Split { plane: u16, children: [usize; 2] },
    Leaf(Leaf),
}

#[derive(Default)]
pub struct World {
    pub planes: PlaneTable,
    pub nodes: Vec<Node>,
    pub brushes: Vec<Brush>,
    pub(crate) contents: Vec<i32>,
    structural_bounds: Option<Bounds>,
    hint_nodes: HashSet<usize>,
    boundary_faces: Option<Vec<(usize, Vec<Point>)>>,
}

struct SplitFace {
    index: u16,
    hint: bool,
    priority: i32,
    points: Vec<Point>,
}

#[derive(Clone, Copy)]
pub(crate) struct Bounds {
    pub(crate) min: Point,
    pub(crate) max: Point,
}

impl Bounds {
    pub(crate) fn empty() -> Self {
        Self {
            min: [f64::INFINITY; 3],
            max: [f64::NEG_INFINITY; 3],
        }
    }

    pub(crate) fn include(&mut self, p: Point) {
        for (i, v) in p.into_iter().enumerate() {
            // Strict comparisons preserve the first zero's sign (00435160).
            if v < self.min[i] {
                self.min[i] = v;
            }
            if v > self.max[i] {
                self.max[i] = v;
            }
        }
    }
}

#[derive(PartialEq)]
enum Location {
    Front,
    Back,
    Crossing,
    On,
}

fn classify(plane: Plane, points: &[Point]) -> Location {
    let mut front = false;
    let mut back = false;
    for &point in points {
        let d = plane.signed(point);
        front |= d > EPS;
        back |= d < -EPS;
        if front && back {
            return Location::Crossing;
        }
    }
    if front {
        Location::Front
    } else if back {
        Location::Back
    } else {
        Location::On
    }
}

fn select(
    planes: &mut PlaneTable,
    bounds: Bounds,
    faces: &[SplitFace],
    counts: &mut [i32],
) -> Result<Option<(u16, bool)>, String> {
    for axis in 0..2 {
        let distance = ((bounds.min[axis] / 1024.).floor() + 1.) * 1024.;
        if distance < bounds.max[axis] {
            let mut normal = [0.; 3];
            normal[axis] = 1.;
            return Ok(Some((planes.intern(Plane { normal, distance })?.0, false)));
        }
    }
    // Faces only reference planes present before tree construction.
    // Synthetic block cuts never add faces to either child's list.
    for face in faces {
        counts[face.index as usize] += 1;
    }
    let mut best = None;
    let mut highest = i32::MIN;
    for face in faces {
        let same = std::mem::take(&mut counts[face.index as usize]);
        if same == 0 {
            continue;
        }
        let p = planes.planes()[face.index as usize];
        // All positive terms are known. Crossings can only lower this
        // score and the first plane wins ties, so stop once it cannot win.
        let mut score = face.priority + same * 5 + if p.kind() < 3 { 5 } else { 0 };
        for other in faces {
            if score <= highest {
                break;
            }
            if other.index != face.index && classify(p, &other.points) == Location::Crossing {
                score -= 5;
            }
        }
        if score > highest {
            highest = score;
            best = Some((face.index, face.hint));
        }
    }
    Ok(best)
}

fn partition(
    planes: &PlaneTable,
    index: u16,
    faces: Vec<SplitFace>,
    v51: bool,
) -> Result<[Vec<SplitFace>; 2], String> {
    let mut output = [Vec::new(), Vec::new()];
    let mut scratch = Vec::new();
    let plane = planes.planes()[index as usize];
    // Both lists prepend. v51 retains the rebuilt face's hint and priority.
    for face in faces.into_iter().rev() {
        if face.index == index {
            continue;
        }
        match classify(plane, &face.points) {
            Location::Front => output[0].push(face),
            Location::Back => output[1].push(face),
            Location::On => (),
            Location::Crossing => {
                // 0042d44f passes 0.2 after classification at 0.1.
                // All-on windings go to the back child in SplitWindingByPlane.
                let epsilon = if v51 { f64::from(0.2f32) } else { EPS };
                if v51 && !face.points.iter().any(|&p| plane.signed(p) > epsilon) {
                    output[1].push(face);
                    continue;
                }
                for (child, list) in output.iter_mut().enumerate() {
                    let mut points = face.points.clone();
                    planes.planes()[index as usize ^ (1 - child)].clip(
                        &mut points,
                        &mut scratch,
                        epsilon,
                    )?;
                    if points.len() >= 3 {
                        list.push(SplitFace {
                            index: face.index,
                            hint: face.hint,
                            priority: if v51 { face.priority } else { 0 },
                            points,
                        });
                    }
                }
            }
        }
    }
    Ok(output)
}

#[test]
fn narrow_crossing_splits_only_in_v50() {
    let mut planes = PlaneTable::default();
    let (index, _) = planes
        .intern(Plane {
            normal: [1., 0., 0.],
            distance: 0.,
        })
        .unwrap();
    let face = || SplitFace {
        index: index + 2,
        hint: false,
        priority: 0,
        points: vec![
            [-0.15, 0., 0.],
            [0.15, 0., 0.],
            [0.15, 1., 0.],
            [-0.15, 1., 0.],
        ],
    };
    let [front, back] = partition(&planes, index, vec![face()], false).unwrap();
    assert_eq!((front.len(), back.len()), (1, 1));
    let [front, back] = partition(&planes, index, vec![face()], true).unwrap();
    assert!(front.is_empty());
    assert_eq!(back[0].points, face().points);
}

fn tiny(points: &[Point]) -> bool {
    points
        .iter()
        .enumerate()
        .filter(|&(i, a)| {
            let b = points[(i + 1) % points.len()];
            (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>() > 0.2 * 0.2
        })
        .take(3)
        .count()
        < 3
}

// ClassifyBrushMostlySide (004011c0) only replaces the side on a
// strictly larger distance. Equal extrema keep the first vertex.
fn mostly_front(distances: impl Iterator<Item = f64>) -> bool {
    let mut best = 0f64;
    for d in distances {
        if d.abs() > best.abs() {
            best = d;
        }
    }
    best >= 0.
}

#[test]
fn tiny_cap_keeps_first_extreme_on_either_side() {
    assert!(mostly_front([1., -8., 16., -16.].into_iter()));
    assert!(!mostly_front([-1., 8., -16., 16.].into_iter()));
    assert!(mostly_front([-16., 16.125].into_iter()));
}

fn split_brush(
    brush: Brush,
    index: u16,
    planes: &PlaneTable,
) -> Result<[Option<Brush>; 2], String> {
    let plane = planes.planes()[index as usize];
    let mut min = 0f64;
    let mut max = 0f64;
    let distances = brush
        .sides
        .iter()
        .flat_map(|s| &s.winding)
        .map(|&point| plane.signed(point));
    for d in distances.clone() {
        min = min.min(d);
        max = max.max(d);
    }
    if max < EPS {
        return Ok([None, Some(brush)]);
    }
    if min > -EPS {
        return Ok([Some(brush), None]);
    }
    let mut cap = plane.base_winding()?;
    let mut scratch = Vec::new();
    for side in &brush.sides {
        side.plane.clip(&mut cap, &mut scratch, 0.)?;
    }
    if tiny(&cap) {
        let front = max > -min || (max == -min && mostly_front(distances));
        return Ok(if front {
            [Some(brush), None]
        } else {
            [None, Some(brush)]
        });
    }
    let mut halves = [None, None];
    for (child, half) in halves.iter_mut().enumerate() {
        let plane_index = index ^ (1 - child as u16);
        let cut = planes.planes()[plane_index as usize];
        let mut sides = Vec::new();
        for side in &brush.sides {
            let mut winding = side.winding.clone();
            cut.clip(&mut winding, &mut scratch, 0.)?;
            if winding.len() >= 3 {
                sides.push(Side { winding, ..*side });
            }
        }
        let mut winding = cap.clone();
        if child == 0 {
            winding.reverse();
        }
        sides.push(Side {
            plane_index,
            plane: cut,
            source: None,
            winding,
        });
        let (mins, maxs) = bounds(&sides)?;
        let fragment = Brush { mins, maxs, sides };
        if fragment.volume() >= 1. {
            *half = Some(fragment);
        }
    }
    Ok(halves)
}

// ParseBrushSides applies defaults before ResolveBrushContentsFromSides
// compares sides. Missing material definitions currently start with zero flags.
pub(crate) fn contents(faces: &[Face<'_>]) -> i32 {
    brush_contents(faces, false, false)
}

pub(crate) fn brush_contents(faces: &[Face<'_>], full_detail: bool, v51: bool) -> i32 {
    if faces
        .first()
        .and_then(|f| f.overrides)
        .is_some_and(|v| v[0] == 0x8000)
    {
        return 0x8000;
    }
    let mut first = None;
    let mut translucent = false;
    for face in faces {
        let [mut value, flags, _] = face.overrides.unwrap_or_default();
        if !v51 && (flags & 0x10 != 0 || value & 0x30000 != 0) {
            value |= 0x0800_0000;
        }
        // 0042f9b0 clears detail before applying fog and resolving Trans.
        if full_detail {
            value &= !0x0800_0000;
        }
        if value & 0x303ff == 0 {
            value |= 1;
        }
        if value & 0x80 != 0 {
            value |= 0x1800_0000;
        }
        // ApplyEffectorToTextureInfo (0042f570 / 00430fe0) runs after
        // explicit fog contents have been expanded. Surface fog alone
        // keeps the default solid bit and only v50 adds detail here.
        if flags & 0x400 != 0 {
            value |= if v51 { 0x80 } else { 0x0800_0080 };
        }
        if v51 && value < 0 {
            value &= !1;
        }
        translucent |= flags & 0x10 != 0;
        if *first.get_or_insert(value) != value {
            break;
        }
    }
    let mut value = first.unwrap_or_default();
    if v51 {
        // 00430580: surface Trans makes the brush detail without
        // replacing solid with window. Structural overrides detail,
        // and clip forces it back on after that conflict is resolved.
        if translucent || value & 0x1000_0000 != 0 {
            value |= 0x0800_0000;
        }
        if value & 0x800 != 0 {
            value &= !0x0800_0000;
        }
        if value & 0x30000 != 0 {
            value |= 0x0800_0000;
        }
    } else if translucent {
        value |= 0x1800_0000;
        if value & 1 != 0 {
            value = (value & !1) | 2;
        }
    }
    value
}

// 0042fda0 forces clip brushes into the detail pass independently of
// the stored contents bit, even under -fulldetail.
pub(crate) fn detail(contents: i32) -> bool {
    contents & 0x0803_0000 != 0
}

impl World {
    pub fn build(source: &[Vec<Face<'_>>]) -> Result<Self, String> {
        Self::build_with_planes(source, PlaneTable::default(), contents, false, vec![])
    }

    pub(crate) fn build_with_planes(
        source: &[Vec<Face<'_>>],
        planes: PlaneTable,
        resolve_contents: impl Fn(&[Face<'_>]) -> i32,
        v51: bool,
        prebuilt: Vec<Brush>,
    ) -> Result<Self, String> {
        let mut world = Self {
            planes,
            ..Self::default()
        };
        let mut faces = Vec::new();
        let mut brushes = Vec::new();
        let mut bounds = Bounds::empty();
        if !prebuilt.is_empty() && prebuilt.len() != source.len() {
            return Err("preloaded world brush count mismatch".into());
        }
        let mut prebuilt = prebuilt.into_iter();
        for (number, input) in source.iter().enumerate() {
            world.brushes.push(match prebuilt.next() {
                Some(brush) => brush,
                None => Brush::build_indexed(input, &mut world.planes)
                    .map_err(|e| format!("brush {number}: {e}"))?,
            });
            let brush = &world.brushes[number];
            let contents = resolve_contents(input);
            world.contents.push(contents);
            if contents & 0x01000000 != 0 {
                return Err(format!("brush {number}: origin brush in worldspawn"));
            }
            // Detail brushes and curved brushes converted to patches don't split the tree.
            if detail(contents) || contents & 0x100 != 0 {
                continue;
            }
            bounds.include(brush.mins);
            bounds.include(brush.maxs);
            // Source brushes and collected faces each passed through a head insertion.
            for side in brush.sides.iter().rev() {
                let Some(i) = side.source else { continue };
                if side.winding.is_empty() {
                    continue;
                }
                let flags = input[i].overrides.unwrap_or_default()[1];
                let priority = if v51 {
                    // 0042d730 and 0042d7f0 use the same priorities.
                    if flags & 0x20 != 0 { 1000 } else { 0 }
                } else if flags & 0x20 != 0 {
                    100000
                } else if flags & 0x100 != 0 {
                    1000
                } else {
                    0
                };
                faces.push(SplitFace {
                    index: side.plane_index & !1,
                    hint: v51 && flags & 0x120 != 0,
                    priority,
                    points: side.winding.clone(),
                });
            }
            brushes.push((number, contents));
        }
        world.structural_bounds = (!faces.is_empty()).then_some(bounds);
        world.build_tree(bounds, faces, v51)?;
        for (number, contents) in brushes {
            world.filter(number, contents, world.brushes[number].clone(), v51)?;
        }
        Ok(world)
    }

    fn build_tree(&mut self, root: Bounds, faces: Vec<SplitFace>, v51: bool) -> Result<(), String> {
        let mut counts = vec![0; self.planes.planes().len()];
        self.nodes.push(Node::Leaf(Leaf::default()));
        let mut pending = vec![(0, root, faces)];
        while let Some((id, bounds, faces)) = pending.pop() {
            let Some((plane, hint)) = select(&mut self.planes, bounds, &faces, &mut counts)? else {
                continue;
            };
            if hint {
                self.hint_nodes.insert(id);
            }
            let first = self.nodes.len();
            if first >= 131071 {
                return Err("BSP exceeds 65536 leaves".into());
            }
            let [front, back] = partition(&self.planes, plane, faces, v51)?;
            let mut a = bounds;
            let mut b = bounds;
            let p = self.planes.planes()[plane as usize];
            if let Some(axis) = p.normal.iter().position(|&n| n == 1.) {
                a.min[axis] = p.distance;
                b.max[axis] = p.distance;
            }
            self.nodes[id] = Node::Split {
                plane,
                children: [first, first + 1],
            };
            self.nodes
                .extend([Node::Leaf(Leaf::default()), Node::Leaf(Leaf::default())]);
            pending.push((first + 1, b, back));
            pending.push((first, a, front));
        }
        Ok(())
    }

    fn filter(
        &mut self,
        number: usize,
        contents: i32,
        brush: Brush,
        v51: bool,
    ) -> Result<(), String> {
        let mut pending = vec![(0, brush)];
        while let Some((id, part)) = pending.pop() {
            match &mut self.nodes[id] {
                Node::Leaf(leaf) => {
                    leaf.brushes.push(number);
                    if detail(contents) {
                        continue;
                    }
                    // v50 ParseBrush (0042fda0) restores nSolid after
                    // ResolveBrushContentsFromSides clears it for Trans.
                    leaf.opaque |= contents & 0x8000 == 0
                        && (contents & 0x1000_0000 == 0 || (!v51 && contents & 1 != 0));
                    leaf.area_portal = !leaf.opaque && (leaf.area_portal || contents & 0x8000 != 0);
                }
                Node::Split { plane, children } => {
                    for (&child, fragment) in
                        children
                            .iter()
                            .zip(split_brush(part, *plane, &self.planes)?)
                    {
                        if let Some(fragment) = fragment {
                            pending.push((child, fragment));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    pub fn leaf_at(&self, point: Point) -> Option<&Leaf> {
        match self.nodes.get(self.leaf_id(point)?)? {
            Node::Leaf(leaf) => Some(leaf),
            _ => None,
        }
    }

    fn leaf_id(&self, point: Point) -> Option<usize> {
        let mut id = 0;
        loop {
            match self.nodes.get(id)? {
                Node::Leaf(_) => return Some(id),
                Node::Split { plane, children } => {
                    id = children
                        [usize::from(self.planes.planes()[*plane as usize].signed(point) < 0.)];
                }
            }
        }
    }
}
