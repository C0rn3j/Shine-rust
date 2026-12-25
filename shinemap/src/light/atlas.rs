use super::patch::Mesh;
use super::*;
use std::collections::HashMap;

const SIZE: usize = 128;
const PAGE: usize = SIZE * SIZE * 3;
const STEP: f64 = 16.;

pub(super) struct Atlas {
    pub pages: Vec<u8>,
    pub styles: Vec<u8>,
    pub data: Vec<u8>,
    skyline: [usize; SIZE],
}

fn put(record: &mut [u8], offset: usize, value: u32) {
    record[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn span(s: &[u8], vertices: &[u8]) -> Result<std::ops::Range<usize>, String> {
    let first = word(s, 12) as usize;
    let count = word(s, 16) as usize;
    if count < 3 || first > vertices.len() / 44 || count > vertices.len() / 44 - first {
        return Err("invalid lightmap vertex range".into());
    }
    Ok(first * 44..(first + count) * 44)
}

impl Atlas {
    // 004320d0 prepends each surface to its material's list, then visits
    // materials in first-seen order. Rendering still follows disk order.
    pub fn allocate(
        scene: &mut Scene<'_>,
        textures: &[u8],
        surfaces: &mut [u8],
        vertices: &mut [u8],
        materials: &Materials,
    ) -> Result<Self, String> {
        let mut atlas = Self {
            pages: vec![0; PAGE],
            styles: Vec::new(),
            data: Vec::new(),
            skyline: [0; SIZE],
        };
        let mut groups = Vec::<Vec<usize>>::new();
        let mut names = HashMap::new();
        for (index, s) in surfaces.as_chunks_mut::<136>().0.iter_mut().enumerate() {
            // Triangle meshes and effects carry no baked page. Retain their
            // original metadata and vertex colors during standalone LIGHT.
            if word(s, 8) == 3 && word(s, 44) == u32::MAX {
                continue;
            }
            let id = word(s, 0) as usize;
            if id >= textures.len() / 76 {
                return Err("invalid surface texture".into());
            }
            let tex = &textures[id * 76..][..76];
            let flare = materials.flare(tex).is_some();
            if word(s, 8) == 4 && word(s, 44) == u32::MAX {
                let style = word(s, 132) as usize;
                if flare || (128..256).contains(&style) {
                    scene.sources.flare(
                        style,
                        vector(s, 64),
                        vector(s, 76),
                        word(tex, 36) as i32,
                    )?;
                }
                continue;
            }
            let flags = word(tex, 32);
            let range = span(s, vertices)?;
            let value = word(tex, 36) as i32;
            let emission = Emission {
                flags,
                value,
                color: materials.emission(tex),
            };
            match word(s, 8) {
                1 => {
                    if !flare && word(s, 128) == 0 {
                        scene.sources.emitter(
                            emission,
                            vertices[range]
                                .as_chunks::<44>()
                                .0
                                .iter()
                                .map(|v| add(vector(v, 0), scene.origins[index])),
                            vector(s, 100),
                        )?;
                    }
                    s[64..100].fill(0);
                }
                2 => {
                    // +76/+88 are shared patch LOD bounds, not projection axes.
                    let mesh = Mesh::from_disk(s, &vertices[range], 9999.)?;
                    scene.patch_facets(index, mesh, emission)?;
                }
                _ => return Err("lighting requires planar faces or quadratic patches".into()),
            }
            s[44..64].fill(0);
            put(s, 44, u32::MAX);
            s[112..120].fill(0);
            let group = *names
                .entry(tex[40..72].to_ascii_lowercase())
                .or_insert_with(|| {
                    groups.push(Vec::new());
                    groups.len() - 1
                });
            if flags & 0x200000 == 0 {
                groups[group].push(index);
            }
        }
        for group in groups {
            for index in group.into_iter().rev() {
                let s = &mut surfaces[index * 136..][..136];
                let range = span(s, vertices)?;
                if word(s, 8) == 2 {
                    atlas.project_patch(s, &mut vertices[range])?;
                    continue;
                }
                let plane = scene
                    .world
                    .planes
                    .planes()
                    .get(word(s, 124) as usize)
                    .ok_or("invalid face plane")?;
                atlas.project(s, vertices, *plane)?;
            }
        }
        // 0043b5b0: planar vertex colors are evaluated without tracing.
        for (index, s) in surfaces
            .as_chunks::<136>()
            .0
            .iter()
            .enumerate()
            .filter(|(_, s)| word(&s[..], 44) != u32::MAX)
        {
            let range = span(s, vertices)?;
            for v in vertices[range].as_chunks_mut::<44>().0 {
                let (p, n) = (add(vector(v, 0), scene.origins[index]), vector(v, 28));
                let mut color = scene.sources.ambient;
                for light in scene.sources.styles[&0].iter().rev() {
                    if let Some((_, c)) = light.evaluate(p, Some(n)) {
                        color = add(color, c);
                    }
                }
                v[40..43].copy_from_slice(&rgb(color));
                v[43] = 255;
            }
        }
        Ok(atlas)
    }

    fn pack(&mut self, w: usize, h: usize) -> Result<[usize; 2], String> {
        let (mut x, mut y) = (0, SIZE);
        for (i, cols) in self.skyline.windows(w).enumerate() {
            let top = *cols.iter().max().unwrap();
            if top < y {
                (x, y) = (i, top);
            }
        }
        if y + h > SIZE {
            if self.pages.len() + PAGE > 0x1000000 {
                return Err("lightmaps exceed 16 MiB".into());
            }
            self.pages.resize(self.pages.len() + PAGE, 0);
            self.skyline.fill(0);
            (x, y) = (0, 0);
        }
        self.skyline[x..x + w].fill(y + h);
        Ok([x, y])
    }

    fn rectangle(&mut self, s: &mut [u8], w: usize, h: usize) -> Result<[usize; 2], String> {
        let xy = self.pack(w, h)?;
        for (k, v) in [self.pages.len() / PAGE - 1, xy[0], xy[1], w, h]
            .into_iter()
            .enumerate()
        {
            put(s, 44 + 4 * k, v as u32);
        }
        Ok(xy)
    }

    fn project_patch(&mut self, s: &mut [u8], vertices: &mut [u8]) -> Result<(), String> {
        let mesh = Mesh::from_disk(s, vertices, 20.)?;
        let width = word(s, 128) as usize;
        let xy = self.rectangle(s, mesh.columns.len(), mesh.rows.len())?;
        for (i, v) in vertices.as_chunks_mut::<44>().0.iter_mut().enumerate() {
            for (axis, ids) in [&mesh.columns, &mesh.rows].into_iter().enumerate() {
                let control = if axis == 0 { i % width } else { i / width };
                let sample = ids
                    .iter()
                    .position(|&id| id == control)
                    .ok_or("lost patch control during subdivision")?;
                let uv = ((xy[axis] + sample) as f32 + 0.5) / SIZE as f32;
                put(v, 20 + 4 * axis, uv.to_bits());
            }
        }
        Ok(())
    }

    // 00431b60: project onto the two remaining axes, then solve the
    // dominant component of the origin and both step vectors on the plane.
    fn project(
        &mut self,
        s: &mut [u8],
        vertices: &mut [u8],
        plane: crate::brush::Plane,
    ) -> Result<(), String> {
        let n = plane.normal;
        let [x, y, z] = n.map(f64::abs);
        let (major, axes) = if x >= y.max(z) {
            (0, [1, 2])
        } else if y >= z {
            (1, [0, 2])
        } else {
            (2, [0, 1])
        };
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        let primary = span(s, vertices)?;
        let alt = if word(s, 40) != 0 {
            let start = word(s, 28) as usize * 44;
            start..start + word(s, 32) as usize * 44
        } else {
            0..0
        };
        for v in vertices[primary.clone()].as_chunks::<44>().0 {
            let p = vector(v, 0);
            for i in 0..3 {
                lo[i] = lo[i].min((p[i] / STEP).floor() * STEP);
                hi[i] = hi[i].max((p[i] / STEP).ceil() * STEP);
            }
        }
        let extent = axes.map(|i| (hi[i] - lo[i]) / STEP + 1.);
        let [w, h] = extent.map(|e| (e as usize).clamp(1, SIZE));
        let xy = self.rectangle(s, w, h)?;
        lo[major] -= plane.signed(lo) / n[major];
        let mut basis = [lo, BLACK, BLACK];
        for (i, axis) in axes.into_iter().enumerate() {
            let step = STEP * (extent[i] / SIZE as f64).max(1.);
            basis[i + 1][axis] = step;
            basis[i + 1][major] = -step * n[axis] / n[major];
            for range in [primary.clone(), alt.clone()] {
                for v in vertices
                    .get_mut(range)
                    .ok_or("invalid vertex span")?
                    .as_chunks_mut::<44>()
                    .0
                {
                    let uv =
                        ((vector(v, 0)[axis] - lo[axis]) / step + xy[i] as f64 + 0.5) / SIZE as f64;
                    put(v, 20 + 4 * i, (uv as f32).to_bits());
                }
            }
        }
        for (i, v) in basis.into_iter().flatten().enumerate() {
            put(
                s,
                64 + 4 * i,
                if v == 0. { 0 } else { (v as f32).to_bits() },
            );
        }
        Ok(())
    }

    pub fn render(
        &mut self,
        scene: &mut Scene<'_>,
        surfaces: &mut [u8],
        vertices: &[u8],
        wide: bool,
    ) -> Result<(), String> {
        let styles: Vec<_> = scene.sources.styles.keys().copied().collect();
        for (index, s) in surfaces.as_chunks_mut::<136>().0.iter_mut().enumerate() {
            let [page, x, y, w, h] = [44, 48, 52, 56, 60].map(|i| word(s, i) as usize);
            if page == u32::MAX as usize {
                continue;
            }
            let translation = scene.origins[index];
            scene.excluded = Some(index);
            let positions = if word(s, 8) == 2 {
                let mesh = Mesh::from_disk(s, &vertices[span(s, vertices)?], 20.)?;
                if (w, h) != (mesh.columns.len(), mesh.rows.len()) {
                    return Err("patch lightmap size mismatch".into());
                }
                mesh.samples(wide)
                    .into_iter()
                    .map(|(p, n)| {
                        // BuildOrthonormalBasis, 0044f600.
                        let seed = [n[2], -n[0], n[1]];
                        let u = normalized(sub(seed, scale(n, dot(seed, n))));
                        let v = cross(u, n);
                        scene.sample(add(add(p, n), translation), u, v, n)
                    })
                    .collect()
            } else {
                scene.samples(s, translation, w, h, wide)
            };
            for &style in &styles {
                let mut colors = Vec::with_capacity(positions.len());
                for &p in &positions {
                    let mut color = BLACK;
                    if let Some((p, n)) = p {
                        color = scene.sources.ambient;
                        scene.contributions(p, Some(n), style, |_, c| color = add(color, c));
                    }
                    colors.push(color);
                }
                filter(&mut colors, &positions, w, h, wide);
                if style == 0 {
                    for j in 0..h {
                        let start = page * PAGE + ((y + j) * SIZE + x) * 3;
                        for i in 0..w {
                            let at = start + i * 3;
                            self.pages[at..at + 3].copy_from_slice(&rgb(colors[j * w + i]));
                        }
                    }
                } else {
                    self.write_style(s, style, &colors[..w * h])?;
                }
            }
        }
        Ok(())
    }

    fn write_style(&mut self, s: &mut [u8], style: usize, colors: &[Point]) -> Result<(), String> {
        let [x, y, w, h] = [48, 52, 56, 60].map(|i| word(s, i) as usize);
        let (mut left, mut top, mut right, mut bottom) = (w, h, 0, 0);
        for (i, &c) in colors.iter().enumerate() {
            if c != BLACK {
                left = left.min(i % w);
                top = top.min(i / w);
                right = right.max(i % w + 1);
                bottom = bottom.max(i / w + 1);
            }
        }
        if right == 0 {
            return Ok(());
        }
        let count = word(s, 112);
        if count == 0 {
            put(s, 116, (self.styles.len() / 24) as u32);
        }
        put(s, 112, count + 1);
        if self.styles.len() + 24 > 32 << 20
            || self.data.len() + 3 * (right - left) * (bottom - top) > 32 << 20
        {
            return Err("light style lump exceeds runtime limit".into());
        }
        for v in [
            style,
            x + left,
            y + top,
            right - left,
            bottom - top,
            self.data.len(),
        ] {
            self.styles.extend((v as i32).to_le_bytes());
        }
        for j in top..bottom {
            for c in &colors[j * w + left..j * w + right] {
                self.data.extend(rgb(*c));
            }
        }
        Ok(())
    }
}

impl Scene<'_> {
    fn sample(&mut self, p: Point, u: Point, v: Point, n: Point) -> Option<(Point, Point)> {
        let offsets = [
            (0, 0),
            (-1, -1),
            (-1, 0),
            (-1, 1),
            (0, -1),
            (0, 1),
            (1, -1),
            (1, 0),
            (1, 1),
        ];
        offsets
            .into_iter()
            .map(|(a, b)| add(p, add(scale(u, a as f64 / STEP), scale(v, b as f64 / STEP))))
            .find(|&q| self.no_trace || self.open(q))
            .map(|q| (q, n))
    }

    fn samples(
        &mut self,
        s: &[u8],
        translation: Point,
        w: usize,
        h: usize,
        wide: bool,
    ) -> Vec<Option<(Point, Point)>> {
        let [origin, mut u, mut v, n] = [64, 76, 88, 100].map(|i| vector(s, i));
        let mut base = add(add(origin, n), translation);
        let factor = if wide {
            base = sub(base, scale(add(u, v), 0.25));
            u = scale(u, 0.5);
            v = scale(v, 0.5);
            2
        } else {
            1
        };
        let mut samples = Vec::with_capacity(w * h * factor * factor);
        for y in 0..h * factor {
            for x in 0..w * factor {
                let p = add(base, add(scale(u, x as f64), scale(v, y as f64)));
                samples.push(self.sample(p, u, v, n));
            }
        }
        samples
    }
}

// 0043b9c0: only originally open samples can fill a hole. Wide filtering
// averages full 2x2 blocks at the center and available cardinal neighbors.
fn filter(
    colors: &mut [Point],
    positions: &[Option<(Point, Point)>],
    w: usize,
    h: usize,
    wide: bool,
) {
    let (nx, ny) = if wide { (2 * w, 2 * h) } else { (w, h) };
    for (i, p) in positions.iter().enumerate() {
        if p.is_some() {
            continue;
        }
        let (x, y) = (i % nx, i / nx);
        let mut sum = BLACK;
        let mut count = 0;
        for row in y.saturating_sub(1)..=(y + 1).min(ny - 1) {
            for col in x.saturating_sub(1)..=(x + 1).min(nx - 1) {
                let j = row * nx + col;
                if positions[j].is_some() {
                    sum = add(sum, colors[j]);
                    count += 1;
                }
            }
        }
        if count != 0 {
            colors[i] = scale(sum, 1. / count as f64);
        }
    }
    if !wide {
        return;
    }
    let mut blocks = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let i = 2 * (y * nx + x);
            blocks.push(add(
                add(colors[i], colors[i + 1]),
                add(colors[i + nx], colors[i + nx + 1]),
            ));
        }
    }
    for i in 0..w * h {
        let mut sum = blocks[i];
        let mut count = 4;
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let x = (i % w).wrapping_add_signed(dx);
            let y = (i / w).wrapping_add_signed(dy);
            if x < w && y < h {
                sum = add(sum, blocks[y * w + x]);
                count += 4;
            }
        }
        colors[i] = scale(sum, 1. / count as f64);
    }
}
