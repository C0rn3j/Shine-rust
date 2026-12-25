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

struct Scene<'a> {
    world: &'a World,
    sources: Sources,
    no_trace: bool,
    detail: Vec<Facet>,
    leaf_facets: Vec<Vec<usize>>,
    patch_links: usize,
    origins: Vec<Point>,
}

// Each worker has a private traversal stack and patch exclusion. The scene
// is immutable once the emitters and patch facets have been collected.
struct Tracer<'a> {
    scene: &'a Scene<'a>,
    pending: Vec<(usize, Point, Point)>,
    excluded: Option<usize>,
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
    patch: Option<usize>,
}

impl Facet {
    fn new(plane: Plane, points: &[Point], patch: Option<usize>) -> Self {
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
            patch,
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
            if flags & 0x80 != 0 {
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

    fn tracer(&self, excluded: Option<usize>) -> Tracer<'_> {
        Tracer {
            scene: self,
            pending: Vec::new(),
            excluded,
        }
    }
}

impl Tracer<'_> {
    // 004399d0, 00439a90. A point on a split belongs to both sides.
    // A ray in the tolerance band goes to the front child first.
    fn trace(&mut self, start: Point, end: Point, point: bool) -> Option<Point> {
        self.pending.clear();
        self.pending.push((0, start, end));
        while let Some((id, a, b)) = self.pending.pop() {
            match &self.scene.world.nodes[id] {
                Node::Leaf(leaf) => {
                    if leaf.cluster.is_none() {
                        return Some(a);
                    }
                    if !point && !self.leaf_facets[id].is_empty() {
                        let hit = self.leaf_facets[id]
                            .iter()
                            .filter(|&&i| {
                                self.excluded.is_none() || self.detail[i].patch != self.excluded
                            })
                            .filter_map(|&i| self.detail[i].hit(start, end))
                            .filter(|&(_, p)| dot(sub(p, a), sub(p, b)) <= 0.)
                            .min_by(|a, b| a.0.total_cmp(&b.0));
                        if let Some((_, p)) = hit {
                            return Some(p);
                        }
                    }
                }
                Node::Split {
                    plane,
                    children: [front, back],
                } => {
                    let plane = self.world.planes.planes()[*plane as usize];
                    let da = plane.signed(a);
                    if point {
                        if da <= 0. {
                            self.pending.push((*back, a, b));
                        }
                        if da >= 0. {
                            self.pending.push((*front, a, b));
                        }
                        continue;
                    }
                    let db = plane.signed(b);
                    if da >= -0.1 && db >= -0.1 {
                        self.pending.push((*front, a, b));
                    } else if da < 0.1 && db < 0.1 {
                        self.pending.push((*back, a, b));
                    } else {
                        let mid = add(a, scale(sub(b, a), da / (da - db)));
                        let (near, far) = if da < 0. {
                            (back, front)
                        } else {
                            (front, back)
                        };
                        self.pending.push((*far, mid, b));
                        self.pending.push((*near, a, mid));
                    }
                }
            }
        }
        None
    }

    fn open(&mut self, p: Point) -> bool {
        self.trace(p, p, true).is_none()
    }

    // Grid lights always trace (0043c700); -notrace affects planar samples.
    fn contributions(
        &mut self,
        p: Point,
        normal: Option<Point>,
        style: usize,
        mut emit: impl FnMut(Point, Point),
    ) {
        let mut count = 0;
        for i in (0..self.sources.styles[&style].len()).rev() {
            let light = &self.sources.styles[&style][i];
            let Some((dir, color)) = light.evaluate(p, normal) else {
                continue;
            };
            if (normal.is_none() || !self.no_trace) && self.trace(p, light.origin, false).is_some()
            {
                continue;
            }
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
            emit(dir, scale(self.sources.sun, cosine));
        }
    }
}

pub(crate) fn layout(
    world: &World,
    entries: &mut [(&str, Vec<u8>)],
    materials: &Materials,
    resolution: Option<u8>,
) -> Result<(), String> {
    let (mut textures, mut surfaces, mut vertices, mut models) = (None, None, None, None);
    for (name, data) in entries {
        match *name {
            "STexInfo" => textures = Some(data),
            "SSurfaces" => surfaces = Some(data),
            "SVertexes" => vertices = Some(data),
            "SModels" => models = Some(data),
            _ => (),
        }
    }
    atlas::Layout::layout(
        world,
        models.ok_or("missing SModels")?,
        textures.ok_or("missing STexInfo")?,
        surfaces.ok_or("missing SSurfaces")?,
        vertices.ok_or("missing SVertexes")?,
        materials,
        resolution,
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
    /// Skip lightmap styles without local sources, as in 0043b9c0.
    pub legacy_bugs: bool,
    pub workers: crate::Workers,
    pub sampling: Sampling,
    pub no_trace: bool,
    pub border: bool,
    pub point_scale: f32,
    pub area_scale: f32,
    /// LIGHT sample offset spacing. BSP owns the stored atlas layout.
    pub lm_resolution: Option<u8>,
}

impl Default for LightOptions {
    fn default() -> Self {
        Self {
            legacy_bugs: false,
            workers: Default::default(),
            sampling: Sampling::Normal,
            no_trace: false,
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

/// Bake planar faces and world patches from disk lumps. Headerless inputs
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
    let original = std::mem::replace(table, expanded);
    let result = bake_with_materials(
        entries,
        entities,
        level,
        (extra_wide, no_trace).into(),
        &Materials::default(),
    );
    entries.iter_mut().find(|e| e.0 == "STexInfo").unwrap().1 = original;
    result
}

pub(crate) fn bake_with_materials(
    entries: &mut Vec<(&'static str, Vec<u8>)>,
    entities: &[Entity<'_>],
    level: &RebuiltWorld,
    options: LightOptions,
    materials: &Materials,
) -> Result<(), String> {
    let lump = |name, stride| {
        entries
            .iter()
            .find(|e| e.0 == name)
            .map(|e| &e.1)
            .filter(|data| !data.is_empty() && data.len() % stride == 0)
            .ok_or_else(|| format!("missing or malformed {name} for lighting"))
    };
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
        world: &level.world,
        sources: Sources::new(entities, &level.world, options, materials)?,
        no_trace: options.no_trace,
        detail: Vec::new(),
        leaf_facets: vec![Vec::new(); level.world.nodes.len()],
        patch_links: 0,
        origins,
    };
    scene.index_detail(level, &entities[0])?;
    let mut atlas = atlas::Atlas::allocate(
        &mut scene,
        textures,
        &mut surfaces,
        &mut vertices,
        materials,
        options.lm_resolution,
    )?;
    let grid = scene.grid(model, options.workers)?;
    atlas.render(&scene, &mut surfaces, &vertices, options)?;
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
