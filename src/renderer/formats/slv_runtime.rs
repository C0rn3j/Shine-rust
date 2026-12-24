//! Partial PE32 BSP record conversion, not an engine-publishable model.
//!
//! The caller supplies virtual addresses solely for testing the fixups.
//! Leaves do not yet have surface pointers; plane normal-table indices and
//! texture-info pointers are not recovered here. Do not pass these to Shine.

use super::slv::{CollisionData, SlvMetadata};
use super::slv_geometry::{Geometry, TextureInfo};

#[repr(C)]
#[derive(Clone, Debug, Default)]
pub struct Plane32 {
    pub normal: [f32; 3],
    pub distance: f32,
    pub axial_type: u8,
    pub sign_bits: u8,
    pub normal_table_index: u8,
    pub padding: u8,
}

#[repr(C)]
#[derive(Clone, Debug, Default)]
pub struct Node32 {
    pub kind: i32,
    pub visibility_stamp: i32,
    pub alternate_visibility_stamp: i32,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub parent: u32,
    pub plane: u32,
    pub children: [u32; 2],
    pub source_child_indices: [i32; 2],
}

#[repr(C)]
#[derive(Clone, Debug, Default)]
pub struct Leaf32 {
    pub kind_or_contents: i32,
    pub visibility_stamp: i32,
    pub alternate_visibility_stamp: i32,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub parent: u32,
    pub cluster: i32,
    pub area: i32,
    pub leaf_faces: u32,
    pub leaf_face_count: i32,
    pub source_28: i16,
    pub source_2a: i16,
    pub auxiliary_count: i32,
    pub auxiliary_elements: u32,
}

#[repr(C)]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Brush32 {
    pub source_word_8: i32,
    pub first_side_index: i32,
    pub source_word_4_low: u8,
    pub padding: [u8; 7],
}

#[repr(C)]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BrushSide32 {
    pub plane: u32,
    pub texture_info: u32,
}

/// Renderer-provided submodel records consumed by WorldInitializeInlineModels.
#[repr(C)]
#[derive(Clone, Debug)]
pub struct Submodel32 {
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub origin: [f32; 3],
    pub radius: f32,
    pub first_node: i32,
    pub reserved_2c: i32,
    pub source_word_28: i32,
    pub source_word_2c: i32,
}

pub fn submodel_records(metadata: &SlvMetadata, node_count: usize, leaf_count: usize)
    -> Result<Vec<Submodel32>, RuntimeError>
{
    metadata.submodels.iter().map(|model| {
        let first = model.source_words[0];
        if (first >= 0 && first as usize >= node_count)
            || (first < 0 && (!first) as usize >= leaf_count) {
            return Err(RuntimeError::InvalidReference);
        }
        Ok(Submodel32 { bounds_min: model.bounds_min, bounds_max: model.bounds_max,
            origin: model.origin, radius: model.radius, first_node: first, reserved_2c: 0,
            source_word_28: model.source_words[1], source_word_2c: model.source_words[2] })
    }).collect()
}

/// Fields written by ShineEng WorldInitializeInlineModels (0x10127d50).
/// The real renderer supplies the vtable and registry index separately.
#[repr(C)]
pub struct InlineModel32 {
    pub vtable: u32,
    pub name: [u8; 256],
    pub registry_index: i32,
    pub needs_load: i32,
    pub loaded: i32,
    pub model_type: i32,
    pub first_node: i32,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub radius: f32,
    pub source_word_28: i32,
    pub source_word_2c: i32,
}

/// Offline conversion only; records lack a vtable and have not been registered.
pub fn inline_models(metadata: &SlvMetadata, node_length: usize, leaf_length: usize) -> Result<Vec<InlineModel32>, RuntimeError> {
    let mut records = Vec::with_capacity(metadata.submodels.len());
    for (i, model) in metadata.submodels.iter().enumerate() {
        let first_node = model.source_words[0];
        if (first_node >= 0 && first_node as usize >= node_length)
            || (first_node < 0 && (!first_node) as usize >= leaf_length) {
            return Err(RuntimeError::InvalidReference);
        }
        let name_text = format!("*{i}");
        let mut name = [0; 256];
        name[..name_text.len()].copy_from_slice(name_text.as_bytes());
        records.push(InlineModel32 {
            vtable: 0, name, registry_index: -1, needs_load: 0, loaded: 0,
            model_type: 6, first_node, bounds_min: model.bounds_min,
            bounds_max: model.bounds_max, radius: model.radius,
            source_word_28: model.source_words[1], source_word_2c: model.source_words[2],
        });
    }
    Ok(records)
}

#[derive(Clone, Copy, Debug)]
pub struct AddressBases { pub planes: u32, pub nodes: u32, pub leaves: u32 }

#[derive(Debug, PartialEq, Eq)]
pub enum RuntimeError {
    InvalidAddress,
    InvalidReference,
    InvalidTree,
}

/// This is deliberately incomplete and only suitable for offline inspection.
pub struct PartialCollision32 {
    pub planes: Vec<Plane32>,
    pub nodes: Vec<Node32>,
    pub leaves: Vec<Leaf32>,
    pub brushes: Vec<Brush32>,
    pub leaf_brushes: Vec<i32>,
    pub brush_sides: Vec<BrushSide32>,
}

/// Stable allocations for the collision portion of a PE32 BSP. This is not
/// itself a publishable model: surface and texture records must still be
/// attached, and the owner must outlive every engine reference.
pub struct OwnedCollision32 {
    records: PartialCollision32,
    leaf_faces: Option<Box<[u32]>>,
}

impl OwnedCollision32 {
    /// Read-only access keeps callers from reallocating the linked buffers.
    pub fn records(&self) -> &PartialCollision32 { &self.records }

    /// Link brush sides after the caller has allocated stable texture records.
    /// Both texture addresses must remain valid for the lifetime of this owner.
    pub fn attach_brush_sides(&mut self, source: &CollisionData, geometry: &Geometry,
        texture_base: u32, fallback_texture: u32) -> Result<(), RuntimeError>
    {
        let planes = u32::try_from(self.records.planes.as_ptr() as usize)
            .map_err(|_| RuntimeError::InvalidAddress)?;
        self.records.attach_brush_sides(source, geometry, planes, texture_base, fallback_texture)
    }

    /// Keep the leaf-to-surface pointer array in the same owner as the leaves.
    /// `surfaces_base` must refer to stable 52-byte engine surface records.
    pub fn attach_leaf_faces(&mut self, source: &CollisionData, geometry: &Geometry,
        surfaces_base: u32) -> Result<(), RuntimeError>
    {
        let mut faces = vec![0u32; geometry.leaf_faces.len()].into_boxed_slice();
        let base = u32::try_from(faces.as_mut_ptr() as usize).map_err(|_| RuntimeError::InvalidAddress)?;
        let linked = self.records.attach_leaf_faces(source, geometry, base, surfaces_base)?;
        faces.copy_from_slice(&linked);
        self.leaf_faces = Some(faces);
        Ok(())
    }

    /// Allocates the final buffers before constructing any internal pointers.
    /// This operation is meaningful only in a 32-bit process.
    pub fn new(source: &CollisionData) -> Result<Self, RuntimeError> {
        if usize::BITS != 32 { return Err(RuntimeError::InvalidAddress); }
        let planes_len = source.planes.len().checked_add(12).ok_or(RuntimeError::InvalidAddress)?;
        let nodes_len = source.nodes.len().checked_add(6).ok_or(RuntimeError::InvalidAddress)?;
        let leaves_len = source.leaves.len().checked_add(7).ok_or(RuntimeError::InvalidAddress)?;
        let mut planes = vec![Plane32::default(); planes_len];
        let mut nodes = vec![Node32::default(); nodes_len];
        let mut leaves = vec![Leaf32::default(); leaves_len];
        let bases = AddressBases {
            planes: u32::try_from(planes.as_mut_ptr() as usize).map_err(|_| RuntimeError::InvalidAddress)?,
            nodes: u32::try_from(nodes.as_mut_ptr() as usize).map_err(|_| RuntimeError::InvalidAddress)?,
            leaves: u32::try_from(leaves.as_mut_ptr() as usize).map_err(|_| RuntimeError::InvalidAddress)?,
        };
        let converted = PartialCollision32::from_collision(source, bases)?;
        planes.clone_from_slice(&converted.planes);
        nodes.clone_from_slice(&converted.nodes);
        leaves.clone_from_slice(&converted.leaves);
        Ok(Self { records: PartialCollision32 {
            planes, nodes, leaves, brushes: converted.brushes,
            leaf_brushes: converted.leaf_brushes, brush_sides: converted.brush_sides,
        }, leaf_faces: None })
    }
}

/// Owned source data and initialized engine-side area tables. This still does
/// not constitute a renderer model or expose process pointers.
pub struct PreparedLevel {
    pub metadata: SlvMetadata,
    pub collision: CollisionData,
    pub geometry: Geometry,
    pub areas: Vec<[i32; 2]>,
    pub area_connections: Vec<i32>,
}

#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TextureInfo32 {
    pub words: [u32; 12],
}

impl From<&TextureInfo> for TextureInfo32 {
    fn from(info: &TextureInfo) -> Self {
        // LoadBspTextureInfo: reserved word, two projections, flags,
        // then name and effector pointers (unbound in this scaffold).
        let mut words = [0; 12];
        for (dst, src) in words[1..9].iter_mut().zip(info.vectors.iter().flatten()) {
            *dst = src.to_bits();
        }
        words[9] = info.flags;
        Self { words }
    }
}

/// Owns the data needed by the engine's BSP collision and map setup paths.
/// This remains incomplete until renderer surfaces and the model ABI are wired.
pub struct OwnedLevel32 {
    prepared: PreparedLevel,
    collision: OwnedCollision32,
    submodels: Box<[Submodel32]>,
    _texture_infos: Box<[TextureInfo32]>,
    _fallback_texture: Box<TextureInfo32>,
    _surfaces: Box<[[u32; 13]]>,
    model_words: Box<[u32; 0x234 / 4]>,
}

impl OwnedLevel32 {
    pub fn new(prepared: PreparedLevel) -> Result<Self, RuntimeError> {
        let submodels = submodel_records(&prepared.metadata,
            prepared.collision.nodes.len(), prepared.collision.leaves.len())?.into_boxed_slice();
        let mut collision = OwnedCollision32::new(&prepared.collision)?;
        let texture_infos: Box<[TextureInfo32]> = prepared.geometry.texture_info.iter()
            .map(TextureInfo32::from).collect();
        let fallback_texture = Box::new(TextureInfo32::default());
        let ptr = |p: usize| u32::try_from(p).map_err(|_| RuntimeError::InvalidAddress);
        let fallback_ptr = ptr(&*fallback_texture as *const TextureInfo32 as usize)?;
        let texture_base = if texture_infos.is_empty() {
            fallback_ptr
        } else {
            ptr(texture_infos.as_ptr() as usize)?
        };
        collision.attach_brush_sides(&prepared.collision, &prepared.geometry, texture_base, fallback_ptr)?;
        let surfaces = vec![[0u32; 13]; prepared.geometry.surfaces.len().max(1)].into_boxed_slice();
        let surfaces_base = ptr(surfaces.as_ptr() as usize)?;
        collision.attach_leaf_faces(&prepared.collision, &prepared.geometry, surfaces_base)?;
        let mut model_words = Box::new([0u32; 0x234 / 4]);
        let count = |n: usize| i32::try_from(n).map(|v| v as u32).map_err(|_| RuntimeError::InvalidAddress);
        let r = collision.records();
        // The known engine-facing fields only. Loaded, vtable, rendering
        // records, visibility and registry integration deliberately remain unset.
        for (offset, value) in [
            (0x134, count(submodels.len())?), (0x138, ptr(submodels.as_ptr() as usize)?),
            (0x13c, count(submodels.len())?),
            (0x144, count(prepared.collision.planes.len())?), (0x148, ptr(r.planes.as_ptr() as usize)?),
            (0x14c, count(r.planes.len())?),
            (0x154, count(r.leaves.len())?),
            (0x158, count(prepared.collision.leaves.len())?), (0x15c, ptr(r.leaves.as_ptr() as usize)?),
            (0x160, count(r.leaves.len())?),
            (0x168, count(prepared.collision.nodes.len())?), (0x16c, ptr(r.nodes.as_ptr() as usize)?),
            (0x170, count(r.nodes.len())?),
            (0x1a8, count(prepared.collision.leaf_brushes.len())?), (0x1ac, ptr(r.leaf_brushes.as_ptr() as usize)?),
            (0x1b0, count(r.leaf_brushes.len())?),
            (0x1b8, count(prepared.collision.brushes.len())?), (0x1bc, ptr(r.brushes.as_ptr() as usize)?),
            (0x1c0, count(r.brushes.len())?),
            (0x1c8, count(prepared.collision.brush_sides.len())?), (0x1cc, ptr(r.brush_sides.as_ptr() as usize)?),
            (0x1d0, count(r.brush_sides.len())?),
            (0x200, count(prepared.areas.len())?), (0x204, ptr(prepared.areas.as_ptr() as usize)?),
            (0x210, ptr(prepared.area_connections.as_ptr() as usize)?),
            (0x214, count(prepared.area_connections.len())?),
            (0x230, ptr(prepared.metadata.objects.as_ptr() as usize)?),
        ] { model_words[offset / 4] = value; }
        Ok(Self {
            prepared,
            collision,
            submodels,
            _texture_infos: texture_infos,
            _fallback_texture: fallback_texture,
            _surfaces: surfaces,
            model_words,
        })
    }

    pub fn prepared(&self) -> &PreparedLevel { &self.prepared }
    pub fn collision(&self) -> &OwnedCollision32 { &self.collision }
    pub fn submodels(&self) -> &[Submodel32] { &self.submodels }
    /// Partial, unloaded record for validation only. It must not be published.
    pub fn partial_model_words(&self) -> &[u32; 0x234 / 4] { &self.model_words }

    /// Publish an incomplete model for crash investigation only.
    ///
    /// # Safety
    /// The caller must keep this owner alive while the engine holds its address.
    /// The resulting model is incomplete and is not safe for gameplay.
    pub unsafe fn activate_incomplete(&mut self, base: &crate::rendogl_abi::registry::ModelRecord32) -> *mut u32 { unsafe {
        std::ptr::copy_nonoverlapping(
            (base as *const crate::rendogl_abi::registry::ModelRecord32).cast::<u8>(),
            self.model_words.as_mut_ptr().cast::<u8>(),
            std::mem::size_of::<crate::rendogl_abi::registry::ModelRecord32>(),
        );
        self.model_words[0x10c / 4] = 1;
        self.model_words.as_mut_ptr()
    }}
}

impl PreparedLevel {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let metadata = SlvMetadata::parse(bytes).map_err(|e| format!("metadata: {e:?}"))?;
        let collision = CollisionData::parse(bytes).map_err(|e| format!("collision: {e:?}"))?;
        let geometry = Geometry::parse(bytes).map_err(|e| format!("geometry: {e:?}"))?;
        submodel_records(&metadata, collision.nodes.len(), collision.leaves.len())
            .map_err(|e| format!("inline models: {e:?}"))?;
        let area_count = collision.leaves.iter().filter_map(|leaf| usize::try_from(leaf.area).ok())
            .max().map_or(0, |max| max.saturating_add(1));
        // The original allocates an area_count squared matrix; cap this
        // untrusted input before allocation.
        let matrix_len = area_count.checked_mul(area_count).filter(|&n| n <= 1_048_576)
            .ok_or("area matrix exceeds limit")?;
        for (i, leaf) in collision.leaves.iter().enumerate() {
            collision.point_contents_in_leaf(i, [0.; 3]).map_err(|e| format!("leaf {i}: {e:?}"))?;
            let count = usize::try_from(leaf.leaf_face_count).map_err(|_| "negative leaf face count")?;
            let first = usize::try_from(leaf.first_leaf_face).map_err(|_| "negative leaf face index")?;
            first.checked_add(count).filter(|&v| v <= geometry.leaf_faces.len())
                .ok_or("leaf face range outside array")?;
        }
        Ok(Self { metadata, collision, geometry, areas: vec![[0, 0]; area_count],
            area_connections: vec![0; matrix_len] })
    }
}

fn address(base: u32, index: usize, stride: usize) -> Result<u32, RuntimeError> {
    if base == 0 { return Err(RuntimeError::InvalidAddress); }
    let offset = index.checked_mul(stride).and_then(|v| u32::try_from(v).ok())
        .ok_or(RuntimeError::InvalidAddress)?;
    base.checked_add(offset).ok_or(RuntimeError::InvalidAddress)
}

impl PartialCollision32 {
    pub fn from_collision(source: &CollisionData, bases: AddressBases) -> Result<Self, RuntimeError> {
        if source.nodes.is_empty() || source.leaves.is_empty() || source.planes.is_empty() {
            return Err(RuntimeError::InvalidReference);
        }
        // Check the full arrays, not just pointers to the first byte.
        for (base, count, size) in [
            (bases.planes, source.planes.len().checked_add(12).ok_or(RuntimeError::InvalidAddress)?, 20usize),
            (bases.nodes, source.nodes.len().checked_add(6).ok_or(RuntimeError::InvalidAddress)?, 60),
            (bases.leaves, source.leaves.len().checked_add(7).ok_or(RuntimeError::InvalidAddress)?, 68),
        ] {
            address(base, count, size)?;
        }
        let mut planes: Vec<_> = source.planes.iter().map(|p| Plane32 {
            normal: p.normal, distance: p.distance, axial_type: p.source_type as u8,
            sign_bits: p.sign_bits, normal_table_index: 0, padding: 0,
        }).collect();
        planes.resize(source.planes.len() + 12, Plane32::default());
        let mut brushes: Vec<_> = source.brushes.iter().map(|b| Brush32 {
            source_word_8: b[2], first_side_index: b[0],
            source_word_4_low: b[1] as u8, padding: [0; 7],
        }).collect();
        brushes.push(Brush32::default());
        let mut leaves: Vec<Leaf32> = source.leaves.iter().map(|l| Leaf32 {
            kind_or_contents: l.source_2c,
            bounds_min: l.bounds_min.map(|x| x as f32),
            bounds_max: l.bounds_max.map(|x| x as f32),
            cluster: l.cluster, area: l.area, leaf_face_count: l.leaf_face_count,
            source_28: l.source_28, source_2a: l.source_2a,
            ..Default::default()
        }).collect();
        let mut nodes = Vec::with_capacity(source.nodes.len());
        for n in &source.nodes {
            if n.plane >= source.planes.len() { return Err(RuntimeError::InvalidReference); }
            let mut children = [0; 2];
            for (slot, &child) in n.children.iter().enumerate() {
                let (base, idx, count, stride) = if child >= 0 {
                    (bases.nodes, child as usize, source.nodes.len(), 60)
                } else {
                    (bases.leaves, (!child) as usize, source.leaves.len(), 68)
                };
                if idx >= count { return Err(RuntimeError::InvalidReference); }
                children[slot] = address(base, idx, stride)?;
            }
            nodes.push(Node32 {
                kind: -1, bounds_min: n.bounds_min.map(|x| x as f32),
                bounds_max: n.bounds_max.map(|x| x as f32),
                plane: address(bases.planes, n.plane, 20)?,
                children, source_child_indices: n.children,
                ..Default::default()
            });
        }
        // SetBspNodeParents walks from node zero. Reject cycles and repeated
        // internal nodes instead of allowing an unbounded walk.
        let mut seen = vec![false; nodes.len()];
        let mut stack = vec![(0usize, 0u32)];
        while let Some((idx, parent)) = stack.pop() {
            if seen[idx] { return Err(RuntimeError::InvalidTree); }
            seen[idx] = true;
            nodes[idx].parent = parent;
            let own = address(bases.nodes, idx, 60)?;
            for &child in source.nodes[idx].children.iter().rev() {
                if child >= 0 { stack.push((child as usize, own)); }
                else { leaves[(!child) as usize].parent = own; }
            }
        }
        nodes.resize(source.nodes.len() + 6, Node32::default());
        leaves.resize(source.leaves.len() + 7, Leaf32::default());
        let mut leaf_brushes = source.leaf_brushes.clone();
        leaf_brushes.push(0);
        // Texture pointers require separate, stable PE32 allocations.
        let brush_sides = vec![BrushSide32::default(); source.brush_sides.len() + 6];
        Ok(Self { planes, nodes, leaves, brushes, leaf_brushes, brush_sides })
    }

    pub fn attach_brush_sides(&mut self, source: &CollisionData, geometry: &Geometry,
        planes_base: u32, texture_base: u32, fallback_texture: u32) -> Result<(), RuntimeError>
    {
        if self.brush_sides.len() != source.brush_sides.len() + 6 || fallback_texture == 0 {
            return Err(RuntimeError::InvalidReference);
        }
        address(planes_base, self.planes.len(), 20)?;
        address(texture_base, geometry.texture_info.len(), 48)?;
        let mut linked = Vec::with_capacity(source.brush_sides.len());
        for side in &source.brush_sides {
            if side.plane >= source.planes.len() { return Err(RuntimeError::InvalidReference); }
            let texture_info = if side.texture_info < 0 { fallback_texture } else {
                let i = side.texture_info as usize;
                if i >= geometry.texture_info.len() { return Err(RuntimeError::InvalidReference); }
                address(texture_base, i, 48)?
            };
            linked.push(BrushSide32 { plane: address(planes_base, side.plane, 20)?, texture_info });
        }
        self.brush_sides[..linked.len()].clone_from_slice(&linked);
        Ok(())
    }

    /// Builds the original leaf-face pointer array using hypothetical PE32
    /// addresses. Surface records are not constructed by this method.
    pub fn attach_leaf_faces(&mut self, source: &CollisionData, geometry: &Geometry,
        leaf_faces_base: u32, surfaces_base: u32) -> Result<Vec<u32>, RuntimeError>
    {
        if self.leaves.len() < source.leaves.len() { return Err(RuntimeError::InvalidReference); }
        address(leaf_faces_base, geometry.leaf_faces.len(), 4)?;
        address(surfaces_base, geometry.surfaces.len(), 52)?;
        let mut pointers = Vec::with_capacity(geometry.leaf_faces.len());
        for &face in &geometry.leaf_faces {
            if face >= geometry.surfaces.len() { return Err(RuntimeError::InvalidReference); }
            pointers.push(address(surfaces_base, face, 52)?);
        }
        // Validate every range before changing any leaf so failure is atomic.
        let mut starts = Vec::with_capacity(source.leaves.len());
        for leaf in &source.leaves {
            let first = usize::try_from(leaf.first_leaf_face).map_err(|_| RuntimeError::InvalidReference)?;
            let count = usize::try_from(leaf.leaf_face_count).map_err(|_| RuntimeError::InvalidReference)?;
            first.checked_add(count).filter(|&end| end <= pointers.len())
                .ok_or(RuntimeError::InvalidReference)?;
            starts.push(address(leaf_faces_base, first, 4)?);
        }
        for (leaf, start) in self.leaves.iter_mut().zip(starts) { leaf.leaf_faces = start; }
        Ok(pointers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texture_info_matches_collision_surface_offsets() {
        let info = TextureInfo { vectors: [[1., 2., 3., 4.], [5., 6., 7., 8.]],
            flags: 0x0200_0000, light_value: 200, next_texture_info: Some(-1), name: vec![] };
        let record = TextureInfo32::from(&info);
        assert_eq!(std::mem::size_of_val(&record), 48);
        assert_eq!(record.words[0], 0);
        assert_eq!(record.words[1..9], [1f32, 2., 3., 4., 5., 6., 7., 8.].map(f32::to_bits));
        assert_eq!(record.words[9..], [info.flags, 0, 0]);
    }
    use std::mem::{offset_of, size_of};

    #[test]
    fn runtime_layouts_match_recovered_offsets() {
        assert_eq!(size_of::<Plane32>(), 20);
        assert_eq!(size_of::<Node32>(), 60);
        assert_eq!(size_of::<Leaf32>(), 68);
        assert_eq!(size_of::<Brush32>(), 16);
        assert_eq!(size_of::<BrushSide32>(), 8);
        assert_eq!(size_of::<Submodel32>(), 0x38);
        assert_eq!(offset_of!(Submodel32, first_node), 0x28);
        assert_eq!(offset_of!(Submodel32, source_word_28), 0x30);
        assert_eq!(size_of::<InlineModel32>(), 0x13c);
        assert_eq!(offset_of!(InlineModel32, first_node), 0x114);
        assert_eq!(offset_of!(InlineModel32, source_word_28), 0x134);
        assert_eq!(offset_of!(Node32, plane), 40);
        assert_eq!(offset_of!(Node32, children), 44);
        assert_eq!(offset_of!(Leaf32, leaf_faces), 48);
        assert_eq!(offset_of!(Leaf32, source_28), 56);
    }

    #[test]
    fn fixups_and_parents_for_shipped_enter() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../NMG/HTT/Data/Maps/enter.SLV");
        if !path.is_file() { return; }
        let source = CollisionData::parse(&std::fs::read(path).unwrap()).unwrap();
        let bases = AddressBases { planes: 0x100000, nodes: 0x1000000, leaves: 0x2000000 };
        let output = PartialCollision32::from_collision(&source, bases).unwrap();
        assert_eq!(output.nodes[0].parent, 0);
        assert_eq!(output.nodes[0].plane, bases.planes + source.nodes[0].plane as u32 * 20);
        assert!(output.leaves.iter().any(|leaf| leaf.parent != 0));
        assert_eq!(output.nodes[0].kind, -1);
        assert_eq!(output.brushes[0].first_side_index, source.brushes[0][0]);
    }

    #[test]
    fn shipped_maps_and_malformed_cycle() {
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../NMG/HTT/Data/Maps");
        if !directory.is_dir() { return; }
        let bases = AddressBases { planes: 0x100000, nodes: 0x1000000, leaves: 0x2000000 };
        let mut count = 0;
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if !path.extension().is_some_and(|s| s.eq_ignore_ascii_case("slv")) { continue; }
            let prepared = PreparedLevel::parse(&std::fs::read(&path).unwrap())
                .unwrap_or_else(|e| panic!("{} prepare: {e}", path.display()));
            let mut source = prepared.collision;
            let metadata = prepared.metadata;
            let mut output = PartialCollision32::from_collision(&source, bases)
                .unwrap_or_else(|e| panic!("{}: {e:?}", path.display()));
            let inline = inline_models(&metadata, output.nodes.len(), output.leaves.len())
                .unwrap_or_else(|e| panic!("{} inline model: {e:?}", path.display()));
            assert_eq!(inline.len(), metadata.submodels.len());
            let geometry = prepared.geometry;
            output.attach_brush_sides(&source, &geometry, bases.planes, 0x5000000, 0x6000000)
                .unwrap_or_else(|e| panic!("{} brush sides: {e:?}", path.display()));
            assert_eq!(output.planes.len(), source.planes.len() + 12);
            assert_eq!(output.nodes.len(), source.nodes.len() + 6);
            assert_eq!(output.leaves.len(), source.leaves.len() + 7);
            assert_eq!(output.brushes.len(), source.brushes.len() + 1);
            assert_eq!(output.brush_sides.len(), source.brush_sides.len() + 6);
            assert_eq!(output.leaf_brushes.len(), source.leaf_brushes.len() + 1);
            let face_ptrs = output.attach_leaf_faces(&source, &geometry, 0x3000000, 0x4000000)
                .unwrap_or_else(|e| panic!("{} leaf faces: {e:?}", path.display()));
            assert_eq!(face_ptrs.len(), geometry.leaf_faces.len());
            source.nodes[0].children[0] = 0;
            assert!(matches!(PartialCollision32::from_collision(&source, bases), Err(RuntimeError::InvalidTree)));
            count += 1;
        }
        assert!(count > 0);
    }

    #[test]
    fn address_checks_overflow_and_null() {
        assert_eq!(address(0, 0, 20), Err(RuntimeError::InvalidAddress));
        assert_eq!(address(u32::MAX - 2, 1, 20), Err(RuntimeError::InvalidAddress));
    }

    #[test]
    fn submodels_reject_spare_box_hull_indices() {
        let mut metadata = SlvMetadata { version: 51, objects: vec![0],
            submodels: vec![super::super::slv::Submodel { bounds_min: [-1.; 3],
                bounds_max: [1.; 3], origin: [0.; 3], radius: 2.,
                source_words: [1, 5, 6] }] };
        assert!(matches!(submodel_records(&metadata, 1, 1), Err(RuntimeError::InvalidReference)));
        metadata.submodels[0].source_words[0] = -2;
        assert!(matches!(submodel_records(&metadata, 1, 1), Err(RuntimeError::InvalidReference)));
        metadata.submodels[0].source_words[0] = -1;
        let record = submodel_records(&metadata, 1, 1).unwrap().remove(0);
        assert_eq!((record.first_node, record.source_word_28, record.source_word_2c), (-1, 5, 6));
    }

    #[test]
    fn owned_collision_requires_pe32_addresses() {
        if usize::BITS == 32 { return; }
        let source = CollisionData { planes: vec![], nodes: vec![], leaves: vec![],
            brushes: vec![], brush_sides: vec![], leaf_brushes: vec![] };
        assert!(matches!(OwnedCollision32::new(&source), Err(RuntimeError::InvalidAddress)));
    }

    #[test]
    #[cfg(target_pointer_width = "32")]
    fn owned_collision_links_actual_stable_addresses() {
        use super::super::slv::{Leaf, Node, Plane};
        let leaf = || Leaf { cluster: 0, area: 0, bounds_min: [0; 3], bounds_max: [0; 3],
            first_leaf_face: 0, leaf_face_count: 0, source_28: 0, source_2a: 0, source_2c: 0 };
        let source = CollisionData {
            planes: vec![Plane { normal: [1., 0., 0.], distance: 0., source_type: 0, sign_bits: 0 }],
            nodes: vec![Node { plane: 0, children: [-1, -2], bounds_min: [0; 3], bounds_max: [0; 3] }],
            leaves: vec![leaf(), leaf()], brushes: vec![], brush_sides: vec![], leaf_brushes: vec![],
        };
        let mut owner = OwnedCollision32::new(&source).unwrap();
        let geometry = Geometry { texture_info: vec![], vertices: vec![], indices: vec![],
            surfaces: vec![super::super::slv_geometry::Surface { texture_info: 0, fog: 0, kind: 0,
                vertex_range: 0..0, index_range: 0..0, lightmap: 0, disk_record: [0; 136] }],
            leaf_faces: vec![0] };
        owner.attach_leaf_faces(&source, &geometry, 0x10000).unwrap();
        assert_eq!(owner.leaf_faces.as_ref().unwrap()[0], 0x10000);
        assert_eq!(owner.records().leaves[0].leaf_faces,
            owner.leaf_faces.as_ref().unwrap().as_ptr() as u32);
        let records = owner.records();
        let plane_base = records.planes.as_ptr() as u32;
        let node_base = records.nodes.as_ptr() as u32;
        let leaf_base = records.leaves.as_ptr() as u32;
        assert_eq!(records.nodes[0].plane, plane_base + source.nodes[0].plane as u32 * 20);
        for (i, node) in source.nodes.iter().enumerate() {
            for (slot, &child) in node.children.iter().enumerate() {
                let expected = if child >= 0 { node_base + child as u32 * 60 }
                    else { leaf_base + (!child) as u32 * 68 };
                assert_eq!(records.nodes[i].children[slot], expected);
            }
        }
        let moved = Box::new(owner);
        assert_eq!(moved.records().nodes.as_ptr() as u32, node_base);
        assert_eq!(moved.records().planes.as_ptr() as u32, plane_base);
        assert_eq!(moved.records().leaves.as_ptr() as u32, leaf_base);
    }

    #[test]
    #[cfg(target_pointer_width = "32")]
    fn owned_level_keeps_shipped_map_buffers_stable() {
        let Some(path) = std::env::var_os("SHINE_SLV_TEST_MAP") else { return };
        let prepared = PreparedLevel::parse(&std::fs::read(path).unwrap()).unwrap();
        let level = OwnedLevel32::new(prepared).unwrap();
        let submodels = level.submodels().as_ptr();
        let entities = level.prepared().metadata.objects.as_ptr();
        let areas = level.prepared().areas.as_ptr();
        let matrix = level.prepared().area_connections.as_ptr();
        let nodes = level.collision().records().nodes.as_ptr();
        assert_eq!(level.submodels().len(), level.prepared().metadata.submodels.len());
        assert_eq!(level.prepared().metadata.objects.last(), Some(&0));
        let moved = Box::new(level);
        assert_eq!(moved.submodels().as_ptr(), submodels);
        assert_eq!(moved.prepared().metadata.objects.as_ptr(), entities);
        assert_eq!(moved.prepared().areas.as_ptr(), areas);
        assert_eq!(moved.prepared().area_connections.as_ptr(), matrix);
        assert_eq!(moved.collision().records().nodes.as_ptr(), nodes);
        let model = moved.partial_model_words();
        assert_eq!(model[0x10c / 4], 0); // Never advertise this incomplete model as loaded.
        assert_eq!(model[0x138 / 4], submodels as u32);
        assert_eq!(model[0x16c / 4], nodes as u32);
        assert_eq!(model[0x230 / 4], entities as u32);
        assert_eq!(model[0x204 / 4], areas as u32);
        assert_eq!(model[0x210 / 4], matrix as u32);
        assert_eq!(model[0x170 / 4] as usize, moved.prepared().collision.nodes.len() + 6);
    }
}
