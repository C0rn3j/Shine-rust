//! Unlit planar world surfaces for SBSP 50.
use super::collision::words;
use crate::{
    brush::{Point, cross, dot, sub},
    bsp::visible::RebuiltWorld,
    map::Face,
    spck::{ResourceArchive, word},
};
use std::{array::from_fn, collections::HashMap, fs, io::Read, path::Path};

#[derive(Default)]
pub(super) struct Draw {
    pub textures: Vec<u8>,
    pub vertices: Vec<u8>,
    pub indices: Vec<u8>,
    pub surfaces: Vec<u8>,
    pub leaf_faces: Vec<u8>,
    pub links: Vec<Vec<i32>>,
    pub side_textures: Vec<Vec<i32>>,
}

// Axis table at 00463874: strict greatest dot product, ties Z, X, Y.
fn projection(normal: Point, [s, t, angle, sx, sy]: [f32; 5]) -> [[f32; 4]; 2] {
    let [x, y, z] = normal.map(f64::abs);
    let (a, b) = if z >= x.max(y) {
        (0, 1)
    } else if x >= y {
        (1, 2)
    } else {
        (0, 2)
    };
    let (sin, cos) = match angle.rem_euclid(360.) {
        0. => (0., 1.),
        90. => (1., 0.),
        180. => (0., -1.),
        270. => (-1., 0.),
        _ => angle.to_radians().sin_cos(),
    };
    let mut axes = [[0., 0., 0., s], [0., 0., 0., t]];
    for (row, (u, v, scale)) in axes.iter_mut().zip([(cos, sin, sx), (sin, -cos, sy)]) {
        let divisor = if scale == 0. { 1. } else { scale };
        row[a] = u / divisor;
        row[b] = v / divisor;
    }
    axes
}

// Match directory entries instead of treating material names as filesystem paths.
fn dimensions(
    dir: Option<&Path>,
    source: &[Vec<Face<'_>>],
) -> Result<HashMap<Vec<u8>, [f64; 2]>, String> {
    let mut sizes = HashMap::new();
    let Some(dir) = dir else { return Ok(sizes) };
    let mut archives = HashMap::new();
    for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("stx"))
        {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if archives
            .insert(stem.as_bytes().to_ascii_lowercase(), path)
            .is_some()
        {
            return Err("ambiguous STX archive names".into());
        }
    }
    let mut needed = HashMap::<_, std::collections::BTreeSet<_>>::new();
    for face in source.iter().flatten() {
        let name = face.material;
        if let Some(i) = name.iter().position(|&b| b == b'/' || b == b'\\') {
            let entry = &name[i + 1..];
            let key = entry.split(|&b| b == b'.').next().unwrap_or_default();
            needed
                .entry(name[..i].to_ascii_lowercase())
                .or_default()
                .insert((name, key));
        }
    }
    for (stem, names) in needed {
        let path = archives
            .get(&stem)
            .ok_or_else(|| format!("missing {}.stx", String::from_utf8_lossy(&stem)))?;
        let mut bytes = Vec::new();
        const LIMIT: usize = 128 * 1024 * 1024;
        fs::File::open(path)
            .and_then(|f| f.take(LIMIT as u64 + 1).read_to_end(&mut bytes))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if bytes.len() > LIMIT {
            return Err("STX exceeds 128 MiB".into());
        }
        let archive =
            ResourceArchive::parse(&bytes).map_err(|e| format!("{}: {e:?}", path.display()))?;
        for (name, key) in names {
            let data = archive
                .read(key, 64 * 1024 * 1024)
                .map_err(|e| format!("STX: {e:?}"))?
                .filter(|b| b.len() >= 108)
                .ok_or_else(|| {
                    format!(
                        "missing or invalid texture {}",
                        String::from_utf8_lossy(name)
                    )
                })?;
            let size = [word(&data, 32), word(&data, 36)];
            if size.iter().any(|&v| v == 0 || v > 65536) {
                return Err("invalid STX dimensions".into());
            }
            sizes.insert(name.to_vec(), size.map(f64::from));
        }
    }
    Ok(sizes)
}

fn floats(bytes: &mut Vec<u8>, values: impl IntoIterator<Item = f32>) -> Result<(), String> {
    for v in values {
        if !v.is_finite() {
            return Err("nonfinite surface component".into());
        }
        bytes.extend((if v == 0. { 0. } else { v }).to_le_bytes());
    }
    Ok(())
}

fn texture(face: &Face<'_>, axes: [[f32; 4]; 2]) -> Result<Vec<u8>, String> {
    if face.material.is_empty() || face.material.len() > 31 || face.material.contains(&0) {
        return Err(format!(
            "invalid v50 material name: {}",
            String::from_utf8_lossy(face.material)
        ));
    }
    let [_, flags, value] = face.overrides.unwrap_or_default();
    let mut record = Vec::with_capacity(76);
    floats(&mut record, axes.into_iter().flatten())?;
    words(
        &mut record,
        [
            flags,
            if flags & 1 != 0 && value == 0 {
                200
            } else {
                value
            },
        ],
    );
    record.extend(face.material);
    record.resize(72, 0);
    words(&mut record, [-1]);
    Ok(record)
}

// Try alternating diagonals starting at each corner before a center fan.
fn triangulate(points: &mut Vec<Point>) -> Result<Vec<i32>, String> {
    let n = points.len();
    let mut indices = Vec::new();
    for start in 0..n {
        indices.clear();
        let (mut lo, mut hi) = (start, start + n - 1);
        while hi > lo + 1 {
            let [a, b, c] = if (lo - start) == (start + n - 1 - hi) {
                hi -= 1;
                [hi + 1, lo, hi]
            } else {
                lo += 1;
                [hi, lo - 1, lo]
            }
            .map(|i| i % n);
            let v = cross(sub(points[b], points[a]), sub(points[c], points[a]));
            if dot(v, v) < 100. {
                break;
            }
            indices.extend([a as i32, b as i32, c as i32]);
        }
        if indices.len() == 3 * (n - 2) {
            return Ok(indices);
        }
    }
    indices.clear();
    let center = from_fn(|k| points.iter().map(|p| p[k]).sum::<f64>() / n as f64);
    for i in 0..n {
        let j = (i + 1) % n;
        let v = cross(sub(points[i], center), sub(points[j], center));
        if dot(v, v) == 0. {
            return Err("degenerate face after vertex snapping".into());
        }
        indices.extend([n as i32, i as i32, j as i32]);
    }
    points.push(center);
    Ok(indices)
}

impl Draw {
    pub fn build(
        level: &RebuiltWorld,
        source: &[Vec<Face<'_>>],
        dir: Option<&Path>,
    ) -> Result<Self, String> {
        let world = &level.world;
        let sizes = dimensions(dir, source)?;
        let mut draw = Self {
            links: vec![Vec::new(); world.nodes.len()],
            ..Self::default()
        };
        let mut unique = HashMap::new();
        for (i, brush) in world.brushes.iter().enumerate() {
            let mut ids = vec![-1; brush.sides.len()];
            for (j, side) in brush.sides.iter().enumerate() {
                let Some(k) = side.source else { continue };
                if world.contents[i] & 0x30000 != 0 {
                    continue;
                }
                let face = &source[i][k];
                let record = texture(face, projection(side.plane.normal, face.texture))?;
                ids[j] = *unique.entry(record.clone()).or_insert_with(|| {
                    let id = (draw.textures.len() / 76) as i32;
                    draw.textures.extend(record);
                    id
                });
            }
            draw.side_textures.push(ids);
        }
        if unique.len() > 32768 {
            return Err("too many texture records".into());
        }
        let mut references = 0;
        for visible in &level.faces {
            let side = &world.brushes[visible.brush].sides[visible.side];
            let face = &source[visible.brush][side.source.unwrap()];
            if face.overrides.unwrap_or_default()[1] & 0x80 != 0 {
                continue;
            }
            let texture = draw.side_textures[visible.brush][visible.side];
            let index = (draw.surfaces.len() / 136) as i32;
            let before = references;
            world.visit_open(side, &visible.points, |id, _| {
                references += 1;
                if references > 128000 {
                    return Err("too many leaf face references".into());
                }
                draw.links[id].push(index);
                Ok(())
            })?;
            if references == before {
                continue;
            }
            let size = sizes.get(face.material).copied().unwrap_or([64.; 2]);
            draw.emit(side, face, texture, &visible.points, size)?;
        }
        if draw.surfaces.is_empty() {
            return Err("world has no drawable faces".into());
        }
        Ok(draw)
    }

    fn emit(
        &mut self,
        side: &crate::brush::Side,
        face: &Face<'_>,
        texture: i32,
        polygon: &[Point],
        size: [f64; 2],
    ) -> Result<(), String> {
        if polygon.len() > 64 {
            return Err("draw face exceeds 64 points".into());
        }
        let mut points: Vec<_> = polygon
            .iter()
            .map(|p| p.map(|v| (v * 8. + 0.5).floor() / 8.))
            .collect();
        let indices = triangulate(&mut points)?;
        let first = self.vertices.len() / 44;
        let start = self.indices.len() / 4;
        if first + points.len() > 0x80000
            || start + indices.len() > 0x80000
            || self.surfaces.len() / 136 >= 0x20000
        {
            return Err("draw geometry exceeds v50 limits".into());
        }
        let normal = side.plane.normal.map(|v| v as f32);
        let axes = projection(side.plane.normal, face.texture);
        let uv = |p: Point| -> [f64; 2] {
            from_fn(|i| {
                let [x, y, z, w] = axes[i].map(f64::from);
                (dot([x, y, z], p) + w) / size[i]
            })
        };
        let mut min = [f64::INFINITY; 2];
        for &p in &points {
            let st = uv(p);
            for k in 0..2 {
                min[k] = min[k].min(st[k].floor());
            }
        }
        for p in &points {
            let st = uv(*p);
            floats(&mut self.vertices, p.map(|v| v as f32))?;
            floats(
                &mut self.vertices,
                [(st[0] - min[0]) as f32, (st[1] - min[1]) as f32, 0., 0.],
            )?;
            floats(&mut self.vertices, normal)?;
            words(&mut self.vertices, [-1]);
        }
        let mut surface = [0i32; 34];
        surface[..7].copy_from_slice(&[
            texture,
            -1,
            1,
            first as i32,
            points.len() as i32,
            start as i32,
            indices.len() as i32,
        ]);
        surface[11] = -1;
        surface[25..28].copy_from_slice(&normal.map(|v| v.to_bits() as i32));
        surface[30] = 1;
        surface[31] = i32::from(side.plane_index);
        words(&mut self.surfaces, surface);
        words(&mut self.indices, indices);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn texture_axes_rotation_scale_and_offsets() {
        assert_eq!(
            projection([0., 0., -1.], [8., -2., 90., 2., -4.]),
            [[0., 0.5, 0., 8.], [-0.25, 0., 0., -2.]]
        );
        assert_eq!(
            projection([1., 0., 0.], [0.; 5]),
            [[0., 1., 0., 0.], [0., 0., -1., 0.]]
        );
        assert_eq!(
            projection([0., -1., 0.], [0.; 5]),
            [[1., 0., 0., 0.], [0., 0., -1., 0.]]
        );
        assert_eq!(
            projection([1., 1., 1.], [0.; 5]),
            [[1., 0., 0., 0.], [0., -1., 0., 0.]]
        );
    }

    #[test]
    fn alternating_indices_and_small_face_center() {
        let mut points = vec![[0., 0., 0.], [0., 16., 0.], [16., 16., 0.], [16., 0., 0.]];
        assert_eq!(triangulate(&mut points).unwrap(), [3, 0, 2, 2, 0, 1]);
        for p in &mut points {
            *p = p.map(|x| x / 16.);
        }
        assert_eq!(
            triangulate(&mut points).unwrap(),
            [4, 0, 1, 4, 1, 2, 4, 2, 3, 4, 3, 0]
        );
        assert_eq!(points[4], [0.5, 0.5, 0.]);
    }
}
