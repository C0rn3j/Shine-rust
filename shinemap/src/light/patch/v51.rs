//! v51 patch atlas and LIGHT grids (004338d0, 0043fb10).
use super::*;

type Sample = (Point, Point);

fn transpose(lines: &[Vec<Sample>]) -> Vec<Vec<Sample>> {
    (0..lines[0].len())
        .map(|i| lines.iter().map(|line| line[i]).collect())
        .collect()
}

// 00429970 removes a control only when every line is within 0.1 of
// the chord. Recheck the new occupant of the removed control's slot.
fn simplify(lines: &mut [Vec<Sample>], ids: &mut Vec<usize>) {
    let mut i = 1;
    while i + 1 < ids.len() {
        if lines.iter().all(|line| {
            let a = line[i - 1].0;
            let b = sub(line[i].0, a);
            let axis = normalized(sub(line[i + 1].0, a));
            length(sub(b, scale(axis, dot(b, axis)))) < 0.1
        }) {
            ids.remove(i);
            for line in &mut *lines {
                line.remove(i);
            }
        } else {
            i += 1;
        }
    }
}

// 0042a0c0 assigns an equal insertion budget to each original interval.
// Exact multiples of the spacing receive one additional interval too.
fn expand(lines: &mut [Vec<Sample>], ids: &mut Vec<usize>, spacing: f64) {
    let budget = (128 - ids.len()) / (ids.len() - 1);
    let mut i = 0;
    while i + 1 < ids.len() {
        let longest = lines
            .iter()
            .map(|row| length(sub(row[i + 1].0, row[i].0)) as f32)
            .fold(0., f32::max);
        let count = budget.min((f64::from(longest) / spacing) as usize);
        if count > 0 {
            let id = ids[i];
            ids.splice(i + 1..i + 1, std::iter::repeat_n(id, count));
            for row in &mut *lines {
                let (a, b) = (row[i], row[i + 1]);
                row.splice(
                    i + 1..i + 1,
                    (1..=count).map(|k| {
                        let t = f64::from(k as f32 / (count + 1) as f32);
                        let lerp = |x: Point, y: Point| {
                            add(x, scale(sub(y, x), t)).map(|v| f64::from(v as f32))
                        };
                        // 00429f10 stores the normalized BakeVertex before
                        // the second axis interpolates between columns.
                        (lerp(a.0, b.0), stored(normalized(lerp(a.1, b.1))))
                    }),
                );
            }
        }
        i += count + 1;
    }
}

impl Mesh {
    pub(super) fn resample(&mut self, spacing: Option<f64>, facet_ids: bool) {
        let width = self.columns.len();
        self.smooth();
        self.sample_normals.iter_mut().for_each(|n| *n = stored(*n));
        if facet_ids {
            self.columns = (0..width).collect();
            self.rows = (0..self.rows.len()).collect();
        }
        let mut lines: Vec<Vec<Sample>> = self
            .points
            .chunks_exact(width)
            .zip(self.sample_normals.chunks_exact(width))
            .map(|(p, n)| p.iter().copied().zip(n.iter().copied()).collect())
            .collect();
        simplify(&mut lines, &mut self.columns);
        let mut cols = transpose(&lines);
        simplify(&mut cols, &mut self.rows);
        lines = transpose(&cols);
        for channel in [&mut self.uv, &mut self.atlas_uv] {
            if !facet_ids || channel.is_empty() {
                continue;
            }
            // VL_BuildMeshFacets projects from the simplified vertices,
            // before the additional receiver samples are inserted.
            let uv = std::mem::take(channel);
            for &y in &self.rows {
                channel.extend(self.columns.iter().map(|&x| uv[y * width + x]));
            }
        }
        if let Some(spacing) = spacing {
            expand(&mut lines, &mut self.columns, spacing);
            cols = transpose(&lines);
            expand(&mut cols, &mut self.rows, spacing);
            lines = transpose(&cols);
        }
        (self.points, self.sample_normals) = lines.into_iter().flatten().unzip();
    }
}

#[test]
fn arch_grid_retains_control_ordinals_and_bounds_dense_sampling() {
    let mut surface = [0; 136];
    surface[128] = 3;
    surface[132] = 3;
    let mut vertices = [0; 44 * 9];
    for (i, v) in vertices.as_chunks_mut::<44>().0.iter_mut().enumerate() {
        let xyz = [
            32 + 48 * (i % 3),
            32 + 48 * (i / 3),
            if i == 4 { 112 } else { 48 },
        ];
        for (dst, x) in v.as_chunks_mut::<4>().0.iter_mut().zip(xyz) {
            dst.copy_from_slice(&(x as f32).to_le_bytes());
        }
    }
    let grid =
        |legacy, step| Mesh::lightmap(&surface, &vertices, Format::V51, legacy, step).unwrap();
    let legacy = grid(true, 16.);
    assert_eq!(legacy.columns, [0, 0, 0, 0, 1, 1, 1, 1, 2]);
    assert_eq!(legacy.rows, [0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2]);
    let regular = grid(false, 16.);
    assert_eq!(regular.rows, regular.columns);
    assert_eq!(regular.rows.len(), 9);
    let dense = grid(false, 0.1);
    assert!((120..=128).contains(&dense.rows.len()));
    assert_eq!(dense.samples(false).len(), 125 * 125);

    // The texture and atlas channels share the geometric splits, but
    // neither is interpolated again when the receiver grid expands.
    for (i, v) in vertices.as_chunks_mut::<44>().0.iter_mut().enumerate() {
        let x = (i % 3) as f32;
        let y = (i / 3) as f32;
        for (off, value) in [(12, x), (16, y), (20, 2. + y), (24, 4. - x)] {
            v[off..off + 4].copy_from_slice(&value.to_le_bytes());
        }
    }
    let mesh = Mesh::volume_grid(&surface, &vertices, false, 16., true).unwrap();
    assert!(mesh.uv.len() < mesh.points.len());
    assert_eq!(mesh.uv.len(), mesh.atlas_uv.len());
    assert!(mesh.uv.iter().any(|p| p[0] == 0.5));
    for (uv, atlas) in mesh.uv.iter().zip(&mesh.atlas_uv) {
        assert_eq!(atlas[..2], [2. + uv[1], 4. - uv[0]]);
    }
}
