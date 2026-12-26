use super::*;
use std::collections::HashMap;

impl Geometry {
    // 0045d4d0 searches in surface, facet and edge order. Index the
    // first endpoint, retaining that order even across neighboring bins.
    pub(in crate::light::volume) fn stitch(&self, maps: &mut [Vec<Texel>]) {
        let mut edges = HashMap::<[i32; 3], Vec<(usize, usize)>>::new();
        let mut first = vec![usize::MAX; maps.len()];
        let bin = |p: Point| p.map(|x| x.floor() as i32);
        for (i, face) in self.0.iter().enumerate().filter(|(_, f)| f.width != 0) {
            first[face.index] = first[face.index].min(i);
            for (j, &p) in face.polygon.iter().enumerate() {
                edges.entry(bin(p)).or_default().push((i, j));
            }
        }
        let near = |p, q| sub(p, q).iter().all(|d| d.abs() < 0.1);
        for face in self.0.iter().filter(|f| f.width != 0) {
            for (j, &p) in face.polygon.iter().enumerate() {
                let next = (j + 1) % face.polygon.len();
                let q = face.polygon[next];
                let mut found = None;
                let lo = bin(q.map(|c| c - 0.1));
                let hi = bin(q.map(|c| c + 0.1));
                for x in lo[0]..=hi[0] {
                    for y in lo[1]..=hi[1] {
                        for z in lo[2]..=hi[2] {
                            let Some(list) = edges.get(&[x, y, z]) else {
                                continue;
                            };
                            for &(i, k) in list {
                                if found.is_some_and(|best| best <= (i, k)) {
                                    break;
                                }
                                let other = &self.0[i];
                                if other.index != face.index
                                    && dot(face.plane.normal, other.plane.normal) >= 0.9
                                    && near(q, other.polygon[k])
                                    && near(p, other.polygon[(k + 1) % other.polygon.len()])
                                    // 0045d4d0 abandons a planar surface on
                                    // its first incompatible facet normal.
                                    && (other.patch.is_some()
                                        || self.0[first[other.index]..i].iter().all(|f| {
                                            dot(face.plane.normal, f.plane.normal) >= 0.9
                                        }))
                                {
                                    found = Some((i, k));
                                    break;
                                }
                            }
                        }
                    }
                }
                if let Some((i, k)) = found {
                    face.blend_edge(j, next, &self.0[i], k, maps);
                }
            }
        }
    }
}

impl Face {
    // 0045d750 walks axis-aligned atlas edges in place. The reverse
    // visit sees the colors already written by the earlier surface.
    fn blend_edge(&self, j: usize, next: usize, other: &Face, k: usize, maps: &mut [Vec<Texel>]) {
        let xy = |f: &Face, i: usize| f.atlas_uv[i].map(|v| if v >= 128. { 127. } else { v });
        let mut a = xy(self, j).map(|v| v as i32);
        let mut b = xy(self, next).map(|v| v as i32);
        let axis = usize::from(a[0] != b[0]);
        if a[axis] != b[axis] {
            return;
        }
        let size = |f: &Face| [f.width, maps[f.index].len() / f.width];
        let bounds = |f: &Face| -> [[i32; 2]; 2] {
            from_fn(|d| [f.offset[d] as i32, (f.offset[d] + size(f)[d]) as i32])
        };
        let local = bounds(self);
        let remote = bounds(other);
        let inward = cross(sub(self.polygon[next], self.polygon[j]), self.plane.normal);
        let delta = if dot(inward, self.axes[axis]) >= 0. {
            -1
        } else {
            1
        };
        let shifted = a[axis] + delta;
        if (local[axis][0]..local[axis][1]).contains(&shifted) {
            a[axis] = shifted;
            b[axis] = shifted;
        }
        if (0..2).any(|d| {
            ![a[d], b[d]]
                .iter()
                .all(|v| (local[d][0]..local[d][1]).contains(v))
        }) {
            return;
        }
        let n = (a[1 - axis] - b[1 - axis]).unsigned_abs();
        let mut uv = xy(other, (k + 1) % other.polygon.len());
        let end = xy(other, k);
        let step: [f32; 2] = from_fn(|d| (end[d] - uv[d]) / n.max(1) as f32);
        if step.iter().all(|v| v.abs() >= 1.) {
            return;
        }
        for _ in 0..=n {
            let read: [usize; 2] = from_fn(|d| {
                ((uv[d] as i32).clamp(remote[d][0], remote[d][1] - 1) - remote[d][0]) as usize
            });
            let source = maps[other.index][read[1] * other.width + read[0]].color;
            let dst = &mut maps[self.index]
                [(a[1] as usize - self.offset[1]) * self.width + a[0] as usize - self.offset[0]];
            dst.color = if dst.area >= 0.01 {
                stored(add(scale(dst.color, 0.3), scale(source, 0.7)))
            } else {
                source
            };
            a[1 - axis] += (b[1 - axis] - a[1 - axis]).signum();
            for d in 0..2 {
                uv[d] += step[d];
                if uv[d] < remote[d][0] as f32 {
                    uv[d] = remote[d][0] as f32;
                }
                if uv[d] >= remote[d][1] as f32 {
                    uv[d] = (remote[d][1] - 1) as f32;
                }
            }
        }
    }
}
