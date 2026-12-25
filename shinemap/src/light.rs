//! SBSP world lighting. Positions and colors stay in floating point
//! until the final RGB packing (including the style crop test).
mod atlas;
mod grid;
mod patch;
mod sources;

use crate::{
    brush::{Plane, Point, cross, dot, sub},
    bsp::{Node, World, visible::RebuiltWorld},
    map::Entity,
    slv::{Format, TEX_SIZE, materials::Materials},
    spck::word,
};
use sources::Sources;
use std::array::from_fn;

const BLACK: Point = [0.; 3];
#[derive(Clone, Copy)]
struct Emission {
    flags: u32,
    value: i32,
    color: Point,
}
fn add(a: Point, b: Point) -> Point {
    from_fn(|i| a[i] + b[i])
}
fn scale(v: Point, k: f64) -> Point {
    v.map(|x| x * k)
}
fn stored(v: Point) -> Point {
    v.map(|c| f64::from(c as f32))
}
fn length(v: Point) -> f64 {
    dot(v, v).sqrt()
}
fn normalized(v: Point) -> Point {
    let d = length(v);
    if d == 0. { BLACK } else { v.map(|x| x / d) }
}
fn peak([r, g, b]: Point) -> f64 {
    r.max(g).max(b)
}
fn rgb(v: Point) -> [u8; 3] {
    let max = peak(v);
    if max > 255. {
        v.map(|x| (x / max * 255.) as u8)
    } else {
        v.map(|x| x as u8)
    }
}
fn vector(bytes: &[u8], offset: usize) -> Point {
    from_fn(|i| f32::from_bits(word(bytes, offset + 4 * i)) as f64)
}

// 0043c5ee: Wine's single-worker path rounds the quotient and product
// with 64 significand bits. For a peak red channel, the product can land
// one ulp below 255. Cancel the exponent and scale the quotient to [2^63,
// 2^64); 255 has an extended-precision half-ulp of 2^-57.
fn scaled_red(red: f64, max: f64, extended: bool) -> u8 {
    if !extended || red != max || !max.is_finite() {
        return (red * (255. / max)) as u8;
    }
    let m = u128::from(((max as f32).to_bits() & 0x7fffff) | 0x800000);
    let shift = if m > 255 << 16 { 80 } else { 79 };
    let target = 255u128 << shift;
    let product = ((target + m / 2) / m) * m;
    if product + (1 << (shift - 57)) < target {
        254
    } else {
        255
    }
}

// 00441150: keep the disk plane with its children so each ray can
// traverse the tree without loading brush geometry or leaf contents.
enum TraceNode {
    Leaf {
        solid: bool,
    },
    Split {
        plane: Plane,
        children: [usize; 2],
        axis: Option<usize>,
    },
}

impl TraceNode {
    fn build(world: &World) -> Vec<Self> {
        world
            .nodes
            .iter()
            .map(|node| match *node {
                Node::Leaf(ref leaf) => Self::Leaf {
                    solid: leaf.cluster.is_none(),
                },
                Node::Split { plane, children } => {
                    let plane = world.planes.stored_plane(plane as usize);
                    let axis = plane.normal.iter().position(|&n| n == 1.);
                    Self::Split {
                        plane,
                        children,
                        axis,
                    }
                }
            })
            .collect()
    }
}

struct Scene<'a> {
    format: Format,
    x87: bool,
    world: &'a World,
    trace_nodes: Vec<TraceNode>,
    sources: Sources,
    no_trace: bool,
    no_surface_trace: bool,
    detail: Vec<Facet>,
    leaf_facets: Vec<Vec<usize>>,
    facet_links: usize,
    origins: Vec<Point>,
}

// Each worker has a private traversal stack and surface exclusion. The scene
// is immutable once the emitters and shadow facets have been collected.
struct Tracer<'a> {
    scene: &'a Scene<'a>,
    pending: Vec<(usize, Point, Point)>,
    excluded: Option<usize>,
    transmission: [f32; 3],
}

impl<'a> std::ops::Deref for Tracer<'a> {
    type Target = Scene<'a>;
    fn deref(&self) -> &Self::Target {
        self.scene
    }
}

// Opaque detail brushes never split the BSP. Index their convex faces by
// open leaf, using the same front and edge tolerances as 0043a230.
struct Facet {
    plane: Plane,
    edges: Vec<Plane>,
    surface: Option<usize>,
    filter: Option<Box<SurfaceFilter>>,
}

struct SurfaceFilter {
    material: std::sync::Arc<crate::slv::materials::Filter>,
    axes: [[f64; 4]; 2],
}

impl SurfaceFilter {
    // 00438b40 fits a zero-bias projection to three stored UVs. Moving
    // the whole-repeat UV offset into the normal matters because the
    // trace samples 0.1 units in front of the plane. On a singular plane
    // through the origin retain the BSP's affine texture projection.
    fn planar(
        material: &std::sync::Arc<crate::slv::materials::Filter>,
        texture: &[u8],
        vertices: &[[u8; 44]],
        normalized: bool,
    ) -> Self {
        let a = vector(&vertices[0], 0);
        let b = vector(&vertices[1], 0);
        let mut axes =
            from_fn(|i| from_fn(|j| f64::from(f32::from_bits(word(texture, i * 16 + j * 4)))));
        for c in &vertices[2..] {
            let p = vector(c, 0);
            let uv = [&vertices[0], &vertices[1], c].map(|v| vector(v, 12));
            if let Some(projection) = Self::projection(material, [a, b, p], uv, normalized) {
                axes = projection;
                break;
            }
        }
        Self {
            material: material.clone(),
            axes,
        }
    }

    fn projection(
        material: &crate::slv::materials::Filter,
        [a, b, c]: [Point; 3],
        uv: [Point; 3],
        normalized: bool,
    ) -> Option<[[f64; 4]; 2]> {
        let rows = [cross(b, c), cross(c, a), cross(a, b)];
        let det = dot(a, rows[0]);
        if det.abs() < 1e-8 {
            return None;
        }
        Some(from_fn(|k| {
            let scale = if normalized {
                material.dimension(k)
            } else {
                1.
            };
            from_fn(|j| {
                if j == 3 {
                    0.
                } else {
                    f64::from((dot(uv.map(|v| v[k]), rows.map(|r| r[j])) * scale / det) as f32)
                }
            })
        }))
    }
}

impl Facet {
    fn new(plane: Plane, points: &[Point], surface: Option<usize>) -> Self {
        let edges = points
            .iter()
            .enumerate()
            .map(|(i, &a)| {
                let b = points[(i + 1) % points.len()];
                let normal = normalized(cross(plane.normal, sub(b, a)));
                Plane {
                    normal,
                    distance: dot(normal, a),
                }
            })
            .collect();
        Self {
            plane,
            edges,
            surface,
            filter: None,
        }
    }

    fn hit(&self, start: Point, end: Point) -> Option<(f64, Point)> {
        let a = self.plane.signed(start);
        let b = self.plane.signed(end);
        if a.abs() < 1. || b.abs() < 1. || a * b >= 0. {
            return None;
        }
        let t = (a - 0.1) / (a - b);
        let hit = add(start, scale(sub(end, start), t));
        self.edges
            .iter()
            .all(|edge| edge.signed(hit) <= 0.1)
            .then_some((t, hit))
    }
}

impl Scene<'_> {
    fn index_detail(
        &mut self,
        level: &RebuiltWorld,
        worldspawn: &Entity<'_>,
        materials: &Materials,
    ) -> Result<(), String> {
        for face in &level.faces {
            if self.world.contents[face.brush] & 0x1800_0000 != 0x0800_0000 {
                continue;
            }
            let side = &self.world.brushes[face.brush].sides[face.side];
            let Some(source) = side.source else { continue };
            let flags = worldspawn.brushes[face.brush][source]
                .overrides
                .unwrap_or_default()[1];
            if flags & 0x80 != 0
                || materials
                    .filter(worldspawn.brushes[face.brush][source].material)
                    .is_some()
            {
                continue;
            }
            let points = &face.points;
            let index = self.detail.len();
            self.detail.push(Facet::new(side.plane, points, None));
            self.world.visit_open(side, points, |id, _| {
                self.leaf_facets[id].push(index);
                Ok(())
            })?;
        }
        Ok(())
    }

    // Index the same serialized world polygons for combined and standalone
    // LIGHT, with the same stored UVs and polygon boundaries.
    fn index_filters(
        &mut self,
        materials: &Materials,
        textures: &[u8],
        surfaces: &[u8],
        vertices: &[u8],
        count: usize,
    ) -> Result<(), String> {
        let textures = textures.as_chunks::<TEX_SIZE>().0;
        let vertices = vertices.as_chunks::<44>().0;
        for s in surfaces.as_chunks::<136>().0.iter().take(count) {
            if word(s, 8) != 1 {
                continue;
            }
            let t = textures
                .get(word(s, 0) as usize)
                .ok_or("invalid lighting texture")?;
            let Some(material) = materials.texture_filter(t) else {
                continue;
            };
            let plane_index = word(s, 124);
            let plane = *self
                .world
                .planes
                .planes()
                .get(plane_index as usize)
                .ok_or("invalid filter plane")?;
            let side = crate::brush::Side {
                plane_index: plane_index as u16,
                plane,
                source: None,
                winding: Vec::new(),
            };
            let first = word(s, 12) as usize;
            let mut n = word(s, 16) as usize;
            if !(3..=257).contains(&n) {
                return Err("invalid filter polygon".into());
            }
            if word(s, 24) as usize == 3 * (n - 1) {
                n -= 1;
            }
            let polygon = vertices
                .get(first..)
                .and_then(|v| v.get(..n))
                .ok_or("invalid filter vertices")?;
            let points: Vec<_> = polygon.iter().map(|v| vector(v, 0)).collect();
            let mut facet = Facet::new(plane, &points, None);
            facet.filter = Some(Box::new(SurfaceFilter::planar(
                material,
                t,
                polygon,
                word(s, 120) != 0,
            )));
            let index = self.detail.len();
            self.detail.push(facet);
            self.world.visit_open(&side, &points, |id, _| {
                self.leaf_facets[id].push(index);
                Ok(())
            })?;
        }
        Ok(())
    }

    fn tracer(&self, excluded: Option<usize>) -> Tracer<'_> {
        Tracer {
            scene: self,
            pending: Vec::new(),
            excluded,
            transmission: [1.; 3],
        }
    }
}

impl Tracer<'_> {
    // 004399d0, 00439a90. A point on a split belongs to both sides.
    // A ray in the tolerance band goes to the front child first.
    fn trace(&mut self, start: Point, end: Point, point: bool) -> Option<Point> {
        self.transmission = [1.; 3];
        self.pending.clear();
        // Descend directly through single-child tests and the near side
        // of a split. Only deferred far segments need stack storage.
        let (mut id, mut a, mut b) = (0, start, end);
        loop {
            match &self.scene.trace_nodes[id] {
                TraceNode::Leaf { solid } => {
                    if *solid {
                        return Some(a);
                    }
                    if !point && !self.no_surface_trace && !self.leaf_facets[id].is_empty() {
                        let mut hit = None;
                        for &i in &self.scene.leaf_facets[id] {
                            let facet = &self.scene.detail[i];
                            if self.excluded.is_some() && self.excluded == facet.surface {
                                continue;
                            }
                            let Some((t, p)) = facet.hit(start, end) else {
                                continue;
                            };
                            if dot(sub(p, a), sub(p, b)) > 0. {
                                continue;
                            }
                            if let Some(filter) = &facet.filter {
                                let uv = filter.axes.map(|[x, y, z, w]| dot([x, y, z], p) + w);
                                let factor = filter.material.factor(uv);
                                self.transmission = from_fn(|k| self.transmission[k] * factor[k]);
                            } else if hit.is_none_or(|(old, _)| t < old) {
                                hit = Some((t, p));
                            }
                        }
                        if let Some((_, p)) = hit {
                            return Some(p);
                        }
                    }
                    (id, a, b) = self.pending.pop()?;
                }
                TraceNode::Split {
                    plane,
                    axis,
                    children: [front, back],
                } => {
                    let signed =
                        |p: Point| axis.map_or_else(|| plane.signed(p), |k| p[k] - plane.distance);
                    let da = signed(a);
                    if point {
                        if da == 0. {
                            self.pending.push((*back, a, b));
                        }
                        id = if da < 0. { *back } else { *front };
                        continue;
                    }
                    let db = signed(b);
                    if da >= -0.1 && db >= -0.1 {
                        id = *front;
                    } else if da < 0.1 && db < 0.1 {
                        id = *back;
                    } else {
                        // 00441b18 keeps the fraction live and stores all
                        // three coordinates before descending either child.
                        let mid = stored(add(a, scale(sub(b, a), da / (da - db))));
                        let (near, far) = if da < 0. {
                            (back, front)
                        } else {
                            (front, back)
                        };
                        self.pending.push((*far, mid, b));
                        id = *near;
                        b = mid;
                    }
                }
            }
        }
    }

    fn open(&mut self, p: Point) -> bool {
        self.trace(p, p, true).is_none()
    }

    // Grid lights always trace (0043c700); -notrace affects planar samples.
    fn contributions<'a>(
        &mut self,
        p: Point,
        normal: Option<Point>,
        style: usize,
        lights: impl DoubleEndedIterator<Item = &'a sources::Light>,
        mut emit: impl FnMut(Point, Point),
    ) {
        let mut count = 0;
        for light in lights.rev() {
            let Some((dir, color)) = light.evaluate(p, normal, self.format, || {
                (normal.is_none() || !self.no_trace) && self.trace(p, light.origin, false).is_some()
            }) else {
                continue;
            };
            // 0043c700 tests blockage only. Surface lighting (0043aee0)
            // also multiplies by the accumulated transmission.
            let color = if normal.is_some() && !self.no_trace {
                from_fn(|k| color[k] * f64::from(self.transmission[k]))
            } else {
                color
            };
            emit(dir, color);
            count += 1;
            if normal.is_none() && count == 1023 {
                break;
            }
        }
        let dir = self.sources.sun_dir;
        let cosine = normal.map_or(1., |n| dot(n, dir));
        if style == 0
            && cosine > 0.
            && self.sources.sun != BLACK
            && !self.sources.sky.is_empty()
            && let Some(hit) = self.trace(p, add(p, scale(dir, 8192.)), false)
            && self
                .sources
                .sky
                .iter()
                .any(|&(lo, hi)| (0..3).all(|k| hit[k] >= lo[k] - 1. && hit[k] <= hi[k] + 1.))
        {
            emit(
                dir,
                from_fn(|k| self.sources.sun[k] * cosine * f64::from(self.transmission[k])),
            );
        }
    }
}

pub(crate) fn layout(
    entries: &mut [(&str, Vec<u8>)],
    materials: &Materials,
    options: crate::slv::BspOptions,
) -> Result<(), String> {
    let (mut textures, mut surfaces, mut vertices, mut models) = (None, None, None, None);
    let mut planes = None;
    for (name, data) in entries {
        match *name {
            "SPlanes" => planes = Some(data),
            "STexInfo" => textures = Some(data),
            "SSurfaces" => surfaces = Some(data),
            "SVertexes" => vertices = Some(data),
            "SModels" => models = Some(data),
            _ => (),
        }
    }
    atlas::Layout::layout(
        planes.ok_or("missing SPlanes")?,
        models.ok_or("missing SModels")?,
        textures.ok_or("missing STexInfo")?,
        surfaces.ok_or("missing SSurfaces")?,
        vertices.ok_or("missing SVertexes")?,
        materials,
        options,
    )?;
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sampling {
    #[default]
    Normal,
    Extra,
    ExtraWide,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightOptions {
    /// Emulate extended precision when packing saturated red samples.
    pub x87: bool,
    /// Skip lightmap styles without local sources, as in 0043b9c0.
    pub legacy_bugs: bool,
    pub workers: crate::Workers,
    pub sampling: Sampling,
    pub no_trace: bool,
    pub no_surface_trace: bool,
    /// v51 CLI override for both BSP packing and LIGHT sampling.
    pub sample_size: Option<u32>,
    /// v51 switched-style crop threshold, applied before RGB packing.
    pub styles_min: Option<i32>,
    pub no_vertex: bool,
    pub no_grid: bool,
    pub no_flare_lights: bool,
    pub border: bool,
    pub point_scale: f32,
    pub area_scale: f32,
    /// LIGHT sample offset spacing. BSP owns the stored atlas layout.
    pub lm_resolution: Option<u32>,
}

impl Default for LightOptions {
    fn default() -> Self {
        Self {
            x87: false,
            legacy_bugs: false,
            workers: Default::default(),
            sampling: Sampling::Normal,
            no_trace: false,
            no_surface_trace: false,
            sample_size: None,
            styles_min: None,
            no_vertex: false,
            no_grid: false,
            no_flare_lights: false,
            border: false,
            point_scale: 1.,
            area_scale: 1.,
            lm_resolution: None,
        }
    }
}

impl From<(bool, bool)> for LightOptions {
    fn from((wide, no_trace): (bool, bool)) -> Self {
        Self {
            sampling: if wide {
                Sampling::ExtraWide
            } else {
                Sampling::Normal
            },
            no_trace,
            ..Default::default()
        }
    }
}

/// Bake planar faces, meshes and world patches from disk lumps. Headerless inputs
/// retain the original v50 convention.
pub fn bake(
    entries: &mut Vec<(&'static str, Vec<u8>)>,
    entities: &[Entity<'_>],
    level: &RebuiltWorld,
    extra_wide: bool,
    no_trace: bool,
) -> Result<(), String> {
    let format = entries
        .iter()
        .find(|e| e.0 == "SHeader")
        .map(|e| Format::parse(&e.1))
        .transpose()?
        .unwrap_or_default();
    let table = &mut entries
        .iter_mut()
        .find(|e| e.0 == "STexInfo")
        .ok_or("missing STexInfo")?
        .1;
    let expanded = format.expand(table, false)?;
    let mut original = std::mem::replace(table, expanded);
    let result = bake_with_materials(
        entries,
        entities,
        level,
        (extra_wide, no_trace).into(),
        &Materials::default(),
        format,
    );
    let table = &mut entries.iter_mut().find(|e| e.0 == "STexInfo").unwrap().1;
    if result.is_ok() {
        format.copy_baked_values(&mut original, table);
    }
    *table = original;
    result
}

pub(crate) fn bake_with_materials(
    entries: &mut Vec<(&'static str, Vec<u8>)>,
    entities: &[Entity<'_>],
    level: &RebuiltWorld,
    options: LightOptions,
    materials: &Materials,
    format: Format,
) -> Result<(), String> {
    let lump = |name, stride| {
        entries
            .iter()
            .find(|e| e.0 == name)
            .map(|e| &e.1)
            .filter(|data| !data.is_empty() && data.len() % stride == 0)
            .ok_or_else(|| format!("missing or malformed {name} for lighting"))
    };
    if format != Format::V51
        && (options.no_vertex
            || options.no_grid
            || options.no_flare_lights
            || options.sample_size.is_some()
            || options.styles_min.is_some())
    {
        return Err(
            "-novertex, -nogrid, -noflarelights, -samplesize and -stylesmin require v51 LIGHT"
                .into(),
        );
    }
    let model = lump("SModels", 56usize)?;
    let textures = lump("STexInfo", TEX_SIZE)?;
    let mut surfaces = lump("SSurfaces", 136)?.clone();
    let mut vertices = lump("SVertexes", 44)?.clone();
    // 00438a80: inline vertices and projection vectors are model-local.
    // The sample translation comes from the entity, not the disk model.
    let mut origins = vec![BLACK; surfaces.len() / 136];
    let mut inline = entities.iter().enumerate().skip(1).filter(|(_, e)| {
        !e.patches.is_empty() || e.brushes.iter().any(|b| !crate::brush::is_origin(b))
    });
    for m in model.as_chunks::<56>().0.iter().skip(1) {
        let (index, entity) = inline.next().ok_or("missing inline light origin")?;
        let origin = crate::objects::brush_origin(index, entity)?
            .map(|v| v.map(f64::from))
            .unwrap_or_else(|| sources::vec3(entity, b"origin"));
        let first = word(m, 40) as usize;
        let count = word(m, 44) as usize;
        origins
            .get_mut(first..)
            .and_then(|s| s.get_mut(..count))
            .ok_or("invalid inline surface span")?
            .fill(origin);
    }
    let mut scene = Scene {
        format,
        x87: options.x87,
        world: &level.world,
        trace_nodes: TraceNode::build(&level.world),
        sources: Sources::new(entities, &level.world, options, materials, format)?,
        no_trace: options.no_trace,
        no_surface_trace: options.no_surface_trace,
        detail: Vec::new(),
        leaf_facets: vec![Vec::new(); level.world.nodes.len()],
        facet_links: 0,
        origins,
    };
    scene.index_detail(level, &entities[0], materials)?;
    scene.index_filters(
        materials,
        textures,
        &surfaces,
        &vertices,
        word(model, 44) as usize,
    )?;
    if surfaces
        .as_chunks::<136>()
        .0
        .iter()
        .any(|s| word(s, 8) == 3)
    {
        scene.mesh_facets(
            textures,
            &surfaces,
            &vertices,
            lump("SIndexes", 4)?,
            materials,
        )?;
    }
    let mut atlas = atlas::Atlas::allocate(
        &mut scene,
        textures,
        &mut surfaces,
        &mut vertices,
        materials,
        options,
    )?;
    let previous_grid = entries
        .iter()
        .find(|e| e.0 == "SGridPoints")
        .map(|e| e.1.as_slice());
    let grid = scene.grid(model, options, previous_grid)?;
    atlas.render(&scene, &mut surfaces, &vertices, options)?;
    // v50 00437ebd stores the truncated length of the diffuse sky RGB
    // vector in each referenced sky texture before normalizing the hue.
    if format == Format::V50
        && let Some(value) = scene.sources.sky_value()
    {
        let table = &mut entries.iter_mut().find(|e| e.0 == "STexInfo").unwrap().1;
        for surface in surfaces.as_chunks::<136>().0 {
            if let Some(tex) = table
                .as_chunks_mut::<TEX_SIZE>()
                .0
                .get_mut(word(surface, 0) as usize)
                && word(tex, 32) & 4 != 0
            {
                tex[36..40].copy_from_slice(&value.to_le_bytes());
            }
        }
    }
    entries.retain(|e| {
        !matches!(
            e.0,
            "SLighting" | "SGridPoints" | "SLStyles" | "SLStyleData"
        )
    });
    for (name, data) in entries.iter_mut() {
        match *name {
            "SSurfaces" => *data = std::mem::take(&mut surfaces),
            "SVertexes" => *data = std::mem::take(&mut vertices),
            _ => {}
        }
    }
    entries.push(("SLighting", atlas.pages));
    if !grid.is_empty() {
        entries.push(("SGridPoints", grid));
    }
    if !atlas.styles.is_empty() {
        entries.push(("SLStyles", atlas.styles));
        entries.push(("SLStyleData", atlas.data));
    }
    Ok(())
}
