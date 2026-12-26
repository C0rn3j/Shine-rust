//! Static map_model geometry (0042c7e0, 0044a000 and 0044a470).
use super::{
    collision::words,
    draw::{self, Draw},
    lump, materials, patch,
};
use crate::{
    bsp::{Bounds, visible::RebuiltWorld},
    map::{Entity, Face},
    smd_pose::{PoseBone, mul, pose_matrices, rigid_bind_components},
    spck::{ResourceArchive, word},
};
use std::{
    array::from_fn,
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

mod recover;
pub use recover::recover_model;

fn short(b: &[u8], i: usize) -> usize {
    u16::from_le_bytes([b[i], b[i + 1]]) as usize
}
fn float(b: &[u8], i: usize) -> f32 {
    f32::from_bits(word(b, i))
}
fn name(bytes: &[u8]) -> &[u8] {
    bytes.split(|&v| v == 0).next().unwrap()
}

fn path(root: &Path, model: &[u8]) -> Result<PathBuf, String> {
    let model = std::str::from_utf8(model).map_err(|_| "invalid SMD filename")?;
    if !model.to_ascii_lowercase().ends_with(".smd") {
        return Err("expected model ending in .smd".into());
    }
    let mut dir = root.to_owned();
    for part in model.split(['/', '\\']) {
        if matches!(part, "" | "." | "..") || part.contains(':') {
            return Err("invalid model path".into());
        }
        let mut found = None;
        for entry in fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let entry = entry.map_err(|e| e.to_string())?;
            if entry.file_name().eq_ignore_ascii_case(part) {
                if entry.file_type().map_err(|e| e.to_string())?.is_symlink() {
                    return Err("symlink in model path".into());
                }
                if found.replace(entry.path()).is_some() {
                    return Err("ambiguous model path".into());
                }
            }
        }
        dir = found.ok_or_else(|| format!("missing model {model}"))?;
    }
    if !dir.is_file() {
        return Err("expected regular SMD file".into());
    }
    Ok(dir)
}

pub(super) fn field<'a>(e: &Entity<'a>, key: &[u8]) -> &'a [u8] {
    e.properties
        .iter()
        .rev()
        .find(|p| p.0 == key)
        .map_or(b"", |p| p.1)
}
pub(super) fn vector<const N: usize>(e: &Entity<'_>, key: &[u8]) -> Result<[f32; N], String> {
    let mut result = [0.; N];
    let raw = field(e, key);
    if raw.is_empty() {
        return Ok(result);
    }
    let mut values = std::str::from_utf8(raw)
        .map_err(|_| "invalid model transform")?
        .split_ascii_whitespace();
    for x in &mut result {
        *x = values
            .next()
            .and_then(|v| v.parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .ok_or("invalid model transform")?;
    }
    if values.next().is_some() {
        return Err("extra model transform component".into());
    }
    Ok(result)
}

struct Model {
    bones: Vec<u8>,
    stride: usize,
    vertices: Vec<u8>,
    uv: Vec<u8>,
    faces: Vec<u8>,
    default: Vec<u8>,
    selections: Vec<u8>,
    names: Vec<u8>,
    scale: f32,
    pose: Vec<[f32; 16]>,
}

impl Model {
    fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 20 || word(bytes, 12) > 1024 {
            return Err("invalid SMD directory".into());
        }
        let file = ResourceArchive::parse(bytes).map_err(|e| format!("SMD: {e:?}"))?;
        let info = lump(&file, "MModelInfo", 168)?;
        if !matches!(info.len(), 164 | 168) || word(&info, 64) != 1 {
            return Err("unsupported SMD header".into());
        }
        let mut scale = float(&info, 160);
        if scale == 0. {
            scale = 1.
        }
        let count = short(&info, 72);
        if !(1..=64).contains(&count) {
            return Err("invalid SMD bone count".into());
        }
        let bones = lump(&file, "MBones", count * 324)?;
        let stride = bones.len() / count;
        if !matches!((info.len(), stride), (164, 284) | (168, 292 | 324))
            || bones.len() != stride * count
        {
            return Err("invalid MBones length".into());
        }
        let records = |key: &str, offset, size| -> Result<Vec<u8>, String> {
            let n = short(&info, offset);
            if n == 0 || n > 32767 {
                return Err(format!("invalid {key} count"));
            }
            let data = lump(&file, key, n * size)?;
            if data.len() != n * size {
                return Err(format!("invalid {key} size"));
            }
            Ok(data)
        };
        let children = records("MChilds", 76, 2)?;
        let child = |i: usize| -> Result<usize, String> {
            if i >= children.len() / 2 || short(&children, i * 2) >= count {
                return Err("invalid SMD child".into());
            }
            Ok(short(&children, i * 2))
        };
        let root = child(short(&info, 156))?;
        let mut parents = vec![None; count];
        let mut joints = Vec::new();
        let (links, matrix) = if stride == 324 {
            (216, 252)
        } else {
            (200, 220)
        };
        for (i, b) in bones.chunks_exact(stride).enumerate() {
            let first = short(b, links + 2);
            for slot in first..first + short(b, links) {
                let id = child(slot)?;
                if id == root || parents[id].replace(i).is_some() {
                    return Err("invalid SMD hierarchy".into());
                }
            }
            let m = from_fn(|k| float(b, matrix + 4 * k));
            let offset = from_fn(|k| float(b, 64 + 4 * k));
            let (base_translation, _) =
                rigid_bind_components(&m, offset, scale).ok_or("nonrigid SMD bind transform")?;
            let base_rotation = bind_angles(&m);
            joints.push(PoseBone {
                parent: None,
                flags: word(b, matrix - 4),
                base_translation,
                base_rotation,
            });
        }
        for (joint, parent) in joints.iter_mut().zip(parents) {
            joint.parent = parent;
        }
        let pose = pose_matrices::<true>(&joints, &vec![([0.; 3], [0.; 3]); count])?;
        // level/armor.smd contains a detached Joint1 -> Joint2 chain
        // without geometry. Only mesh-bearing bones need a path to the
        // model root. pose_matrices has already rejected cycles.
        for (i, b) in bones.chunks_exact(stride).enumerate() {
            if short(b, links + 6) != 0 {
                let mut ancestor = i;
                while ancestor != root {
                    ancestor = joints[ancestor].parent.ok_or("disconnected SMD mesh")?;
                }
            }
        }
        let optional = |key: &[u8]| {
            file.read(key, 1 << 20)
                .map(|v| v.unwrap_or_default())
                .map_err(|e| format!("invalid SMD skin: {e:?}"))
        };
        Ok(Self {
            bones,
            stride,
            vertices: records("MVertexes", 68, 40)?,
            uv: records("MTexCoords", 70, 8)?,
            faces: records("MFaces", 74, 16)?,
            default: name(&info[92..156]).to_vec(),
            selections: optional(b"MBoneEffectors")?,
            names: optional(b"MNameEffectors")?,
            scale,
            pose,
        })
    }

    fn material<'a>(&'a self, b: &[u8]) -> Result<&'a [u8], String> {
        if self.stride == 284 || word(b, self.stride - 8) == 0 {
            return Ok(&self.default);
        }
        let id = *self
            .selections
            .get(word(b, self.stride - 4) as usize)
            .ok_or("invalid SMD skin selection")? as usize;
        Ok(name(
            self.names
                .get(id * 64..id * 64 + 64)
                .ok_or("invalid SMD material index")?,
        ))
    }
}

// XYZ branch of 0044b390. Both secondary columns are projected off
// the original first column before normalization, then stored as floats.
fn bind_angles(m: &[f32; 16]) -> [f32; 3] {
    let column = |k: usize| [m[k], m[k + 1], m[k + 2]].map(f64::from);
    let first = column(0);
    let normalize = |v: [f64; 3]| {
        // FST leaves the unrounded value in ST(0) for the next operation.
        // Later components reload the single-precision copy from memory.
        let [x, y, z] = v.map(|c| f64::from(c as f32));
        let len = (v[2] * z + y * y + x * x).sqrt();
        [
            (x / len) as f32,
            y as f32 / len as f32,
            z as f32 / len as f32,
        ]
        .map(f64::from)
    };
    let project = |v: [f64; 3]| {
        let d = crate::brush::dot(first, v);
        normalize(from_fn(|i| {
            v[i] - (if i == 0 { d } else { f64::from(d as f32) }) * first[i]
        }))
    };
    let [a, b, c] = [normalize(first), project(column(4)), project(column(8))];
    let sy = -a[2];
    let cy = (1. - sy * sy).sqrt() as f32;
    let angles = if cy >= 1e-5 {
        [b[2].atan2(c[2]), sy.atan2(f64::from(cy)), a[1].atan2(a[0])]
    } else {
        // Literal double at 00460390, deliberately less than pi/2.
        let half = f64::from_bits(0x3ff921f9f01b866e);
        [(-c[1]).atan2(b[1]), half.copysign(sy), 0.]
    };
    let [x, y, z] =
        angles.map(|v| (f64::from(v as f32) * 180. * std::f64::consts::FRAC_1_PI) as f32);
    [-x, y, -z]
}

fn transform(m: &[f32; 16], p: [f32; 3], position: bool) -> [f32; 3] {
    from_fn(|i| {
        let term = |k: usize| f64::from(m[4 * k + i]) * f64::from(p[k]);
        let sum = match (position, i) {
            (true, 0) | (false, 1) => term(0) + term(1) + term(2),
            (false, 2) => term(0) + term(2) + term(1),
            _ => term(1) + term(2) + term(0),
        };
        (sum + if position { f64::from(m[12 + i]) } else { 0. }) as f32
    })
}

struct Output<'a> {
    draw: &'a mut Draw,
    unique: &'a mut HashMap<Vec<u8>, i32>,
    level: Option<&'a RebuiltWorld>,
    total: usize,
}

fn placement(entity: &Entity<'_>) -> Result<([f32; 16], bool), String> {
    let [yaw] = vector(entity, b"angle")?;
    let angles = if yaw != 0. {
        [0., yaw, 0.]
    } else {
        vector(entity, b"angles")?
    };
    let origin = vector(entity, b"origin")?;
    // 0044a470 concatenates translation, Z, Y, X in that order.
    let placement = pose_matrices::<true>(
        &[PoseBone {
            parent: None,
            flags: 8 | 6,
            base_translation: origin,
            base_rotation: angles,
        }],
        &[([0.; 3], [0.; 3])],
    )?[0];
    Ok((placement, origin != [0.; 3] || angles != [0.; 3]))
}

impl Output<'_> {
    fn emit(&mut self, model: &Model, entity: &Entity<'_>) -> Result<(), String> {
        let (placement, placed) = placement(entity)?;
        // Editor previews show the bind pose before entity placement.
        // BSP retains the original zero-transform shortcut.
        let transform_pose = self.level.is_none() || placed;
        let (fc, ff, vert) = if model.stride == 324 {
            (196, 204, 220)
        } else {
            (192, 194, 204)
        };
        for (id, b) in model.bones.chunks_exact(model.stride).enumerate() {
            let count = short(b, vert + 2);
            if count == 0 {
                continue;
            }
            let start = short(b, vert);
            let first = short(b, ff);
            let faces = model
                .faces
                .get(first * 16..(first + short(b, fc)) * 16)
                .ok_or("invalid SMD face span")?;
            if faces.is_empty() || start + count > model.vertices.len() / 40 {
                return Err("invalid SMD mesh range".into());
            }
            // The first UV at each vertex retains the original index. A UV
            // seam appends a vertex once for each additional (vertex,UV).
            let mut slots = vec![None; count];
            let mut seams = HashMap::new();
            let mut indices = Vec::new();
            for f in faces.as_chunks::<16>().0 {
                for k in 0..3 {
                    let vertex = short(f, 2 * k);
                    let uv = short(f, 6 + 2 * k);
                    if !(start..start + count).contains(&vertex) || uv >= model.uv.len() / 8 {
                        return Err("invalid SMD triangle index".into());
                    }
                    let slot = vertex - start;
                    let pair = (vertex, uv);
                    let index = if *slots[slot].get_or_insert(pair) == pair {
                        slot
                    } else {
                        *seams.entry(pair).or_insert_with(|| {
                            slots.push(Some(pair));
                            slots.len() - 1
                        })
                    };
                    indices.push(index as i32);
                }
            }
            let draw = &mut self.draw;
            let base = draw.vertices.len() / 44;
            let ix = draw.indices.len() / 4;
            let surface = draw.surfaces.len() / 136;
            if base + slots.len() > 0x80000 || ix + indices.len() > 0x80000 || surface >= 0x20000 {
                return Err("SMD exceeds v50 geometry limits".into());
            }
            let face = Face {
                material: model.material(b)?,
                points: [[0.; 3]; 3],
                texture: [0., 0., 0., 1., 1.],
                overrides: None,
            };
            let mut record = draw.texture(&face, draw::projection([1., 0., 0.], face.texture))?;
            let texture = *self
                .unique
                .entry(draw::texture_key(&record))
                .or_insert_with(|| {
                    let index = (draw.textures.len() / super::TEX_SIZE) as i32;
                    // Like map_effect, v51 registers the default texture
                    // with the supplied spelling on first insertion.
                    record[40..40 + face.material.len()].copy_from_slice(face.material);
                    draw.textures.extend(record);
                    index
                });
            if texture >= 32768 {
                return Err("too many texture records".into());
            }
            let mut bounds = Bounds::empty();
            let mut points = Vec::new();
            let matrix = mul::<true>(&placement, &model.pose[id]);
            for slot in &slots {
                let (mut p, mut n, uv) = if let Some((vertex, uv)) = *slot {
                    let convert = |i: usize| {
                        [
                            -float(&model.vertices, i + 8),
                            -float(&model.vertices, i),
                            float(&model.vertices, i + 4),
                        ]
                    };
                    (
                        convert(vertex * 40).map(|x| x * model.scale),
                        convert(vertex * 40 + 12),
                        [float(&model.uv, 8 * uv), 1. - float(&model.uv, 8 * uv + 4)],
                    )
                } else {
                    ([0.; 3], [0.; 3], [0.; 2])
                };
                // v51 leaves unreferenced slots at world zero. They still
                // contribute to the surface bounds (level/armor.smd).
                if transform_pose && (slot.is_some() || draw.format == super::Format::V50) {
                    p = transform(&matrix, p, true);
                    n = transform(&matrix, n, false);
                }
                if p.iter().any(|v| v.abs() > 32768.) {
                    return Err("SMD vertex outside world limits".into());
                }
                draw::floats(
                    &mut draw.vertices,
                    p.into_iter().chain(uv).chain([0.; 2]).chain(n),
                )?;
                words(&mut draw.vertices, [-1]);
                bounds.include(p.map(f64::from));
                points.push(p.map(f64::from));
            }
            let fog = if let Some(level) = self.level {
                patch::link(
                    level,
                    &mut draw.links,
                    surface as i32,
                    points.into_iter(),
                    &mut self.total,
                )?;
                super::fog::object_fog(level, &draw.fog, bounds)
            } else {
                -1
            };
            let mut r = [0; 34];
            r[..7].copy_from_slice(&[
                texture,
                fog,
                3,
                base as i32,
                slots.len() as i32,
                ix as i32,
                indices.len() as i32,
            ]);
            words(&mut draw.indices, indices);
            r[11] = -1;
            r[30] = 1;
            let mut diagonal = 0.;
            for k in 0..3 {
                let (lo, hi) = (bounds.min[k] as f32, bounds.max[k] as f32);
                r[16 + k] = ((lo + hi) * 0.5).to_bits() as i32;
                r[19 + k] = lo.to_bits() as i32;
                r[22 + k] = hi.to_bits() as i32;
                diagonal += (f64::from(hi) - f64::from(lo)).powi(2);
            }
            r[25] = (diagonal.sqrt() as f32).to_bits() as i32;
            words(&mut draw.surfaces, r);
        }
        Ok(())
    }
}

/// Export the rigid bind pose for editor placement. Use the same triangle
/// validation, scale, seam splits and bone transforms as map_model.
pub fn model_preview(bytes: &[u8]) -> Result<Vec<u8>, String> {
    use std::io::Write;
    let mut draw = Draw::default();
    Output {
        draw: &mut draw,
        unique: &mut HashMap::new(),
        level: None,
        total: 0,
    }
    .emit(&Model::parse(bytes)?, &Entity::default())?;
    if draw.indices.is_empty() {
        return Err("SMD has no triangles".into());
    }
    let mut obj = Vec::new();
    for v in draw.vertices.as_chunks::<44>().0 {
        let [x, y, z, u, t] = [0, 4, 8, 12, 16].map(|i| float(v, i));
        // TrenchBroom's Assimp loader maps OBJ (right, up, forward)
        // to editor (forward, right, up) and flips texture V.
        writeln!(obj, "v {y} {z} {x}\nvt {u} {}", 1. - t).unwrap();
    }
    for s in draw.surfaces.as_chunks::<136>().0 {
        let base = word(s, 12) + 1;
        let start = word(s, 20) as usize * 4;
        let count = word(s, 24) as usize * 4;
        for face in draw.indices[start..start + count].as_chunks::<12>().0 {
            let [a, b, c] = [0, 4, 8].map(|i| base + word(face, i));
            writeln!(obj, "f {a}/{a} {b}/{b} {c}/{c}").unwrap();
        }
    }
    Ok(obj)
}

pub(super) fn append(
    draw: &mut Draw,
    unique: &mut HashMap<Vec<u8>, i32>,
    level: &RebuiltWorld,
    entities: &[Entity<'_>],
    assets: super::AssetPaths<'_>,
) -> Result<(), String> {
    let total = draw.links.iter().map(Vec::len).sum();
    let mut out = Output {
        draw,
        unique,
        level: Some(level),
        total,
    };
    for (i, e) in entities
        .iter()
        .enumerate()
        .skip(1)
        .filter(|(_, e)| e.class_is(b"map_model"))
    {
        let root = assets
            .models
            .map(Path::to_owned)
            .or_else(|| {
                assets.textures.and_then(Path::parent).map(|p| {
                    let lower = p.join("models");
                    if lower.is_dir() {
                        lower
                    } else {
                        p.join("Models")
                    }
                })
            })
            .ok_or("map_model requires ModelsPath or --textures with a sibling models directory")?;
        let file = path(&root, field(e, b"model")).map_err(|err| format!("entity {i}: {err}"))?;
        let data = materials::read(&file, 64 << 20)?;
        Model::parse(&data)
            .and_then(|m| out.emit(&m, e))
            .map_err(|err| format!("entity {i}, {}: {err}", file.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        map::parse_map,
        slv::{compile_bsp, pack},
    };

    fn triangle(last: u8) -> Vec<u8> {
        let mut info = vec![0; 164];
        for (i, n) in [(64, 1), (68, 3), (70, 3), (72, 1), (74, 1), (76, 1)] {
            info[i] = n;
        }
        info[92..96].copy_from_slice(b"skin");
        info[160..].copy_from_slice(&2f32.to_le_bytes());
        let mut bone = vec![0; 284];
        for i in [220, 240, 260, 280] {
            bone[i..i + 4].copy_from_slice(&1f32.to_le_bytes());
        }
        bone[192] = 1;
        bone[206] = 3;
        let mut vertices = vec![0; 120];
        for i in [0, 44, 20, 60, 100] {
            vertices[i..i + 4].copy_from_slice(&1f32.to_le_bytes());
        }
        pack(
            &[
                ("MModelInfo", info),
                ("MBones", bone),
                ("MChilds", vec![0; 2]),
                ("MVertexes", vertices),
                ("MTexCoords", vec![0; 24]),
                (
                    "MFaces",
                    vec![0, 0, 1, 0, last, 0, 0, 0, 1, 0, 2, 0, 0, 0, 0, 0],
                ),
            ],
            crate::Workers::default(),
        )
        .unwrap()
    }

    #[test]
    fn preview_uses_editor_axes_and_one_based_indices() {
        let obj = String::from_utf8(model_preview(&triangle(2)).unwrap()).unwrap();
        let vertex = obj
            .lines()
            .next()
            .unwrap()
            .split_whitespace()
            .skip(1)
            .map(|s| s.parse::<f32>().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(vertex, [-2., 0., 0.]);
        assert_eq!(obj.lines().filter(|l| l.starts_with("vt ")).count(), 3);
        assert!(obj.ends_with("f 1/1 2/2 3/3\n"));
        assert!(
            model_preview(&triangle(3))
                .unwrap_err()
                .contains("triangle index")
        );
    }

    #[test]
    fn rigid_triangle_and_invalid_indices() {
        let root = std::env::temp_dir().join(format!("shinemap-smd-{}", std::process::id()));
        let dir = root.join("Textures");
        fs::create_dir_all(&dir).unwrap();
        fs::create_dir_all(root.join("models")).unwrap();
        let file = root.join("models/Test.smd");
        let mut room = parse_map(include_bytes!("../../tests/fixtures/room.map")).unwrap();
        for face in room[0].brushes.iter_mut().flatten() {
            face.material = b"stone";
        }
        room.extend(parse_map(br#"{classname map_model model test.SMD origin "80 80 80" angle 90 angles "1 2 3"}"#).unwrap());
        fs::write(&file, triangle(2)).unwrap();
        let bytes = compile_bsp(&room, Some(&dir)).unwrap();
        let configured = crate::slv::compile_with_assets(
            &room,
            crate::slv::AssetPaths {
                models: Some(&root.join("models")),
                ..Default::default()
            },
            Default::default(),
            Default::default(),
            None,
            None,
        )
        .unwrap();
        assert!(bytes == configured);
        let a = ResourceArchive::parse(&bytes).unwrap();
        let surfaces = lump(&a, "SSurfaces", 1 << 20).unwrap();
        let s = surfaces.as_chunks::<136>().0.iter().last().unwrap();
        assert_eq!((word(s, 8), word(s, 16), word(s, 24)), (3, 3, 3));
        let v = lump(&a, "SVertexes", 1 << 20).unwrap();
        let start = word(s, 12) as usize * 44;
        assert_eq!(
            [0, 4, 8, 12, 16].map(|i| float(&v, start + i)),
            [82., 80., 80., 0., 1.]
        );
        let links = lump(&a, "SLeafFaces", 1 << 20).unwrap();
        assert!(
            links
                .as_chunks::<4>()
                .0
                .iter()
                .any(|r| word(r, 0) as usize == surfaces.len() / 136 - 1)
        );
        assert!(recover_model(&bytes, b"missing.smd").is_err());
        let corrupt = |entry: &str, offset: usize, value: u32| {
            let mut data = lump(&a, entry, 1 << 20).unwrap();
            data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            let damaged = crate::slv::replace_lump(&bytes, &a, entry.as_bytes(), &data).unwrap();
            recover_model(&damaged, b"test.smd").unwrap_err()
        };
        let mesh = surfaces.len() - 136;
        assert!(corrupt("SSurfaces", mesh + 8, 1).contains("ambiguous"));
        assert!(corrupt("SSurfaces", mesh + 12, u32::MAX).contains("mesh vertex"));
        assert!(corrupt("SSurfaces", mesh + 20, u32::MAX).contains("mesh index"));
        assert!(corrupt("SIndexes", word(s, 20) as usize * 4, 3).contains("local mesh index"));
        let recovered = recover_model(&bytes, b"Test.smd").unwrap();
        fs::write(&file, &recovered).unwrap();
        let rebuilt = compile_bsp(&room, Some(&dir)).unwrap();
        let archive = ResourceArchive::parse(&rebuilt).unwrap();
        let verts = lump(&archive, "SVertexes", 1 << 20).unwrap();
        for i in (start..start + 3 * 44).step_by(44) {
            for offset in [0, 4, 8, 12, 16, 28, 32, 36] {
                assert!((float(&v, i + offset) - float(&verts, i + offset)).abs() < 1e-5);
            }
        }
        fs::write(&file, triangle(3)).unwrap();
        assert!(
            compile_bsp(&room, Some(&dir))
                .unwrap_err()
                .contains("triangle index")
        );
        assert!(path(&root, b"../Test.smd").is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
