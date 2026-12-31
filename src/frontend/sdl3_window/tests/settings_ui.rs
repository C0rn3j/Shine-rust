//! Settings serialization, display/layout bounds, and INI/TOML round-trip tests.

use crate::engine::startup::Config;

#[test]
fn mouse_controls_round_trip_and_transform_both_axes() {
    let settings = super::super::ControlsSettings { sensitivity: 200, invert_y: true, capture_mouse: false, ..Default::default() };
    let loaded = super::super::ControlsSettings::parse(settings.serialize().as_bytes());
    assert_eq!((loaded.sensitivity, loaded.invert_y, loaded.capture_mouse), (200, true, false));
    let (yaw, pitch) = loaded.look(0.0, 0.0, 10.0, 10.0);
    assert!((yaw + 4.4).abs() < 0.0001);
    assert!((pitch + 4.4).abs() < 0.0001);
    assert_eq!(loaded.look(0.0, -88.0, 0.0, 100.0).1, -89.0);
    let defaults = super::super::ControlsSettings::parse(b"[Controls]\nSensitivity=0\nInvertY=2\nCaptureMouse=no\n");
    assert_eq!((defaults.sensitivity, defaults.invert_y, defaults.capture_mouse), (100, false, true));
    assert_eq!(defaults.look(0.0, 88.0, 0.0, 100.0).1, 89.0);
    let (_, up) = defaults.look(0.0, 0.0, 0.0, -10.0);
    assert!(up < 0.0 && crate::frontend::map_view::camera_axes(0.0, up).0[2] > 0.0);
}

#[test]
fn movement_bindings_swap_conflicts_and_reject_invalid_saved_layouts() {
    let mut settings = super::super::ControlsSettings::default();
    settings.rebind(0, super::super::SDLK_S);
    assert_eq!(settings.keys[0], super::super::SDLK_S);
    assert_eq!(settings.keys[1], super::super::SDLK_W);
    settings.rebind(4, b'q' as u32);
    let restored = super::super::ControlsSettings::parse(settings.serialize().as_bytes());
    assert_eq!(restored.keys, settings.keys);
    let duplicate = super::super::ControlsSettings::parse(b"[Controls]\nForward=115\n");
    assert_eq!(duplicate.keys, super::super::DEFAULT_BINDINGS);
    assert!(!super::super::bindable_key(super::super::SDLK_ESCAPE));
    assert!(!super::super::bindable_key(super::super::SDLK_TAB));
    assert!(!super::super::bindable_key(b'1' as u32));
    assert!(super::super::bindable_key(super::super::SDLK_SPACE));
    assert!(super::super::bindable_key(super::super::SDLK_LCTRL));
    assert!(super::super::bindable_key(super::super::SDLK_RCTRL));
    assert_eq!(super::super::binding_label(super::super::SDLK_LCTRL), "LCtrl");
    assert_eq!(super::super::binding_label(super::super::SDLK_RCTRL), "RCtrl");
    assert_eq!(super::super::DEFAULT_BINDINGS[super::super::ZOOM_BIND_INDEX], super::super::SDLK_V);
    assert_eq!(super::super::BIND_NAMES[super::super::ZOOM_BIND_INDEX], "Zoom");
    settings.rebind(super::super::ZOOM_BIND_INDEX, b'z' as u32);
    let restored_zoom = super::super::ControlsSettings::parse(settings.serialize().as_bytes());
    assert_eq!(restored_zoom.keys[super::super::ZOOM_BIND_INDEX], b'z' as u32);
}

#[test]
fn shine_toml_migrates_legacy_six_key_controls() {
    use super::super::config_toml::ShineConfig;
    use super::super::{SDLK_A, SDLK_C, SDLK_D, SDLK_S, SDLK_SPACE, SDLK_V, SDLK_W, ZOOM_BIND_INDEX};

    // Free V slot gets SDLK_V as the new Zoom binding while keeping custom movement keys.
    let legacy = format!(
        "[controls]\nkeys = [{}, {}, {}, {}, {}, {}]\n",
        b'q' as u32, SDLK_S, SDLK_A, SDLK_D, SDLK_SPACE, SDLK_C
    );
    let loaded = ShineConfig::parse(&legacy);
    assert_eq!(loaded.controls.keys[0], b'q' as u32);
    assert_eq!(loaded.controls.keys[ZOOM_BIND_INDEX], SDLK_V);

    // If V was already bound to one of the six legacy slots, pick a non-conflicting fallback.
    let legacy_conflict = format!(
        "[controls]\nkeys = [{}, {}, {}, {}, {}, {}]\n",
        SDLK_W, SDLK_S, SDLK_A, SDLK_D, SDLK_SPACE, SDLK_V
    );
    let loaded_conflict = ShineConfig::parse(&legacy_conflict);
    assert_eq!(loaded_conflict.controls.keys[5], SDLK_V);
    assert_eq!(loaded_conflict.controls.keys[ZOOM_BIND_INDEX], b'z' as u32);
    assert!(!loaded_conflict.controls.keys[..6].contains(&loaded_conflict.controls.keys[ZOOM_BIND_INDEX]));

    // Seven-key configs round-trip custom Zoom bindings.
    let mut cfg = ShineConfig::default();
    cfg.controls.rebind(ZOOM_BIND_INDEX, b'f' as u32);
    let round_tripped = ShineConfig::parse(&cfg.serialize());
    assert_eq!(round_tripped.controls.keys[ZOOM_BIND_INDEX], b'f' as u32);
}

#[test]
fn crouch_uses_rebound_key_or_unbound_lctrl_and_sets_down_axis() {
    use crate::engine::sim::{CommandButtons, PlayerInputAccumulator};
    use std::collections::HashSet;

    let mut controls = super::super::ControlsSettings::default();
    controls.rebind(5, b'x' as u32);
    let game_opts = super::super::GameOptionsSettings::default();

    // Rebound crouch key (`x`) activates CROUCH and up_move = -1.
    let mut keys = HashSet::from([b'x' as u32]);
    let mut acc = PlayerInputAccumulator::default();
    let (mut yaw, mut pitch) = (0.0, 0.0);
    let cmd = super::super::Sdl3Window::sample_local_command_from_state(
        &keys, &controls, &game_opts, &mut yaw, &mut pitch, false, false, &mut acc, 1.0 / 60.0,
    );
    assert!(cmd.is_active(CommandButtons::CROUCH));
    assert_eq!(cmd.up_move, -1.0);

    // Unbound Left Ctrl also activates CROUCH and up_move = -1.
    keys = HashSet::from([super::super::SDLK_LCTRL]);
    let cmd = super::super::Sdl3Window::sample_local_command_from_state(
        &keys, &controls, &game_opts, &mut yaw, &mut pitch, false, false, &mut acc, 1.0 / 60.0,
    );
    assert!(cmd.is_active(CommandButtons::CROUCH));
    assert_eq!(cmd.up_move, -1.0);

    // If Left Ctrl is rebound to Forward, it no longer triggers CROUCH.
    controls.rebind(0, super::super::SDLK_LCTRL);
    let cmd = super::super::Sdl3Window::sample_local_command_from_state(
        &keys, &controls, &game_opts, &mut yaw, &mut pitch, false, false, &mut acc, 1.0 / 60.0,
    );
    assert!(!cmd.is_active(CommandButtons::CROUCH));
    assert_eq!(cmd.up_move, 0.0);
    assert_eq!(cmd.forward_move, 1.0);
}

#[test]
fn audio_settings_validate_values_and_mute_without_losing_volumes() {
    let defaults = super::super::AudioSettings { music: 75, effects: 65, muted: false, sound_3d: true, reverse_stereo: false, cd_audio: true };
    let settings = super::super::AudioSettings::parse(b"[Audio]\nMusic=20\nEffects=90\nMute=1\n", defaults);
    assert_eq!((settings.music, settings.effects, settings.muted), (20, 90, true));
    assert_eq!(settings.effective(settings.music), 0.0);
    let restored = super::super::AudioSettings::parse(settings.serialize().as_bytes(), defaults);
    assert_eq!((restored.music, restored.effects, restored.muted), (20, 90, true));
    let invalid = super::super::AudioSettings::parse(b"[Audio]\nMusic=101\nEffects=-1\nMute=maybe\n", defaults);
    assert_eq!((invalid.music, invalid.effects, invalid.muted), (75, 65, false));
    assert!((invalid.effective(invalid.effects) - 0.65).abs() < 0.001);
}

#[test]
fn sound_rows_match_controls_and_exclude_gaps() {
    for row in 0..3 {
        let y = 60.0 + row as f32 * 28.0;
        assert_eq!(super::super::audio_row(12.0, y), Some((row, false)));
        assert_eq!(super::super::audio_row(248.0, y + 24.0), Some((row, true)));
        assert_eq!(super::super::audio_row(20.0, y + 26.0), None);
    }
    assert_eq!(super::super::audio_row(20.0, 144.0), None);
    assert_eq!(super::super::audio_row(11.0, 60.0), None);
}

#[test]
fn display_rows_match_visible_controls_and_exclude_gaps() {
    for row in 0..8 {
        let y = 32.0 + row as f32 * 28.0;
        assert_eq!(super::super::display_row(12.0, y), Some((row, false)));
        assert_eq!(super::super::display_row(248.0, y + 24.0), Some((row, true)));
        assert_eq!(super::super::display_row(20.0, y + 26.0), None);
    }
    assert_eq!(super::super::display_row(11.0, 32.0), None);
    assert_eq!(super::super::display_row(249.0, 32.0), None);
    assert_eq!(super::super::display_row(20.0, 256.0), None);
}

#[test]
fn display_settings_round_trip_and_reject_invalid_values() {
    use crate::frontend::gl_backend::GlBackendKind;
    let settings = super::super::DisplaySettings {
        vsync: false,
        linear_filter: false,
        lightmaps: false,
        fov: 110,
        brightness: 130,
        gl_backend: GlBackendKind::Modern,
    };
    let restored = super::super::DisplaySettings::parse(settings.serialize().as_bytes());
    assert!(!restored.vsync);
    assert!(!restored.linear_filter);
    assert!(!restored.lightmaps);
    assert_eq!(restored.fov, 110);
    assert_eq!(restored.brightness, 130);
    assert_eq!(restored.gl_backend, GlBackendKind::Modern);
    let invalid = super::super::DisplaySettings::parse(
        b"[Display]\nVSync=2\nLinearFilter=no\nFOV=900\nBrightness=-1\nRenderer=dx9\n",
    );
    assert!(invalid.vsync);
    assert!(invalid.linear_filter);
    assert_eq!(invalid.fov, 90);
    assert_eq!(invalid.brightness, 100);
    assert_eq!(invalid.gl_backend, GlBackendKind::default_for_platform());
}

#[test]
fn display_settings_are_written_to_the_requested_file() {
    let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("shine-display-{}-{unique}", std::process::id()));
    let path = dir.join("display.ini");
    let settings = super::super::DisplaySettings { brightness: 70, ..Default::default() };
    super::super::save_display_settings(&path, settings).unwrap();
    let restored = super::super::DisplaySettings::parse(&std::fs::read(&path).unwrap());
    assert_eq!(restored.brightness, 70);
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn brightness_to_gamma_matches_shine_ini_scale() {
    assert!((super::super::brightness_to_gamma(50) - 0.5).abs() < 1e-6);
    assert!((super::super::brightness_to_gamma(100) - 1.0).abs() < 1e-6);
    assert!((super::super::brightness_to_gamma(120) - 1.8).abs() < 1e-6);
    assert!((super::super::brightness_to_gamma(150) - 3.0).abs() < 1e-6);
    assert!((super::super::brightness_to_gamma(0) - 0.5).abs() < 1e-6);
    assert!((super::super::brightness_to_gamma(200) - 3.0).abs() < 1e-6);

    for (gamma_str, expected_pct, expected_gamma) in [
        ("0.500000", 50, 0.5),
        ("0.750000", 75, 0.75),
        ("1.000000", 100, 1.0),
        ("1.800000", 120, 1.8),
        ("3.000000", 150, 3.0),
    ] {
        let ini = format!("[Video]\ngamma = {gamma_str}\n");
        let cfg = Config::parse_text(ini.as_bytes()).unwrap();
        let ds = super::super::DisplaySettings::from_shine_ini(&cfg);
        assert_eq!(ds.brightness, expected_pct);
        assert!((super::super::brightness_to_gamma(ds.brightness) - expected_gamma).abs() < 1e-6);
    }
}

#[test]
fn shine_ini_loads_advanced_graphics_and_game_options_with_og_polarities() {
    let ini = br#"
[Render]
SkyFlat = 1.000000
SunFlares = 1.000000
Coronas = 0.000000
UseBumpmap = 0.000000
NoPortals = 1.000000
nolightstyles = 1.000000
texprocedures = 1.000000
NoFog = 0.000000
DetailTextures = 0.000000
DynamicLights = 1.000000
nolightcalc = 1.000000
CompressTextures = 0.000000
Shadows = 0.000000
SimpleMipmaps = 0.000000
texresolution = 1.000000
CurveSubdivisions = 4.000000
FogNoTess = 1.000000
SkyQuality = 0.000000
Texture_Filter_Anisotropic = 0.000000
NoParticles = 0.000000
Trees = 0.000000
HWLights = 0.000000
[OpenGL]
texturefilter = GL_LINEAR_MIPMAP_LINEAR
[Direct3D]
usemipmapping = 1
[Screen]
drawfps = 1
[Client]
Identitytarget = 1
AlwaysRun = 1
autoswitch = 0
[ClientGame]
NoMarks = 0
Blood = 1
IconItems = 0
cartridgeCaseTime = 3.500000
Gibs = 1
nosplash = 0
noshadows = 0
smoketrail = 0.000000
[View]
DrawGun = 1
"#;
    let cfg = crate::engine::startup::Config::parse_text_lenient(ini);
    let adv = super::super::AdvancedGraphicsSettings::from_shine_ini(&cfg);
    assert!(!adv.sky_texture);
    assert!(adv.lens_flares);
    assert!(!adv.coronas);
    assert!(!adv.portals);
    assert!(!adv.light_styles);
    assert!(adv.tex_procedures);
    assert!(adv.show_fog);
    assert!(!adv.detail_textures);
    assert!(adv.dynamic_lights);
    assert!(!adv.model_lighting);
    assert!(adv.mip_mapping);
    assert!(adv.particles);
    assert!(adv.mipmap_quality_high);
    assert!(adv.texture_quality_high);
    assert!(adv.trilinear_filter);
    assert_eq!(adv.world_detail, 1);
    assert!(!adv.fog_quality_high);
    assert!(!adv.sky_quality_high);
    let high = super::super::AdvancedGraphicsSettings::high_preset();
    assert!(high.sky_texture && high.portals && high.detail_textures && high.bump_mapping);
    assert!(high.trilinear_filter && high.anisotropic_filtering && high.fog_quality_high && high.sky_quality_high);
    assert_eq!(high.world_detail, 0);

    let adv_round = super::super::AdvancedGraphicsSettings::parse_with_default(adv.serialize().as_bytes(), Default::default());
    assert_eq!(adv_round, adv);

    let go = super::super::GameOptionsSettings::from_shine_ini(&cfg);
    assert!(go.target_id);
    assert!(go.bullet_marks);
    assert!(go.show_fps);
    assert!(go.always_run);
    assert!(go.show_blood);
    assert!(!go.simple_items);
    assert!(go.show_weapon);
    assert!(go.shell_ejection);
    assert!(go.gibs);
    assert!(go.water_splashes);
    assert!(go.show_shadows);
    assert!(!go.smoke_trails);
    assert!(!go.auto_switch_weapon);

    let go_round = super::super::GameOptionsSettings::parse_with_default(go.serialize().as_bytes(), Default::default());
    assert_eq!(go_round, go);
}

#[test]
fn player_setup_roundtrips_crosshair_type_and_clamps_range() {
    let cfg = crate::engine::startup::Config::parse_text_lenient(
        b"[Client]\nname = Tester\nmodel = players/fatman\ncolor = 3\ncrosshairetype = 7\n",
    );
    let setup = super::super::PlayerSetupSettings::from_shine_ini(&cfg);
    assert_eq!(setup.crosshair_type, 7);
    let round = super::super::PlayerSetupSettings::parse_with_default(setup.serialize().as_bytes(), setup.clone());
    assert_eq!(round.crosshair_type, 7);
    let clamped = super::super::PlayerSetupSettings::parse_with_default(b"[Client]\ncrosshairetype = 99\n", setup);
    assert_eq!(clamped.crosshair_type, 12);
}

#[test]
fn team_limit_ends_match_without_unlocking_a_tie() {
    use super::super::MatchResult::*;
    assert_eq!(super::super::team_match_result(None, 100, 0), None);
    assert_eq!(super::super::team_match_result(Some(0), 0, 0), None);
    assert_eq!(super::super::team_match_result(Some(10), 9, 9), None);
    assert_eq!(super::super::team_match_result(Some(10), 10, 9), Some(Win));
    assert_eq!(super::super::team_match_result(Some(10), 9, 10), Some(Loss));
    assert_eq!(super::super::team_match_result(Some(10), 10, 10), Some(Draw));
}

#[test]
fn deathmatch_limit_requires_a_unique_player_lead_to_win() {
    use super::super::MatchResult::*;
    assert_eq!(super::super::deathmatch_result(Some(10), 9, [8, 9].into_iter()), None);
    assert_eq!(super::super::deathmatch_result(Some(10), 10, [8, 9].into_iter()), Some(Win));
    assert_eq!(super::super::deathmatch_result(Some(10), 9, [10, 4].into_iter()), Some(Loss));
    assert_eq!(super::super::deathmatch_result(Some(10), 10, [10].into_iter()), Some(Draw));
}

#[test]
fn mission_unlock_paths_are_safe_and_distinct() {
    let dir = std::path::Path::new("/progress");
    assert_eq!(super::super::mission_unlock_path(dir, b"../x"), dir.join("2e2e2f78.unlocked"));
    assert_ne!(super::super::mission_unlock_path(dir, b"Mission1"), super::super::mission_unlock_path(dir, b"Mission2"));
}
#[test]
fn mission_limits_parse_inline_and_multiline_profiles() {
    let limits = super::super::parse_mission_limits(b".Profile 'One'\n(\n ModGame = Tactical\n Vars (FragLimit = 10 TimeLimit = 5)\n)\n.Task 'One'\n{}\n.Profile 'Two'\n(\n Vars\n (\n CaptureLimit = 5\n )\n)\n");
    assert_eq!(limits, vec![
        super::super::MissionLimits { name: b"One".to_vec(), frag_limit: Some(10), capture_limit: None, points_of_victory: None, time_limit: Some(5), mod_game: b"Tactical".to_vec() },
        super::super::MissionLimits { name: b"Two".to_vec(), frag_limit: None, capture_limit: Some(5), points_of_victory: None, time_limit: None, mod_game: Vec::new() },
    ]);
}
#[test]
fn preview_standings_sort_stably_and_reserve_overflow_row() {
    assert_eq!(super::super::preview_standings(&[(2, 4), (5, 2), (5, 1), (5, 1)]), [2, 3, 1, 0]);
    assert_eq!(super::super::visible_standings(4, 4), (4, 0));
    assert_eq!(super::super::visible_standings(5, 4), (3, 2));
    assert_eq!(super::super::visible_standings(5, 1), (0, 5));
    assert_eq!(super::super::visible_standings(5, 0), (0, 5));
}
#[test]
fn preview_scores_distinguish_team_kills_and_unknown_teams() {
    assert_eq!(super::super::player_frag_delta(true, Some(b"1")), -1);
    assert_eq!(super::super::player_frag_delta(true, Some(b"2")), 1);
    assert_eq!(super::super::player_frag_delta(false, Some(b"1")), 1);
    assert_eq!(super::super::preview_team_scores(2, &[(Some(b"1"), 3), (Some(b"2"), 4), (None, 99)]), (5, 4));
}
#[test]
fn viewport_stretches_to_full_framebuffer_and_scales_mouse_coords() {
    assert_eq!(super::super::game_viewport((800, 600), (1920, 1080), (1920, 1080)), (0, 0, 1920, 1080));
    assert_eq!(super::super::game_viewport((800, 600), (1920, 1080), (3840, 2160)), (0, 0, 3840, 2160));
    assert_eq!(super::super::game_viewport((800, 600), (800, 600), (800, 600)), (0, 0, 800, 600));
    assert_eq!(super::super::window_to_game_coords(960.0, 540.0, (1920, 1080), (800, 600)), (400.0, 300.0));
    assert_eq!(super::super::window_to_game_coords(123.0, 456.0, (800, 600), (800, 600)), (123.0, 456.0));
}

#[test]
fn display_slider_math_clamps_and_maps_endpoints() {
    assert!((super::super::slider_fraction(50, 50, 120) - 0.0).abs() < 1e-6);
    assert!((super::super::slider_fraction(85, 50, 120) - 0.5).abs() < 1e-6);
    assert!((super::super::slider_fraction(120, 50, 120) - 1.0).abs() < 1e-6);
    assert!((super::super::slider_fraction(10, 50, 120) - 0.0).abs() < 1e-6);
    assert!((super::super::slider_fraction(200, 50, 120) - 1.0).abs() < 1e-6);

    assert_eq!(super::super::slider_value_from_x(0.0, 100.0, 100.0, 50, 120), 50);
    assert_eq!(super::super::slider_value_from_x(100.0, 100.0, 100.0, 50, 120), 50);
    assert_eq!(super::super::slider_value_from_x(150.0, 100.0, 100.0, 50, 120), 85);
    assert_eq!(super::super::slider_value_from_x(200.0, 100.0, 100.0, 50, 120), 120);
    assert_eq!(super::super::slider_value_from_x(500.0, 100.0, 100.0, 50, 150), 150);
}

#[test]
fn combined_display_panel_clamps_inside_viewport() {
    let loc = super::super::LocalizationTable::default();
    let layout = super::super::load_menu_layout_for_language(768, "English", &loc);
    let (x, y, w, h) = layout.sub_window_rect(2, Some(2), false, 1024.0, 768.0);
    assert_eq!((w, h), (super::super::DISPLAY_PANEL_W, super::super::DISPLAY_PANEL_H));
    assert!(x >= 0.0 && y >= 0.0);
    assert!(x + w <= 1024.0);
    assert!(y + h <= 768.0);
}

#[test]
fn sound_settings_controls_fit_inside_window_without_overlap() {
    let loc = super::super::LocalizationTable::default();
    let layout = super::super::load_menu_layout_for_language(768, "English", &loc);
    let (pw, ph) = layout.sub_window_size(2, Some(1), false);
    let title_bar_h = 20.0;

    let mut rects: Vec<(&str, f32, f32, f32, f32)> = Vec::new();
    // Header label ("System default output")
    rects.push(("header", 14.0, 32.0, 200.0, 14.0));
    // 6 sound rows (Music slider, Effects slider, Mute, 3D Sound, Reverse Stereo, CD Audio)
    for row in 0..super::super::SOUND_ROW_COUNT {
        let (rx, ry, rw, rh) = super::super::sound_settings_row_rect(row);
        rects.push(("row", rx, ry, rw, rh));
        assert_eq!(super::super::sound_settings_row(rx, ry), Some((row, false)));
        assert_eq!(super::super::sound_settings_row(rx + rw, ry + rh), Some((row, true)));
        assert_eq!(super::super::sound_settings_row(rx + 10.0, ry + rh + 2.0), None);
    }
    // Status line and Back button
    let status_y = ph - super::super::SOUND_STATUS_OFFSET_FROM_BOTTOM;
    rects.push(("status", 14.0, status_y, pw - 28.0, 14.0));
    let back_y = ph - super::super::SETTINGS_BACK_BTN_OFFSET_FROM_BOTTOM;
    rects.push((
        "back",
        super::super::SETTINGS_BACK_BTN_X,
        back_y,
        super::super::SETTINGS_BACK_BTN_W,
        super::super::SETTINGS_BACK_BTN_H,
    ));

    // Every control stays strictly inside the client area (below title bar, within pw x ph)
    for &(name, x, y, w, h) in &rects {
        assert!(x >= 0.0, "{name} starts left of window: x={x}");
        assert!(y >= title_bar_h, "{name} overlaps title bar: y={y}");
        assert!(x + w <= pw, "{name} extends past right edge: {} > {pw}", x + w);
        assert!(y + h <= ph, "{name} extends past bottom edge: {} > {ph}", y + h);
    }

    // No pair of controls overlaps
    for i in 0..rects.len() {
        for j in (i + 1)..rects.len() {
            let (na, ax, ay, aw, ah) = rects[i];
            let (nb, bx, by, bw, bh) = rects[j];
            let overlaps = ax < bx + bw && ax + aw > bx && ay < by + bh && ay + ah > by;
            assert!(
                !overlaps,
                "{na} ({ax},{ay},{aw},{ah}) overlaps {nb} ({bx},{by},{bw},{bh})"
            );
        }
    }
}

#[test]
fn auto_resolution_preserves_drawable_aspect_and_menu_access() {
    assert_eq!(super::super::auto_game_dimensions(3840, 2160), (3840, 2160));
    assert_eq!(super::super::auto_game_dimensions(320, 240), (640, 480));
    assert_eq!(super::super::auto_game_dimensions(360, 720), (640, 1280));
    assert_eq!(super::super::auto_game_dimensions(800, 400), (960, 480));
}

#[test]
fn auto_resolution_survives_config_round_trip() {
    use super::super::config_toml::ShineConfig;
    for (w, h) in [(0, 0), (1280, 720)] {
        let config = ShineConfig::parse(&format!("[display]\nwidth = {w}\nheight = {h}\n"));
        let loaded = ShineConfig::parse(&config.serialize());
        assert_eq!((loaded.width, loaded.height), (w, h));
    }
}

#[test]
fn resolution_dropdown_fits_in_panel_and_hits_scrolled_items() {
    let px = 62.0;
    let py = 32.0;
    let (dx, dy, dw, dh, visible) = super::super::resolution_dropdown_rect(px, py, 14);
    assert_eq!(visible, super::super::RES_DROPDOWN_MAX_VISIBLE);
    assert!(dx >= px && dx + dw <= px + super::super::DISPLAY_PANEL_W);
    assert!(dy >= py + 84.0 && dy + dh <= py + super::super::DISPLAY_PANEL_H);

    // Unscrolled hits
    assert_eq!(super::super::resolution_dropdown_hit(dx + 10.0, dy + 2.0, px, py, 14, 0), Some(0));
    assert_eq!(
        super::super::resolution_dropdown_hit(dx + 10.0, dy + 9.0 * super::super::RES_DROPDOWN_ITEM_H + 5.0, px, py, 14, 0),
        Some(9)
    );
    // Scrolled past end clamps cleanly to max_scroll = 4
    assert_eq!(super::super::resolution_dropdown_hit(dx + 10.0, dy + 2.0, px, py, 14, 99), Some(4));
    assert_eq!(
        super::super::resolution_dropdown_hit(dx + 10.0, dy + 9.0 * super::super::RES_DROPDOWN_ITEM_H + 5.0, px, py, 14, 99),
        Some(13)
    );
    // Outside returns None
    assert_eq!(super::super::resolution_dropdown_hit(dx - 1.0, dy + 5.0, px, py, 14, 0), None);
    assert_eq!(super::super::resolution_dropdown_hit(dx + dw + 1.0, dy + 5.0, px, py, 14, 0), None);
    assert_eq!(super::super::resolution_dropdown_hit(dx + 5.0, dy - 1.0, px, py, 14, 0), None);
    assert_eq!(super::super::resolution_dropdown_hit(dx + 5.0, dy + dh + 1.0, px, py, 14, 0), None);
    assert_eq!(super::super::resolution_dropdown_hit(dx + 5.0, dy + 5.0, px, py, 0, 0), None);
}

#[test]
fn audio_sliders_map_full_percentage_range() {
    assert_eq!(super::super::ActiveSlider::Music.range(), (0, 100));
    assert_eq!(super::super::ActiveSlider::Effects.range(), (0, 100));
    let start = super::super::DISPLAY_SLIDER_ROW_X + super::super::DISPLAY_SLIDER_TRACK_OFFSET_X;
    let width = super::super::DISPLAY_SLIDER_TRACK_W;
    assert_eq!(super::super::slider_value_from_x(start, start, width, 0, 100), 0);
    assert_eq!(super::super::slider_value_from_x(start + width * 0.5, start, width, 0, 100), 50);
    assert_eq!(super::super::slider_value_from_x(start + width, start, width, 0, 100), 100);
    assert!((super::super::slider_fraction(0, 0, 100) - 0.0).abs() < 1e-6);
    assert!((super::super::slider_fraction(75, 0, 100) - 0.75).abs() < 1e-6);
    assert!((super::super::slider_fraction(100, 0, 100) - 1.0).abs() < 1e-6);
}

#[test]
fn display_and_sound_text_never_overlaps_checkboxes_or_sliders_across_locales() {
    use crate::renderer::formats::font::{FontGlyph32, FontMetrics};

    // Load real glyph metrics from shipped font_menu.ofs when available (no GL needed),
    // otherwise synthesize a generous monospace table to still exercise layout invariants.
    let font = std::env::var_os("SHINE_TEST_DATA_DIRECTORY")
        .and_then(|d| std::fs::read(std::path::Path::new(&d).join("System/font_menu.ofs")).ok())
        .and_then(|bytes| FontMetrics::parse(&bytes).ok())
        .map(|metrics| {
            let glyphs = metrics
                .glyphs
                .iter()
                .map(|g| FontGlyph32 {
                    x: i16::from_le_bytes([g[0], g[1]]),
                    y: i16::from_le_bytes([g[2], g[3]]),
                    width: i16::from_le_bytes([g[4], g[5]]),
                    height: i16::from_le_bytes([g[6], g[7]]),
                })
                .collect();
            super::super::BitmapFont {
                texture: super::super::GlTexture { id: 0, width: 1, height: 1 },
                glyphs,
            }
        });

    let measure = |text: &[u8]| -> f32 {
        font.as_ref().map_or(text.len() as f32 * 7.0, |f| {
            super::super::measure_bitmap_text_width(f, text, 1.0)
        })
    };

    // Test English defaults, Czech (actual shipped Strings.ini), and a synthetic verbose locale
    // (simulating German/French/Russian translations that expand labels significantly).
    let locales: &[(&str, &[u8], &[u8], &[u8], &[u8], &[u8])] = &[
        ("English", b"Yes", b"No", b"Low", b"Medium", b"High"),
        ("Czech", b"Ano", b"Ne", b"N\xedzk\xe1", b"St\xf8edn\xed", b"Vysok\xe1"),
        ("Verbose", b"Confirm", b"Disable", b"VeryLow", b"Standard", b"Maximum"),
    ];

    for &(locale, yes_lbl, no_lbl, low_lbl, med_lbl, high_lbl) in locales {
        let layout = super::super::AdvancedGraphicsLayout::compute(measure, yes_lbl, no_lbl, low_lbl, med_lbl, high_lbl);
        let right_pane_w = layout.panel_w - super::super::DISPLAY_ADV_X;

        // Top 9x2 checkbox rows: label -> Yes -> No -> right label -> Yes -> No -> right edge
        for row in 0..9 {
            let l_end = measure(super::super::ADV_LEFT_LABELS[row]);
            assert!(
                l_end <= layout.left_yes_x - 4.0,
                "[{locale}] left row {row} label overlaps Yes: {l_end} > {}",
                layout.left_yes_x - 4.0
            );
            let l_yes_end = layout.left_yes_x + super::super::ADV_CHECKBOX_TEXT_OFFSET + measure(yes_lbl);
            assert!(
                l_yes_end <= layout.left_no_x - 4.0,
                "[{locale}] left row {row} Yes overlaps No: {l_yes_end} > {}",
                layout.left_no_x - 4.0
            );
            let l_no_end = layout.left_no_x + super::super::ADV_CHECKBOX_TEXT_OFFSET + measure(no_lbl);
            assert!(
                l_no_end <= layout.right_label_x - 8.0,
                "[{locale}] left row {row} No overlaps right label: {l_no_end} > {}",
                layout.right_label_x - 8.0
            );
            let r_end = layout.right_label_x + measure(super::super::ADV_RIGHT_LABELS[row]);
            assert!(
                r_end <= layout.right_yes_x - 4.0,
                "[{locale}] right row {row} label overlaps Yes: {r_end} > {}",
                layout.right_yes_x - 4.0
            );
            let r_yes_end = layout.right_yes_x + super::super::ADV_CHECKBOX_TEXT_OFFSET + measure(yes_lbl);
            assert!(
                r_yes_end <= layout.right_no_x - 4.0,
                "[{locale}] right row {row} Yes overlaps No: {r_yes_end} > {}",
                layout.right_no_x - 4.0
            );
            let r_no_end = layout.right_no_x + super::super::ADV_CHECKBOX_TEXT_OFFSET + measure(no_lbl);
            assert!(
                r_no_end <= right_pane_w - 8.0,
                "[{locale}] right row {row} No overflows panel: {r_no_end} > {}",
                right_pane_w - 8.0
            );
        }

        // Bottom 6 quality rows (including 4-option World Detail and Trilinear/Bilinear)
        let quality_rows: [&[&[u8]]; 6] = [
            &[high_lbl, low_lbl],
            &[high_lbl, low_lbl],
            &[b"Trilinear", b"Bilinear"],
            &[b"Ultra", high_lbl, med_lbl, low_lbl],
            &[high_lbl, low_lbl],
            &[high_lbl, low_lbl],
        ];
        for (i, opts) in quality_rows.iter().enumerate() {
            let lbl_end = measure(super::super::ADV_BOTTOM_LABELS[i]);
            assert!(
                lbl_end <= layout.quality_opt_x - 4.0,
                "[{locale}] quality row {i} label overlaps option 0: {lbl_end} > {}",
                layout.quality_opt_x - 4.0
            );
            for (j, opt) in opts.iter().enumerate() {
                let ox = layout.quality_opt_x + j as f32 * layout.quality_opt_step;
                let o_end = ox + super::super::ADV_CHECKBOX_TEXT_OFFSET + measure(opt);
                if j + 1 < opts.len() {
                    let next_ox = layout.quality_opt_x + (j + 1) as f32 * layout.quality_opt_step;
                    assert!(
                        o_end <= next_ox - 4.0,
                        "[{locale}] quality row {i} opt {j} overlaps opt {}: {o_end} > {}",
                        j + 1,
                        next_ox - 4.0
                    );
                } else {
                    assert!(
                        o_end <= right_pane_w - 8.0,
                        "[{locale}] quality row {i} last opt overflows panel: {o_end} > {}",
                        right_pane_w - 8.0
                    );
                }
            }
        }
    }

    // Display and Sound sliders: label, thumb at 0%/100%, and value readout never collide
    let half_thumb = super::super::DISPLAY_SLIDER_THUMB_W * 0.5;
    let sliders: &[(&[u8], &[u8])] = &[
        (b"FOV", b"120"),
        (b"Brightness", b"150%"),
        (b"Music", b"100%"),
        (b"Effects", b"100%"),
    ];
    for &(label, max_val) in sliders {
        let lbl_end = 6.0 + measure(label);
        let track_min_x = super::super::DISPLAY_SLIDER_TRACK_OFFSET_X - half_thumb;
        assert!(
            lbl_end <= track_min_x - 4.0,
            "slider {:?} label overlaps thumb at 0%: {lbl_end} > {}",
            String::from_utf8_lossy(label),
            track_min_x - 4.0
        );
        let track_max_x = super::super::DISPLAY_SLIDER_TRACK_OFFSET_X + super::super::DISPLAY_SLIDER_TRACK_W + half_thumb;
        let val_start = super::super::DISPLAY_SLIDER_ROW_W - 6.0 - measure(max_val);
        assert!(
            track_max_x <= val_start - 4.0,
            "slider {:?} thumb at 100% overlaps value readout: {track_max_x} > {}",
            String::from_utf8_lossy(label),
            val_start - 4.0
        );
    }

    // Verify slider_track_layout keeps long localized labels clear of the track
    let (ox, tw) = super::super::slider_track_layout(super::super::DISPLAY_SLIDER_ROW_W, 100.0, 32.0);
    assert!(ox - half_thumb >= 6.0 + 100.0 + 8.0);
    assert!(tw >= 32.0);
}

#[test]
fn resolution_dropdown_scrollbar_drag_and_hit_exclusion() {
    let px = 62.0;
    let py = 32.0;
    let total = 15usize;
    let visible = super::super::RES_DROPDOWN_MAX_VISIBLE;

    // Non-scrollable list has no scrollbar
    assert!(super::super::resolution_dropdown_scrollbar_rect(px, py, 5, 0).is_none());

    // Scrollable list returns a valid thumb strictly inside the track
    let (sb_x, sb_y, sb_w, sb_h, thumb_y0, thumb_h) =
        super::super::resolution_dropdown_scrollbar_rect(px, py, total, 0).expect("scrollbar present");
    assert!(thumb_y0 >= sb_y && thumb_y0 + thumb_h <= sb_y + sb_h);
    assert!(sb_w >= 8.0);

    // Clicking on the scrollbar column does NOT trigger a resolution selection
    assert_eq!(
        super::super::resolution_dropdown_hit(sb_x + sb_w * 0.5, sb_y + 10.0, px, py, total, 0),
        None
    );

    // Dragging thumb to top / middle / bottom maps cleanly to 0..=max_scroll
    let max_scroll = total - visible;
    assert_eq!(
        super::super::resolution_dropdown_scroll_from_y(sb_y + 1.0, sb_y, sb_h, thumb_h, total, visible),
        0
    );
    assert_eq!(
        super::super::resolution_dropdown_scroll_from_y(sb_y + sb_h, sb_y, sb_h, thumb_h, total, visible),
        max_scroll
    );
    let mid = super::super::resolution_dropdown_scroll_from_y(
        sb_y + (sb_h - thumb_h) * 0.5,
        sb_y,
        sb_h,
        thumb_h,
        total,
        visible,
    );
    assert!(mid > 0 && mid < max_scroll);
    let (_, _, _, _, thumb_y_end, _) =
        super::super::resolution_dropdown_scrollbar_rect(px, py, total, max_scroll).unwrap();
    assert!((thumb_y_end + thumb_h - (sb_y + sb_h - 1.0)).abs() < 0.01);
}

#[test]
fn player_settings_controls_fit_inside_window_without_overlap() {
    let loc = super::super::LocalizationTable::default();
    let layout = super::super::load_menu_layout_for_language(768, "English", &loc);
    let (pw, ph) = layout.sub_window_size(2, Some(4), false);
    assert_eq!((pw, ph), (super::super::PLAYER_PANEL_W, super::super::PLAYER_PANEL_H));
    let title_bar_h = 20.0;

    let rects: Vec<(&str, f32, f32, f32, f32)> = vec![
        ("profile", super::super::PLAYER_LEFT_X, super::super::PLAYER_PROFILE_Y, super::super::PLAYER_LEFT_W, 14.0),
        ("language", super::super::PLAYER_LANG_RECT.0, super::super::PLAYER_LANG_RECT.1, super::super::PLAYER_LANG_RECT.2, super::super::PLAYER_LANG_RECT.3),
        ("name_label", super::super::PLAYER_LEFT_X, super::super::PLAYER_NAME_LABEL_Y, super::super::PLAYER_LEFT_W, 14.0),
        ("name_input", super::super::PLAYER_NAME_RECT.0, super::super::PLAYER_NAME_RECT.1, super::super::PLAYER_NAME_RECT.2, super::super::PLAYER_NAME_RECT.3),
        ("model_label", super::super::PLAYER_LEFT_X, super::super::PLAYER_MODEL_LABEL_Y, super::super::PLAYER_LEFT_W, 14.0),
        ("model_picker", super::super::PLAYER_MODEL_RECT.0, super::super::PLAYER_MODEL_RECT.1, super::super::PLAYER_MODEL_RECT.2, super::super::PLAYER_MODEL_RECT.3),
        ("color_label", super::super::PLAYER_LEFT_X, super::super::PLAYER_COLOR_LABEL_Y, super::super::PLAYER_LEFT_W, 14.0),
        ("color_picker", super::super::PLAYER_COLOR_RECT.0, super::super::PLAYER_COLOR_RECT.1, super::super::PLAYER_COLOR_RECT.2, super::super::PLAYER_COLOR_RECT.3),
        ("crosshair_label", super::super::PLAYER_LEFT_X, super::super::PLAYER_CROSSHAIR_LABEL_Y, super::super::PLAYER_LEFT_W, 14.0),
        (
            "crosshair_preview",
            super::super::PLAYER_CROSSHAIR_PREVIEW_RECT.0,
            super::super::PLAYER_CROSSHAIR_PREVIEW_RECT.1,
            super::super::PLAYER_CROSSHAIR_PREVIEW_RECT.2,
            super::super::PLAYER_CROSSHAIR_PREVIEW_RECT.3,
        ),
        (
            "crosshair_slider",
            super::super::PLAYER_CROSSHAIR_SLIDER_RECT.0,
            super::super::PLAYER_CROSSHAIR_SLIDER_RECT.1,
            super::super::PLAYER_CROSSHAIR_SLIDER_RECT.2,
            super::super::PLAYER_CROSSHAIR_SLIDER_RECT.3,
        ),
        (
            "model_preview_3d",
            super::super::PLAYER_PREVIEW_RECT.0,
            super::super::PLAYER_PREVIEW_RECT.1,
            super::super::PLAYER_PREVIEW_RECT.2,
            super::super::PLAYER_PREVIEW_RECT.3,
        ),
        ("model_caption", super::super::PLAYER_PREVIEW_RECT.0, super::super::PLAYER_PREVIEW_CAPTION_Y, super::super::PLAYER_PREVIEW_RECT.2, 14.0),
        (
            "back_btn",
            super::super::SETTINGS_BACK_BTN_X,
            ph - super::super::SETTINGS_BACK_BTN_OFFSET_FROM_BOTTOM,
            super::super::SETTINGS_BACK_BTN_W,
            super::super::SETTINGS_BACK_BTN_H,
        ),
        ("ok_btn", super::super::PLAYER_OK_BTN_RECT.0, super::super::PLAYER_OK_BTN_RECT.1, super::super::PLAYER_OK_BTN_RECT.2, super::super::PLAYER_OK_BTN_RECT.3),
        ("status_line", super::super::PLAYER_STATUS_POS.0, super::super::PLAYER_STATUS_POS.1, super::super::PLAYER_OK_BTN_RECT.0 - super::super::PLAYER_STATUS_POS.0 - 8.0, 14.0),
    ];

    for &(name, x, y, w, h) in &rects {
        assert!(x >= 0.0, "{name} starts left of window: x={x}");
        assert!(y >= title_bar_h, "{name} overlaps title bar: y={y}");
        assert!(x + w <= pw, "{name} extends past right edge: {} > {pw}", x + w);
        assert!(y + h <= ph, "{name} extends past bottom edge: {} > {ph}", y + h);
    }

    for i in 0..rects.len() {
        for j in (i + 1)..rects.len() {
            let (na, ax, ay, aw, ah) = rects[i];
            let (nb, bx, by, bw, bh) = rects[j];
            let overlaps = ax < bx + bw && ax + aw > bx && ay < by + bh && ay + ah > by;
            assert!(!overlaps, "{na} ({ax},{ay},{aw},{ah}) overlaps {nb} ({bx},{by},{bw},{bh})");
        }
    }

    // Verify crosshair icon fits strictly inside its preview box
    let icon_sz = 32.0;
    assert!(icon_sz <= super::super::PLAYER_CROSSHAIR_PREVIEW_RECT.2);
    assert!(icon_sz <= super::super::PLAYER_CROSSHAIR_PREVIEW_RECT.3);

    // Verify skin grouping & effector lookup
    let skins = super::super::parse_skins_ini(
        b"[TotalSkins]\nNum=3\n[Skin0]\nModel=players/baster\nColor=0\nEffector=BasterSkin0\n[Skin1]\nModel=players/baster\nColor=2\nEffector=BasterSkin2\n[Skin2]\nModel=players/cat\nColor=0\nEffector=CatSkin3\n",
    );
    assert_eq!(super::super::unique_player_models(&skins), vec![b"baster".to_vec(), b"cat".to_vec()]);
    assert_eq!(super::super::skin_colors_for_model(&skins, b"baster"), vec![0, 2]);
    assert_eq!(super::super::find_skin_effector(&skins, b"baster", 2).as_deref(), Some(b"BasterSkin2".as_slice()));
}

#[test]
fn aspect_ratio_labels_handle_common_and_ultrawide_modes() {
    assert_eq!(super::super::format_aspect_ratio(640, 480), "4:3");
    assert_eq!(super::super::format_aspect_ratio(1024, 768), "4:3");
    assert_eq!(super::super::format_aspect_ratio(1600, 1200), "4:3");
    assert_eq!(super::super::format_aspect_ratio(1280, 1024), "5:4");
    assert_eq!(super::super::format_aspect_ratio(1280, 720), "16:9");
    assert_eq!(super::super::format_aspect_ratio(1366, 768), "16:9");
    assert_eq!(super::super::format_aspect_ratio(1920, 1080), "16:9");
    assert_eq!(super::super::format_aspect_ratio(2560, 1440), "16:9");
    assert_eq!(super::super::format_aspect_ratio(3840, 2160), "16:9");
    assert_eq!(super::super::format_aspect_ratio(1280, 800), "16:10");
    assert_eq!(super::super::format_aspect_ratio(2560, 1600), "16:10");
    assert_eq!(super::super::format_aspect_ratio(2560, 1080), "21:9");
    assert_eq!(super::super::format_aspect_ratio(3440, 1440), "21:9");
    assert_eq!(super::super::format_aspect_ratio(5120, 1440), "32:9");
    assert_eq!(super::super::format_aspect_ratio(1920, 1280), "3:2");
}

#[test]
fn shine_toml_round_trips_all_sections_atomically() {
    let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("shine-toml-{}-{unique}", std::process::id()));
    let path = dir.join("Shine.toml");

    let mut cfg = super::super::ShineConfig::default();
    cfg.width = 2560;
    cfg.height = 1600;
    cfg.fullscreen = true;
    cfg.language = "Czech".to_string();
    cfg.intro_played = true;
    cfg.welcome_win = false;
    cfg.display.fov = 95;
    cfg.display.brightness = 125;
    cfg.display.vsync = false;
    cfg.display.gl_backend = crate::frontend::gl_backend::GlBackendKind::Modern;
    cfg.advanced_graphics.bump_mapping = true;
    cfg.advanced_graphics.world_detail = 3;
    cfg.game_options.show_fps = true;
    cfg.audio.music = 40;
    cfg.audio.effects = 80;
    cfg.audio.muted = true;
    cfg.controls.sensitivity = 175;
    cfg.controls.invert_y = true;
    cfg.player.name = "Hero \"One\"".to_string();
    cfg.player.model = b"fatman".to_vec();
    cfg.player.color = 4;
    cfg.player.crosshair_type = 9;
    cfg.render_flags.insert("FullBright".to_string(), true);
    cfg.render_ints.insert("MapOverbrightBits".to_string(), 1);
    cfg.render_floats.insert("AmbientLightScale".to_string(), 0.75);
    cfg.render_floats.insert("DirectLightScale".to_string(), 1.25);

    super::super::save_shine_toml(&path, &cfg).unwrap();
    let loaded = super::super::load_shine_toml(&path);

    assert_eq!((loaded.width, loaded.height, loaded.fullscreen), (2560, 1600, true));
    assert_eq!(loaded.language, "Czech");
    assert!(loaded.intro_played);
    assert!(!loaded.welcome_win);
    assert_eq!(loaded.display.fov, 95);
    assert_eq!(loaded.display.brightness, 125);
    assert!(!loaded.display.vsync);
    assert_eq!(loaded.display.gl_backend, crate::frontend::gl_backend::GlBackendKind::Modern);
    assert!(loaded.advanced_graphics.bump_mapping);
    assert_eq!(loaded.advanced_graphics.world_detail, 3);
    assert!(loaded.game_options.show_fps);
    assert_eq!((loaded.audio.music, loaded.audio.effects, loaded.audio.muted), (40, 80, true));
    assert_eq!((loaded.controls.sensitivity, loaded.controls.invert_y), (175, true));
    assert_eq!(loaded.player.name, "Hero \"One\"");
    assert_eq!(loaded.player.model, b"fatman");
    assert_eq!((loaded.player.color, loaded.player.crosshair_type), (4, 9));
    assert_eq!(loaded.render_flags.get("FullBright"), Some(&true));
    assert_eq!(loaded.render_ints.get("MapOverbrightBits"), Some(&1));
    assert_eq!(loaded.render_floats.get("AmbientLightScale"), Some(&0.75));
    assert_eq!(loaded.render_floats.get("DirectLightScale"), Some(&1.25));

    // Invalid / out-of-range values fall back safely to defaults
    let bad = super::super::ShineConfig::parse("[display]\nfov = 999\nbrightness = -5\n[player]\ncrosshair_type = 42\n");
    assert_eq!(bad.display.fov, 90);
    assert_eq!(bad.display.brightness, 100);
    assert_eq!(bad.player.crosshair_type, 3);

    std::fs::remove_file(&path).unwrap();
    std::fs::remove_dir(&dir).unwrap();
}

#[test]
fn mission_unlock_marker_is_persistent_and_idempotent() {
    let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("shine-unlock-{}-{unique}", std::process::id()));
    super::super::persist_mission_unlock(&dir, b"Mission2").unwrap();
    super::super::persist_mission_unlock(&dir, b"Mission2").unwrap();
    assert!(super::super::mission_unlock_path(&dir, b"Mission2").is_file());
    assert!(!super::super::mission_unlock_path(&dir, b"Mission3").exists());
    std::fs::remove_file(super::super::mission_unlock_path(&dir, b"Mission2")).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn main_menu_has_load_game_and_pause_menu_has_save_load() {
    let loc = super::super::LocalizationTable::default();
    let mut layout = super::super::load_menu_layout_for_language(768, "English", &loc);

    assert_eq!(layout.buttons.len(), layout.main_button_targets.len());
    let load_idx = layout
        .buttons
        .iter()
        .position(|b| b.label == b"Load Game")
        .expect("main menu should contain Load Game button");
    assert_eq!(
        layout.main_button_targets[load_idx],
        Some(super::super::SUB_WINDOW_SAVE_LOAD)
    );
    for (i, a) in layout.buttons.iter().enumerate() {
        assert!(
            a.y + a.h <= layout.win_y + layout.win_h,
            "main menu button {} extends past MainWnd bottom",
            String::from_utf8_lossy(&a.label)
        );
        for b in &layout.buttons[i + 1..] {
            let overlaps = a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y;
            assert!(
                !overlaps,
                "main menu buttons '{}' and '{}' overlap",
                String::from_utf8_lossy(&a.label),
                String::from_utf8_lossy(&b.label)
            );
        }
    }

    assert_eq!(layout.pause_menu.buttons.len(), 6);
    assert_eq!(layout.pause_menu.buttons[0].label, b"Resume");
    assert_eq!(layout.pause_menu.buttons[1].label, b"Save Game");
    assert_eq!(layout.pause_menu.buttons[2].label, b"Load Game");
    assert_eq!(layout.pause_menu.buttons[3].label, b"Settings");
    assert_eq!(layout.pause_menu.buttons[4].label, b"To Menu");
    assert_eq!(layout.pause_menu.buttons[5].label, b"Quit");
    for (i, a) in layout.pause_menu.buttons.iter().enumerate() {
        assert!(a.y + a.h <= layout.pause_menu.y + layout.pause_menu.h);
        for b in &layout.pause_menu.buttons[i + 1..] {
            let overlaps = a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y;
            assert!(!overlaps, "pause menu buttons overlap");
        }
    }

    let (sx0, sy0) = (
        layout.sub_windows[super::super::SUB_WINDOW_SAVE_LOAD].x,
        layout.sub_windows[super::super::SUB_WINDOW_SAVE_LOAD].y,
    );
    layout.move_sub_window_to(super::super::SUB_WINDOW_SAVE_LOAD, sx0 + 25.0, sy0 + 15.0);
    assert_eq!(
        (
            layout.sub_windows[super::super::SUB_WINDOW_SAVE_LOAD].x,
            layout.sub_windows[super::super::SUB_WINDOW_SAVE_LOAD].y
        ),
        (sx0 + 25.0, sy0 + 15.0)
    );
    let (px0, py0) = (layout.pause_menu.x, layout.pause_menu.y);
    let b5_0 = (layout.pause_menu.buttons[5].x, layout.pause_menu.buttons[5].y);
    layout.move_pause_menu_to(px0 + 10.0, py0 + 20.0);
    assert_eq!(
        (layout.pause_menu.buttons[5].x, layout.pause_menu.buttons[5].y),
        (b5_0.0 + 10.0, b5_0.1 + 20.0)
    );
}

#[test]
fn scan_save_slots_lists_native_legacy_and_empty_defaults() {
    let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root = std::env::temp_dir().join(format!("shine-saves-{}-{unique}", std::process::id()));
    std::fs::create_dir_all(root.join("slot2")).unwrap();
    std::fs::create_dir_all(root.join("quicksave")).unwrap();
    std::fs::create_dir_all(root.join("slot1")).unwrap();
    std::fs::create_dir_all(root.join("empty_dir")).unwrap();

    let native_sav = |map: &str, task: &str, elapsed: f32| {
        let mut blk = crate::engine::savegame::ObjectBlock::default();
        blk.pairs.push(("classname".to_string(), "native_header".to_string()));
        blk.pairs.push(("version".to_string(), crate::engine::savegame::NATIVE_SAVE_VERSION.to_string()));
        blk.pairs.push(("map_name".to_string(), map.to_string()));
        blk.pairs.push(("task_type".to_string(), task.to_string()));
        blk.pairs.push(("match_elapsed".to_string(), format!("{elapsed:.6}")));
        crate::engine::savegame::serialize_object_blocks(&[blk])
    };
    std::fs::write(
        root.join("slot2").join(crate::engine::savegame::NATIVE_SAVE_FILENAME),
        native_sav("enter", "SinglePlayer", 75.4),
    )
    .unwrap();
    std::fs::write(
        root.join("quicksave").join(crate::engine::savegame::NATIVE_SAVE_FILENAME),
        native_sav("arena", "Deathmatch", 125.0),
    )
    .unwrap();
    let legacy = crate::engine::savegame::SaveGameMeta {
        version: crate::engine::savegame::SAVEGAME_VERSION,
        sv_rule_profile: "Custom".to_string(),
        sv_game_type: "DM".to_string(),
        sv_rule_task: "None".to_string(),
        sv_rule_task_num: 0.0,
        map_name: "legacy_map".to_string(),
        area_count: 1,
        area_connections: vec![1],
        match_time: 10.0,
        server_game_time: 10.0,
        interned_strings: Vec::new(),
        reload_waypoints: false,
        cvars: Vec::new(),
    };
    std::fs::write(root.join("slot1").join("CServer.sve"), legacy.serialize()).unwrap();

    let load_slots = super::super::scan_save_slots(&root, false);
    assert_eq!(
        load_slots.iter().map(|s| s.slot_name.as_str()).collect::<Vec<_>>(),
        vec!["slot1", "slot2", "quicksave"]
    );
    assert!(load_slots[0].legacy && load_slots[0].map_name == "legacy_map");
    assert!(!load_slots[1].legacy && load_slots[1].map_name == "enter" && load_slots[1].task_type == "SinglePlayer");
    assert_eq!(load_slots[1].elapsed_secs, Some(75));
    assert_eq!(load_slots[1].display_label(), "slot2      enter (SinglePlayer, 01:15)");
    assert_eq!(load_slots[2].map_name, "arena");

    let save_slots = super::super::scan_save_slots(&root, true);
    assert_eq!(save_slots.len(), 11);
    assert_eq!(save_slots[0].slot_name, "slot0");
    assert!(!save_slots[0].occupied);
    assert!(save_slots[1].occupied && save_slots[1].legacy);
    assert!(save_slots[2].occupied && !save_slots[2].legacy);
    assert!(!save_slots[3].occupied);
    assert_eq!(save_slots[10].slot_name, "quicksave");

    std::fs::remove_dir_all(&root).unwrap();
}

