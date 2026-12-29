use super::resource::ResourceArchive;

/// Omit only triangles wholly owned by a disabled rigid bone.
pub fn face_in_vertex_range(face: [u16; 3], range: (usize, usize)) -> bool {
    let (first, count) = range;
    face.iter().all(|&v| (v as usize).checked_sub(first).is_some_and(|i| i < count))
}

#[derive(Debug, Clone)]
pub struct SmdModelData {
    /// Optional approximate static skeleton; invalid hierarchy does not prevent mesh loading.
    pub skeleton: Option<super::skeleton::Skeleton>,
    pub rigid_player_preview: bool,
    pub default_effector: Vec<u8>,
    pub scale: f32,
    pub vertices: Vec<[f32; 3]>,
    /// Per-vertex normals parsed from `MVertexes` `+0x0c..+0x18` (`AppendSmdSectionStride32Records` 0x20014070).
    pub normals: Vec<[f32; 3]>,
    /// Bone-local converted vertices retained for per-instance rigid posing.
    pub rigid_source_vertices: Option<Vec<[f32; 3]>>,
    /// Bone-local converted normals retained for per-instance rigid posing.
    pub rigid_source_normals: Option<Vec<[f32; 3]>>,
    pub texcoords: Vec<[f32; 2]>,
    pub faces: Vec<([u16; 3], [u16; 3])>,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub radius: f32,
}

fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_i16(bytes: &[u8], offset: usize) -> i16 {
    i16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([bytes[offset], bytes[offset + 1], bytes[offset + 2], bytes[offset + 3]])
}

fn read_f32(bytes: &[u8], offset: usize) -> f32 {
    f32::from_le_bytes([bytes[offset], bytes[offset + 1], bytes[offset + 2], bytes[offset + 3]])
}

impl SmdModelData {
    /// Whole-mesh approximation: per-group overrides and per-bone divergence
    /// are not applied. Unsupported selections retain the preview fallback.
    pub fn preview_effector(&self, selection: u8) -> &[u8] {
        self.skeleton.as_ref()
            .filter(|_| self.rigid_player_preview)
            .and_then(|s| s.common_materials.get((selection & 0x1f) as usize))
            .and_then(Option::as_deref)
            .unwrap_or(&self.default_effector)
    }

    /// Approximate player bind pose. Returns false without modifying the mesh
    /// when hierarchy or vertex ownership is unsupported.
    pub fn prepare_rigid_player_preview(&mut self) -> bool {
        let Some(skeleton) = &self.skeleton else { return false; };
        let Ok(vertices) = skeleton.rigid_vertices(&self.vertices) else { return false; };
        if vertices.is_empty() { return false; }
        // RendOGL BuildSmdModelFromSections (20016b80) computes model bounds from
        // UpdateSmdBoneHierarchyTransforms (pose_matrices::<true>) with x87
        // extended-precision accumulation before rounding each coordinate to f32.
        let bounds_vertices = skeleton
            .pose_bones
            .as_deref()
            .and_then(|bones| {
                let zero = vec![([0.0f32; 3], [0.0f32; 3]); bones.len()];
                super::skeleton::smd_pose::pose_matrices::<true>(bones, &zero).ok()
            })
            .and_then(|mats| {
                if mats.len() != skeleton.vertex_ranges.len() {
                    return None;
                }
                let mut out = self.vertices.clone();
                for (m, &(first, count)) in mats.iter().zip(&skeleton.vertex_ranges) {
                    let end = first.checked_add(count).filter(|&n| n <= out.len())?;
                    for i in first..end {
                        let p = self.vertices[i];
                        out[i] = std::array::from_fn(|axis| {
                            (f64::from(p[0]) * f64::from(m[axis])
                                + f64::from(p[1]) * f64::from(m[4 + axis])
                                + f64::from(p[2]) * f64::from(m[8 + axis])
                                + f64::from(m[12 + axis])) as f32
                        });
                    }
                }
                Some(out)
            });
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        let mut radius_sq = 0.0f32;
        for p in bounds_vertices.as_deref().unwrap_or(&vertices) {
            for axis in 0..3 {
                min[axis] = min[axis].min(p[axis]);
                max[axis] = max[axis].max(p[axis]);
            }
            radius_sq = radius_sq.max(p.iter().map(|v| v * v).sum());
        }
        if let Some(material) = &skeleton.first_material { self.default_effector = material.clone(); }
        if let Ok(normals) = skeleton.rigid_normals(&self.normals) {
            self.rigid_source_normals = Some(std::mem::replace(&mut self.normals, normals));
        }
        self.rigid_source_vertices = Some(std::mem::replace(&mut self.vertices, vertices));
        self.bounds_min = min;
        self.bounds_max = max;
        self.radius = radius_sq.sqrt();
        self.rigid_player_preview = true;
        true
    }

    /// Bounds after the model-space rotation used when drawing SMDs.
    pub fn render_bounds(&self) -> ([f32; 3], [f32; 3]) {
        if self.rigid_player_preview { return (self.bounds_min, self.bounds_max); }
        (
            [self.bounds_min[0], self.bounds_min[2], -self.bounds_max[1]],
            [self.bounds_max[0], self.bounds_max[2], -self.bounds_min[1]],
        )
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        Self::parse_for_model(bytes, false)
    }

    pub(crate) fn parse_view_weapon(bytes: &[u8]) -> Result<Self, String> {
        // FinalizeSmdModelCoordinates swizzles the stored normals without
        // normalizing them. Sphere-map UV generation uses those exact values.
        Self::parse_for_model(bytes, true)
    }

    fn parse_for_model(bytes: &[u8], view_weapon: bool) -> Result<Self, String> {
        let archive = ResourceArchive::parse(bytes).map_err(|e| format!("invalid SMD archive: {e:?}"))?;
        let info = archive
            .read(b"MModelInfo", 4096)
            .map_err(|e| format!("MModelInfo read error: {e:?}"))?
            .ok_or_else(|| "missing MModelInfo".to_string())?;
        if info.len() != 0xa4 && info.len() != 0xa8 {
            return Err(format!("unexpected MModelInfo size {}", info.len()));
        }
        if read_u32(&info, 0x40) != 1 {
            return Err("unsupported SMD version".into());
        }
        let vertex_count = read_i16(&info, 0x44).max(0) as usize;
        let texcoord_count = read_i16(&info, 0x46).max(0) as usize;
        let face_count = read_i16(&info, 0x4a).max(0) as usize;
        let raw_scale = read_f32(&info, 0xa0);
        let scale = if raw_scale == 0.0 || !raw_scale.is_finite() { 1.0 } else { raw_scale };
        let effector_slice = &info[0x5c..0x9c.min(info.len())];
        let eff_end = effector_slice.iter().position(|&b| b == 0).unwrap_or(effector_slice.len());
        let default_effector = effector_slice[..eff_end].to_vec();

        let v_bytes = archive
            .read(b"MVertexes", 4 * 1024 * 1024)
            .map_err(|e| format!("MVertexes read error: {e:?}"))?
            .ok_or_else(|| "missing MVertexes".to_string())?;
        if v_bytes.len() / 0x28 != vertex_count {
            return Err(format!("MVertexes size mismatch: {} vs {}", v_bytes.len(), vertex_count));
        }
        let mut vertices = Vec::with_capacity(vertex_count);
        let mut normals = Vec::with_capacity(vertex_count);
        let mut bounds_min = [f32::MAX; 3];
        let mut bounds_max = [f32::MIN; 3];
        for i in 0..vertex_count {
            let off = i * 0x28;
            let raw_x = read_f32(&v_bytes, off) * scale;
            let raw_y = read_f32(&v_bytes, off + 4) * scale;
            let raw_z = read_f32(&v_bytes, off + 8) * scale;
            // FinalizeSmdModelCoordinates converts SMD (x, y, z) -> Shine (-z, -x, y).
            let p = [-raw_z, -raw_x, raw_y];
            for k in 0..3 {
                if p[k] < bounds_min[k] { bounds_min[k] = p[k]; }
                if p[k] > bounds_max[k] { bounds_max[k] = p[k]; }
            }
            vertices.push(p);
            let raw_nx = read_f32(&v_bytes, off + 0x0c);
            let raw_ny = read_f32(&v_bytes, off + 0x10);
            let raw_nz = read_f32(&v_bytes, off + 0x14);
            let n = [-raw_nz, -raw_nx, raw_ny];
            let nlen = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            normals.push(if nlen.is_finite() && nlen > 1e-8 {
                if view_weapon { n } else { n.map(|v| v / nlen) }
            } else {
                [0.0, 0.0, 1.0]
            });
        }
        if vertices.is_empty() {
            bounds_min = [0.0; 3];
            bounds_max = [0.0; 3];
        }
        let mut max_r2 = 0.0f32;
        for p in &vertices {
            let r2 = p[0] * p[0] + p[1] * p[1] + p[2] * p[2];
            if r2 > max_r2 { max_r2 = r2; }
        }
        let radius = max_r2.sqrt();

        let tc_bytes = archive
            .read(b"MTexCoords", 4 * 1024 * 1024)
            .map_err(|e| format!("MTexCoords read error: {e:?}"))?
            .ok_or_else(|| "missing MTexCoords".to_string())?;
        if tc_bytes.len() / 8 != texcoord_count {
            return Err(format!("MTexCoords size mismatch: {} vs {}", tc_bytes.len(), texcoord_count));
        }
        let mut texcoords = Vec::with_capacity(texcoord_count);
        for i in 0..texcoord_count {
            let off = i * 8;
            texcoords.push([read_f32(&tc_bytes, off), 1.0 - read_f32(&tc_bytes, off + 4)]);
        }

        let f_bytes = archive
            .read(b"MFaces", 4 * 1024 * 1024)
            .map_err(|e| format!("MFaces read error: {e:?}"))?
            .ok_or_else(|| "missing MFaces".to_string())?;
        if f_bytes.len() / 0x10 != face_count {
            return Err(format!("MFaces size mismatch: {} vs {}", f_bytes.len(), face_count));
        }
        let mut faces = Vec::with_capacity(face_count);
        for i in 0..face_count {
            let off = i * 0x10;
            // MFaces 16-byte entry: 3 vertex u16s (+0..+6), 3 texcoord u16s (+6..+12)
            let v_idx = [read_u16(&f_bytes, off), read_u16(&f_bytes, off + 2), read_u16(&f_bytes, off + 4)];
            let t_idx = [read_u16(&f_bytes, off + 6), read_u16(&f_bytes, off + 8), read_u16(&f_bytes, off + 10)];
            faces.push((v_idx, t_idx));
        }

        Ok(Self {
            skeleton: super::skeleton::Skeleton::parse_for_model(bytes, view_weapon).ok(),
            rigid_player_preview: false,
            default_effector,
            scale,
            vertices,
            normals,
            rigid_source_vertices: None,
            rigid_source_normals: None,
            texcoords,
            faces,
            bounds_min,
            bounds_max,
            radius,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shipped_first_person_weapons_use_rigid_geometry_when_available() {
        let root = std::path::Path::new("../NMG/HTT/Data/models");
        if !root.exists() { return; }
        for weapon in ["pistol", "machinegun", "shotgun", "glauncher", "rifle",
            "rlauncher", "hyperblaster", "supersonic", "elektra"] {
            let path = root.join(weapon).join(format!("{weapon}.smd"));
            if !path.exists() { continue; }
            let mut model = super::SmdModelData::parse(&std::fs::read(&path).unwrap()).unwrap();
            let raw = model.vertices.clone();
            let raw_normals = model.normals.clone();
            assert!(model.prepare_rigid_player_preview(), "{}", path.display());
            assert_ne!(model.vertices, raw, "{}", path.display());
            assert!(model.vertices.iter().flatten().all(|v| v.is_finite()));
            let src_normals = model.rigid_source_normals.as_deref().expect("rigid_source_normals");
            assert_eq!(src_normals, raw_normals.as_slice(), "{}", path.display());
            let skel = model.skeleton.as_ref().unwrap();
            let pose_bones = skel.pose_bones.as_ref().unwrap();
            let zero_anim = vec![([0.0f32; 3], [0.0f32; 3]); pose_bones.len()];
            let mats = super::super::skeleton::pose_matrices(pose_bones, &zero_anim).unwrap();
            let posed_n = skel.rigid_normals_from_matrices(src_normals, &mats).unwrap();
            assert_eq!(posed_n.len(), model.normals.len());
            for (a, b) in posed_n.iter().zip(&model.normals) {
                let len = (a[0]*a[0] + a[1]*a[1] + a[2]*a[2]).sqrt();
                assert!((len - 1.0).abs() < 1e-4, "non-unit normal in {}: {len}", path.display());
                for k in 0..3 {
                    assert!((a[k] - b[k]).abs() < 1e-3, "normal mismatch in {}: {a:?} vs {b:?}", path.display());
                }
            }
        }
    }
    #[test]
    fn shipped_hand_models_support_rigid_preview_when_available() {
        let dir = std::path::Path::new("../NMG/HTT/Data/models/hands");
        if !dir.exists() { return; }
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| !e.eq_ignore_ascii_case("smd")) { continue; }
            let mut model = super::SmdModelData::parse(&std::fs::read(&path).unwrap()).unwrap();
            assert!(model.prepare_rigid_player_preview(), "{}", path.display());
            assert!(!model.vertices.is_empty());
            let name = format!("models/hands/{}", path.file_name().unwrap().to_string_lossy());
            let range = model.skeleton.as_ref().unwrap().shipped_hand_flash_range(name.as_bytes()).unwrap();
            if range.1 > 0 {
                assert!(model.faces.iter().any(|(face, _)| super::face_in_vertex_range(*face, range)), "{}", path.display());
                assert!(model.faces.iter().any(|(face, _)| !super::face_in_vertex_range(*face, range)), "{}", path.display());
            }
        }
    }
    #[test]
    fn omitted_bone_range_requires_all_three_vertices() {
        assert!(super::face_in_vertex_range([10, 11, 12], (10, 3)));
        assert!(!super::face_in_vertex_range([9, 10, 11], (10, 3)));
        assert!(!super::face_in_vertex_range([10, 11, 13], (10, 3)));
        assert!(!super::face_in_vertex_range([0, 0, 0], (usize::MAX, 2)));
    }
    use super::*;

    #[test]
    fn render_bounds_rotate_all_smds_before_entity_orientation() {
        for effector in [b"desk_modef".as_slice(), b"pickup".as_slice()] {
            let model = SmdModelData {
                skeleton: None,
                rigid_player_preview: false,
                default_effector: effector.to_vec(),
                scale: 1.0,
                vertices: vec![],
                normals: vec![],
                rigid_source_vertices: None,
                rigid_source_normals: None,
                texcoords: vec![],
                faces: vec![],
                bounds_min: [-1.0, -2.0, -3.0],
                bounds_max: [4.0, 5.0, 6.0],
                radius: 0.0,
            };
            assert_eq!(model.render_bounds(), ([-1.0, -3.0, -5.0], [4.0, 6.0, 2.0]));
        }
    }

    #[test]
    fn parses_desk_logo_smd_when_supplied() {
        let Some(data_dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else {
            return;
        };
        let path = std::path::PathBuf::from(data_dir).join("models").join("DeskLogo.smd");
        let bytes = std::fs::read(&path).expect("read DeskLogo.smd");
        let model = SmdModelData::parse(&bytes).expect("parse DeskLogo.smd");
        assert_eq!(model.vertices.len(), 40);
        assert_eq!(model.texcoords.len(), 81);
        assert_eq!(model.faces.len(), 60);
        assert!(model.radius > 0.0);
        let (min, max) = model.render_bounds();
        assert_eq!(min[2], -model.bounds_max[1]);
        assert_eq!(max[2], -model.bounds_min[1]);
        for (vi, ti) in &model.faces {
            assert!(vi.iter().all(|&v| (v as usize) < model.vertices.len()));
            assert!(ti.iter().all(|&t| (t as usize) < model.texcoords.len()));
        }
    }

    #[test]
    fn shipped_player_rigid_preview_when_available() {
        let path = std::path::Path::new("../NMG/HTT/Data/models/players/ron.smd");
        if !path.exists() { return; }
        let mut model = SmdModelData::parse(&std::fs::read(path).unwrap()).unwrap();
        let before = model.vertices.clone();
        assert!(model.prepare_rigid_player_preview());
        assert_ne!(before, model.vertices);
        assert_eq!(model.default_effector, b"ron_green0");
        assert_eq!(model.preview_effector(3), b"ron_blue0");
        assert_eq!(model.preview_effector(0x83), b"ron_blue0");
        assert_eq!(model.preview_effector(31), b"ron_green0");
        let script = std::path::Path::new("../NMG/HTT/Data/Effectors/RudyBear/Player.ses");
        if script.exists() {
            let mut index = crate::renderer::formats::effector::EffectorScriptIndex::default();
            index.add_script_bytes(&std::fs::read(script).unwrap()).unwrap();
            let effector = crate::renderer::formats::effector::parse_ui_effector_body(index.get("ron_green0").unwrap()).unwrap();
            assert_eq!(effector.texture_name.as_deref(), Some(&b"player/makskin"[..]));
        }
        assert_eq!(model.render_bounds(), (model.bounds_min, model.bounds_max));
        assert!(model.bounds_max[2] - model.bounds_min[2] > model.bounds_max[1] - model.bounds_min[1]);
    }

    #[test]
    fn fatality_pickup_bounds_use_x87_pose_accumulation() {
        let Some(data_dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else {
            return;
        };
        let path = std::path::PathBuf::from(data_dir).join("models/level/fatality.smd");
        let bytes = std::fs::read(&path).expect("read fatality.smd");
        let mut model = SmdModelData::parse_view_weapon(&bytes).expect("parse fatality.smd");
        assert!(model.prepare_rigid_player_preview());
        let skel = model.skeleton.as_ref().unwrap();
        let bones = skel.pose_bones.as_deref().unwrap();
        let zero = vec![([0.0f32; 3], [0.0f32; 3]); bones.len()];
        let mats = super::super::skeleton::smd_pose::pose_matrices::<true>(bones, &zero).unwrap();
        let src = model.rigid_source_vertices.as_deref().unwrap();
        let mut exp_min = [f32::INFINITY; 3];
        let mut exp_max = [f32::NEG_INFINITY; 3];
        for (m, &(first, count)) in mats.iter().zip(&skel.vertex_ranges) {
            for &p in &src[first..first + count] {
                for axis in 0..3 {
                    let v = (f64::from(p[0]) * f64::from(m[axis])
                        + f64::from(p[1]) * f64::from(m[4 + axis])
                        + f64::from(p[2]) * f64::from(m[8 + axis])
                        + f64::from(m[12 + axis])) as f32;
                    exp_min[axis] = exp_min[axis].min(v);
                    exp_max[axis] = exp_max[axis].max(v);
                }
            }
        }
        assert_eq!(model.bounds_min, exp_min);
        assert_eq!(model.bounds_max, exp_max);
    }
}
