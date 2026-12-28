use super::patch::Mesh;
use super::*;
use std::collections::HashMap;

const SIZE: usize = 128;

// BSP 00431b60 and volume 0045a310 both drop the largest normal
// component. Ties prefer X, then Y.
pub(super) fn projection_axes(normal: Point) -> (usize, [usize; 2]) {
    let [x, y, z] = normal.map(f64::abs);
    if x >= y.max(z) {
        (0, [1, 2])
    } else if y >= z {
        (1, [0, 2])
    } else {
        (2, [0, 1])
    }
}
const PAGE: usize = SIZE * SIZE * 3;

fn control_uv(
    columns: &[usize],
    rows: &[usize],
    xy: [usize; 2],
    col: usize,
    row: usize,
) -> Option<[u32; 2]> {
    let coordinate = |ids: &[usize], origin: usize, control: usize| {
        let sample = ids.iter().position(|&id| id >= control)?;
        Some((((origin + sample) as f32 + 0.5) / SIZE as f32).to_bits())
    };
    Some([
        coordinate(columns, xy[0], col)?,
        coordinate(rows, xy[1], row)?,
    ])
}

impl Scene<'_> {
    pub(super) fn recover_patch_grid(
        &self,
        s: &[u8],
        controls: &[u8],
        spacing: f64,
    ) -> Option<(Mesh, bool, f64)> {
        if self.strict_patch_spacing {
            return None;
        }
        alternate_patch_grid(s, controls, self.legacy_bugs, spacing)
    }
}

// Standalone LIGHT may lack the BSP's SES LMRes or sample size. Try the
// other row test first, then recover an integer spacing. As spacing grows,
// width decreases; for equal widths all horizontal insertion counts are
// identical, so height also decreases. Search the dimensions lexicographically.
pub(super) fn alternate_patch_grid(
    s: &[u8],
    controls: &[u8],
    legacy: bool,
    spacing: f64,
) -> Option<(Mesh, bool, f64)> {
    let [x, y, w, h, width] = [48, 52, 56, 60, 128].map(|i| word(s, i) as usize);
    let matches = |mesh: &Mesh| {
        controls
            .as_chunks::<44>()
            .0
            .iter()
            .enumerate()
            .all(|(i, v)| {
                control_uv(&mesh.columns, &mesh.rows, [x, y], i % width, i / width)
                    == Some([word(v, 20), word(v, 24)])
            })
    };
    let grid = |rows, step| Mesh::lightmap(s, controls, Format::V51, rows, step).ok();
    let dims = |mesh: &Mesh| (mesh.columns.len(), mesh.rows.len());
    let other = grid(!legacy, spacing)?;
    if dims(&other) == (w, h) && matches(&other) {
        return Some((other, !legacy, spacing));
    }
    for rows in [legacy, !legacy] {
        // Only INI resolution is capped at 64. CLI and SES can be larger.
        // All steps beyond the ±32768 control box's diagonal produce the
        // same unexpanded grid. Search the common INI range first.
        let (mut lo, mut hi) = (1, 1 << 17);
        while lo <= hi {
            let end = if lo <= 64 { hi.min(64) } else { hi };
            let mid = (lo + end) / 2;
            let step = f64::from(mid);
            let mesh = grid(rows, step)?;
            match dims(&mesh).cmp(&(w, h)) {
                std::cmp::Ordering::Less => hi = mid - 1,
                std::cmp::Ordering::Greater => lo = mid + 1,
                std::cmp::Ordering::Equal => {
                    if matches(&mesh) {
                        return Some((mesh, rows, step));
                    }
                    break;
                }
            }
        }
    }
    None
}

// 0043c5ee: the sample buffer is f32. Red stays on the FPU stack until
// truncation; green and blue are stored back after the double-precision scale.
pub(super) fn lightmap_rgb(color: Point, extended: bool) -> [u8; 3] {
    let v = color.map(|x| f64::from(x as f32));
    let max = peak(v);
    if max <= 255. {
        return v.map(|x| x as u8);
    }
    let scale = 255. / max;
    [
        scaled_red(v[0], max, extended),
        (v[1] * scale) as f32 as u8,
        (v[2] * scale) as f32 as u8,
    ]
}

pub(super) struct Atlas {
    pub pages: Vec<u8>,
    pub styles: Vec<u8>,
    pub data: Vec<u8>,
    pub(super) steps: Vec<f64>,
}

// BSP only needs rectangle coordinates. Allocate pixel buffers during LIGHT.
pub(super) struct Layout {
    skyline: [usize; SIZE],
    page: usize,
}

fn put(record: &mut [u8], offset: usize, value: u32) {
    record[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

pub(super) fn span(s: &[u8], vertices: &[u8]) -> Result<std::ops::Range<usize>, String> {
    let first = word(s, 12) as usize;
    let count = word(s, 16) as usize;
    if count < 3 || first > vertices.len() / 44 || count > vertices.len() / 44 - first {
        return Err("invalid lightmap vertex range".into());
    }
    Ok(first * 44..(first + count) * 44)
}

impl Atlas {
    fn new() -> Self {
        Self {
            pages: Vec::new(),
            styles: Vec::new(),
            data: Vec::new(),
            steps: Vec::new(),
        }
    }

    pub fn allocate(
        scene: &mut Scene<'_>,
        textures: &[u8],
        surfaces: &mut [u8],
        vertices: &mut [u8],
        indices: &[u8],
        materials: &Materials,
        options: LightOptions,
    ) -> Result<Self, String> {
        // Standalone LIGHT reuses BSP's stored rectangles, even if the
        // current INI would lay out the same faces at another resolution.
        let mut atlas = Self::new();
        let object_lights: Vec<_> = scene
            .sources
            .styles
            .iter()
            .map(|(&style, lights)| (style, lights.len()))
            .collect();
        let mut pages = 1;
        let mut flare_styles = 128u32..256;
        for (index, s) in surfaces.as_chunks_mut::<136>().0.iter_mut().enumerate() {
            atlas.steps.push(16.);
            let page = word(s, 44);
            if page != u32::MAX {
                let [x, y, w, h] = [48, 52, 56, 60].map(|i| word(s, i) as usize);
                if page as usize >= 0x1000000 / PAGE
                    || !(1..=SIZE).contains(&w)
                    || !(1..=SIZE).contains(&h)
                    || x > SIZE - w
                    || y > SIZE - h
                {
                    return Err(format!("invalid lightmap rectangle on surface {index}"));
                }
                if word(s, 8) == 1
                    && [64, 76, 88]
                        .into_iter()
                        .flat_map(|i| vector(s, i))
                        .any(|x| !x.is_finite())
                {
                    return Err(format!("invalid lightmap projection on surface {index}"));
                }
                pages = pages.max(page as usize + 1);
            }
            // Meshes only receive vertex lighting, after collecting all lights.
            if word(s, 8) == 3 && word(s, 44) == u32::MAX {
                continue;
            }
            let id = word(s, 0) as usize;
            if id >= textures.len() / TEX_SIZE {
                return Err("invalid surface texture".into());
            }
            let tex = &textures[id * TEX_SIZE..][..TEX_SIZE];
            let flare = materials.flare(tex);
            if word(s, 8) == 4 && word(s, 44) == u32::MAX {
                // 004429f0 / 00464970 clear only the automatic binding
                // when disabled. Keep any explicit style from the input.
                if options.no_flare_lights
                    || (scene.format == Format::V51 && flare.is_some() && word(tex, 36) == 0)
                {
                    put(s, 132, 0);
                    continue;
                }
                // 00437e20 / 004429f0 allocate in world then inline order.
                // Re-read the SES flags even on an already lit archive.
                if let Some((_, _, explicit, suppressed)) = flare {
                    put(s, 128, explicit);
                    let automatic = if suppressed {
                        0
                    } else {
                        flare_styles.next().unwrap_or_default()
                    };
                    put(s, 132, automatic);
                }
                let style = word(s, 132) as usize;
                if (flare.is_some() && word(tex, 36) != 0)
                    || (scene.format == Format::V50 && materials.default_flare_power(tex))
                    || (flare.is_none() && (128..256).contains(&style))
                {
                    scene.sources.flare(
                        index,
                        style,
                        vector(s, 64),
                        vector(s, 76),
                        word(tex, 36) as i32,
                    )?;
                }
                continue;
            }
            let flags = word(tex, 32);
            atlas.steps[index] =
                materials.lightmap_step(tex, options.sample_size.or(options.lm_resolution));
            s[112..120].fill(0);
            let range = span(s, vertices)?;
            let (style, emit_back, value) = materials.emission_options(tex);
            // 00437e20 / 004429f0 copy stored winding coordinates directly.
            let emitter_origin = if options.legacy_bugs {
                [0.; 3]
            } else {
                scene.origins[index]
            };
            let emission = Emission {
                // 00437e20 uses the material style only on flare records.
                // 004423e0 also applies it to v51 area lights.
                style: if scene.format == Format::V50 {
                    0
                } else {
                    style
                },
                emit_back,
                flags,
                value,
                color: materials.emission(tex),
            };
            match word(s, 8) {
                1 => {
                    // 00437e20 accepts SES power alone. 004429f0 also
                    // requires SURF_LIGHT, which a translated inline
                    // brush can lose when its projection is re-interned.
                    if flare.is_none()
                        && word(s, 128) == 0
                        && (flags & 5 != 0 || (scene.format == Format::V50 && value != 0.))
                    {
                        // 00437e20 / 004429f0 use the indexed trace facets
                        // as emitters even with surface tracing disabled.
                        let polygon = vertices[range].as_chunks::<44>().0;
                        if Facet::uses_indices(
                            scene.format,
                            s,
                            flags,
                            materials.texture_filter(tex).is_some(),
                        ) {
                            let ix = Facet::indices(s, indices)?;
                            Facet::indexed(
                                FacetMode::Classic {
                                    legacy_bugs: options.legacy_bugs,
                                },
                                ix,
                                polygon,
                                |plane, verts| {
                                    scene.sources.emitter(
                                        emission,
                                        verts.iter().map(|v| add(vector(v, 0), emitter_origin)),
                                        plane.normal,
                                    )
                                },
                            )?;
                            continue;
                        }
                        scene.sources.emitter(
                            emission,
                            polygon.iter().map(|v| add(vector(v, 0), emitter_origin)),
                            vector(s, 100),
                        )?;
                    }
                }
                2 => {
                    // v51 0043e160 checks nNumIndexes before dispatching
                    // to BuildPatchLightingFacets. BSP patches have none.
                    if scene.format == Format::V51 && word(s, 24) == 0 {
                        // 004429f0 falls back to one winding made from all
                        // control vertices when no indexed facets exist.
                        if flare.is_none() && flags & 1 != 0 && value != 0. {
                            scene.sources.emitter(
                                emission,
                                vertices[range]
                                    .as_chunks::<44>()
                                    .0
                                    .iter()
                                    .map(|v| add(vector(v, 0), emitter_origin)),
                                vector(s, 100),
                            )?;
                        }
                        continue;
                    }
                    // +76/+88 are shared patch LOD bounds, not projection axes.
                    let filter = materials.texture_filter(tex);
                    let controls = &vertices[range];
                    let mesh = Mesh::shadow(s, controls, filter.is_some())?;
                    // 004396f0 / 0043e160 bound the original controls before
                    // tessellation. Edge tolerance can extend a facet beyond
                    // this sphere, as on esut's narrow lamp housing.
                    scene.bounds[index] = Some(ShadowSphere::new(
                        controls.as_chunks::<44>().0,
                        scene.origins[index],
                    ));
                    scene.patch_facets(index, mesh, emission, filter, emitter_origin)?;
                }
                _ => return Err("lighting requires planar faces or quadratic patches".into()),
            }
        }
        // 0043d5e0 / 004437f0 create surface lights before BakeWorldLighting
        // prepends object lights. The sample loops walk vectors in reverse.
        // The secondary grid and vertex pass in 004431d0 creates objects
        // first, then surfaces. Preserve that order for volume LIGHT.
        if options.volume.is_none() {
            for (style, count) in object_lights {
                scene
                    .sources
                    .styles
                    .get_mut(&style)
                    .unwrap()
                    .rotate_left(count);
            }
        }
        for links in &mut scene.leaf_facets {
            FacetLink::group(links, &scene.facets);
        }
        atlas.pages.resize(pages * PAGE, 0);
        // Up to 4096 jobs of 128 RGB triples per batch, even when
        // surfaces reference overlapping vertex ranges.
        let inputs = surfaces.as_chunks::<136>().0;
        let mut jobs = Vec::new();
        for (index, s) in inputs.iter().enumerate() {
            if word(s, 8) != 3 && (options.no_vertex || word(s, 44) == u32::MAX) {
                continue;
            }
            let range = span(s, vertices)?;
            for start in range.clone().step_by(128 * 44) {
                jobs.push((index, start..range.end.min(start + 128 * 44)));
                if jobs.len() == 4096 {
                    Self::light_vertices(scene, inputs, vertices, &jobs, options)?;
                    jobs.clear();
                }
            }
        }
        Self::light_vertices(scene, inputs, vertices, &jobs, options)?;
        Ok(atlas)
    }

    fn light_vertices(
        scene: &Scene<'_>,
        inputs: &[[u8; 136]],
        vertices: &mut [u8],
        jobs: &[(usize, std::ops::Range<usize>)],
        options: LightOptions,
    ) -> Result<(), String> {
        let results = options.workers.table(jobs.len(), |i| {
            let (index, range) = jobs[i].clone();
            let s = &inputs[index];
            let mesh = word(s, 8) == 3;
            // The secondary v51 vertex pass also tests shadow facets
            // belonging to the sampled mesh itself (00443150).
            let mut tracer = scene.tracer((options.volume.is_none() || !mesh).then_some(index));
            let mut colors = Vec::with_capacity(range.len() / 44);
            for v in vertices[range].as_chunks::<44>().0 {
                // 0043b5b0 / 0043f690 pass the stored vertex position directly,
                // including model-local positions on inline surfaces.
                let p = vector(v, 0);
                let n = if scene.format == Format::V51 && word(s, 8) == 1 {
                    vector(s, 100)
                } else {
                    vector(v, 28)
                };
                let mut color = scene.sources.ambient;
                let mut accumulate = |c| color = stored(add(color, c));
                // 0043b9c0 / v51 0043fb72: kind 3 always traces, even
                // when -novertex suppresses planar and patch samples.
                if mesh {
                    tracer.contributions(p, Some(n), 0, scene.sources.styles[&0].iter(), |_, c| {
                        accumulate(c)
                    });
                } else {
                    // 0043b5b0: planar vertex colors skip tracing.
                    for light in scene.sources.styles[&0].iter().rev() {
                        if let Some((_, c)) =
                            light.evaluate(p, Some(n), scene.format, false, || false)
                        {
                            accumulate(c);
                        }
                    }
                }
                // 0043b642 / 0043f7b0 store all channels before truncation.
                let max = peak(color);
                if max > 255. {
                    color = stored(scale(color, 255. / max));
                }
                colors.push(color.map(|c| c as u8));
            }
            colors
        })?;
        for ((index, range), colors) in jobs.iter().cloned().zip(results) {
            let mesh = word(&inputs[index], 8) == 3;
            for (v, color) in vertices[range]
                .as_chunks_mut::<44>()
                .0
                .iter_mut()
                .zip(colors)
            {
                v[40..43].copy_from_slice(&color);
                if !mesh {
                    v[43] = 255;
                }
            }
        }
        Ok(())
    }
}

impl Layout {
    fn new() -> Self {
        Self {
            skyline: [0; SIZE],
            page: 0,
        }
    }

    // 004320d0 prepends each surface to its material's list, then visits
    // materials in first-seen order. BSP writes the layout even without LIGHT.
    pub fn layout(
        planes: &[u8],
        models: &[u8],
        textures: &[u8],
        surfaces: &mut [u8],
        vertices: &mut [u8],
        materials: &Materials,
        options: crate::slv::BspOptions,
    ) -> Result<(), String> {
        let mut atlas = Self::new();
        let mut groups = Vec::<Vec<usize>>::new();
        let mut names = HashMap::new();
        // 004320d0 resets the material lists for each model but keeps
        // packing rectangles into the same skyline.
        let mut starts = models
            .as_chunks::<56>()
            .0
            .iter()
            .map(|m| word(m, 40) as usize)
            .peekable();
        for (index, s) in surfaces.as_chunks_mut::<136>().0.iter_mut().enumerate() {
            while starts.next_if_eq(&index).is_some() {
                names.clear();
            }
            match word(s, 8) {
                1 => s[64..100].fill(0),
                2 => (),
                3 | 4 if word(s, 44) == u32::MAX => continue,
                _ => return Err("invalid surface for lightmap layout".into()),
            }
            let tex = textures
                .as_chunks::<TEX_SIZE>()
                .0
                .get(word(s, 0) as usize)
                .ok_or("invalid surface texture")?;
            let flags = word(tex, 32);
            s[44..64].fill(0);
            put(s, 44, u32::MAX);
            s[112..120].fill(0);
            let group = *names
                .entry(tex[40..TEX_SIZE].to_ascii_lowercase())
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
                let tex = &textures[word(s, 0) as usize * TEX_SIZE..];
                let spacing = materials.lightmap_step(tex, options.lm_resolution);
                if word(s, 8) == 2 {
                    atlas.project_patch(s, &mut vertices[range], options, spacing)?;
                    continue;
                }
                // 00431b60 reads the float plane after face emission has
                // cleared tiny components on the rendered side.
                let record = planes
                    .as_chunks::<20>()
                    .0
                    .get(word(s, 124) as usize)
                    .ok_or("invalid face plane")?;
                let plane = crate::brush::Plane {
                    normal: vector(record, 0),
                    distance: f64::from(f32::from_bits(word(record, 12))),
                };
                atlas.project(s, vertices, plane, spacing)?;
                if word(s, 40) != 0 {
                    let start = word(s, 28) as usize * 44;
                    let alt = start..start + word(s, 32) as usize * 44;
                    let name = tex[40..TEX_SIZE].split(|&b| b == 0).next().unwrap();
                    let fog = if word(s, 4) == u32::MAX {
                        0
                    } else {
                        options.fog_tess
                    };
                    crate::slv::tess::project(
                        vertices,
                        range,
                        alt,
                        materials.tess_grid(name, fog),
                    )?;
                }
            }
        }
        Ok(())
    }

    fn pack(&mut self, w: usize, h: usize) -> Result<[usize; 2], String> {
        if !(1..=SIZE).contains(&w) || !(1..=SIZE).contains(&h) {
            return Err("invalid lightmap rectangle".into());
        }
        let (mut x, mut y) = (0, SIZE);
        for (i, cols) in self.skyline.windows(w).enumerate() {
            let top = *cols.iter().max().unwrap();
            if top < y {
                (x, y) = (i, top);
            }
        }
        if y + h > SIZE {
            if (self.page + 2) * PAGE > 0x1000000 {
                return Err("lightmaps exceed 16 MiB".into());
            }
            self.page += 1;
            self.skyline.fill(0);
            (x, y) = (0, 0);
        }
        self.skyline[x..x + w].fill(y + h);
        Ok([x, y])
    }

    // ShineNative build_style_atlases packs SLStyles in file order using
    // the same leftmost, lowest skyline rule. The 32 MiB lump limit alone
    // cannot catch excessive atlas counts, especially with fragmented pages.
    fn pack_style(&mut self, index: usize, w: usize, h: usize) -> Result<(), String> {
        if index >= 65_536 {
            return Err("more than 65536 switched light rectangles".into());
        }
        self.pack(w, h)?;
        if self.page >= 256 {
            return Err(format!(
                "switched light rectangle {index} exceeds ShineNative's 256 style atlases; enable tracing or reduce switched light coverage"
            ));
        }
        Ok(())
    }

    fn rectangle(&mut self, s: &mut [u8], w: usize, h: usize) -> Result<[usize; 2], String> {
        let xy = self.pack(w, h)?;
        for (k, v) in [self.page, xy[0], xy[1], w, h].into_iter().enumerate() {
            put(s, 44 + 4 * k, v as u32);
        }
        Ok(xy)
    }

    fn project_patch(
        &mut self,
        s: &mut [u8],
        vertices: &mut [u8],
        options: crate::slv::BspOptions,
        spacing: f64,
    ) -> Result<(), String> {
        let mesh = Mesh::lightmap(s, vertices, options.format, options.legacy_bugs, spacing)?;
        let width = word(s, 128) as usize;
        let rows = &mesh.rows;
        let xy = self.rectangle(s, mesh.columns.len(), rows.len())?;
        for (i, v) in vertices.as_chunks_mut::<44>().0.iter_mut().enumerate() {
            let [u, t] = control_uv(&mesh.columns, rows, xy, i % width, i / width)
                .ok_or("lost patch control during subdivision")?;
            put(v, 20, u);
            put(v, 24, t);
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
        spacing: f64,
    ) -> Result<(), String> {
        let n = plane.normal;
        let (major, axes) = projection_axes(n);
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        let primary = span(s, vertices)?;
        for v in vertices[primary.clone()].as_chunks::<44>().0 {
            let p = vector(v, 0);
            for i in 0..3 {
                lo[i] = lo[i].min((p[i] / spacing).floor() * spacing);
                hi[i] = hi[i].max((p[i] / spacing).ceil() * spacing);
            }
        }
        let extent = axes.map(|i| (hi[i] - lo[i]) / spacing + 1.);
        let [w, h] = extent.map(|e| (e as usize).clamp(1, SIZE));
        let xy = self.rectangle(s, w, h)?;
        lo[major] -= plane.signed(lo) / n[major];
        let mut basis = [lo, BLACK, BLACK];
        for (i, axis) in axes.into_iter().enumerate() {
            // 00431b60 stores the reciprocal scale before projecting UVs.
            let mut inv = (1. / spacing) as f32;
            if extent[i] > SIZE as f64 {
                inv = (f64::from(inv) * SIZE as f64 / extent[i]) as f32;
            }
            let step = f64::from(inv.recip());
            basis[i + 1][axis] = step;
            basis[i + 1][major] = -step * n[axis] / n[major];
            for v in vertices[primary.clone()].as_chunks_mut::<44>().0 {
                let uv = ((vector(v, 0)[axis] - lo[axis]) * f64::from(inv) + xy[i] as f64 + 0.5)
                    / SIZE as f64;
                put(v, 20 + 4 * i, (uv as f32).to_bits());
            }
        }
        // A complete fan has one triangle per perimeter edge and its
        // extra vertex last. Average the projected UVs, not the positions.
        let count = primary.len() / 44;
        if count >= 4 && word(s, 24) as usize == (count - 1) * 3 {
            let (corners, center) = vertices[primary].split_at_mut((count - 1) * 44);
            let [u, v] = crate::slv::fan_average(corners, 20);
            put(center, 20, u.to_bits());
            put(center, 24, v.to_bits());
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
}

impl Atlas {
    pub fn render(
        &mut self,
        scene: &Scene<'_>,
        surfaces: &mut [u8],
        vertices: &[u8],
        options: LightOptions,
        first_surface: usize,
    ) -> Result<(), String> {
        // Workers only read surface records. Defer updating their style
        // spans so no worker needs to hold a lock or copy the surface table.
        let inputs = surfaces.as_chunks::<136>().0;
        let mut spans = Vec::new();
        let mut style_layout = Layout::new();
        // Include previously baked rectangles in the runtime atlas budget
        // before appending any new ones on a legacy volume relight.
        for (index, rect) in self.styles.as_chunks::<24>().0.iter().enumerate() {
            let [x, y, w, h, offset] = [4, 8, 12, 16, 20].map(|i| word(rect, i) as usize);
            style_layout.pack_style(index, w, h)?;
            if x > SIZE - w || y > SIZE - h || offset.saturating_add(w * h * 3) > self.data.len() {
                return Err(format!("invalid stored light style rectangle {index}"));
            }
        }
        let compute = |index: usize| {
            let s = &inputs[index];
            if index < first_surface || word(s, 44) == u32::MAX {
                return Ok(BakedSurface::default());
            }
            scene
                .tracer(Some(index))
                .bake_surface(index, s, vertices, options, self.steps[index])
        };
        let mut publish = |index: usize, result: BakedSurface| {
            if !result.mask.is_empty() {
                for _ in 0..result.styles {
                    print!("{}", result.mask);
                }
            }
            let page = word(&inputs[index], 44) as usize;
            let first = self.styles.len() / 24;
            for Rect {
                style,
                x,
                y,
                w,
                h,
                pixels,
            } in result.rects
            {
                if style == 0 {
                    for (j, row) in pixels.chunks_exact(w * 3).enumerate() {
                        let start = page * PAGE + ((y + j) * SIZE + x) * 3;
                        self.pages[start..start + row.len()].copy_from_slice(row);
                    }
                    continue;
                }
                style_layout.pack_style(self.styles.len() / 24, w, h)?;
                if self.data.len() + pixels.len() > 32 << 20 {
                    return Err("light style lump exceeds runtime limit".into());
                }
                for v in [style, x, y, w, h, self.data.len()] {
                    self.styles.extend((v as i32).to_le_bytes());
                }
                self.data.extend(pixels);
            }
            let count = self.styles.len() / 24 - first;
            if count > 0 {
                spans.push((index, first, count));
            }
            Ok(())
        };
        let styles = scene.sources.styles.len().max(1);
        // Large rectangles take much longer than small ones. Let workers
        // claim the next surface independently when all RGB results fit
        // within 8 MiB. Count every style at its uncropped dimensions.
        let budget = (8 << 20) / styles;
        if !options.dump
            && options.workers != crate::Workers::default()
            && inputs
                .iter()
                .try_fold(budget, |left, s| {
                    if word(s, 44) == u32::MAX {
                        Some(left)
                    } else {
                        left.checked_sub(
                            3 * word(s, 56) as usize * word(s, 60) as usize + size_of::<Rect>(),
                        )
                    }
                })
                .is_some()
        {
            let results = options.workers.table(inputs.len(), compute)?;
            for (index, rects) in results.into_iter().enumerate() {
                publish(index, rects?)?;
            }
        } else {
            options
                .workers
                .ordered(inputs.len(), 3 / styles, compute, publish)?;
        }
        for (index, first, count) in spans {
            let s = &mut surfaces[index * 136..][..136];
            put(s, 112, count as u32);
            put(s, 116, first as u32);
        }
        Ok(())
    }
}

#[derive(Default)]
struct BakedSurface {
    rects: Vec<Rect>,
    mask: String,
    styles: usize,
}

struct Rect {
    style: usize,
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    pixels: Vec<u8>,
}

#[test]
fn switched_light_limits_include_fragmentation_and_record_count() {
    let mut layout = Layout::new();
    // Each rectangle uses barely a quarter page, yet no two fit together.
    for i in 0..256 {
        layout.pack_style(i, 65, 65).unwrap();
    }
    assert_eq!(layout.page, 255);
    layout.pack_style(256, 63, 65).unwrap();
    assert!(
        layout
            .pack_style(257, 65, 65)
            .unwrap_err()
            .contains("256 style atlases")
    );
    let mut layout = Layout::new();
    layout.pack_style(65_535, 1, 1).unwrap();
    assert!(
        layout
            .pack_style(65_536, 1, 1)
            .unwrap_err()
            .contains("65536")
    );
}

impl Tracer<'_> {
    fn bake_surface(
        &mut self,
        index: usize,
        s: &[u8],
        vertices: &[u8],
        options: LightOptions,
        spacing: f64,
    ) -> Result<BakedSurface, String> {
        let extra = options.sampling != Sampling::Normal;
        let [x, y, w, h] = [48, 52, 56, 60].map(|i| word(s, i) as usize);
        let scene = self.scene;
        let translation = scene.origins[index];
        let positions = if word(s, 8) == 2 {
            let controls = &vertices[span(s, vertices)?];
            let mesh = Mesh::lightmap(s, controls, scene.format, options.legacy_bugs, spacing)?;
            let fits = |mesh: &Mesh| (w, h) == (mesh.columns.len(), mesh.rows.len());
            let mesh = Some(mesh).filter(fits).or_else(|| {
                if scene.format != Format::V51 {
                    return None;
                }
                scene.recover_patch_grid(s, controls, spacing).map(|g| g.0)
            });
            let samples = if let Some(mesh) = mesh {
                mesh.samples(extra)
            } else if scene.format == Format::V51 {
                // Wine validates volume meshes even with -tracelight.
                let kind = if options.volume.is_some() {
                    "Mesh"
                } else {
                    "Patch"
                };
                return Err(format!(
                    "surface {index}: {kind} lightmap miscount ({w}x{h} archived)"
                ));
            } else {
                super::patch::archived_samples(s, controls, extra)?
            };
            samples
                .into_iter()
                .map(|(p, n)| {
                    // 0043b9c0 loads BakeVertex floats, then stores the
                    // offset sample before calling BuildOrthonormalBasis.
                    let n = n.map(|x| f64::from(x as f32));
                    let origin = add(p, n).map(|x| f64::from(x as f32));
                    // BuildOrthonormalBasis, 0044f600.
                    let seed = [n[2], -n[0], n[1]];
                    let u = normalized(sub(seed, scale(n, dot(seed, n))));
                    let v = cross(u, n);
                    self.sample(add(origin, translation), u, v, n, spacing)
                })
                .collect()
        } else {
            self.samples(s, translation, w, h, extra, spacing)
        };
        let bounds = (word(s, 8) != 2 && positions.len() >= 16).then(|| {
            let mut lo = [f64::INFINITY; 3];
            let mut hi = [f64::NEG_INFINITY; 3];
            for (p, _) in positions.iter().flatten() {
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            }
            (lo, hi, vector(s, 100))
        });
        let mut rects = Vec::new();
        for (&style, lights) in &scene.sources.styles {
            // 0043b9c0 checks the style list before evaluating sunlight or
            // ambient. Grid samples are independent of this early exit.
            if options.legacy_bugs && lights.is_empty() {
                continue;
            }
            let candidates: Vec<_> = lights
                .iter()
                .filter(|light| {
                    bounds.is_none_or(|(lo, hi, n)| light.reaches(lo, hi, n, scene.format))
                })
                .collect();
            let mut colors = Vec::with_capacity(positions.len());
            for &p in &positions {
                let mut color = BLACK;
                if let Some((p, n)) = p {
                    if style == 0 || scene.format == Format::V50 {
                        color = scene.sources.ambient;
                    }
                    // 0043aee0 / 0043efe0 store RGB after each emitter.
                    self.contributions(p, Some(n), style, candidates.iter().copied(), |_, c| {
                        color = stored(add(color, c))
                    });
                }
                colors.push(color);
            }
            filter(
                &mut colors,
                &positions,
                w,
                h,
                options.sampling,
                scene.format,
            );
            if style == 0 {
                let mut pixels = Vec::with_capacity(w * h * 3);
                for j in 0..h {
                    for i in 0..w {
                        let rgb =
                            if options.border && (i == 0 || j == 0 || i + 1 == w || j + 1 == h) {
                                [255, 0, 0]
                            } else {
                                lightmap_rgb(colors[j * w + i], options.x87)
                            };
                        pixels.extend(rgb);
                    }
                }
                rects.push(Rect {
                    style,
                    x,
                    y,
                    w,
                    h,
                    pixels,
                });
            } else if let Some(rect) = Self::style_rect(
                s,
                style,
                &colors[..w * h],
                options.x87,
                options.styles_min.unwrap_or(match scene.format {
                    Format::V50 => 0,
                    Format::V51 => 5,
                }) as f32,
            ) {
                rects.push(rect);
            }
        }
        let mut result = BakedSurface {
            rects,
            ..Default::default()
        };
        if options.dump && scene.format == Format::V51 {
            // 004400cd prints one mask per populated style, even if the
            // style rectangle is later cropped away. Publish in map order.
            result.styles = scene
                .sources
                .styles
                .values()
                .filter(|v| !v.is_empty())
                .count();
            result.mask.push('\n');
            for row in positions.chunks_exact(if extra { 2 * w } else { w }) {
                result
                    .mask
                    .extend(row.iter().map(|p| if p.is_none() { '1' } else { '0' }));
                result.mask.push('\n');
            }
        }
        Ok(result)
    }

    fn style_rect(
        s: &[u8],
        style: usize,
        colors: &[Point],
        extended: bool,
        minimum: f32,
    ) -> Option<Rect> {
        let [x, y, w, h] = [48, 52, 56, 60].map(|i| word(s, i) as usize);
        let (mut left, mut top, mut right, mut bottom) = (w, h, 0, 0);
        for (i, &c) in colors.iter().enumerate() {
            // 0043fb10 tests the strongest channel, retaining all pixels
            // inside the resulting rectangle even below the threshold.
            if peak(c) as f32 > minimum {
                left = left.min(i % w);
                top = top.min(i / w);
                right = right.max(i % w + 1);
                bottom = bottom.max(i / w + 1);
            }
        }
        if right == 0 {
            return None;
        }
        let mut pixels = Vec::with_capacity(3 * (right - left) * (bottom - top));
        for j in top..bottom {
            for c in &colors[j * w + left..j * w + right] {
                pixels.extend(lightmap_rgb(*c, extended));
            }
        }
        Some(Rect {
            style,
            x: x + left,
            y: y + top,
            w: right - left,
            h: bottom - top,
            pixels,
        })
    }
}

impl Tracer<'_> {
    fn sample(
        &mut self,
        p: Point,
        u: Point,
        v: Point,
        n: Point,
        spacing: f64,
    ) -> Option<(Point, Point)> {
        // Same tables (00463f00 / 004823b8), opposite basis order:
        // v50 multiplies the first offset by V, v51 by U.
        let (u, v) = if self.format == Format::V50 {
            (v, u)
        } else {
            (u, v)
        };
        let offsets = [
            (0, 0),
            (-1, -1),
            (0, -1),
            (1, -1),
            (-1, 0),
            (1, 0),
            (-1, 1),
            (0, 1),
            (1, 1),
        ];
        // v51 0043ffd1 multiplies by a fixed 1/16 (0047d348),
        // independent of the requested spacing and material LMRes.
        let step = if self.format == Format::V51 {
            1. / 16.
        } else {
            f64::from((1. / spacing) as f32)
        };
        offsets
            .into_iter()
            .map(|(a, b)| {
                stored(add(
                    p,
                    add(scale(u, a as f64 * step), scale(v, b as f64 * step)),
                ))
            })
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
        spacing: f64,
    ) -> Vec<Option<(Point, Point)>> {
        let [origin, mut u, mut v, n] = [64, 76, 88, 100].map(|i| vector(s, i));
        let mut base = origin;
        let factor = if wide {
            base = supersample_origin(base, u, v);
            u = scale(u, 0.5);
            v = scale(v, 0.5);
            2
        } else {
            1
        };
        let mut samples = Vec::with_capacity(w * h * factor * factor);
        for y in 0..h * factor {
            for x in 0..w * factor {
                let delta = add(scale(u, x as f64), scale(v, y as f64));
                let p = stored(add(stored(add(add(delta, base), n)), translation));
                samples.push(self.sample(p, u, v, n, spacing));
            }
        }
        samples
    }
}

// 0043bc2e / 0043fde0 keep X in an x87 register while spilling Y and Z
// between the two quarter-step offsets. A single store shifts sloped
// receivers by one float step before any sample is traced.
fn supersample_origin(origin: Point, u: Point, v: Point) -> Point {
    let [x, y, z] = sub(origin, scale(u, 0.25));
    stored(sub(
        [x, f64::from(y as f32), f64::from(z as f32)],
        scale(v, 0.25),
    ))
}

#[test]
fn supersampling_spills_only_the_last_two_coordinates() {
    // PONR surface 2172's Y projection, repeated on all three axes.
    let base = supersample_origin(
        [2319.998046875; 3],
        [-1.3333407640457153; 3],
        [1.122826099395752; 3],
    );
    assert_eq!(base, [2320.05078125, 2320.050537109375, 2320.050537109375]);
}

// 0043b9c0: only originally open samples can fill a hole. Wide filtering
// averages full 2x2 blocks at the center and available cardinal neighbors.
fn filter(
    colors: &mut [Point],
    positions: &[Option<(Point, Point)>],
    w: usize,
    h: usize,
    sampling: Sampling,
    format: Format,
) {
    let (nx, ny) = if sampling != Sampling::Normal {
        (2 * w, 2 * h)
    } else {
        (w, h)
    };
    for (i, p) in positions.iter().enumerate() {
        if p.is_some() {
            continue;
        }
        let (x, y) = (i % nx, i / nx);
        let mut sum = BLACK;
        let mut count = 0;
        // v50 admits black padding in its 256-wide scratch buffer.
        // v51 0043fb10 uses strict bounds on both axes instead.
        for row in y.saturating_sub(1)..=(y + 1).min(255) {
            for col in x.saturating_sub(1)..=(x + 1).min(255) {
                if row == ny || col == nx {
                    count += usize::from(format == Format::V50);
                    continue;
                }
                let j = row * nx + col;
                if positions[j].is_some() {
                    sum = add(sum, colors[j]);
                    count += 1;
                }
            }
        }
        if count != 0 {
            // 0043c039 / 00440212 use the live reciprocal for red, then
            // reload its float copy for green and blue.
            let weight = 1. / count as f64;
            let rounded = f64::from(weight as f32);
            colors[i] = stored([sum[0] * weight, sum[1] * rounded, sum[2] * rounded]);
        }
    }
    if sampling == Sampling::Normal {
        return;
    }
    if sampling == Sampling::Extra {
        // Each 2x2 block is read once. Write packed rows directly: the
        // destination never overtakes the next unread input block.
        for y in 0..h {
            for x in 0..w {
                let i = 2 * (y * nx + x);
                let top = add(colors[i], colors[i + 1]);
                let sum = add(add(top, colors[i + nx]), colors[i + nx + 1]);
                colors[y * w + x] = stored(scale(sum, 0.25));
            }
        }
        return;
    }
    // The original writes into the top-left quarter of a column-major buffer.
    // Subsequent taps can therefore read already filtered samples.
    for x in 0..w {
        for y in 0..h {
            let mut sum = BLACK;
            let mut count = 0;
            for (dx, dy) in [(0, 0), (0, -1), (0, 1), (-1, 0), (1, 0)] {
                let a = x.wrapping_add_signed(dx);
                let b = y.wrapping_add_signed(dy);
                if a >= w || b >= h {
                    continue;
                }
                let i = 2 * (b * nx + a);
                for j in [i, i + 1, i + nx, i + nx + 1] {
                    sum = add(sum, colors[j]);
                }
                count += 4;
            }
            colors[y * nx + x] = scale(sum, 1. / count as f64).map(|c| f64::from(c as f32));
        }
    }
    for y in 1..h {
        colors.copy_within(y * nx..y * nx + w, y * w);
    }
}
