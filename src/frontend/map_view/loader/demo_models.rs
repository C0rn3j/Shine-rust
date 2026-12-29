//! Demo SMD model loading and face-variant/wall-tint/lava-source loader helpers.

use std::collections::HashMap;
use std::path::Path;
use crate::renderer::formats::effector::EffectorScriptIndex;
use crate::renderer::formats::resource::ShaderColorMode;
use super::super::types::*;
use super::super::*;

impl LoadedMap {
    /// Returns whether a demo `.smd` model path has already been attempted/cached.
    pub fn has_demo_smd_model(&self, model_name: &str) -> bool {
        self.demo_smd_models.contains_key(&model_name.to_ascii_lowercase())
    }

    pub fn no_mipmaps_textures(&self) -> &[u32] {
        &self.no_mipmaps_textures
    }

    /// Loads and caches a single recorded demo `.smd` model under `data_dir/models/`.
    /// Any uploaded GL texture is registered in `owned_textures` for automatic cleanup.
    pub fn load_demo_smd_model<F: FnMut(&[u8]) -> Option<u32>>(
        &mut self,
        data_dir: &Path,
        model_name: &str,
        upload_texture: F,
    ) -> bool {
        let layers = crate::engine::custom_maps::DataLayers::single(data_dir.to_path_buf());
        self.load_demo_smd_model_with_layers(&layers, model_name, upload_texture)
    }

    pub fn load_demo_smd_model_with_layers<F: FnMut(&[u8]) -> Option<u32>>(
        &mut self,
        layers: &crate::engine::custom_maps::DataLayers,
        model_name: &str,
        mut upload_texture: F,
    ) -> bool {
        let key = model_name.to_ascii_lowercase();
        if let Some(existing) = self.demo_smd_models.get(&key) {
            return existing.is_some();
        }
        let mut parts: Vec<&str> = vec!["models"];
        for seg in model_name.split(['/', '\\']) {
            if seg.is_empty() || seg == "." || seg == ".." {
                continue;
            }
            parts.push(seg);
        }
        if parts.len() <= 1 || !key.ends_with(".smd") {
            self.demo_smd_models.insert(key, None);
            return false;
        }
        let scripts = EffectorScriptIndex::scan_directories(&layers.roots).ok();
        if let ["models", dir, file] = parts.as_slice()
            && dir.eq_ignore_ascii_case("players")
            && let Some(stem) = file.get(..file.len().saturating_sub(4))
            && let Some((player, texture)) = super::sim::load_player_model_for_team_layered(
                layers, stem.as_bytes(), false, None, scripts.as_ref(), &mut upload_texture,
            )
        {
            if texture != 0 {
                self.owned_textures.push(texture);
                if effector_has_nomipmaps(&player.model.mesh.default_effector, scripts.as_ref())
                    && !self.no_mipmaps_textures.contains(&texture)
                {
                    self.no_mipmaps_textures.push(texture);
                }
            }
            self.demo_smd_models.insert(key, Some(super::DemoModel::Player(player)));
            return true;
        }
        let loaded = layers.find_relative_file_ci(&parts)
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|bytes| crate::renderer::formats::smd::SmdModelData::parse(&bytes).ok())
            .map(|mut mesh| {
                mesh.prepare_rigid_player_preview();
                let texture_id = resolve_smd_texture_name(&mesh.default_effector, scripts.as_ref())
                    .and_then(|tex_name| upload_texture(&tex_name))
                    .unwrap_or(0);
                if texture_id != 0 {
                    self.owned_textures.push(texture_id);
                    if effector_has_nomipmaps(&mesh.default_effector, scripts.as_ref())
                        && !self.no_mipmaps_textures.contains(&texture_id)
                    {
                        self.no_mipmaps_textures.push(texture_id);
                    }
                }
                let lighting_diffuse = effector_uses_lighting_diffuse(&mesh.default_effector, scripts.as_ref());
                LoadedPickupModel { mesh, texture_id, lighting_diffuse, cull_mode: 2 }
            });
        let ok = loaded.is_some();
        self.demo_smd_models.insert(key, loaded.map(super::DemoModel::Rigid));
        ok
    }
}

pub(super) fn register_face_variants(next: &mut u32, faces: &[usize], lightmap: impl Fn(usize) -> i32,
                          mut assign: impl FnMut(usize, u32)) {
    let mut variants = HashMap::new();
    for &i in faces.iter().rev() {
        let rank = variants.entry(lightmap(i)).or_insert_with(|| {
            *next += 1;
            *next
        });
        assign(i, *rank);
    }
}

#[test]
fn face_variants_register_in_reverse_and_share_only_within_effector() {
    let mut next = 0;
    let mut ranks = [0; 5];
    for group in [&[0, 2, 3, 4][..], &[1][..]] {
        register_face_variants(&mut next, group, |i| [4, 4, 5, 4, -1][i],
            |i, rank| ranks[i] = rank);
    }
    assert_eq!(ranks, [2, 4, 3, 2, 1]);
}

// Fixed RGB generators supply byte colors to the vertex batch. Alpha has
// its own generator and may be replaced per vertex (e.g. VertDecay).
pub(super) fn wall_tint(mut tint: [f32; 4], mode: ShaderColorMode, alpha: ShaderColorMode) -> [f32; 4] {
    // RgbGen Fixed can supply the fourth component without AlphaGen.
    if matches!(alpha, ShaderColorMode::Fixed)
        || matches!((mode, alpha), (ShaderColorMode::Fixed, ShaderColorMode::Identity))
    {
        tint[3] = f32::from((tint[3] * 255.0) as u8) / 255.0;
    }
    if matches!(mode, ShaderColorMode::Fixed) {
        for channel in &mut tint[..3] {
            *channel = f32::from((*channel * 255.0) as u8) / 255.0;
        }
    }
    tint
}

#[test]
fn fixed_wall_rgb_truncates_before_modulation() {
    let tint = [0.1, 0.5, 0.07, 0.75];
    use ShaderColorMode::{Fixed, Identity};
    assert_eq!(wall_tint(tint, Fixed, Identity), [25.0 / 255.0, 127.0 / 255.0, 17.0 / 255.0, 191.0 / 255.0]);
    assert_eq!(wall_tint(tint, Identity, Identity), tint);
    assert_eq!(wall_tint(tint, Identity, Fixed), [0.1, 0.5, 0.07, 191.0 / 255.0]);
}

pub(super) fn link_shared_lava_sources(
    materials: &mut [Option<(u32, SurfaceBlend)>],
    textures: &HashMap<Vec<u8>, u32>,
    procedures: &HashMap<(Vec<u8>, &'static str), u32>,
) -> Vec<bool> {
    let mut shared = vec![false; materials.len()];
    for ((source, procedure), &id) in procedures {
        if *procedure != "water::lava01" || id == 0 { continue; }
        let Some(&ordinary) = textures.get(source) else { continue };
        if ordinary == id { continue; }
        for (i, entry) in materials.iter_mut().enumerate() {
            let Some((texture, _)) = entry else { continue };
            if *texture == ordinary {
                *texture = id;
                shared[i] = true;
            }
        }
    }
    shared
}

#[test]
fn shared_lava_source_keeps_procedure_and_blend() {
    let textures = HashMap::from([(b"liquids/lava01".to_vec(), 7)]);
    let mut procedures = HashMap::new();
    let mut materials = [Some((7, SurfaceBlend::Alpha(1.0))), None, Some((8, SurfaceBlend::Opaque))];
    let shared = link_shared_lava_sources(&mut materials, &textures, &procedures);
    assert_eq!(materials[0], Some((7, SurfaceBlend::Alpha(1.0))));
    assert_eq!(shared, vec![false, false, false]);

    procedures.insert((b"liquids/lava01".to_vec(), "water::lava01"), 8);
    let shared = link_shared_lava_sources(&mut materials, &textures, &procedures);
    assert_eq!(materials, [Some((8, SurfaceBlend::Alpha(1.0))), None, Some((8, SurfaceBlend::Opaque))]);
    assert_eq!(shared, vec![true, false, false]);
}

