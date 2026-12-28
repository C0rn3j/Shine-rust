//! World model and BSP record emission for geometry and collision exports.
use super::{AssetPaths, archive, draw::Draw, model_bindings, serialize_for};
use crate::{
    bsp::{Bounds, Node, World, portals::Flood, visible::RebuiltWorld},
    map::Entity,
};
use std::path::Path;

mod terrain;

pub(super) fn words(bytes: &mut Vec<u8>, values: impl IntoIterator<Item = i32>) {
    for v in values {
        bytes.extend(v.to_le_bytes());
    }
}

fn write_bounds(bytes: &mut Vec<u8>, bounds: Bounds) -> Result<(), String> {
    for v in bounds.min.into_iter().chain(bounds.max) {
        if !v.is_finite() {
            return Err("BSP cell has no portal bounds".into());
        }
        bytes.extend((v as i32).to_le_bytes());
    }
    Ok(())
}

#[derive(Default)]
struct Collision {
    brushes: Vec<u8>,
    sides: Vec<u8>,
    nodes: Vec<u8>,
    leaves: Vec<u8>,
    refs: Vec<u8>,
    model: Vec<u8>,
}

impl Collision {
    fn write_brushes(
        &mut self,
        level: &RebuiltWorld,
        draw: &Draw,
        entity: &Entity<'_>,
    ) -> Result<(), String> {
        let world = &level.world;
        let mut bounds = Bounds::empty();
        // The source parser prepends each brush to the model's list.
        for (index, brush) in world.brushes.iter().enumerate().rev() {
            // BeginSlvModelRecord reads the same pre-bevel float bounds
            // for world and inline brushes. Keep the more precise closure
            // bounds for BSP construction.
            let (mins, maxs) = brush.model_bounds(&world.planes)?;
            bounds.include(mins);
            bounds.include(maxs);
            let first = self.sides.len() / 8;
            if first + brush.sides.len() > 65536 || brush.sides.len() > 255 {
                return Err(format!("brush {index}: collision side limit exceeded"));
            }
            words(
                &mut self.brushes,
                [
                    first as i32,
                    brush.sides.len() as i32,
                    world.contents[index],
                ],
            );
            for (i, side) in brush.sides.iter().enumerate() {
                // Negative texture references resolve to the engine fallback.
                let texture = draw.side_textures.get(index).map_or(-1, |s| s[i]);
                words(&mut self.sides, [i32::from(side.plane_index), texture]);
            }
        }
        // BeginSlvModelRecord includes patch controls after the brush list.
        for patch in entity.patches.iter().rev() {
            for p in &patch.points {
                bounds.include([p[0], p[1], p[2]].map(f64::from));
            }
        }
        for v in bounds.min.into_iter().chain(bounds.max) {
            self.model.extend((v as f32).to_le_bytes());
        }
        // Zero origin, head node 0, entire surface and brush spans.
        words(
            &mut self.model,
            [
                0,
                0,
                0,
                0,
                0,
                (draw.surfaces.len() / 136) as i32,
                0,
                world.brushes.len() as i32,
            ],
        );
        Ok(())
    }

    fn write_tree(
        &mut self,
        level: &RebuiltWorld,
        draw: &mut Draw,
        legacy: bool,
    ) -> Result<(), String> {
        let world = &level.world;
        if !matches!(world.nodes.first(), Some(Node::Split { .. })) {
            return Err("world requires a BSP root split".into());
        }
        // Reserve solid leaf zero. Preorder traversal maps arena indices to
        // separate signed disk references before any child links are written.
        self.leaves.resize(44, 0);
        words(&mut self.leaves, [1]);
        let mut order = Vec::new();
        let mut ids = vec![0; world.nodes.len()];
        let mut stack = vec![(0, 0)];
        let mut nodes = 0i32;
        let mut leaves = 1i32;
        while let Some((id, parent)) = stack.pop() {
            order.push((id, parent));
            match world.nodes[id] {
                Node::Split { children, .. } => {
                    ids[id] = nodes;
                    nodes += 1;
                    stack.extend([(children[1], id), (children[0], id)]);
                }
                Node::Leaf(_) => {
                    ids[id] = !leaves;
                    leaves += 1;
                }
            }
        }
        for (id, parent) in order {
            match &world.nodes[id] {
                Node::Split {
                    plane,
                    children: [a, b],
                } => {
                    if plane & 1 != 0 {
                        return Err("odd BSP split plane".into());
                    }
                    words(&mut self.nodes, [i32::from(*plane), ids[*a], ids[*b]]);
                    write_bounds(&mut self.nodes, level.bounds[id])?;
                }
                Node::Leaf(leaf) => {
                    words(
                        &mut self.leaves,
                        [
                            leaf.cluster.map_or(-1, |i| i as i32),
                            leaf.area.map_or(-1, |i| i as i32),
                        ],
                    );
                    let refs = draw.links.get(id).map_or(&[][..], Vec::as_slice);
                    let mut bounds = level.bounds[id];
                    if bounds.min == [f64::INFINITY; 3]
                        && bounds.max == [f64::NEG_INFINITY; 3]
                        && leaf.brushes.is_empty()
                        && refs
                            .iter()
                            .all(|&i| (i as usize) < draw.surfaces.len() / 136)
                        && !leaf.opaque
                        && leaf.cluster.is_some()
                        && !leaf.area_portal
                    {
                        // Tiny portals may all be discarded for a sliver of open
                        // space. terzon01 retains the original empty bounds
                        // in v51; v50 narrows them to signed shorts.
                        // A patch or polygon can still touch an otherwise
                        // empty cell (Cross). The original keeps both the
                        // surface references and the empty bounds.
                        bounds = if legacy && draw.format == super::Format::V51 {
                            Bounds {
                                min: [99999.; 3],
                                max: [-99999.; 3],
                            }
                        } else if legacy && draw.format == super::Format::V50 {
                            Bounds {
                                min: [-31073.; 3],
                                max: [31073.; 3],
                            }
                        } else {
                            level.bounds[parent]
                        };
                    }
                    write_bounds(&mut self.leaves, bounds)?;
                    let first = if leaf.opaque {
                        0
                    } else {
                        draw.leaf_faces.len() / 4
                    };
                    words(&mut self.leaves, [first as i32, refs.len() as i32]);
                    words(&mut draw.leaf_faces, refs.iter().rev().copied());
                    for n in [self.refs.len() / 4, leaf.brushes.len()] {
                        let field = i16::try_from(n)
                            .map_err(|_| "leaf brush span exceeds signed 16-bit range")?;
                        self.leaves.extend(field.to_le_bytes());
                    }
                    let mut contents = 0;
                    // Detail filtering prepends a second list to the structural
                    // brushes. Each list retains source order on disk.
                    let detail = leaf
                        .brushes
                        .partition_point(|&i| !crate::bsp::detail(world.contents[i]));
                    for &index in leaf.brushes[detail..].iter().chain(&leaf.brushes[..detail]) {
                        contents |= world.contents[index];
                        words(&mut self.refs, [(world.brushes.len() - 1 - index) as i32]);
                    }
                    words(&mut self.leaves, [contents]);
                }
            }
        }
        Ok(())
    }
}

#[test]
fn isolated_open_leaf_preserves_cluster_and_uses_finite_bounds() {
    use crate::bsp::{Leaf, World};
    let mut world = World::default();
    world.nodes = vec![
        Node::Split {
            plane: 0,
            children: [1, 2],
        },
        Node::Leaf(Leaf {
            cluster: Some(7),
            area: Some(3),
            ..Default::default()
        }),
        Node::Leaf(Leaf {
            opaque: true,
            ..Default::default()
        }),
    ];
    let parent = Bounds {
        min: [-32.; 3],
        max: [64.; 3],
    };
    let mut level = RebuiltWorld {
        world,
        bounds: vec![parent, Bounds::empty(), parent],
        faces: vec![],
        portals: vec![],
        clusters: 8,
        areas: 4,
        portal_areas: Default::default(),
    };
    use super::Format;
    for (format, legacy, lo, hi) in [
        (Format::V50, false, -32, 64),
        (Format::V51, false, -32, 64),
        (Format::V50, true, -31073, 31073),
        (Format::V51, true, 99999, -99999),
    ] {
        let mut out = Collision::default();
        let mut draw = Draw {
            format,
            ..Default::default()
        };
        out.write_tree(&level, &mut draw, legacy).unwrap();
        let mut expected = Vec::new();
        words(&mut expected, [7, 3, lo, lo, lo, hi, hi, hi, 0, 0, 0, 0]);
        assert_eq!(&out.leaves[48..96], expected);
        draw.links = vec![vec![], vec![0]];
        assert!(
            Collision::default()
                .write_tree(&level, &mut draw, legacy)
                .is_err()
        );
        draw.surfaces.resize(136, 0);
        let mut linked = Collision::default();
        linked.write_tree(&level, &mut draw, legacy).unwrap();
        assert_eq!(&linked.leaves[48..80], &expected[..32]);
        assert_eq!(&linked.leaves[84..88], &1i32.to_le_bytes());
        assert_eq!(draw.leaf_faces, 0i32.to_le_bytes());
    }
    level.bounds[2] = Bounds::empty();
    assert!(
        Collision::default()
            .write_tree(&level, &mut Draw::default(), true)
            .is_err()
    );
}

pub fn compile_collision(entities: &[Entity<'_>]) -> Result<Vec<u8>, String> {
    compile_collision_as(entities, super::Format::default())
}

pub fn compile_collision_as(
    entities: &[Entity<'_>],
    format: super::Format,
) -> Result<Vec<u8>, String> {
    compile(
        entities,
        false,
        AssetPaths::default(),
        Stages::default(),
        BspOptions {
            format,
            ..Default::default()
        },
        None,
        None,
    )
}

pub fn compile_bsp(entities: &[Entity<'_>], textures: Option<&Path>) -> Result<Vec<u8>, String> {
    compile_world(entities, textures, Stages::default())
}

#[derive(Default, Clone, Copy)]
pub struct Stages {
    pub vis: Option<crate::vis::VisOptions>,
    pub light: Option<crate::light::LightOptions>,
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct BspOptions {
    pub format: super::Format,
    pub legacy_bugs: bool,
    /// Recover uniform v50 brush contents despite translucent surface flags.
    pub keep_v50_contents: bool,
    pub no_fog: bool,
    pub no_water: bool,
    pub no_detail: bool,
    pub full_detail: bool,
    pub ignore_leak: bool,
    /// Require a sealed world even when reproducing legacy behavior.
    pub leak_test: bool,
    /// Maximum grid spacing for fogged planar faces; zero uses SES alone.
    pub fog_tess: u32,
    /// Planar lightmap spacing in world units. Defaults to 16.
    pub lm_resolution: Option<u32>,
    pub no_tjunctions: bool,
    /// Highlight terrain windings spanning more than two layers.
    pub show_seams: bool,
}

impl BspOptions {
    pub(super) fn validate_recovery(self) -> Result<(), String> {
        if self.keep_v50_contents && (self.format != super::Format::V50 || self.full_detail) {
            return Err("--keep-v50-contents requires v50 without -fulldetail".into());
        }
        Ok(())
    }

    pub(super) fn contents(self, faces: &[crate::map::Face<'_>]) -> i32 {
        let mask =
            crate::bsp::brush_contents(faces, self.full_detail, self.format == super::Format::V51);
        if !self.keep_v50_contents || self.full_detail {
            return mask;
        }
        let Some([stored, _, _]) = faces.first().and_then(|f| f.overrides) else {
            return mask;
        };
        // Summoning also has a structural solid with Trans on only
        // some sides. Keep the surface flags and restore the uniform
        // collision value only for the conversions seen in v50 maps.
        let converted = match stored {
            1 | 0x0800_0001 => 0x1800_0002,
            0x0800_0008 | 0x0800_0020 | 0x0800_0040 => stored | 0x1000_0000,
            _ => return mask,
        };
        if mask == converted
            && faces
                .iter()
                .all(|f| f.overrides.is_some_and(|v| v[0] == stored))
        {
            stored
        } else {
            mask
        }
    }

    pub(super) fn skips_brush(self, faces: &[crate::map::Face<'_>]) -> bool {
        let mask = self.contents(faces);
        (self.no_water && mask & 0x38 != 0) || (self.no_detail && mask & 0x0800_0000 != 0)
    }
}

pub fn compile_world(
    entities: &[Entity<'_>],
    textures: Option<&Path>,
    stages: Stages,
) -> Result<Vec<u8>, String> {
    compile_with_options(entities, textures, stages, BspOptions::default())
}

pub fn compile_with_options(
    entities: &[Entity<'_>],
    textures: Option<&Path>,
    stages: Stages,
    bsp: BspOptions,
) -> Result<Vec<u8>, String> {
    compile_with_vis_checkpoint(entities, textures, stages, bsp, None)
}

pub fn compile_with_vis_checkpoint(
    entities: &[Entity<'_>],
    textures: Option<&Path>,
    stages: Stages,
    bsp: BspOptions,
    checkpoint: Option<&Path>,
) -> Result<Vec<u8>, String> {
    compile_with_assets(entities, textures.into(), stages, bsp, checkpoint, None)
}

#[derive(Default)]
pub enum BspSidecar {
    #[default]
    None,
    Portals(String),
    Leak(String),
}

/// Capture the combined build's portal text or the initial flood's leak
/// trail. A leak trail is available even when -leaktest stops compilation.
pub fn compile_with_assets(
    entities: &[Entity<'_>],
    assets: AssetPaths<'_>,
    stages: Stages,
    bsp: BspOptions,
    checkpoint: Option<&Path>,
    sidecar: Option<&mut BspSidecar>,
) -> Result<Vec<u8>, String> {
    if checkpoint.is_some() && stages.vis.is_none() {
        return Err("VIS checkpoints require +vis".into());
    }
    compile(entities, true, assets, stages, bsp, checkpoint, sidecar)
}

pub(super) fn terrain_group(entity: &Entity<'_>) -> bool {
    entity.class_is(b"func_group") && super::mesh::field(entity, b"terrain") == b"1"
}

pub(super) fn remap_terrain(face: &mut crate::map::Face<'_>) -> bool {
    if face.overrides.unwrap_or_default()[1] & 0x80 != 0
        || face
            .material
            .windows(7)
            .any(|s| s.eq_ignore_ascii_case(b"terrain"))
    {
        return false;
    }
    face.material = b"common/terrain";
    true
}

// 00437cc0 remaps ordinary visible sides after all original texture records
// for the group have been interned. 00434ab0 starts the world's draw span
// after the temporary terrain cells. The resulting SLV has planar sides.
fn terrain_sides(
    entity: &mut Entity<'_>,
    brushes: &[crate::brush::Brush],
    draw: &mut Draw,
    unique: &mut std::collections::HashMap<Vec<u8>, i32>,
) -> Result<(), String> {
    // SetTerrainTextures walks the built brush, whose axial sides have
    // already been moved to -X,+X,-Y,+Y,-Z,+Z order.
    let faces = entity
        .brushes
        .iter_mut()
        .filter(|f| !crate::brush::is_origin(f));
    for (faces, brush) in faces.rev().zip(brushes.iter().rev()) {
        for i in brush.sides.iter().filter_map(|side| side.source) {
            let face = &mut faces[i];
            let fields = face.overrides.unwrap_or_default();
            if !remap_terrain(face) {
                continue;
            }
            let plane = crate::brush::Plane::from_points(face.points)?;
            draw.source_texture(
                unique,
                face,
                super::draw::projection(plane.normal, face.texture),
                fields,
            )?;
        }
    }
    Ok(())
}

struct Prepared<'a, 'map, T = RebuiltWorld> {
    original: std::borrow::Cow<'a, [Entity<'map>]>,
    resolved: std::borrow::Cow<'a, [Entity<'map>]>,
    text: Vec<u8>,
    level: T,
    materials: super::materials::Materials,
    draw: Draw,
}

/// v51 00402330/00432550: dump the world brush list in reverse insertion
/// order, using base plane windings including collision bevels.
pub fn debug_map(
    entities: &[Entity<'_>],
    textures: AssetPaths<'_>,
    bsp: BspOptions,
    expand: bool,
) -> Result<String, String> {
    use std::fmt::Write;
    if bsp.format != super::Format::V51 {
        return Err("debug brush maps require v51 BSP".into());
    }
    let mut world = prepare_initial(entities, true, textures, bsp)?.level;
    let mut text = String::from("{\n\"classname\" \"worldspawn\"\n");
    for brush in world.brushes.iter().rev() {
        text.push_str("{\n");
        for side in &brush.sides {
            let mut plane = world.planes.stored_plane(side.plane_index as usize);
            if expand {
                let mut distance = plane.distance as f32;
                for n in plane.normal {
                    distance += (n as f32).abs() * 16.;
                }
                plane.distance = distance.into();
                plane = world.planes.intern(plane)?.1;
            }
            for &[x, y, z] in &plane.seed_winding::<true>()?[..3] {
                write!(text, "( {} {} {} ) ", x as i32, y as i32, z as i32).unwrap();
            }
            text.push_str("notexture 0 0 0 1 1\n");
            if text.len() > super::FILE_LIMIT {
                return Err("debug map exceeds file limit".into());
            }
        }
        text.push_str("}\n");
    }
    text.push_str("}\n");
    Ok(text)
}

/// Use the same parse order, pivots, brush filters and plane table as +bsp.
pub fn build_portals(
    entities: &[Entity<'_>],
    textures: Option<&Path>,
    format: super::Format,
) -> Result<RebuiltWorld, String> {
    build_portals_with_options(
        entities,
        textures,
        BspOptions {
            format,
            ..Default::default()
        },
    )
}

/// Prepare the portal tree using the same BSP options as a combined build.
pub fn build_portals_with_options(
    entities: &[Entity<'_>],
    textures: Option<&Path>,
    bsp: BspOptions,
) -> Result<RebuiltWorld, String> {
    // Export needs the second tree, just like +bsp +vis. A legacy
    // BSP-only compile can keep a leaking first tree without a sidecar.
    let stages = Stages {
        vis: Some(Default::default()),
        light: None,
    };
    Ok(prepare(entities, true, textures.into(), stages, bsp, |_| {})?.level)
}

/// Stop after the same structural BSP and object flood used by +bsp.
pub fn check_leaks(
    entities: &[Entity<'_>],
    textures: Option<&Path>,
    format: super::Format,
) -> Result<(usize, Flood), String> {
    check_leaks_with_options(
        entities,
        textures,
        BspOptions {
            format,
            ..Default::default()
        },
    )
}

/// Apply BSP geometry options but always report the actual flood, even
/// when a legacy BSP-only build would continue after a leak.
pub fn check_leaks_with_options(
    entities: &[Entity<'_>],
    textures: Option<&Path>,
    bsp: BspOptions,
) -> Result<(usize, Flood), String> {
    let mut input = prepare_initial(entities, true, textures.into(), bsp)?;
    let portals = input.level.portals()?;
    Ok((portals.len(), input.level.flood(&portals, &input.resolved)?))
}

struct ParsedBrushes {
    planes: crate::brush::PlaneTable,
    prebuilt: Vec<crate::brush::Brush>,
    filtered_fog: std::collections::BTreeSet<u32>,
}

#[derive(Default)]
pub(super) struct TextureChanges {
    pub filtered_fog: std::collections::BTreeSet<u32>,
    pub patch_power: std::collections::BTreeSet<u32>,
}

pub(super) fn replay_textures(
    entities: &[Entity<'_>],
    assets: AssetPaths<'_>,
    bsp: BspOptions,
) -> Result<TextureChanges, String> {
    let parsed = parse_brushes(entities, true, assets, bsp, None)?;
    let mut changes = TextureChanges {
        filtered_fog: parsed.level.filtered_fog,
        ..Default::default()
    };
    let draw = parsed.draw;
    // Link expansion can renumber the texture IDs on disk. Replay with
    // just the explicit patch references, without building any geometry.
    let mut refs = Vec::new();
    for id in draw.patch_ids.iter().flatten() {
        words(&mut refs, [0, *id]);
    }
    if !refs.is_empty() {
        let mut entries = [("STexInfo", draw.textures), ("SBrushSides", refs)];
        let stride = if bsp.format == super::Format::V50 {
            entries[0].1 = super::Format::narrow(&entries[0].1)?;
            parsed
                .materials
                .link_textures(&mut entries, &draw.link_fields)?;
            76
        } else {
            super::TEX_SIZE
        };
        for r in entries[1].1.as_chunks::<8>().0 {
            let id = super::word(r, 4);
            if super::word(&entries[0].1, id as usize * stride + 36) == 200 {
                changes.patch_power.insert(id);
            }
        }
    }
    Ok(changes)
}

// The original -onlyobjs reloads MAP sides with the old texture table
// still populated. A pre-SES lookup can miss its own final record.
pub(super) fn append_object_textures(
    entities: &[Entity<'_>],
    assets: AssetPaths<'_>,
    bsp: BspOptions,
    disk: &[u8],
) -> Result<Vec<u8>, String> {
    let initial = bsp.format.expand(disk, false)?;
    if bsp.format == super::Format::V50
        && disk
            .as_chunks::<76>()
            .0
            .iter()
            .any(|r| super::word(r, 72) != u32::MAX)
    {
        return Err("texture replay does not support linked v50 textures".into());
    }
    let parsed = parse_brushes(entities, true, assets, bsp, Some(initial))?;
    if parsed.materials.has_links() {
        return Err("texture replay does not support linked v50 textures".into());
    }
    let table = parsed.draw.textures;
    let result = if bsp.format == super::Format::V50 {
        super::Format::narrow(&table)?
    } else {
        table
    };
    if !result.starts_with(disk) {
        return Err("texture replay would modify existing records; rebuild geometry".into());
    }
    Ok(result)
}

fn parse_brushes<'a, 'map>(
    entities: &'a [Entity<'map>],
    render: bool,
    assets: AssetPaths<'_>,
    bsp: BspOptions,
    existing: Option<Vec<u8>>,
) -> Result<Prepared<'a, 'map, ParsedBrushes>, String> {
    bsp.validate_recovery()?;
    let mut filtered_fog = std::collections::BTreeSet::new();
    let mut original = std::borrow::Cow::Borrowed(entities);
    let mut resolved = std::borrow::Cow::Borrowed(entities);
    let mut materials = super::materials::Materials::default();
    if assets.textures.is_some() || assets.effectors.is_some() {
        materials = super::materials::Materials::load(
            assets,
            entities,
            bsp.format,
            bsp.format == super::Format::V50,
            bsp.legacy_bugs,
        )?;
        materials.apply(resolved.to_mut(), bsp.legacy_bugs);
    }
    let mut planes = crate::brush::PlaneTable::for_version(bsp.format == super::Format::V51);
    let mut prebuilt = Vec::new();
    let replay = existing.is_some();
    let mut draw = Draw {
        textures: existing.unwrap_or_default(),
        format: bsp.format,
        legacy_bugs: bsp.legacy_bugs,
        ..Default::default()
    };
    {
        let skip = |faces: &[crate::map::Face<'_>]| bsp.skips_brush(faces);
        let curve = |faces: &[crate::map::Face<'_>]| crate::bsp::contents(faces) & 0x100 != 0;
        let remove = |faces: &[crate::map::Face<'_>]| skip(faces) || curve(faces);
        // Inline brush planes precede the world BSP's synthetic 1024-unit
        // splits, even without groups. v51 also parses discarded group_info.
        let preload = resolved.iter().skip(1).any(|e| {
            (render && !e.brushes.is_empty())
                || e.world_geometry()
                || (bsp.format == super::Format::V51 && e.group_info() && !e.patches.is_empty())
        });
        let patch_overrides = resolved.iter().zip(entities).any(|(entity, raw)| {
            entity.patches.iter().zip(&raw.patches).any(|(p, r)| {
                p.parameters[0] as i32 != materials.patch_flags(r.material, r.parameters[0] as i32)
                    || p.parameters[1] as i32 != r.parameters[1] as i32
            })
        });
        if replay
            || preload
            || patch_overrides
            || resolved.iter().flat_map(|e| &e.brushes).any(|b| remove(b))
        {
            // 0042f9b0 interns each side before 0042fda0 drops the brush.
            // Keep the raw and material-resolved lists aligned for pivots.
            let mut unique = draw.texture_lookup();
            let mut alpha_maps = terrain::AlphaMaps::default();
            for (index, (entity, raw)) in resolved
                .to_mut()
                .iter_mut()
                .zip(original.to_mut())
                .enumerate()
            {
                let mut patch_ids = Vec::new();
                let mut curve_ids = Vec::new();
                let mut curves = Vec::new();
                let mut ids = Vec::new();
                let mut inline = Vec::new();
                let first = prebuilt.len();
                for (i, faces) in entity.brushes.iter().enumerate() {
                    super::patch::register_through(
                        &mut draw,
                        &mut unique,
                        entity,
                        &mut patch_ids,
                        i,
                        Some((&raw.patches, &materials)),
                    )?;
                    let mut side_ids = Vec::with_capacity(faces.len());
                    for (face, source) in faces.iter().zip(&raw.brushes[i]) {
                        let (_, plane) = planes.intern_source(face.points)?;
                        side_ids.push(draw.source_texture(
                            &mut unique,
                            face,
                            super::draw::projection(plane.normal, face.texture),
                            materials.defaults_for(source),
                        )?);
                    }
                    if skip(faces) {
                        // -onlyobjs cannot recover these IDs from SBrushSides:
                        // the brush was discarded after mutating shared records.
                        for (source, id) in raw.brushes[i].iter().zip(side_ids) {
                            let [contents, flags, _] = materials.defaults_for(source);
                            if contents & 0x80 != 0 && flags & 0x200000 == 0 {
                                filtered_fog.insert(id as u32);
                            }
                        }
                        continue;
                    }
                    if !crate::brush::is_origin(faces) {
                        let brush = crate::brush::Brush::build_indexed(faces, &mut planes)?;
                        if curve(faces) {
                            let generated = super::curve::convert(
                                &brush,
                                faces,
                                &materials,
                                bsp.format,
                                bsp.legacy_bugs,
                            )?;
                            let mut patches = Vec::new();
                            for (side, patch) in generated {
                                let id = side_ids[side];
                                // 00427d70 applies the effector again on
                                // conversion. A fractional SurfLight now
                                // looks like a zero-power source light.
                                let start = id as usize * super::TEX_SIZE;
                                let record = &draw.textures[start..start + super::TEX_SIZE];
                                if super::word(record, 32) & 1 != 0 && super::word(record, 36) == 0
                                {
                                    let mut fields: [u8; 8] = record[32..40].try_into().unwrap();
                                    fields[4..].copy_from_slice(&200i32.to_le_bytes());
                                    draw.replace_fields(&mut unique, id, &fields);
                                }
                                curve_ids.push(id);
                                patches.push(patch);
                            }
                            curves.push((i, patches));
                        } else if index == 0 || entity.world_geometry() {
                            prebuilt.push(brush);
                        } else if render {
                            inline.push(brush);
                        }
                    }
                    if !curve(faces) {
                        ids.push(side_ids);
                    }
                }
                super::patch::register_through(
                    &mut draw,
                    &mut unique,
                    entity,
                    &mut patch_ids,
                    usize::MAX,
                    Some((&raw.patches, &materials)),
                )?;
                entity.patches = super::curve::merge(
                    std::mem::take(&mut entity.patches),
                    &entity.patch_brush_counts,
                    curves,
                );
                let mut resolved_brushes = entity.brushes.iter();
                raw.brushes
                    .retain(|_| !remove(resolved_brushes.next().unwrap()));
                entity.brushes.retain(|faces| !remove(faces));
                if index != 0 && render {
                    super::inline::preload_pivot(
                        index,
                        entity,
                        raw,
                        &materials,
                        &mut planes,
                        &mut draw,
                        &mut unique,
                        &mut inline,
                    )?;
                }
                if bsp.format == super::Format::V51 && terrain_group(entity) {
                    let mut seams = 0;
                    let mut has_winding = false;
                    alpha_maps.visit(
                        entity,
                        &prebuilt[first..],
                        assets.textures,
                        bsp,
                        |blend| {
                            has_winding = true;
                            seams += usize::from(blend.seam);
                        },
                    )?;
                    if bsp.show_seams && seams != 0 {
                        eprintln!(
                            "terrain group {index}: {seams} multi-layer seams (common/white)"
                        );
                    }
                    // AppendTerrainBrushSide (00437310) interns the XY
                    // projection plane even for temporary marker meshes.
                    if has_winding {
                        planes.intern(crate::brush::Plane {
                            normal: [0., 0., 1.],
                            distance: 0.,
                        })?;
                    }
                    terrain_sides(entity, &prebuilt[first..], &mut draw, &mut unique)?;
                    ids.iter_mut().for_each(Vec::clear);
                }
                // Match move_world_geometry and the v51 group removal below.
                // Reusing the IDs is essential when SES changed the stored
                // record so that the next identical raw side missed lookup.
                if index != 0 && entity.world_geometry() {
                    prebuilt[first..].reverse();
                    draw.source_ids[0].extend(ids.drain(..).rev());
                    draw.patch_ids[0].append(&mut patch_ids);
                    draw.curve_ids[0].append(&mut curve_ids);
                }
                if index == 0 || bsp.format != super::Format::V51 || !entity.editor_group() {
                    draw.source_ids.push(ids);
                    draw.patch_ids.push(patch_ids);
                    draw.curve_ids.push(curve_ids);
                    draw.inline_brushes.push(inline);
                }
            }
        }
    }
    let text = serialize_for(&resolved, bsp.format)?;
    if resolved.iter().skip(1).any(|e| e.world_geometry()) {
        crate::map::move_world_geometry(resolved.to_mut())?;
        crate::map::move_world_geometry(original.to_mut())?;
    }
    if bsp.format == super::Format::V51 && resolved.iter().skip(1).any(Entity::editor_group) {
        for list in [&mut resolved, &mut original] {
            list.to_mut()
                .extract_if(1.., |e| e.editor_group())
                .for_each(drop);
        }
    }
    Ok(Prepared {
        original,
        resolved,
        text,
        materials,
        draw,
        level: ParsedBrushes {
            planes,
            prebuilt,
            filtered_fog,
        },
    })
}

fn prepare_initial<'a, 'map>(
    entities: &'a [Entity<'map>],
    render: bool,
    assets: AssetPaths<'_>,
    bsp: BspOptions,
) -> Result<Prepared<'a, 'map, World>, String> {
    let Prepared {
        original,
        resolved,
        text,
        materials,
        draw,
        level: ParsedBrushes {
            planes, prebuilt, ..
        },
    } = parse_brushes(entities, render, assets, bsp, None)?;
    let entities = &resolved[..];
    let world = entities.first().ok_or("missing worldspawn")?;
    if world.properties.is_empty() {
        return Err("missing worldspawn properties".into());
    }
    if world.brushes.len() > 8192 {
        return Err("more than 8192 world brushes".into());
    }
    if !render && entities.iter().any(|e| !e.patches.is_empty()) {
        return Err("patches require a rendered model".into());
    }
    let level = World::build_with_planes(
        &world.brushes,
        planes,
        |faces| bsp.contents(faces),
        bsp.format == super::Format::V51,
        prebuilt,
    )?;
    Ok(Prepared {
        original,
        resolved,
        text,
        level,
        materials,
        draw,
    })
}

fn prepare<'a, 'map>(
    entities: &'a [Entity<'map>],
    render: bool,
    textures: AssetPaths<'_>,
    stages: Stages,
    bsp: BspOptions,
    observe: impl FnOnce(&Flood),
) -> Result<Prepared<'a, 'map>, String> {
    let Prepared {
        original,
        resolved,
        text,
        level,
        materials,
        draw,
    } = prepare_initial(entities, render, textures, bsp)?;
    let allow_initial_tree =
        bsp.legacy_bugs && !bsp.leak_test && !bsp.ignore_leak && stages.vis.is_none();
    let level = RebuiltWorld::from_initial(
        level,
        &resolved,
        bsp.ignore_leak,
        allow_initial_tree,
        bsp.format == super::Format::V51,
        observe,
    )?;
    if level.areas > 1024 {
        return Err("world exceeds runtime area matrix limit".into());
    }
    Ok(Prepared {
        original,
        resolved,
        text,
        level,
        materials,
        draw,
    })
}

// FilterDrawSurfacesIntoTree (0042c310) selects a tree-specific callback
// for these effect surfaces. Replace the generic point links before writing
// SLeafFaces, preserving surface order and sharing each generated tree.
fn link_trees(
    draw: &mut Draw,
    level: &RebuiltWorld,
    materials: &super::materials::Materials,
) -> Result<(), String> {
    use crate::spck::word;
    use std::collections::BTreeMap;
    let mut branches = BTreeMap::new();
    let mut budget = 128_000usize;
    let mut trees = Vec::new();
    for (index, surface) in draw.surfaces.as_chunks::<136>().0.iter().enumerate() {
        if word(surface, 8) != 4 {
            continue;
        }
        let texture = word(surface, 0) as usize;
        if let std::collections::btree_map::Entry::Vacant(entry) = branches.entry(texture) {
            let Some(tree) = materials.tree(&draw.textures[texture * super::TEX_SIZE..]) else {
                continue;
            };
            entry.insert(tree.positions(&mut budget)?);
        }
        let origin = [64, 68, 72].map(|i| f32::from_bits(word(surface, i)));
        trees.push((index as i32, texture, origin));
    }
    if trees.is_empty() {
        return Ok(());
    }
    let mut total = 0;
    for links in &mut draw.links {
        links.retain(|id| trees.binary_search_by_key(id, |t| t.0).is_err());
        total += links.len();
    }
    let mut remaining = 16_000_000usize;
    for (index, texture, origin) in trees {
        let vertices = &branches[&texture];
        remaining = remaining
            .checked_sub(vertices.len())
            .ok_or("procedural tree point budget exceeded")?;
        let points = vertices
            .iter()
            .map(|p| std::array::from_fn(|i| f64::from(origin[i] + p[i])));
        super::patch::link(level, &mut draw.links, index, points, &mut total)?;
    }
    for links in &mut draw.links {
        links.sort_unstable();
    }
    Ok(())
}

fn compile(
    entities: &[Entity<'_>],
    render: bool,
    textures: AssetPaths<'_>,
    stages: Stages,
    bsp: BspOptions,
    checkpoint: Option<&Path>,
    mut sidecar: Option<&mut BspSidecar>,
) -> Result<Vec<u8>, String> {
    let mut sealed = false;
    let Prepared {
        original,
        resolved,
        text,
        mut level,
        mut materials,
        mut draw,
    } = prepare(entities, render, textures, stages, bsp, |flood| {
        sealed = matches!(flood, Flood::Sealed { .. });
        if let Some(output) = sidecar.as_deref_mut() {
            *output = match flood {
                Flood::Leak { trail, .. } => {
                    BspSidecar::Leak(crate::bsp::portals::line_file(trail))
                }
                _ => BspSidecar::None,
            };
        }
    })?;
    // 00466100 loads SPRT1 even with -tracelight or -nostitching.
    // The legacy first-tree fallback never produces this file.
    if !sealed
        && bsp.format == super::Format::V51
        && stages.light.is_some_and(|o| o.volume.is_some())
    {
        return Err("LoadPortals: couldn't read .spt: BSP flood failed; volume lighting requires a sealed world with an open entity origin".into());
    }
    let entities = &resolved[..];
    let world = &entities[0];
    let mut out = Collision::default();
    if render {
        draw = draw.build(
            &level,
            entities,
            &original[0].brushes,
            &materials,
            textures,
            bsp,
        )?;
        if bsp.format == super::Format::V51 {
            link_trees(&mut draw, &level, &materials)?;
        }
        if stages.light.is_some() {
            materials.load_mesh_filters(textures, &draw)?;
        }
    }
    out.write_brushes(&level, &draw, world)?;
    out.write_tree(&level, &mut draw, bsp.legacy_bugs)?;
    let mut entries = vec![
        ("SHeader", bsp.format.header()),
        ("SPlanes", Vec::new()),
        ("SLeafs", out.leaves),
        ("SVertexes", draw.vertices),
        ("SIndexes", draw.indices),
        ("SNodes", out.nodes),
        ("STexInfo", draw.textures),
        ("SSurfaces", draw.surfaces),
        ("SBrushes", out.brushes),
        ("SBrushSides", out.sides),
        ("SLeafFaces", draw.leaf_faces),
        ("SLeafBrushes", out.refs),
        ("SModels", out.model),
        ("SObjects", text),
    ];
    if !draw.fog.is_empty() {
        entries.push(("SFog", draw.fog));
    }
    super::inline::append(
        &mut entries,
        entities,
        &original,
        &materials,
        render,
        &mut level.world.planes,
        bsp,
        &draw.source_ids,
        draw.patch_ids,
        draw.curve_ids,
        draw.inline_brushes,
        draw.scratch_edges,
    )?;
    let mut planes = level.world.planes.encode_planes();
    // ComputePlaneBasisVectors (0042c5c0 / 0042dc10) clears tiny normal
    // components in place when emitting a face. Its opposite plane stays
    // untouched unless a surface uses that direction as well.
    let surfaces = &entries.iter().find(|e| e.0 == "SSurfaces").unwrap().1;
    for face in surfaces.as_chunks::<136>().0 {
        if crate::spck::word(face, 8) == 1 {
            let index = crate::spck::word(face, 124) as usize;
            planes[index * 20..index * 20 + 12].copy_from_slice(&face[100..112]);
            // Classic shadow rays also traverse the emitted split planes.
            // Even a tiny unsnapped component changes grazing hits in Summoning.
            if stages.light.is_some() {
                let normal =
                    [100, 104, 108].map(|i| f64::from(f32::from_bits(crate::spck::word(face, i))));
                level.world.planes.set_light_normal(index, normal);
            }
        }
    }
    entries.iter_mut().find(|e| e.0 == "SPlanes").unwrap().1 = planes;
    let models = entries.iter().find(|e| e.0 == "SModels").unwrap().1.len() / 56;
    model_bindings(
        &entries.iter().find(|e| e.0 == "SObjects").unwrap().1,
        models,
        bsp.format,
    )?;
    if stages.vis.is_some() || (sealed && sidecar.is_some()) {
        let portals = match bsp.format {
            super::Format::V50 => level.portal_file()?,
            super::Format::V51 => level.sprt_file()?,
        };
        if let Some(options) = stages.vis {
            let data =
                crate::vis::compile_with_checkpoint(&portals, level.clusters, options, checkpoint)?;
            entries.push(("SVisibility", data));
        }
        if let Some(text) = sidecar {
            *text = BspSidecar::Portals(portals);
        }
    }
    if render {
        // v51 parses all stages before BSP reads the shared sample size.
        let mut layout = bsp;
        if let Some(size) = stages.light.and_then(|o| o.sample_size) {
            layout.lm_resolution = Some(size);
        }
        crate::light::layout(&mut entries, &materials, layout)?;
    }
    if let Some(mut options) = stages.light {
        options.legacy_bugs |= bsp.legacy_bugs;
        crate::light::bake_with_materials(
            &mut entries,
            entities,
            &level,
            options,
            &materials,
            bsp.format,
            false,
        )?;
    }
    if bsp.format == super::Format::V50 {
        let table = &mut entries.iter_mut().find(|e| e.0 == "STexInfo").unwrap().1;
        *table = super::Format::narrow(table)?;
        materials.link_textures(&mut entries, &draw.link_fields)?;
    }
    // Optional lumps are produced later than their slots in 0044c5c0.
    if bsp.legacy_bugs {
        entries.sort_by_key(|(name, _)| super::legacy_rank(name.as_bytes()));
    }
    let workers = stages
        .light
        .map(|o| o.workers)
        .or_else(|| stages.vis.map(|o| o.workers))
        .unwrap_or_default();
    archive(&entries, workers)
}
