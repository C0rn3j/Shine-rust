//! SLV map loader and OpenGL 1.1 world renderer for `ShineNative`.

#[cfg(feature = "frontend")]
mod gl;
#[cfg(feature = "frontend")]
mod loader;
#[cfg(feature = "frontend")]
pub(crate) use loader::load_slv_map_with_fog_detail;
mod loader_entities;
#[cfg(feature = "frontend")]
mod loader_materials;
#[cfg(feature = "frontend")]
pub(crate) use loader_entities::pickup_spec_for_classname;
#[cfg(feature = "frontend")]
mod render;
#[cfg(feature = "frontend")]
mod render_portals;
#[cfg(feature = "frontend")]
mod render_surfaces;
mod sim;
mod launch;
pub(crate) mod projectile;
pub use projectile::trace_projectiles;
#[cfg(feature = "frontend")]
mod physics_harness;
#[cfg(feature = "frontend")]
pub use physics_harness::trace_physics;
mod sonic;
pub(crate) use sonic::{EntitySlots, SonicCloud, SonicStage};
mod sim_bots;
mod deviation;
#[cfg(feature = "frontend")]
mod sim_effects;
#[cfg(feature = "frontend")]
mod particles;
#[cfg(feature = "frontend")]
mod sky;
mod types;
#[cfg(feature = "frontend")]
mod view_weapon;
mod weapon_rules;
pub mod save_state;
mod world;
#[cfg(all(test, feature = "frontend"))]
mod shinemap_audit;
#[cfg(all(test, feature = "frontend"))]
mod tests;

#[cfg(feature = "frontend")]
use std::os::raw::c_int;
#[cfg(feature = "frontend")]
use crate::renderer::formats::lightmap;
use crate::renderer::formats::slv::CollisionData;

#[cfg(feature = "frontend")]
use gl::*;
#[cfg(feature = "frontend")]
use loader::*;
use types::*;

pub use loader_entities::{find_map_file_ci, parse_spawn_point, MovementSettings, MOVEMENT_CVAR_NAMES};
#[cfg(feature = "frontend")]
pub use loader::{
    load_slv_map, load_slv_map_with_layers, load_slv_map_with_sky_uploader,
    load_slv_map_with_sky_uploader_and_shift,
};
pub use types::*;
pub use weapon_rules::WEAPON_RULE_CVAR_NAMES;
pub use sim::{HitscanHit, MultiHitscanHit};
pub use world::{load_headless_map, load_headless_map_with_layers, MapWorld};

/// Kept outside the match roster except during the world draw.
#[cfg(feature = "frontend")]
pub(crate) struct LabActor(BotActor, Option<LoadedBotModel>);

#[cfg(feature = "frontend")]
impl LoadedMap {
    // EffectorCompileLayer (2003ced0) sets TEX_FLAG_NO_RES_SCALE for
    // alpha-tested layers. Downsampling changes which fragments pass.
    pub(crate) fn cutout_texture_ids(&self) -> std::collections::HashSet<u32> {
        self.surfaces.iter().filter(|s| s.blend == SurfaceBlend::Cutout)
            .map(|s| s.texture_id).collect()
    }

    #[cfg(test)]
    pub(crate) fn curved_effect_count(&self) -> usize {
        self.curved_effects.borrow().len()
    }

    pub(crate) fn attach_lab_actor(&mut self, actor: LabActor) {
        self.bots.push(actor.0);
        self.bot_models.push(actor.1);
    }

    pub(crate) fn detach_lab_actor(&mut self) -> LabActor {
        LabActor(self.bots.pop().unwrap(), self.bot_models.pop().unwrap())
    }
}

#[cfg(feature = "frontend")]
pub struct LoadedMap {
    pub world: MapWorld,
    surfaces: Vec<LoadedSurface>,
    // Stable BSP order within each depth pass. Breakage and LOD remain dynamic.
    fog_equal: Vec<usize>,
    overlay_surfaces: Vec<usize>,
    detail_surfaces: Vec<usize>,
    opaque_surfaces: Vec<usize>,
    translucent_surfaces: Vec<usize>,
    portal_surfaces: Vec<usize>,
    flare_surfaces: Vec<usize>,
    inline_brush_surfaces: Vec<usize>,
    wall_occluder_candidates: Vec<usize>,
    has_sky_surface: bool,
    procedural_texture_ids: Vec<u32>,
    liquid_colors: std::collections::HashMap<usize, [f32; 3]>,
    fog_only: Vec<usize>,
    sky: Option<SkyPreview>,
    fog_texture: u32,
    view_fogs: Vec<BspFogVolume>,
    owned_textures: Vec<u32>,
    purple_fire: Option<std::cell::RefCell<(u32, crate::renderer::fire::PurpleFloorFire)>>,
    blue_fire: Option<std::cell::RefCell<(u32, crate::renderer::fire::DeskFire, u32)>>,
    red_fire: Option<std::cell::RefCell<(u32, crate::renderer::fire::DeskFire, u32)>>,
    spark_procedures: std::cell::RefCell<Vec<(u32, crate::renderer::fire::GenericSparkFire)>>,
    live_spark_rng: std::cell::RefCell<Option<crate::renderer::fire::ProcedureRandom>>,
    procedure_leaves: Vec<(usize, Vec<u32>)>,
    queue_faces: Vec<(usize, u32, i32, bool)>,
    live_spark_start: std::cell::Cell<bool>,
    water_procedures: std::cell::RefCell<Vec<(u32, crate::renderer::water::WaterProcedure)>>,
    deferred_water_binds: std::cell::RefCell<Option<(Vec<(u32, u32)>, f32)>>,
    lava_source_updated: std::cell::Cell<bool>,
    lava: Option<std::cell::RefCell<(u32, crate::renderer::lava::LavaPreview)>>,
    load_view: [f32; 3],
    demo_procedures: bool,
    world_procedure_ids: Vec<u32>,
    inline_procedures: Vec<InlineProcedure>,
    pub(crate) demo_mirror_model: Option<String>,
    pub(crate) demo_brush_models: Vec<usize>,
    pub surface_count: usize,
    pub triangle_count: usize,
    particle_sprays: std::cell::RefCell<Vec<ParticleSprayInstance>>,
    demo_spray_templates: std::collections::HashMap<Vec<u8>, (ParticleSprayConfig, u32)>,
    poly_blends: Vec<PolyBlendInstance>,
    sky_planets: Vec<PolyBlendInstance>,
    sun_dir: [f32; 3],
    sun_flare: Vec<SunFlareRenderEntry>,
    world_detail: u8,
    impact_anims: ImpactAnimSet,
    map_effect_flares: Vec<SurfaceFlare>,
    break_spray: Option<(ParticleSprayConfig, u32)>,
    break_flashes: std::cell::RefCell<Vec<BreakFlash>>,
    break_seed: std::cell::Cell<u32>,
    has_intermission_candidates: bool,
    // Shared by scripted sprays and the recorded demo startup sequence.
    spray_rng: std::cell::RefCell<crate::engine::runtime::MsvcrtRandom>,
    spray_alpha: std::cell::RefCell<Vec<f32>>,
    locked_pvs_pos: std::cell::Cell<Option<[f32; 3]>>,
    sonic_preshot_start: std::cell::Cell<Option<f32>>,
    light_styles: Vec<LightStyleState>,
    animated_light_styles: std::collections::HashMap<i32, Vec<[f32; 3]>>,
    base_lightmaps: Vec<Vec<u8>>,
    lightmap_ids: Vec<u32>,
    no_mipmaps_textures: Vec<u32>,
    style_atlases: Option<lightmap::StyleAtlases>,
    lightmap_style_refs: Vec<Vec<usize>>,
    animated_style_faces: Vec<(usize, usize)>,
    placement_ticks: Vec<std::cell::Cell<Option<i64>>>,
    lightmaps_dirty: std::cell::Cell<bool>,
    last_light_styles_opt: std::cell::Cell<[bool; 2]>,
    last_lightstyle_tick: std::cell::Cell<i64>,
    debris_model: Option<LoadedPickupModel>,
    gib_models: Vec<LoadedPickupModel>,
    robot_gib_models: Vec<LoadedPickupModel>,
    cartridge_model: Option<LoadedPickupModel>,
    grenade_model: Option<LoadedPickupModel>,
    rocket_model: Option<LoadedPickupModel>,
    debris_fragments: std::cell::RefCell<Vec<DebrisFragment>>,
    pub(crate) replay_brass: Vec<[f32; 12]>,
    pub(crate) replay_dlights: Vec<([f32; 3], f32, [f32; 3])>,
    pub(crate) replay_smoke: Vec<ReplaySmokeSprite>,
    pending_brass_sounds: std::cell::RefCell<Vec<[f32; 3]>>,
    pending_gib_sounds: std::cell::RefCell<Vec<[f32; 3]>>,
    world_effects: std::cell::RefCell<Vec<MovingWorldEffect>>,
    curved_effects: std::cell::RefCell<Vec<CurvedSpriteEffect>>,
    screen_blood_until: std::cell::Cell<f32>,
    screen_blood_amount: std::cell::Cell<f32>,
    screen_blood_offset: std::cell::Cell<[f32; 2]>,
    smoke_grey_sp_textures: Vec<u32>,
    smoke_debris_sp_textures: Vec<u32>,
    dlight_spot_texture: u32,
    detail_mask: u32,
    smoke_puffs: std::cell::RefCell<Vec<SmokeTrailPuff>>,
    last_flare_time: std::cell::Cell<f32>,
    corona_frame: std::cell::Cell<u64>,
    pickup_models: Vec<LoadedPickupModel>,
    pickup_simple_icons: std::collections::HashMap<&'static str, u32>,
    torch_model: Option<LoadedPickupModel>,
    torches: Vec<([f32; 3], f32, f32)>,
    trees: Vec<TreeMesh>,
    ctf_flag_models: [Option<LoadedFlagModel>; 2],
    dom_mark_models: [Option<LoadedFlagModel>; 3],
    hand_models: [Option<HeldWeaponModel>; 9],
    local_player_model: Option<LoadedBotModel>,
    local_player_anim: std::cell::RefCell<PlayerAnimState>,
    local_player_anim_time: std::cell::Cell<f32>,
    local_player_prev_fire_age: std::cell::Cell<Option<f32>>,
    bot_models: Vec<Option<LoadedBotModel>>,
    visibility: Option<crate::renderer::formats::slv::BspVisibility>,
    light_grid: Option<crate::renderer::formats::slv::BspLightGrid>,
    surface_marks: std::cell::RefCell<Vec<SurfaceMark>>,
    hb_waves: std::cell::RefCell<Vec<ExpandingSurfaceWave>>,
    demo_smd_models: std::collections::HashMap<String, Option<DemoModel>>,
    pub demo_entities: Vec<DemoRenderEntity>,
}

#[cfg(feature = "frontend")]
impl std::ops::Deref for LoadedMap {
    type Target = MapWorld;
    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.world
    }
}

#[cfg(feature = "frontend")]
impl std::ops::DerefMut for LoadedMap {
    #[inline]
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.world
    }
}

#[cfg(feature = "frontend")]
impl LoadedMap {
    /// Clears all spawned bots and their loaded 3D models.
    pub fn clear_bots(&mut self) {
        self.world.bots.clear();
        self.bot_models.clear();
    }
}

#[cfg(feature = "frontend")]
enum DemoModel {
    Rigid(LoadedPickupModel),
    Player(LoadedBotModel),
}

#[cfg(feature = "frontend")]
#[derive(Clone, Debug)]
pub struct DemoRenderEntity {
    suppress_shadow: bool,
    damage_levels: [u8; 8],
    pub model_name: String,
    pub origin: [f32; 3],
    pub yaw: f32,
    number: u16,
    spawn_count: u8,
    time: f32,
    weapon: usize,
    muzzle_flash: bool,
    death: Option<crate::engine::demo::death::DeathPose>,
    animation: Option<Box<PlayerAnimState>>,
}

#[cfg(all(test, feature = "frontend"))]
#[test]
fn recorded_item_spin_uses_presentation_time_and_wraps() {
    use crate::engine::demo::object_state::ObjectState;
    let angle = |kind, flags, time| {
        let mut obj = ObjectState { number: 9, fields: [0; 54] };
        obj.fields[0] = kind;
        obj.fields[28] = flags;
        DemoRenderEntity::from_snapshot(&obj, "level/shotgun.smd", [0.; 3], 30., time,
            None, None, &mut []).yaw
    };
    assert_eq!(angle(3, 0x0100_0000, 3.072), 210.);
    assert_eq!(angle(3, 0x0100_0000, 2.048), 30.);
    assert_eq!(angle(3, 0, 3.072), 30.);
    assert_eq!(angle(0, 0x0100_0000, 3.072), 30.);
}

#[cfg(feature = "frontend")]
struct InlineProcedure {
    model: usize,
    id: u32,
    lo: [f32; 3],
    hi: [f32; 3],
    translation: Option<[f32; 3]>,
}

#[cfg(feature = "frontend")]
impl LoadedMap {
    fn mirror_model(&self) -> Option<&LoadedBotModel> {
        if self.demo_procedures {
            return match self.demo_smd_models.get(self.demo_mirror_model.as_ref()?)?.as_ref()? {
                DemoModel::Player(model) => Some(model),
                _ => None,
            };
        }
        self.local_player_model.as_ref().or_else(|| self.bot_models.iter().flatten().next())
    }

    pub(crate) fn reset_demo_brush_visibility(&mut self) {
        for p in &mut self.inline_procedures { p.translation = None; }
    }

    pub(crate) fn submit_demo_brush(&mut self, model: usize, translation: [f32; 3]) {
        for p in self.inline_procedures.iter_mut().filter(|p| p.model == model) {
            p.translation = Some(translation);
        }
    }
}

#[cfg(feature = "frontend")]
impl DemoRenderEntity {
    #[cfg(test)]
    pub(crate) fn firing_pose(&self) -> bool {
        self.muzzle_flash && self.animation.as_ref().is_some_and(|a| a.upper_state() == UpperAnimState::Firing)
    }

    /// The snapshot iterator supplies entities in ascending number order.
    /// Keep a controller per visible actor, independent of the shared mesh.
    pub(super) fn from_snapshot(
        obj: &crate::engine::demo::object_state::ObjectState,
        model_name: &str,
        origin: [f32; 3],
        yaw: f32,
        time: f32,
        shot: Option<crate::engine::demo::fire::Shot>,
        death: Option<crate::engine::demo::death::DeathPose>,
        previous: &mut [Self],
    ) -> Self {
        let weapon = usize::from(obj.weapon());
        let yaw = if obj.entity_type() == 3 && obj.render_fx() & 0x0100_0000 != 0 {
            spinning_item_yaw(yaw, time)
        } else { yaw };
        let mut entity = Self {
            // CEntityNetState.nPowerup_bits at byte 172, checked by 1000f5d0.
            suppress_shadow: obj.fields[47] & 0x20 != 0,
            damage_levels: std::array::from_fn(|i| obj.fields[32+i].min(2) as u8),
            model_name: model_name.to_owned(), origin, yaw, number: obj.number,
            spawn_count: obj.spawn_count(), time, weapon, animation: None, death,
            muzzle_flash: shot.is_some_and(|s| s.age(f64::from(time)) < 0.132),
        };
        // Type 2 is the observed live player kind in enter-sp-2bots.
        if obj.entity_type() != 2 || death.is_some() { return entity; }
        if let Ok(index) = previous.binary_search_by_key(&obj.number, |e| e.number) {
            let old = &mut previous[index];
            let dt = time - old.time;
            let delta: [f32; 3] = std::array::from_fn(|i| origin[i] - old.origin[i]);
            if old.spawn_count == entity.spawn_count && old.model_name == model_name
                && (0.0..=0.25).contains(&dt)
                && delta.iter().map(|d| d * d).sum::<f32>() < 256.0 * 256.0
                && let Some(mut prior) = old.animation.take()
            {
                if dt > 0.0 {
                    prior.step(PlayerAnimInput {
                        velocity: delta.map(|d| d / dt),
                        yaw_deg: yaw, aim_pitch_deg: 0.0, active_weapon: weapon,
                        aiming: false, fired: shot.is_some_and(|s| s.time > old.time),
                        switching: false, switch_progress: None,
                        on_ground: true, jumped: false, crouching: false, water_level: 0,
                    }, dt);
                }
                entity.animation = Some(prior);
                return entity;
            }
        }
        entity.animation = Some(Box::new(PlayerAnimState::new(weapon, yaw)));
        entity
    }
}

#[derive(Clone, Debug)]
pub(super) struct PlayerCorpse {
    pub(super) weapon: Option<usize>,
    pub(super) flow_pending: bool,
    pub(super) feet: [f32; 3],
    pub(super) velocity: [f32; 3],
    pub(super) on_ground: bool,
    pub(super) yaw: f32,
    pub(super) death_time: f32,
    pub(super) despawn_time: f32,
    pub(super) death_variant: u8,
    pub(super) health: i32,
    pub(super) is_robot: bool,
    pub(super) gibbed_now: bool,
    pub(super) bot_model_index: Option<usize>,
    pub(super) body_group_levels: [u8; 8],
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

#[cfg(feature = "frontend")]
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

/// Orthonormal camera basis and horizontal FOV for world-space viewmodel queries.
#[derive(Clone, Copy, Debug)]
pub struct CameraBasis {
    pub eye: [f32; 3],
    pub fwd: [f32; 3],
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub fov_x: f32,
}

/// First-person viewmodel animation pose flags for tag/bone queries.
#[derive(Clone, Copy, Debug)]
pub struct ViewWeaponPose {
    pub fire_elapsed: Option<f32>,
    pub release_elapsed: Option<f32>,
    pub shotgun_reload: bool,
}

impl MapWorld {
    /// Exact OG `AICallback_EE_Main_Think` (`0x100a1c00`) activation gate.
    pub fn ee_mode_active(&self) -> bool {
        crate::engine::ee_logic::ee_is_active(&self.sv_game_type, self.developer_cvar)
    }
}

#[cfg(feature = "frontend")]
impl LoadedMap {
    /// Drains pending gameplay-queued visual side effects (blood splatters, toggled
    /// light styles/flares/sprays/poly-blends, and breakable debris) into client state.
    pub fn flush_world_visual_events(&mut self) {
        let splatters = std::mem::take(&mut self.world.pending_blood_splatters);
        for (pos, dir, robotic) in splatters {
            self.splatter_blood_nearby(pos, dir, robotic);
        }
        let bleed_marks = std::mem::take(&mut self.world.pending_bleed_marks);
        for (pos, is_robot) in bleed_marks {
            let kind = if is_robot { SurfaceMarkKind::Oil } else { SurfaceMarkKind::Blood };
            self.project_surface_mark(pos, [0.0, 0.0, 1.0], 10.0, kind, [1.0; 4]);
        }
        let targets = std::mem::take(&mut self.world.pending_triggered_targets);
        if !targets.is_empty() {
            let mut toggled_light = false;
            for key in targets {
                for pb in &mut self.poly_blends {
                    if pb.targetname.as_deref() == Some(key.as_str()) {
                        pb.enabled = !pb.enabled;
                    }
                }
                for flare in &mut self.map_effect_flares {
                    if flare.targetname.as_deref() == Some(key.as_str()) {
                        flare.enabled = !flare.enabled;
                    }
                }
                for spray in self.particle_sprays.borrow_mut().iter_mut() {
                    if spray.targetname.as_deref() == Some(key.as_str()) {
                        spray.enabled = !spray.enabled;
                    }
                }
                for style in &mut self.light_styles {
                    if style.targetname.as_deref() == Some(key.as_str()) {
                        style.on = !style.on;
                        toggled_light = true;
                    }
                }
            }
            if toggled_light {
                self.lightmaps_dirty.set(true);
            }
        }
        let debris = std::mem::take(&mut self.world.pending_breakable_debris);
        for (origin, count) in debris {
            self.spawn_breakable_debris(origin, count);
        }
    }

    /// Change the filtering of textures owned by this map, without affecting UI textures.
    pub fn sample_light_info_at(&self, pos: [f32; 3], ambient_scale: f32, direct_scale: f32) -> ([f32; 3], [f32; 3], [f32; 3]) {
        self.sample_light_grid_and_dlights_scaled(pos, &[], ambient_scale, direct_scale)
    }

    pub fn set_texture_filter(&self, linear: bool) {
        self.set_texture_filter_options(linear, false, false, false);
    }

    /// Apply texture filtering, mipmap mode, and anisotropic filtering to map-owned textures,
    /// matching OG `SetTextureFilterByName` (`0x200805e0`).
    pub fn set_texture_filter_options(
        &self,
        linear: bool,
        mip_mapping: bool,
        trilinear: bool,
        anisotropic: bool,
    ) {
        const GL_NEAREST: c_int = 0x2600;
        const GL_NEAREST_MIPMAP_NEAREST: c_int = 0x2700;
        const GL_LINEAR_MIPMAP_NEAREST: c_int = 0x2701;
        const GL_LINEAR_MIPMAP_LINEAR: c_int = 0x2703;
        const GL_TEXTURE_MAX_ANISOTROPY_EXT: u32 = 0x84FE;
        let min_filter = if mip_mapping {
            if trilinear {
                GL_LINEAR_MIPMAP_LINEAR
            } else if linear {
                GL_LINEAR_MIPMAP_NEAREST
            } else {
                GL_NEAREST_MIPMAP_NEAREST
            }
        } else if linear {
            GL_LINEAR
        } else {
            GL_NEAREST
        };
        let mag_filter = if linear || trilinear { GL_LINEAR } else { GL_NEAREST };
        let aniso = if anisotropic { 2.0f32 } else { 1.0f32 };
        let supports_aniso = unsafe {
            crate::frontend::gl_backend::has_extension("GL_EXT_texture_filter_anisotropic")
        };
        let lava_id = self.lava.as_ref().map(|c| c.borrow().0);
        let purple_id = self.purple_fire.as_ref().map(|c| c.borrow().0);
        let blue_id = self.blue_fire.as_ref().map(|c| c.borrow().0);
        let red_id = self.red_fire.as_ref().map(|c| c.borrow().0);
        let sparks = self.spark_procedures.borrow();
        let waters = self.water_procedures.borrow();
        unsafe {
            for &id in &self.owned_textures {
                if self.lightmap_ids.contains(&id) {
                    continue;
                }
                let is_procedural = lava_id == Some(id)
                    || purple_id == Some(id)
                    || blue_id == Some(id)
                    || red_id == Some(id)
                    || sparks.iter().any(|(pid, _)| *pid == id)
                    || waters.iter().any(|(pid, _)| *pid == id)
                    || self.no_mipmaps_textures.contains(&id);
                glBindTexture(GL_TEXTURE_2D, id);
                let effective_min = if is_procedural {
                    mag_filter
                } else {
                    let has_mips = {
                        let mut mip1_w: c_int = 0;
                        glGetTexLevelParameteriv(GL_TEXTURE_2D, 1, 0x1000, &mut mip1_w);
                        mip1_w > 0
                    };
                    if has_mips { min_filter } else { mag_filter }
                };
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, effective_min);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, mag_filter);
                if supports_aniso {
                    glTexParameterf(
                        GL_TEXTURE_2D,
                        GL_TEXTURE_MAX_ANISOTROPY_EXT,
                        if is_procedural { 1.0 } else { aniso },
                    );
                }
            }
        }
    }

    /// Rebuild curved Bezier patch meshes when `world_detail` (`0`=High, `1`=Medium, `2`=Low) changes.
    pub fn set_world_detail(&mut self, world_detail: u8) {
        if self.world_detail == world_detail {
            return;
        }
        self.world_detail = world_detail;
        let threshold = crate::renderer::formats::slv_geometry::Geometry::world_detail_curve_subdivisions(world_detail);
        for surf in &mut self.surfaces {
            let Some(src) = &mut surf.patch_source else {
                continue;
            };
            if let Ok(mesh) = crate::renderer::formats::slv_geometry::Geometry::tessellate_patch_grid_adaptive(
                src.width,
                src.height,
                &src.control,
                threshold,
            ) {
                src.grid_width = mesh.grid_width;
                src.grid_height = mesh.grid_height;
                src.row_lod_errors = mesh.row_lod_errors;
                src.col_lod_errors = mesh.col_lod_errors;
                surf.vertices = mesh.vertices;
                surf.indices = mesh.indices;
            }
        }
    }

    /// Recorded players use the same standing bounds and world occlusion as live targets.
    pub(crate) fn demo_target_under_crosshair(&self, start: [f32; 3], dir: [f32; 3]) -> bool {
        let nearest = self.demo_entities.iter()
            .filter(|ent| ent.animation.is_some() && ent.death.is_none())
            .filter_map(|ent| player_ray_distance(start, dir, ent.origin, 2048.0))
            .min_by(f32::total_cmp);
        nearest.is_some_and(|distance| self.trace_ray(start, dir, distance).is_none())
    }

    #[cfg(test)]
    pub(crate) fn demo_brush_translation(&self, model: usize) -> Option<[f32; 3]> {
        self.lifts.iter().find(|l| l.submodel == model).map(Lift::translation)
    }

    /// Inline model numbers identify SLV brushes, independently of SDM
    /// object numbers and the model table's ordering.
    pub(crate) fn apply_demo_brush(&mut self, model: usize, translation: [f32; 3], angles: [f32; 3]) {
        let (portal, was_open, open) = if let Some(lift) = self.lifts.iter_mut().find(|l| l.submodel == model) {
            lift.demo_translation = Some(translation);
            (lift.portal_areas, &mut lift.portal_open, translation.iter().any(|v| v.abs() > 0.001))
        } else if let Some(rot) = self.rotators.iter_mut().find(|r| r.submodel == model) {
            // The map axis includes the reverse flag. Recorded angles
            // already have their sign, so project onto that signed axis.
            let angle = dot3(rot.axis, [angles[2], angles[0], angles[1]]);
            rot.active = false;
            rot.base_angle = angle;
            rot.door_angle = angle;
            (rot.portal_areas, &mut rot.portal_open, angle.abs() > 0.001)
        } else {
            return;
        };
        if *was_open != open {
            *was_open = open;
            if let Some((a, b)) = portal {
                self.area_portals.set_portal(a, b, open);
            }
        }
    }
}

/// Unrolled world axes (forward, right, up). Native yaw zero faces +Y.
/// Shine's recorded pitch is positive down, so forward.z = -sin(pitch).
pub(crate) fn camera_axes(yaw_deg: f32, pitch_deg: f32) -> ([f32; 3], [f32; 3], [f32; 3]) {
    let (sy, cy) = yaw_deg.to_radians().sin_cos();
    let (sp, cp) = pitch_deg.to_radians().sin_cos();
    ([-sy * cp, cy * cp, -sp], [cy, sy, 0.0], [-sy * sp, cy * sp, cp])
}

// ShineEng 10148e70 and RendOGL 20002850 round each axis only on store.
// In particular, deriving right from the rounded forward/up changes the view.
pub(crate) fn view_basis(yaw: f32, pitch: f32, roll: f32) -> [[f32; 3]; 3] {
    let (sy, cy) = f64::from(yaw).to_radians().sin_cos();
    let (sp, cp) = f64::from(pitch).to_radians().sin_cos();
    let (sr, cr) = f64::from(roll).to_radians().sin_cos();
    [
        [cr*sy - sr*sp*cy, -cr*cy - sr*sp*sy, -sr*cp],
        [sr*sy + sp*cr*cy, sp*cr*sy - sr*cy, cr*cp],
        [-cp*cy, -cp*sy, sp],
    ].map(|axis| axis.map(|v| v as f32))
}

#[cfg(feature = "frontend")]
use crate::renderer::formats::resource::WAVE_SINE;

/// Camera and viewport parameters passed to `LoadedMap::render`.
#[derive(Clone, Copy, Debug)]
pub struct RenderCamera {
    pub pos: [f32; 3],
    pub yaw_deg: f32,
    /// Negative looks up, positive looks down (same as SDM view angles).
    pub pitch_deg: f32,
    pub width: i32,
    pub height: i32,
    pub fov: crate::renderer::projection::ViewFov,
}

/// First-person viewmodel and player-movement state passed to `LoadedMap::render`.
#[derive(Clone, Copy, Debug, Default)]
pub struct ViewWeaponFrame {
    /// Absolute client clock for demo sway, independent of map elapsed time.
    pub demo_time: Option<f32>,
    /// Captured forward and up axes, including sub-degree camera roll.
    pub view_axes: Option<[[f32; 3]; 2]>,
    /// Base horizontal `v_fov` cvar (unwarped), matching `ClientQueueFirstPersonWeaponModel`.
    pub base_fov_x: Option<f32>,
    pub active_weapon: usize,
    pub recoil_kick: f32,
    pub fire_elapsed: Option<f32>,
    pub release_elapsed: Option<f32>,
    pub switch: Option<(bool, f32)>,
    pub hand: u8,
    pub gun_offset: [f32; 3],
    pub shotgun_reload: bool,
    pub horizontal_speed: f32,
    pub signed_stride: f32,
    pub muzzle_flash: bool,
    /// Demo-only override matching `ClientQueueWeaponModelAndEffect` (0x100149b0):
    /// `flTime - player_obj->flFire_time <= 0.02`, independent of `ThinkWeaponMachineGun`.
    pub demo_muzzle_dlight: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct RenderOptions {
    pub lightmaps: bool,
    pub full_bright: bool,
    pub sky_texture: bool,
    pub sky_rend_type: bool,
    pub sky_color: [f32; 3],
    pub sky_always: bool,
    pub sky_cull: bool,
    pub vertex_light: bool,
    pub lens_flares: bool,
    pub coronas: bool,
    pub corona_fade: f32,
    pub z_near: f32,
    pub z_far: f32,
    pub light_styles: bool,
    pub flare_light_styles: bool,
    pub tex_procedures: bool,
    pub no_bind_textures: bool,
    pub show_lines: bool,
    pub show_normals: bool,
    pub normals_length: f32,
    pub no_vis: bool,
    pub lock_pvs: bool,
    pub mesh_model_lod_bias: f32,
    pub mot_model_lod_bias: f32,
    pub mot_model_no_deform: bool,
    pub shininess: f32,
    pub custom_offs_viewmodel: bool,
    pub terrains: bool,
    pub bump_mode: u8,
    pub bump_shadowing: bool,
    pub no_mesh_model: bool,
    pub no_mot_model: bool,
    pub no_cull: bool,
    pub face_plane_cull: bool,
    pub draw_world: bool,
    pub draw_objects: bool,
    pub draw_curves: bool,
    pub curve_lod_bias_override: Option<f32>,
    pub no_draw: bool,
    pub lightmap_only: bool,
    pub gl_clear: bool,
    pub polygon_offset_factor: f32,
    pub polygon_offset_units: f32,
    pub wave_scale: f32,
    /// Captured renderer texture-coordinate clock. Defaults to scene time.
    pub material_time: Option<f32>,
    /// Ratio of vertical to horizontal projection scale during underwater replay.
    pub projection_aspect: Option<f32>,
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
    /// Per-alias-group progressive body-damage levels (`0`, `1`, `2`) for the local player model.
    pub third_person_player_damage_levels: [u8; 8],
    pub mirror_player: Option<([f32; 3], f32, [f32; 3], usize)>,
    pub mirror_player_fire_age: Option<f32>,
    pub local_player_on_ground: bool,
    pub local_player_crouching: bool,
    pub local_player_aim_pitch: f32,
    pub local_player_switch_progress: Option<f32>,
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
            sky_cull: true,
            vertex_light: false,
            lens_flares: true,
            coronas: true,
            corona_fade: 8.0,
            z_near: 4.0,
            z_far: 8192.0,
            light_styles: true,
            flare_light_styles: false,
            tex_procedures: true,
            no_bind_textures: false,
            show_lines: false,
            show_normals: false,
            normals_length: 10.0,
            no_vis: false,
            lock_pvs: false,
            mesh_model_lod_bias: 250.0,
            mot_model_lod_bias: 250.0,
            mot_model_no_deform: false,
            shininess: 15.0,
            custom_offs_viewmodel: false,
            terrains: true,
            bump_mode: 1,
            bump_shadowing: false,
            no_mesh_model: false,
            no_mot_model: false,
            no_cull: false,
            face_plane_cull: true,
            draw_world: true,
            draw_objects: true,
            draw_curves: true,
            curve_lod_bias_override: None,
            no_draw: false,
            lightmap_only: false,
            gl_clear: false,
            polygon_offset_factor: -1.0,
            polygon_offset_units: -2.0,
            wave_scale: 1.0,
            material_time: None,
            projection_aspect: None,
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
            third_person_player_damage_levels: [0; 8],
            mirror_player: None,
            mirror_player_fire_age: None,
            local_player_on_ground: true,
            local_player_crouching: false,
            local_player_aim_pitch: 0.0,
            local_player_switch_progress: None,
        }
    }
}
