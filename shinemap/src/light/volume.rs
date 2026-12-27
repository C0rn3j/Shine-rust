//! v51 volume pass. Cast point, spot, area and bounce beams through BSP
//! portals. Incompatible grids use visibility rays.
use super::*;
pub(super) mod cast;

impl Scene<'_> {
    // 0045c400 accepts unindexed patches. Add them after grid, vertex
    // and forced trace sampling, which use the ordinary LIGHT facet set.
    pub(super) fn volume_patches(
        &mut self,
        surfaces: &[u8],
        vertices: &[u8],
        textures: &[u8],
        materials: &Materials,
        world_count: usize,
    ) -> Result<(), String> {
        let before = self.facets.len();
        for (index, s) in surfaces.as_chunks::<136>().0.iter().enumerate() {
            let tex = textures
                .as_chunks::<TEX_SIZE>()
                .0
                .get(word(s, 0) as usize)
                .ok_or("invalid volume texture")?;
            let (style, emit_back, value) = materials.emission_options(tex);
            // 00464970 dispatches a flare material to its kind-4 point
            // only. Keep the parent facet for occlusion and filtering,
            // but don't cast another area light from its reverse side.
            let flags = if materials.flare(tex).is_some() {
                0
            } else {
                word(tex, 32)
            };
            let emission = Emission {
                style,
                emit_back,
                flags,
                value,
                color: materials.emission(tex),
            };
            self.volume_emissions.push(emission);
            if index >= world_count || word(s, 8) != 2 || word(s, 24) != 0 {
                continue;
            }
            let filter = materials.texture_filter(tex);
            let mesh =
                patch::Mesh::shadow(s, &vertices[atlas::span(s, vertices)?], filter.is_some())?;
            self.patch_facets(index, mesh, emission, filter, self.origins[index])?;
        }
        if self.facets.len() != before {
            for links in &mut self.leaf_facets {
                FacetLink::group(links, &self.facets);
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Default)]
struct Texel {
    order: usize,
    position: Point,
    ray_start: Point,
    normal: Point,
    area: f64,
    color: Point,
}

// 0046be70 spills only X and Y of the second edge and cross product.
// The fan sum stays in a register until the caller stores the winding area.
fn triangle_cross(a: Point, b: Point, c: Point) -> Point {
    let xy = |[x, y, z]: Point| [f64::from(x as f32), f64::from(y as f32), z];
    xy(cross(sub(b, a), xy(sub(c, a))))
}

fn triangle_area(a: Point, b: Point, c: Point) -> f64 {
    length(triangle_cross(a, b, c)) * 0.5
}

fn winding_area(poly: &[Point]) -> f64 {
    use crate::extended::Wide;
    let fan = poly.windows(2).skip(1);
    let sum = fan
        .clone()
        .map(|p| triangle_area(poly[0], p[0], p[1]))
        .sum::<f64>();
    // At a float midpoint the residual of FSQRT (0046bf06) can decide
    // which way the final area rounds. Keep the common path inexpensive.
    if sum.to_bits() & 0x1fff_ffff != 0x1000_0000 {
        return f64::from(sum as f32);
    }
    fan.fold(Wide(0., 0.), |total, p| {
        let [x, y, z] = triangle_cross(poly[0], p[0], p[1]);
        let squared = Wide(z, 0.).mul(z).add(Wide(y * y, 0.)).add(Wide(x * x, 0.));
        total.add(squared.sqrt().mul(0.5))
    })
    .stored()
}

#[test]
fn winding_area_preserves_the_square_root_residual() {
    // halls patch 17 at (10,46), clipped by the beam from (948,-1582.9,536).
    let poly = [
        [941.75, -1319.0625, 508.2475280761719],
        [941.75, -1319.0625, 496.3404235839844],
        [934.0302734375, -1315.845947265625, 496.3404235839844],
        [934.0302734375, -1315.845947265625, 508.06060791015625],
    ];
    assert_eq!(winding_area(&poly), 98.7979507446289);
}

// 0045cf40 clips a planar footprint to the face and then (unless
// -nostitching) to open leaves. Accumulate triangle moments so that a
// partial footprint near a wall can still receive and emit light.
impl Texel {
    fn include(&mut self, polygon: &[Point]) {
        if polygon.len() < 3 {
            return;
        }
        let a = polygon[0];
        let mut total = 0.;
        for pair in polygon[1..].windows(2) {
            let (b, c) = (pair[0], pair[1]);
            let area = triangle_area(a, b, c);
            total += area;
            self.ray_start = add(self.ray_start, scale(add(add(a, b), c), area / 3.));
        }
        // 0045cdd1 adds the fan sum before spilling the leaf accumulator.
        self.area = f64::from((self.area + total) as f32);
    }

    fn merge_coverage(&mut self, part: &Self) {
        self.area = f64::from((self.area + part.area) as f32);
        self.ray_start = add(self.ray_start, part.ray_start);
    }

    fn finish(&mut self, position: Point, normal: Point) {
        // Interior beam samples use the grid position even if the whole
        // footprint was discarded by the coverage pass.
        self.position = stored(position);
        if self.area > 0. {
            self.normal = normal;
            self.ray_start = stored(add(scale(self.ray_start, self.area.recip()), normal));
        }
    }
}

// 0045ca60 / 0045cc10: retain the pieces outside each solid brush.
// If the remainder is wholly outside or coplanar at any side, the
// original winding did not intersect the interior of this brush.
fn chop_brush(
    polygon: Vec<Point>,
    brush: &crate::brush::Brush,
    planes: &crate::brush::PlaneTable,
    out: &mut Vec<Vec<Point>>,
) -> Result<(), String> {
    let start = out.len();
    let mut inside = polygon.clone();
    let mut scratch = Vec::new();
    let eps = f64::from(0.1f32);
    for side in &brush.sides {
        let p = planes.stored_plane(side.plane_index as usize);
        let distance = |q| cast::winding_distance(p, q);
        if inside.iter().all(|&q| distance(q) >= -eps) {
            out.truncate(start);
            out.push(polygon);
            return Ok(());
        }
        if inside.iter().any(|&q| distance(q) > eps) {
            let mut outside = inside.clone();
            cast::chop(&mut outside, &mut scratch, p, eps);
            cast::chop(&mut inside, &mut scratch, cast::reverse(p), eps);
            if inside.len() > 128 || outside.len() > 128 {
                return Err("clipped face exceeds 128 points".into());
            }
            out.push(outside);
        }
    }
    Ok(())
}

// Coverage (0045d18f), direct samples (00460078), beam corners
// (00460c90) and bounce origins (00463aec) all spill the U step
// before adding V. Compute half-step corners independently of centers.
fn atlas_point(base: Point, [u, v]: [Point; 2], x: f64, y: f64) -> Point {
    stored(add(stored(add(base, scale(u, x))), scale(v, y)))
}

fn footprints(
    scene: &Scene<'_>,
    surface: &[u8],
    vertices: &[u8],
    spacing: f64,
    legacy: bool,
    volume: VolumeOptions,
) -> Result<Vec<Texel>, String> {
    let [w, h] = [56, 60].map(|i| word(surface, i) as usize);
    let mut result = vec![Texel::default(); w * h];
    let vertices = &vertices[atlas::span(surface, vertices)?];
    let measure = |texel: &mut Texel, polygon: Vec<Point>, normal| -> Result<(), String> {
        // 0045cc10, 0045ce10 and 0045cf40 keep separate float sums
        // for brush fragments, open leaves and indexed facets.
        let mut facet = Texel::default();
        if volume.no_stitching {
            facet.include(&polygon);
        } else {
            let area = cast::volume_area(scene.world, polygon, Some(normal), |id, part| {
                let Node::Leaf(leaf) = &scene.world.nodes[id] else {
                    unreachable!()
                };
                let mut pieces = vec![part];
                for &index in &leaf.brushes {
                    let Some(&contents) = scene.world.contents.get(index) else {
                        continue;
                    };
                    if contents & 0x100380b9 != 1 {
                        continue;
                    }
                    let mut next = Vec::new();
                    for piece in pieces {
                        chop_brush(
                            piece,
                            &scene.world.brushes[index],
                            &scene.world.planes,
                            &mut next,
                        )?;
                        if next.len() > 64 {
                            return Err("too many volume texel fragments".into());
                        }
                    }
                    pieces = next;
                    if pieces.is_empty() {
                        break;
                    }
                }
                let mut coverage = Texel::default();
                for piece in pieces {
                    coverage.include(&piece);
                }
                facet.ray_start = add(facet.ray_start, coverage.ray_start);
                Ok(coverage.area as f32)
            })?;
            facet.area = f64::from(area);
        }
        texel.merge_coverage(&facet);
        Ok(())
    };
    if word(surface, 8) == 2 {
        let mesh = patch::Mesh::lightmap(surface, vertices, scene.format, legacy, spacing)?;
        let points = if (mesh.columns.len(), mesh.rows.len()) == (w, h) {
            mesh.samples(false)
        } else if let Some((other, _, _)) =
            atlas::alternate_patch_grid(surface, vertices, legacy, spacing)
        {
            other.samples(false)
        } else {
            return Err(format!(
                "Mesh lightmap miscount: archived {w}x{h}, rebuilt {}x{}",
                mesh.columns.len(),
                mesh.rows.len()
            ));
        };
        // The last row/column bound the adjacent quads even though
        // they do not have receiver areas of their own.
        for (t, &(p, _)) in result.iter_mut().zip(&points) {
            t.position = p;
        }
        for y in 0..h - 1 {
            for x in 0..w - 1 {
                let i = y * w + x;
                let quad = [i, i + w, i + w + 1, i + 1].map(|j| points[j].0);
                measure(&mut result[i], quad.to_vec(), points[i].1)?;
                result[i].finish(points[i].0, points[i].1);
            }
        }
    } else {
        let [base, u, v, normal] = [64, 76, 88, 100].map(|i| vector(surface, i));
        // 0045cf40 sums clipped areas for each indexed facet separately.
        let mut facets = Vec::new();
        Facet::indexed(
            FacetMode::Volume,
            Facet::indices(surface, scene.indices)?,
            vertices.as_chunks::<44>().0,
            |plane, points| {
                let polygon: Vec<_> = points.iter().map(|p| vector(p, 0)).collect();
                facets.push(Facet::with_edges::<true>(plane, &polygon, 0));
                Ok(())
            },
        )?;
        // 00463990 offsets planar bounce origins along the first facet.
        let normal = facets.first().map_or(normal, |f| f.plane.normal);
        let mut scratch = Vec::new();
        for (i, texel) in result.iter_mut().enumerate() {
            let x = (i % w) as f64;
            let y = (i / w) as f64;
            let point = |s, t| atlas_point(base, [u, v], s, t);
            let cell = [
                point(x - 0.5, y - 0.5),
                point(x + 0.5, y - 0.5),
                point(x + 0.5, y + 0.5),
                point(x - 0.5, y + 0.5),
            ];
            for facet in &facets {
                let mut part = cell.to_vec();
                for &edge in &facet.edges {
                    cast::chop(&mut part, &mut scratch, cast::reverse(edge), 0.);
                    if part.len() < 3 {
                        break;
                    }
                }
                if part.len() >= 3 {
                    measure(texel, part, facet.plane.normal)?;
                }
            }
            texel.finish(point(x, y), normal);
        }
    }
    Ok(result)
}

// 00463990 emits a peak-normalized point light for each covered pixel.
// 00463b12 reads 5.0f from 0047d568. 00463c37 multiplies RGB length
// and point scale by 0.05 (double at 0047d200) before dividing by area.
struct Bounce {
    order: usize,
    origin: Point,
    color: Point,
    power: f64,
}

impl Bounce {
    fn new(t: &Texel, scale_factor: f64) -> Option<Self> {
        let max = peak(t.color);
        if t.area <= 0. || max <= 0. {
            return None;
        }
        let power = extended::bounce_power(scale_factor, length(t.color) as f32, t.area);
        // Inverse-square attenuation clamps distance to at least 16
        // and drops contributions <= 1 (0045f3d0).
        (power > 256.).then(|| Self {
            order: t.order,
            origin: stored(add(t.position, scale(t.normal, 5.))),
            color: stored(scale(t.color, f64::from((max as f32).recip()))),
            power,
        })
    }

    fn strength(&self, receiver: &Texel) -> f64 {
        // 0045f3d0 stores the coordinate differences and caps the cosine
        // at one before comparing the rounded strength against one.
        let delta = stored(sub(self.origin, receiver.position));
        let distance = length(delta);
        if distance == 0. {
            return 0.;
        }
        let cosine = dot(stored(scale(delta, distance.recip())), receiver.normal) as f32;
        let d = f64::from(distance as f32).max(16.);
        f64::from((self.power / (d * d) * f64::from(cosine.min(1.))) as f32)
    }

    fn illuminate(&self, receiver: &Texel, tracer: &mut Tracer<'_>) -> Point {
        // 00463c5d restores the emitting pixel from the snapshot after
        // each flood. Only subsequent emitters survive that write. Use
        // single-worker order even when evaluating receivers in parallel.
        if self.order <= receiver.order {
            return BLACK;
        }
        let strength = self.strength(receiver);
        if strength <= 1.
            || (!tracer.no_trace
                && tracer
                    .trace::<false, false>(receiver.ray_start, self.origin)
                    .is_some())
        {
            return BLACK;
        }
        from_fn(|k| {
            self.color[k]
                * strength
                * if tracer.no_trace {
                    1.
                } else {
                    f64::from(tracer.transmission[k])
                }
        })
    }
}

// Bound groups of point lights so distant surfaces do not require a
// quadratic scan of the baked world on every pass.
struct LightTree<'a> {
    lo: Point,
    hi: Point,
    lights: &'a [Bounce],
    children: Option<Box<[LightTree<'a>; 2]>>,
}

impl<'a> LightTree<'a> {
    fn build(lights: &'a [Bounce]) -> Self {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for light in lights.iter() {
            // Both the delta components and distance round to f32 before
            // attenuation, so a point just beyond sqrt(power) can survive.
            let radius = light.power.sqrt() * (1. + f64::from(f32::EPSILON) * 2.);
            for k in 0..3 {
                lo[k] = lo[k].min(light.origin[k] - radius);
                hi[k] = hi[k].max(light.origin[k] + radius);
            }
        }
        if lights.len() <= 16 {
            return Self {
                lo,
                hi,
                lights,
                children: None,
            };
        }
        // Keep the original accumulation order: every addition spills
        // RGB to floats. Adjacent columns are already spatially local.
        let (left, right) = lights.split_at(lights.len() / 2);
        Self {
            lo,
            hi,
            lights: &[],
            children: Some(Box::new([Self::build(left), Self::build(right)])),
        }
    }

    fn accumulate(&self, receiver: &Texel, tracer: &mut Tracer<'_>, mut rgb: Point) -> Point {
        if (0..3).any(|k| receiver.position[k] < self.lo[k] || receiver.position[k] > self.hi[k]) {
            return rgb;
        }
        if let Some(children) = &self.children {
            for child in children.iter() {
                rgb = child.accumulate(receiver, tracer, rgb);
            }
        } else {
            for light in self.lights {
                let c = light.illuminate(receiver, tracer);
                if c != BLACK {
                    rgb = stored(add(rgb, c));
                }
            }
        }
        rgb
    }
}

// 0045dfa0 fills internal gaps from the opposite endpoints first.
// A one-pixel gap gets the left color on the second write. Propagate
// remaining borders before adding ambient.
fn fill_margins(texels: &mut [Texel], width: usize, spacing: u32) {
    // 0045dfa0 builds its valid-texel mask after radiosity, using the
    // global sample size even on surfaces with a local LMRes override.
    // Keep the original area for the separate 0.01 seam test.
    let mut valid: Vec<_> = texels
        .iter()
        .map(|t| t.area > f64::from(spacing) * 0.1)
        .collect();
    let height = texels.len() / width;
    let axes = [(height, width, width, 1), (width, height, 1, width)];
    for (lines, count, pitch, stride) in axes {
        for line in 0..lines {
            let at = |i: usize| line * pitch + i * stride;
            let mut last: Option<usize> = None;
            for i in 0..count {
                if valid[at(i)] {
                    if let Some(start) = last
                        && i > start + 1
                    {
                        for j in 0..(i - start).div_ceil(2) {
                            texels[at(start + 1 + j)].color = texels[at(i)].color;
                            texels[at(i - 1 - j)].color = texels[at(start)].color;
                            valid[at(start + 1 + j)] = true;
                            valid[at(i - 1 - j)] = true;
                        }
                    }
                    last = Some(i);
                }
            }
        }
    }
    // Extend each row before filling empty rows from the columns.
    for (lines, count, pitch, stride) in axes {
        for line in 0..lines {
            let mut color = None;
            for i in (0..count).chain((0..count).rev()) {
                let index = line * pitch + i * stride;
                let t = &mut texels[index];
                if valid[index] {
                    color = Some(t.color);
                } else if let Some(rgb) = color {
                    t.color = rgb;
                    valid[index] = true;
                }
            }
        }
    }
}

impl atlas::Atlas {
    pub(super) fn render_volume(
        &mut self,
        scene: &Scene<'_>,
        surfaces: &[u8],
        vertices: &[u8],
        options: LightOptions,
        volume: VolumeOptions,
        world_count: usize,
    ) -> Result<(), String> {
        let all_surfaces = surfaces.as_chunks::<136>().0;
        let surfaces = all_surfaces
            .get(..world_count)
            .ok_or("invalid world surface count")?;
        let mut remaining = self.pages.len() / 3;
        for s in surfaces {
            if word(s, 44) != u32::MAX {
                remaining = remaining
                    .checked_sub(word(s, 56) as usize * word(s, 60) as usize)
                    .ok_or("volume lightmaps exceed atlas capacity")?;
            }
        }
        // Portal traversal restricts each beam to the facets in the
        // cells it enters.
        // 00466100 links volume surfaces independently of the switches
        // controlling classic ray tests (-notrace and -nosurf).
        let geometry = cast::Geometry::new(
            scene,
            surfaces,
            vertices,
            &self.steps,
            options,
            volume.no_backface_culling,
        )?;
        let mut maps = Vec::with_capacity(world_count);
        options.workers.ordered(
            world_count,
            1,
            |i| {
                let s = &surfaces[i];
                if word(s, 44) == u32::MAX {
                    return Ok(Vec::new());
                }
                let mut texels = footprints(
                    scene,
                    s,
                    vertices,
                    self.steps[i],
                    options.legacy_bugs,
                    volume,
                )?;
                let mut tracer = scene.tracer(Some(i));
                tracer.volume = Some(volume);
                let width = word(s, 56) as usize;
                for (j, t) in texels.iter_mut().enumerate().filter(|(_, t)| t.area > 0.) {
                    // 00463990 scans columns, then rows within a column.
                    t.order = (i * 128 + j % width) * 128 + j / width;
                    if geometry.is_some() {
                        continue;
                    }
                    tracer.volume_ray_start = Some(t.ray_start);
                    for (&style, lights) in &scene.sources.styles {
                        tracer.contributions(
                            t.position,
                            Some(t.normal),
                            style,
                            lights.iter(),
                            |_, color| {
                                t.color = stored(add(t.color, color));
                            },
                        );
                    }
                }
                Ok(texels)
            },
            |_, texels| {
                maps.push(texels);
                Ok(())
            },
        )?;

        // Keep the large direct casts serial.
        if let Some(geometry) = &geometry {
            geometry.paint_emitters(
                &mut maps,
                scene,
                volume,
                options.area_scale,
                all_surfaces,
                vertices,
            )?;
            geometry.paint_sun(&mut maps, scene, volume)?;
        }

        // 00463ce0 snapshots the accumulated light and doubles the
        // denominator each pass. Finish all emitters before updating RGB.
        let mut gain = f64::from(options.point_power_scale());
        for _ in 0..volume.radiosity {
            let mut lights: Vec<_> = maps
                .iter()
                .flatten()
                .filter_map(|t| Bounce::new(t, gain))
                .collect();
            if lights.is_empty() {
                break;
            }
            lights.sort_unstable_by_key(|light| light.order);
            if let Some(geometry) = &geometry {
                // Secondary beams depend only on the snapshot and geometry.
                // Apply their filters and color additions in emitter order.
                options.workers.ordered(
                    lights.len(),
                    1,
                    |i| {
                        let light = &lights[i];
                        geometry.cast(scene.world, light.origin, light.power, Default::default())
                    },
                    |i, cast| {
                        let light = &lights[i];
                        cast.paint(&mut maps, scene, volume, light.color, light.order);
                        Ok(())
                    },
                )?;
                gain *= 0.5;
                continue;
            }
            let tree = LightTree::build(&lights);
            let next = options.workers.table(world_count, |i| {
                let mut tracer = scene.tracer(Some(i));
                tracer.volume = Some(volume);
                maps[i]
                    .iter()
                    .map(|t| {
                        if t.area <= 0. {
                            return BLACK;
                        }
                        tree.accumulate(t, &mut tracer, t.color)
                    })
                    .collect::<Vec<_>>()
            })?;
            for (t, color) in maps.iter_mut().flatten().zip(next.into_iter().flatten()) {
                t.color = color;
            }
            gain *= 0.5;
        }
        for (s, texels) in surfaces.iter().zip(&mut maps) {
            if texels.is_empty() {
                continue;
            }
            fill_margins(
                texels,
                word(s, 56) as usize,
                options.sample_size.or(options.lm_resolution).unwrap_or(16),
            );
        }
        if let Some(geometry) = &geometry {
            geometry.stitch(&mut maps);
        }
        #[cfg(all(test, not(debug_assertions)))]
        tests::capture_atlas(&maps);
        for (s, texels) in surfaces.iter().zip(maps) {
            if texels.is_empty() {
                continue;
            }
            let [page, x, y, w] = [44, 48, 52, 56].map(|i| word(s, i) as usize);
            for (i, t) in texels.iter().enumerate() {
                let dst = ((page * 128 + y + i / w) * 128 + x + i % w) * 3;
                let rgb = atlas::lightmap_rgb(add(t.color, scene.sources.ambient), options.x87);
                self.pages[dst..dst + 3].copy_from_slice(&rgb);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
