//! SLV map loader and OpenGL 1.1 world renderer for `ShineNative`.

mod gl;
mod loader;
mod render;
mod sim;
mod types;
#[cfg(test)]
mod tests;

use std::os::raw::c_int;
use crate::renderer::formats::lightmap;
use crate::renderer::formats::slv::CollisionData;

use gl::*;
use loader::*;
use render::*;
use types::*;

pub use loader::{
    find_map_file_ci, load_slv_map, load_slv_map_with_sky_uploader,
    load_slv_map_with_sky_uploader_and_shift, parse_spawn_point,
};
pub use types::*;

pub struct LoadedMap {
    pub name: String,
    /// Worldspawn's initial sv_gravity; dynamic cvar changes are not yet modeled.
    pub gravity: f32,
    pub(super) movement: MovementSettings,
    pub(super) surfaces: Vec<LoadedSurface>,
    pub(super) sky: Option<SkyPreview>,
    pub(super) owned_textures: Vec<u32>,
    pub(super) purple_fire: Option<std::cell::RefCell<(u32, crate::renderer::fire::PurpleFloorFire)>>,
    pub(super) blue_fire: Option<std::cell::RefCell<(u32, crate::renderer::fire::DeskFire, u32)>>,
    pub(super) red_fire: Option<std::cell::RefCell<(u32, crate::renderer::fire::DeskFire, u32)>>,
    pub(super) spark_procedures: std::cell::RefCell<Vec<(u32, crate::renderer::fire::GenericSparkFire)>>,
    pub(super) water_procedures: std::cell::RefCell<Vec<(u32, crate::renderer::water::WaterProcedure)>>,
    pub(super) lava: Option<std::cell::RefCell<(u32, crate::renderer::lava::LavaPreview)>>,
    pub(super) collision: CollisionData,
    pub(super) patch_collision: Vec<crate::renderer::formats::patch_collision::PatchCollision>,
    pub(super) first_node: i32,
    pub spawn_pos: [f32; 3],
    pub spawn_yaw: f32,
    pub bot_spawns: Vec<([f32; 3], f32)>,
    pub(super) team_spawns: [Vec<([f32; 3], f32)>; 2],
    pub(super) spawn_cursors: [std::cell::Cell<usize>; 3],
    pub ctf_bases: Option<[[f32; 3]; 2]>,
    pub dom_points: Vec<DominationPoint>,
    pub dom_scores: [i32; 2],
    pub(super) bot_patrol_graph: Vec<crate::engine::bot_logic::PatrolPoint>,
    pub surface_count: usize,
    pub triangle_count: usize,
    pub jumppads: Vec<JumpPadTrigger>,
    pub teleports: Vec<TeleportTrigger>,
    pub(super) teleporter_sprays: std::cell::RefCell<Vec<TeleporterSpray>>,
    pub(super) teleporter_effect_texture: u32,
    pub(super) particle_sprays: std::cell::RefCell<Vec<ParticleSprayInstance>>,
    pub(super) poly_blends: Vec<PolyBlendInstance>,
    pub(super) sky_planets: Vec<PolyBlendInstance>,
    pub(super) sun_dir: [f32; 3],
    pub(super) sun_flare: Vec<SunFlareRenderEntry>,
    pub(super) sky_texture_infos: Vec<bool>,
    pub(super) world_detail: u8,
    pub(super) impact_anims: ImpactAnimSet,
    pub(super) map_effect_flares: Vec<SurfaceFlare>,
    pub(super) break_spray: Option<(ParticleSprayConfig, u32)>,
    pub(super) break_flashes: std::cell::RefCell<Vec<BreakFlash>>,
    pub(super) break_seed: std::cell::Cell<u32>,
    pub hurts: Vec<HurtTrigger>,
    pub(super) gravity_triggers: Vec<GravityTrigger>,
    pub(super) gravity_controls: Vec<RotatorTrigger>,
    pub(super) lifts: Vec<Lift>,
    pub(super) rotators: Vec<RotatingBrush>,
    pub(super) rotator_time: f32,
    pub(super) rotator_triggers: Vec<RotatorTrigger>,
    pub(super) effect_triggers: Vec<EffectTrigger>,
    pub(super) trigger_relays: Vec<TriggerRelay>,
    pub(super) pending_triggers: Vec<PendingTrigger>,
    pub(super) rotator_damage_cooldown: f32,
    pub(super) rotator_one_shots: Vec<(String, [f32; 3])>,
    pub(super) area_portals: AreaPortalGraph,
    pub(super) locked_pvs_pos: std::cell::Cell<Option<[f32; 3]>>,
    pub(super) sonic_preshot_start: std::cell::Cell<Option<f32>>,
    pub(super) light_styles: Vec<LightStyleState>,
    pub(super) base_lightmaps: Vec<Vec<u8>>,
    pub(super) lightmap_ids: Vec<u32>,
    pub(super) no_mipmaps_textures: Vec<u32>,
    pub(super) style_atlases: Option<lightmap::StyleAtlases>,
    pub(super) lightmap_style_refs: Vec<Vec<usize>>,
    pub(super) lightmaps_dirty: std::cell::Cell<bool>,
    pub(super) last_light_styles_opt: std::cell::Cell<bool>,
    pub(super) breakables: Vec<BreakableBrush>,
    pub(super) target_speakers: Vec<TargetSpeaker>,
    pub(super) surface_materials: Vec<Option<SurfaceMaterial>>,
    pub(super) last_break_sound: Option<String>,
    pub(super) powerup_respawned: bool,
    pub(super) debris_model: Option<LoadedPickupModel>,
    pub(super) gib_models: Vec<LoadedPickupModel>,
    pub(super) cartridge_model: Option<LoadedPickupModel>,
    pub(super) grenade_model: Option<LoadedPickupModel>,
    pub(super) rocket_model: Option<LoadedPickupModel>,
    pub(super) debris_fragments: std::cell::RefCell<Vec<DebrisFragment>>,
    pub(super) pending_brass_sounds: std::cell::RefCell<Vec<[f32; 3]>>,
    pub(super) world_effects: std::cell::RefCell<Vec<MovingWorldEffect>>,
    pub(super) curved_effects: std::cell::RefCell<Vec<CurvedSpriteEffect>>,
    pub(super) screen_blood_until: std::cell::Cell<f32>,
    pub(super) smoke_trail_texture: u32,
    pub(super) dlight_spot_texture: u32,
    pub(super) smoke_puffs: std::cell::RefCell<Vec<SmokeTrailPuff>>,
    pub(super) last_flare_time: std::cell::Cell<f32>,
    pub(super) pickup_models: Vec<LoadedPickupModel>,
    pub pickups: Vec<PickupItem>,
    pub(super) torch_model: Option<LoadedPickupModel>,
    pub(super) torches: Vec<([f32; 3], f32, f32)>,
    pub(super) trees: Vec<TreeMesh>,
    pub(super) ctf_flag_models: [Option<LoadedFlagModel>; 2],
    pub(super) dom_mark_models: [Option<LoadedFlagModel>; 3],
    pub(super) hand_models: [Option<HeldWeaponModel>; 9],
    pub(super) local_player_model: Option<LoadedBotModel>,
    pub(super) bot_models: Vec<Option<LoadedBotModel>>,
    pub bots: Vec<BotActor>,
    pub(super) visibility: Option<crate::renderer::formats::slv::BspVisibility>,
    pub(super) light_grid: Option<crate::renderer::formats::slv::BspLightGrid>,
    pub(super) surface_marks: std::cell::RefCell<Vec<SurfaceMark>>,
    pub(super) last_time: std::cell::Cell<f32>,
}

// Approximate the original leaf-linked curve objects for static world geometry.
// Movers and special material elements are excluded pending their own semantics.
pub(super) fn world_patch_collision(geometry: &crate::renderer::formats::slv_geometry::Geometry,
    collision: &CollisionData, first_node: i32, submodels: &[crate::renderer::formats::slv::Submodel])
    -> Vec<crate::renderer::formats::patch_collision::PatchCollision>
{
    use crate::renderer::formats::patch_collision::{prepare_grid, PatchCollision};
    let mut surface_indices = std::collections::BTreeSet::new();
    let mut visited = vec![false; collision.nodes.len()];
    let mut pending = vec![first_node];
    while let Some(node) = pending.pop() {
        if node >= 0 {
            let Some(seen) = visited.get_mut(node as usize) else { continue };
            if *seen { continue; }
            *seen = true;
            pending.extend(collision.nodes[node as usize].children);
        } else if let Some(leaf) = collision.leaves.get((!node) as usize) {
            let (Ok(first), Ok(count)) = (usize::try_from(leaf.first_leaf_face), usize::try_from(leaf.leaf_face_count)) else { continue };
            if let Some(end) = first.checked_add(count) {
                if let Some(faces) = geometry.leaf_faces.get(first..end) { surface_indices.extend(faces.iter().copied()); }
            }
        }
    }
    surface_indices.into_iter().filter_map(|index| {
        let surface = geometry.surfaces.get(index)?;
        if surface.kind != 2 || submodels.iter().skip(1).any(|model| {
            let [_, start, count] = model.source_words;
            start >= 0 && count > 0 && (index as i64) >= i64::from(start) && (index as i64) < i64::from(start) + i64::from(count)
        }) { return None; }
        let info = geometry.texture_info.get(usize::try_from(surface.texture_info).ok()?)?;
        if info.flags & 4 != 0 { return None; }
        let width = u32::from_le_bytes(surface.disk_record[128..132].try_into().ok()?) as usize;
        let height = u32::from_le_bytes(surface.disk_record[132..136].try_into().ok()?) as usize;
        let points: Vec<_> = geometry.vertices.get(surface.vertex_range.clone())?.iter().map(|v| v.position).collect();
        PatchCollision::from_grid(&prepare_grid(width, height, &points).ok()?)
    }).collect()
}

impl Drop for LoadedMap {
    fn drop(&mut self) {
        if !self.owned_textures.is_empty() {
            unsafe {
                glDeleteTextures(self.owned_textures.len() as c_int, self.owned_textures.as_ptr());
            }
            self.owned_textures.clear();
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RenderOptions {
    pub lightmaps: bool,
    pub full_bright: bool,
    pub sky_texture: bool,
    pub sky_rend_type: bool,
    pub sky_color: [f32; 3],
    pub sky_always: bool,
    pub lens_flares: bool,
    pub coronas: bool,
    pub corona_fade: f32,
    pub z_near: f32,
    pub z_far: f32,
    pub light_styles: bool,
    pub tex_procedures: bool,
    pub no_bind_textures: bool,
    pub show_lines: bool,
    pub show_normals: bool,
    pub no_vis: bool,
    pub lock_pvs: bool,
    pub mesh_model_lod_bias: f32,
    pub no_mesh_model: bool,
    pub no_cull: bool,
    pub draw_world: bool,
    pub no_draw: bool,
    pub wave_scale: f32,
    pub detail_textures: bool,
    pub detail_distance: f32,
    pub detail_scale: f32,
    pub detail_nums: u32,
    pub portals: bool,
    pub portals_recursive: bool,
    pub trees: bool,
    pub show_fog: bool,
    pub fog_quality_high: bool,
    pub two_part_fog: bool,
    pub dynamic_lights: bool,
    pub smooth_dlights: bool,
    pub model_lighting: bool,
    pub ambient_light_scale: f32,
    pub direct_light_scale: f32,
    pub particles: bool,
    pub show_blood: bool,
    pub show_weapon: bool,
    pub bullet_marks: bool,
    pub simple_items: bool,
    pub brass_trail: bool,
    pub water_splashes: bool,
    pub show_shadows: bool,
    pub enhanced_shadows: bool,
    pub bump_mapping: bool,
    pub compressed_textures: bool,
    pub hw_lights: bool,
    pub smoke_trails: bool,
    pub player_powerup_bits: u32,
    pub team_game: bool,
    pub domination_active: bool,
    pub damage_roll_deg: f32,
    pub view_bob_pitch_roll_up: [f32; 3],
    pub view_run_pitch_roll: [f32; 2],
    pub third_person_player: Option<([f32; 3], f32, [f32; 3], usize)>,
    pub third_person_player_death: Option<(f32, usize, bool)>,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            lightmaps: true,
            full_bright: false,
            sky_texture: true,
            sky_rend_type: true,
            sky_color: [0.0, 0.0, 0.0],
            sky_always: false,
            lens_flares: true,
            coronas: true,
            corona_fade: 8.0,
            z_near: 4.0,
            z_far: 8192.0,
            light_styles: true,
            tex_procedures: true,
            no_bind_textures: false,
            show_lines: false,
            show_normals: false,
            no_vis: false,
            lock_pvs: false,
            mesh_model_lod_bias: 250.0,
            no_mesh_model: false,
            no_cull: false,
            draw_world: true,
            no_draw: false,
            wave_scale: 1.0,
            detail_textures: true,
            detail_distance: 200.0,
            detail_scale: 8.0,
            detail_nums: 2,
            portals: true,
            portals_recursive: false,
            trees: true,
            show_fog: true,
            fog_quality_high: false,
            two_part_fog: false,
            dynamic_lights: true,
            smooth_dlights: false,
            model_lighting: true,
            ambient_light_scale: 0.5,
            direct_light_scale: 1.0,
            particles: true,
            show_blood: true,
            show_weapon: true,
            bullet_marks: true,
            simple_items: false,
            brass_trail: true,
            water_splashes: true,
            show_shadows: true,
            enhanced_shadows: false,
            bump_mapping: false,
            compressed_textures: false,
            hw_lights: false,
            smoke_trails: false,
            player_powerup_bits: 0,
            team_game: false,
            domination_active: false,
            damage_roll_deg: 0.0,
            view_bob_pitch_roll_up: [0.0, 0.0, 0.0],
            view_run_pitch_roll: [0.0, 0.0],
            third_person_player: None,
            third_person_player_death: None,
        }
    }
}

