//! World model and BSP record emission for geometry and collision exports.
use super::{archive, draw::Draw, model_bindings, serialize};
use crate::{
    bsp::{Bounds, Node, visible::RebuiltWorld},
    map::Entity,
};
use std::path::Path;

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
    fn write_brushes(&mut self, level: &RebuiltWorld, draw: &Draw) -> Result<(), String> {
        let world = &level.world;
        let mut bounds = Bounds::empty();
        // The source parser prepends each brush to the model's list.
        for (index, brush) in world.brushes.iter().enumerate().rev() {
            bounds.include(brush.mins);
            bounds.include(brush.maxs);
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

    fn write_tree(&mut self, level: &RebuiltWorld, draw: &mut Draw) -> Result<(), String> {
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
        let mut stack = vec![0];
        let mut nodes = 0i32;
        let mut leaves = 1i32;
        while let Some(id) = stack.pop() {
            order.push(id);
            match world.nodes[id] {
                Node::Split { children, .. } => {
                    ids[id] = nodes;
                    nodes += 1;
                    stack.extend([children[1], children[0]]);
                }
                Node::Leaf(_) => {
                    ids[id] = !leaves;
                    leaves += 1;
                }
            }
        }
        for id in order {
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
                    write_bounds(&mut self.leaves, level.bounds[id])?;
                    let refs = draw.links.get(id).map_or(&[][..], Vec::as_slice);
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
                    for &index in &leaf.brushes {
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

pub fn compile_collision(entities: &[Entity<'_>]) -> Result<Vec<u8>, String> {
    compile(entities, false, None)
}

pub fn compile_bsp(entities: &[Entity<'_>], textures: Option<&Path>) -> Result<Vec<u8>, String> {
    compile(entities, true, textures)
}

fn compile(
    entities: &[Entity<'_>],
    render: bool,
    textures: Option<&Path>,
) -> Result<Vec<u8>, String> {
    let world = entities.first().ok_or("missing worldspawn")?;
    if world.properties.is_empty() {
        return Err("missing worldspawn properties".into());
    }
    if world.brushes.len() > 8192 {
        return Err("more than 8192 world brushes".into());
    }
    if entities.iter().any(|e| !e.patches.is_empty())
        || entities.iter().skip(1).any(|e| !e.brushes.is_empty())
    {
        return Err("BSP output requires world brushes and point entities only".into());
    }
    if world.brushes.iter().any(|b| {
        b.first()
            .and_then(|f| f.overrides)
            .is_some_and(|v| v[0] & 0x100 != 0)
    }) {
        return Err("curved brush collision is unsupported".into());
    }
    let text = serialize(entities)?;
    model_bindings(&text, 1)?;
    let level = RebuiltWorld::build(entities)?;
    if level.areas > 1024 {
        return Err("world exceeds runtime area matrix limit".into());
    }
    let mut out = Collision::default();
    let mut draw = if render {
        Draw::build(&level, &world.brushes, textures)?
    } else {
        Draw::default()
    };
    out.write_brushes(&level, &draw)?;
    out.write_tree(&level, &mut draw)?;
    archive(&[
        ("SHeader", b"SBSP\x32\0\0\0".to_vec()),
        ("SPlanes", level.world.planes.encode_planes()),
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
    ])
}
