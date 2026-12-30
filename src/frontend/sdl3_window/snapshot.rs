//! Headless OpenGL render-parity snapshot runner.

use std::path::PathBuf;
use super::*;

#[cfg(not(target_os = "emscripten"))]
pub use crate::frontend::gl_backend::GlBackendKind;

#[cfg(not(target_os = "emscripten"))]
pub struct RenderSnapshotShot {
    pub gun_offset: [f32; 3],
    pub horizontal_speed: f32,
    pub signed_stride: f32,
    pub view_axes: Option<[[f32; 3]; 2]>,
    pub projection_aspect: Option<f32>,
    pub material_time: Option<f32>,
    pub vfov: Option<f32>,
    pub name: String,
    pub pos: [f32; 3],
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub time_sec: f32,
}

#[cfg(not(target_os = "emscripten"))]
pub struct RenderSnapshotConfig {
    /// Empty saves every shot. Filtering affects readback only, never simulation.
    pub save_shots: std::collections::HashSet<String>,
    pub replay_frames: bool,
    pub spawn_draw: bool,
    pub mirror_player: Option<(String, i32)>,
    pub sonic_at: Option<[f32; 3]>,
    pub lab_scenario: Option<String>,
    pub lab_trace: Option<PathBuf>,
    pub lab_spray_rng: Option<(String, Vec<u32>)>,
    pub lab_spray_draws: Option<(String, Vec<u32>)>,
    pub data_dir: PathBuf,
    pub custom_maps_dirs: Vec<PathBuf>,
    pub map_name: String,
    pub backend: crate::frontend::gl_backend::GlBackendKind,
    pub width: i32,
    pub height: i32,
    pub out_dir: PathBuf,
    pub shots: Vec<RenderSnapshotShot>,
    pub portals: bool,
    pub portals_recursive: bool,
    pub detail_textures: bool,
    pub show_fog: bool,
    pub coronas: bool,
    pub sky_texture: bool,
    pub lightmaps: bool,
    pub mip_mapping: bool,
    pub sky_quality_high: bool,
    pub bump_mapping: bool,
    pub enhanced_shadows: bool,
    pub smoke_trails: bool,
    pub show_weapon: bool,
    pub gamma: f32,
}

/// Renders one or more deterministic camera snapshots of a map using the requested
/// OpenGL backend (`Legacy` GL 1.1 or `Modern` GL 3.3 Core / WebGL 2.0 shim), saving
/// RGBA PNGs and asserting zero GL errors. Used for automated Legacy vs Modern/WebGL
/// visual parity testing.
#[cfg(not(target_os = "emscripten"))]
pub fn render_parity_snapshots(cfg: RenderSnapshotConfig) -> Result<(), String> {
    let width = cfg.width.max(64);
    let height = cfg.height.max(64);
    std::fs::create_dir_all(&cfg.out_dir)
        .map_err(|e| format!("failed to create {}: {e}", cfg.out_dir.display()))?;

    let title_c = CString::new("ShineNative Parity Snapshot").unwrap();
    unsafe {
        #[cfg(target_os = "windows")]
        win_sdl3::api()?;
        if !SDL_Init(SDL_INIT_VIDEO) {
            return Err(format!("SDL_Init failed: {}", sdl_error_string()));
        }
        SDL_GL_SetAttribute(SDL_GL_ALPHA_SIZE, 0);
        SDL_GL_SetAttribute(SDL_GL_DOUBLEBUFFER, 1);
        SDL_GL_SetAttribute(SDL_GL_DEPTH_SIZE, 24);
        SDL_GL_SetAttribute(SDL_GL_STENCIL_SIZE, 8);
        if cfg.backend == crate::frontend::gl_backend::GlBackendKind::Modern {
            SDL_GL_SetAttribute(SDL_GL_CONTEXT_PROFILE_MASK, SDL_GL_CONTEXT_PROFILE_CORE);
            SDL_GL_SetAttribute(SDL_GL_CONTEXT_MAJOR_VERSION, 3);
            SDL_GL_SetAttribute(SDL_GL_CONTEXT_MINOR_VERSION, 3);
        }
        let window = SDL_CreateWindow(title_c.as_ptr(), width, height, SDL_WINDOW_OPENGL);
        if window.is_null() {
            let err = sdl_error_string();
            SDL_Quit();
            return Err(format!("SDL_CreateWindow failed: {err}"));
        }
        let gl_context = SDL_GL_CreateContext(window);
        if gl_context.is_null() {
            let err = sdl_error_string();
            SDL_DestroyWindow(window);
            SDL_Quit();
            return Err(format!("SDL_GL_CreateContext failed: {err}"));
        }
        if let Err(err) = crate::frontend::gl_backend::init(cfg.backend, |name| {
            SDL_GL_GetProcAddress(name.as_ptr().cast())
        }) {
            SDL_GL_DestroyContext(gl_context);
            SDL_DestroyWindow(window);
            SDL_Quit();
            return Err(format!("gl_backend::init failed: {err}"));
        }

        let result = (|| -> Result<(), String> {
            let maps_dir = cfg.data_dir.join("Maps");
            let (slv_path, layers) = if let Some(og_path) = crate::frontend::map_view::find_map_file_ci(&maps_dir, &cfg.map_name) {
                (og_path, crate::engine::custom_maps::DataLayers::single(cfg.data_dir.clone()))
            } else {
                let roots = if cfg.custom_maps_dirs.is_empty() {
                    crate::engine::custom_maps::discover_custom_map_roots(Some(&cfg.data_dir), None)
                } else {
                    cfg.custom_maps_dirs.clone()
                };
                let packs = crate::engine::custom_maps::discover_custom_maps(&roots);
                let pack = packs
                    .iter()
                    .find(|p| p.matches_query(&cfg.map_name))
                    .ok_or_else(|| format!("map '{}' not found in {} or custom maps", cfg.map_name, maps_dir.display()))?;
                (pack.slv_path.clone(), pack.data_layers(&cfg.data_dir))
            };
            let tex_dirs = {
                let found = layers.find_relative_dirs_ci(&["Textures"]);
                if found.is_empty() {
                    vec![cfg.data_dir.join("Textures")]
                } else {
                    found
                }
            };
            let upload_opts = TextureUploadOptions {
                half_resolution: false,
                generate_mipmaps: cfg.mip_mapping,
                simple_mipmaps: false,
                compressed: false,
            };
            let sky_opts = TextureUploadOptions {
                half_resolution: !cfg.sky_quality_high,
                generate_mipmaps: false,
                simple_mipmaps: false,
                compressed: false,
            };
            let mut map = crate::frontend::map_view::load_slv_map_with_layers(
                &slv_path,
                Some(&layers),
                |name| upload_rgba_texture_from_dirs(&tex_dirs, name, true, upload_opts).map(|t| t.id),
                Some(|name: &[u8]| {
                    upload_rgba_texture_from_dirs(&tex_dirs, name, true, sky_opts).map(|t| t.id)
                }),
                0,
                DEFAULT_LIGHTMAP_SHIFT,
            )?;
            if let Some((model, color)) = &cfg.mirror_player {
                let skins = player_skin_texture_candidates(model.as_bytes(), *color, None);
                if !map.load_local_player_model_with_layers(&layers, model.as_bytes(), false, None, |name| {
                    skins.iter().map(|s| s.as_bytes()).chain([name]).find_map(|tex|
                        upload_rgba_texture_from_dirs(&tex_dirs, tex, true, upload_opts).map(|t| t.id))
                }) {
                    return Err(format!("Could not load mirror player {model}"));
                }
            }
            map.apply_mode_pickup_rules(&crate::frontend::map_view::WeaponRulesOverrides::default());
            map.set_texture_filter_options(true, cfg.mip_mapping, false, false);

            // Drain any benign startup query errors before rendering shots.
            while crate::frontend::gl_backend::glGetError() != 0 {}

            let mut gamma_post = GammaPostProcess::default();
            let mut cur_proc_time = 0.0f32;
            let mut rgba_buf = vec![0u8; (width as usize) * (height as usize) * 4];
            let mut flipped = vec![0u8; rgba_buf.len()];
            let row_bytes = (width as usize) * 4;

            let mut burst_pending = cfg.sonic_at;
            // Standalone Sonic snapshots also start after the player spawn.
            if cfg.replay_frames || cfg.sonic_at.is_some() {
                map.prime_spawn_alpha();
            }
            if let Some(pos) = cfg.sonic_at {
                map.spawn_sonic_cloud(pos, 3.0);
            }
            let mut lab_driver = cfg
                .lab_scenario
                .as_deref()
                .map(|spec| lab_scenario::LabScenarioDriver::new(spec, cfg.lab_trace.as_deref()))
                .transpose()?;
            if let Some(driver) = lab_driver.as_mut() {
                driver.prepare_map(&mut map, &layers, |name| {
                    upload_rgba_texture_from_dirs(&tex_dirs, name, true, upload_opts).map(|t| t.id)
                });
            }
            for (shot_idx, shot) in cfg.shots.iter().enumerate() {
                if let Some((name, draws)) = &cfg.lab_spray_draws {
                    map.set_spray_replay_draws(name.as_bytes(), *draws.get(shot_idx).ok_or("missing spray draw count")?);
                }
                if let Some((name, seeds)) = &cfg.lab_spray_rng {
                    map.set_spray_replay_seed(name.as_bytes(), *seeds.get(shot_idx).ok_or("missing spray seed")?);
                }
                if shot.time_sec >= 0.1 && let Some(pos) = burst_pending.take() {
                    map.spawn_world_effect(crate::frontend::map_view::WorldEffectKind::ShockWave, pos, None, 0.1);
                }
                let (lab_projectiles, lab_impacts) = lab_driver
                    .as_mut()
                    .map(|d| d.step(&mut map, shot_idx, shot.time_sec, cfg.replay_frames, cfg.smoke_trails))
                    .unwrap_or_default();
                // Sparse gallery shots need warmup. A complete live trace already
                // includes every presented frame, including the first after load.
                if !cfg.replay_frames && shot.time_sec > cur_proc_time {
                    let mut t = cur_proc_time + 0.04;
                    while t < shot.time_sec - 1e-4 {
                        map.advance_procedural_textures(t);
                        t += 0.04;
                    }
                }
                if cfg.replay_frames && shot_idx == 0 && cfg.spawn_draw {
                    map.begin_live_procedures();
                }
                map.advance_procedural_textures(shot.time_sec);
                cur_proc_time = cur_proc_time.max(shot.time_sec);

                let vp = (0, 0, width, height);
                let (mut ww, mut wh, mut pw, mut ph) = (0, 0, 0, 0);
            if SDL_GetWindowSize(window, &mut ww, &mut wh)
                && SDL_GetWindowSizeInPixels(window, &mut pw, &mut ph)
                && ww > 0 && wh > 0 && pw > 0 && ph > 0
            {
                let (vx, vy, vw, vh) = game_viewport((width, height), (ww, wh), (pw, ph));
                glViewport(vx, vy, vw, vh);
            } else {
                glViewport(0, 0, width, height);
            }
                let use_gamma = (cfg.gamma - 1.0).abs() > 1e-3;
                let gamma_fbo_active = use_gamma && gamma_post.begin_scene(vp);

                let opts = crate::frontend::map_view::RenderOptions {
                    local_player_aim_pitch: shot.pitch_deg,
                    mirror_player: cfg.mirror_player.as_ref().map(|_| {
                        if let Some(pose) = lab_driver.as_ref().and_then(|d| d.mirror_pose(&map, shot_idx)) {
                            return pose;
                        }
                        // Live shots record the bobbing eye, not the standing origin.
                        // Estimate the latter from the floor for stationary DM starts.
                        let mut feet = shot.pos;
                        let mut end = feet;
                        end[2] -= 96.0;
                        let distance = map.trace_world_box(feet, end, [0.; 3], [0.; 3])
                            .ok().filter(|hit| !hit.start_solid && hit.fraction < 1.)
                            .map_or(crate::frontend::map_view::PLAYER_EYE_HEIGHT, |hit| 96. * hit.fraction);
                        feet[2] -= distance;
                        (feet, shot.yaw_deg, [0.; 3], 0)
                    }),
                    material_time: shot.material_time,
                    projection_aspect: shot.projection_aspect,
                    // Live RendOGL projection[14] = -4.000977 at far 8192.
                    z_near: if cfg.replay_frames { 2.0 } else { 4.0 },
                    lightmaps: cfg.lightmaps,
                    sky_texture: cfg.sky_texture,
                    coronas: cfg.coronas,
                    portals: cfg.portals,
                    portals_recursive: cfg.portals_recursive,
                    detail_textures: cfg.detail_textures,
                    detail_distance: DEFAULT_DETAIL_DISTANCE,
                    detail_scale: DEFAULT_DETAIL_SCALE,
                    detail_nums: 2,
                    show_fog: cfg.show_fog,
                    enhanced_shadows: cfg.enhanced_shadows,
                    smoke_trails: cfg.smoke_trails,
                    show_weapon: cfg.show_weapon,
                    tex_procedures: true,
                    ..Default::default()
                };
                let fov = match shot.vfov {
                    Some(vfov) => {
                        let aspect = shot
                            .projection_aspect
                            .map(f64::from)
                            .unwrap_or_else(|| f64::from(width.max(1)) / f64::from(height.max(1)));
                        crate::renderer::projection::ViewFov::from_vertical(vfov, aspect)
                    }
                    None => crate::renderer::projection::ViewFov::from_horizontal(
                        crate::renderer::projection::DEFAULT_HORIZONTAL_FOV,
                        width,
                        height,
                    ),
                };
                map.render(
                    crate::frontend::map_view::RenderCamera {
                        pos: shot.pos,
                        yaw_deg: shot.yaw_deg,
                        pitch_deg: shot.pitch_deg,
                        width,
                        height,
                        fov,
                    },
                    shot.time_sec,
                    crate::frontend::map_view::ViewWeaponFrame {
                        gun_offset: shot.gun_offset,
                        horizontal_speed: shot.horizontal_speed,
                        signed_stride: shot.signed_stride,
                        view_axes: shot.view_axes,
                        switch: cfg.spawn_draw.then(|| {
                            let elapsed = shot.time_sec - cfg.shots[0].time_sec;
                            let duration = crate::frontend::map_view::weapon_switch_duration(
                                0, true, map.view_weapon_frame_time(0));
                            (0.0..duration).contains(&elapsed).then_some((true, elapsed))
                        }).flatten(),
                        ..Default::default()
                    },
                    &lab_projectiles,
                    &lab_impacts,
                    None,
                    opts,
                );

                if use_gamma {
                    glDisable(GL_DEPTH_TEST);
                    glDepthMask(0);
                    glMatrixMode(GL_PROJECTION);
                    glLoadIdentity();
                    glOrtho(0.0, width as f64, height as f64, 0.0, -1.0, 1.0);
                    glMatrixMode(GL_MODELVIEW);
                    glLoadIdentity();
                    if gamma_fbo_active {
                        gamma_post.end_scene_and_apply(vp, width as f32, height as f32, cfg.gamma);
                    } else {
                        gamma_post.apply(vp, width as f32, height as f32, cfg.gamma);
                    }
                    glDepthMask(1);
                    glEnable(GL_DEPTH_TEST);
                }

                crate::frontend::gl_backend::flush_frame();
                let gl_err = crate::frontend::gl_backend::glGetError();
                if gl_err != 0 {
                    return Err(format!(
                        "OpenGL error {gl_err:#x} during shot '{}' ({:?})",
                        shot.name, cfg.backend
                    ));
                }

                if !cfg.save_shots.is_empty() && !cfg.save_shots.contains(&shot.name) {
                    continue;
                }
                glReadPixels(
                    0,
                    0,
                    width,
                    height,
                    GL_RGBA,
                    GL_UNSIGNED_BYTE,
                    rgba_buf.as_mut_ptr().cast(),
                );
                for y in 0..(height as usize) {
                    let src_row = (height as usize - 1 - y) * row_bytes;
                    let dst_row = y * row_bytes;
                    flipped[dst_row..dst_row + row_bytes]
                        .copy_from_slice(&rgba_buf[src_row..src_row + row_bytes]);
                }

                let out_path = cfg.out_dir.join(format!("{}.png", shot.name));
                let file = std::fs::File::create(&out_path)
                    .map_err(|e| format!("failed to create {}: {e}", out_path.display()))?;
                let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width as u32, height as u32);
                encoder.set_color(png::ColorType::Rgba);
                encoder.set_depth(png::BitDepth::Eight);
                let mut writer = encoder
                    .write_header()
                    .map_err(|e| format!("png header write failed: {e}"))?;
                writer
                    .write_image_data(&flipped)
                    .map_err(|e| format!("png image write failed: {e}"))?;
            }

            gamma_post.destroy();
            drop(map);
            Ok(())
        })();

        crate::frontend::gl_backend::shutdown();
        SDL_GL_DestroyContext(gl_context);
        SDL_DestroyWindow(window);
        SDL_Quit();
        result
    }
}

