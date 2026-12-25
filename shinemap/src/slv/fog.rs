//! Split planar world surfaces against convex fog volumes (0042e200).
use super::collision::words;
use crate::{
    brush::{Brush, Point},
    bsp::visible::RebuiltWorld,
    map::Face,
};

pub(super) struct Part {
    pub brush: usize,
    pub side: usize,
    pub reverse: bool,
    pub points: Vec<Point>,
    pub fog: i32,
}

type Fragments = (Vec<Point>, Vec<Vec<Point>>);
fn split(points: &[Point], plane: u16, volume: &Brush) -> Result<Option<Fragments>, String> {
    if (0..3).any(|k| {
        points.iter().all(|p| p[k] < volume.mins[k]) || points.iter().all(|p| p[k] > volume.maxs[k])
    }) {
        return Ok(None);
    }
    let mut inside = points.to_vec();
    let mut outside = Vec::new();
    let mut scratch = Vec::new();
    for boundary in volume.sides.iter().filter(|s| s.source.is_some()) {
        if boundary.plane_index == plane {
            return Ok(None);
        }
        if boundary.plane_index == plane ^ 1 {
            continue;
        }
        let p = boundary.plane;
        if inside.iter().all(|&v| p.signed(v) >= -0.1) {
            return Ok(None);
        }
        if inside.iter().all(|&v| p.signed(v) <= 0.1) {
            continue;
        }
        let mut front = inside.clone();
        let inverse = crate::brush::Plane {
            normal: p.normal.map(|x| -x),
            distance: -p.distance,
        };
        inverse.clip(&mut front, &mut scratch, 0.1)?;
        p.clip(&mut inside, &mut scratch, 0.1)?;
        if inside.len() < 3 {
            return Ok(None);
        }
        if front.len() >= 3 {
            outside.push(front);
        }
    }
    Ok(Some((inside, outside)))
}

pub(super) fn partition(
    level: &RebuiltWorld,
    source: &[Vec<Face<'_>>],
    records: &mut Vec<u8>,
) -> Result<Vec<Part>, String> {
    let world = &level.world;
    let mut parts = Vec::new();
    // Visible faces are collected in split-candidate order. The draw pass
    // walks the prepended brush list, then each brush's sides forwards.
    for face in level.faces.iter().rev() {
        let (brush, side) = (face.brush, face.side);
        let face_id = world.brushes[brush].sides[side].source.unwrap();
        if source[brush][face_id].overrides.unwrap_or_default()[1] & 0x80 != 0 {
            continue;
        }
        parts.push(Part {
            brush,
            side,
            reverse: false,
            points: face.points.clone(),
            fog: -1,
        });
        if world.contents[brush] & 0x80 != 0 {
            parts.push(Part {
                brush,
                side,
                reverse: true,
                points: face.points.iter().rev().copied().collect(),
                fog: -1,
            });
        }
    }
    for (i, volume) in world.brushes.iter().enumerate().rev() {
        if world.contents[i] & 0x80 == 0 {
            continue;
        }
        let id = (records.len() / 72) as i32;
        if id >= 256 {
            return Err("more than 256 fog volumes".into());
        }
        let name = volume
            .sides
            .iter()
            .filter_map(|s| s.source)
            .map(|k| &source[i][k])
            .find(|f| f.overrides.unwrap_or_default()[0] & 0x80 != 0)
            .ok_or("fog volume missing material")?
            .material;
        let mut visible = -1;
        let mut fragments = Vec::new();
        for part in &mut parts {
            if part.brush == i && !part.reverse && part.side <= 6 {
                visible = part.side as i32;
            }
            let plane =
                world.brushes[part.brush].sides[part.side].plane_index ^ u16::from(part.reverse);
            if let Some((inside, outside)) = split(&part.points, plane, volume)? {
                for points in outside {
                    fragments.push(Part { points, ..*part });
                    if fragments.len() > 0x20000 {
                        return Err("too many fog fragments".into());
                    }
                }
                part.points = inside;
                part.fog = id;
            }
        }
        if parts.len() + fragments.len() > 0x20000 {
            return Err("too many fog surfaces".into());
        }
        parts.extend(fragments);
        let end = records.len() + 64;
        records.extend(name);
        records.resize(end, 0);
        words(records, [(world.brushes.len() - 1 - i) as i32, visible]);
    }
    Ok(parts)
}
