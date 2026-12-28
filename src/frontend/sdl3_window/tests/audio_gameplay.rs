//! Audio paths, bot voice selection, domination, credits, drag/hit-test, and SFX tests.

use crate::engine::runtime::{InputEventQueue, MainLoopState, QueuedInputEvent};
use crate::engine::startup::Config;
use super::super::*;
use super::super::audio::*;
use super::super::ffi::*;
use super::super::gl_textures::*;
use super::super::settings::*;

#[test]
fn demo_sound_paths_stay_under_sounds_directory() {
    assert_eq!(super::super::demo_sound_path("Sounds\\Weapon\\shot.wav").as_deref(), Some("Weapon/shot.wav"));
    assert_eq!(super::super::demo_sound_path("weapon/shot").as_deref(), Some("weapon/shot.wav"));
    for path in ["../secret.wav", "/tmp/file.wav", "x/../../file.wav", "C:\\file.wav", "x.ogg"] {
        assert!(super::super::demo_sound_path(path).is_none(), "{path}");
    }
}

#[test]
fn supplied_demo_sound_resolves_to_decodable_asset_when_available() {
    let Ok(file) = std::fs::File::open("demos/enter-sp-2bots.sdm") else { return };
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let sounds = std::path::Path::new(&data).join("Sounds");
    let mut player = crate::engine::demo::DemoPlayer::new(std::io::BufReader::new(file)).unwrap();
    let mut found = false;
    for _ in 0..300 {
        let (events, done) = player.advance(1.0).unwrap();
        for event in events {
            if let crate::engine::demo::PlaybackEvent::Sound { name, .. } = event {
                if let Some(path) = super::super::demo_sound_path(&name) {
                    if super::super::SfxPlayer::load_wav(&sounds, &path).is_some() { found = true; break; }
                }
            }
        }
        if found || done { break; }
    }
    assert!(found, "recorded sound must resolve to a decodable asset");
}
#[test]
fn bot_voice_selection_uses_original_model_groups_and_thresholds() {
    use crate::frontend::map_view::BotVoice;
    for (model, expected) in [(b"LR300".as_slice(), "lr300"), (b"rd_600m", "lr300"),
        (b"kc_301f", "lr300"), (b"fatman", "ron"), (b"rock_ray", "baster"),
        (b"paul", "baster"), (b"cat", "cat"), (b"../bad", "default")] {
        assert_eq!(super::super::player_voice_directory(model), expected);
    }
    for (value, file) in [(24, "pain25.wav"), (25, "pain50.wav"),
        (49, "pain50.wav"), (50, "pain75.wav"), (74, "pain75.wav"), (75, "pain100.wav"),
        (76, "pain100.wav")] {
        assert_eq!(super::super::bot_voice_filename(BotVoice::Pain(value)), file);
    }
    assert_eq!(super::super::bot_voice_filename(BotVoice::Death), "death1.wav");
}

#[test]
fn spatial_pan_and_attenuation_match_og_formula() {
    let mut sfx = super::super::SfxPlayer::new(None, 1.0);
    sfx.set_listener([0.0, 0.0, 0.0], 0.0);
    // Dead ahead (+Y): equal left/right, attenuated by dist/1000.
    let (l, r) = sfx.spatial_gains([0.0, 500.0, 0.0], 1000.0);
    assert!((l - 0.5).abs() < 1e-5 && (r - 0.5).abs() < 1e-5, "ahead: l={l} r={r}");
    // Directly to the right (+X): left=0, right=atten.
    let (l, r) = sfx.spatial_gains([500.0, 0.0, 0.0], 1000.0);
    assert!(l.abs() < 1e-5 && (r - 0.5).abs() < 1e-5, "right: l={l} r={r}");
    // Directly to the left (-X): left=atten, right=0.
    let (l, r) = sfx.spatial_gains([-500.0, 0.0, 0.0], 1000.0);
    assert!((l - 0.5).abs() < 1e-5 && r.abs() < 1e-5, "left: l={l} r={r}");
    // Beyond clip distance (1000.0): silent.
    let (l, r) = sfx.spatial_gains([1000.0, 0.0, 0.0], 1000.0);
    assert!(l == 0.0 && r == 0.0);
    // Mono S16 sample 1000 panned (0.25, 0.75) -> stereo (250, 750).
    let mono = 1000i16.to_le_bytes();
    let stereo = super::super::SfxPlayer::pan_pcm_to_stereo(&mono, 1, 0.25, 0.75);
    assert_eq!(stereo.len(), 4);
    assert_eq!(i16::from_le_bytes([stereo[0], stereo[1]]), 250);
    assert_eq!(i16::from_le_bytes([stereo[2], stereo[3]]), 750);
}

#[test]
fn newly_wired_sound_helpers_and_assets_are_valid() {
    assert_eq!(super::super::player_pain_filename(10), "pain25.wav");
    assert_eq!(super::super::player_pain_filename(40), "pain50.wav");
    assert_eq!(super::super::player_pain_filename(60), "pain75.wav");
    assert_eq!(super::super::player_pain_filename(90), "pain100.wav");
    assert_eq!(super::super::normalize_player_model_name(Some(b"players/fatman")), b"fatman");
    assert_eq!(super::super::normalize_player_model_name(Some(b"Players\\lr300.smd")), b"lr300");
    assert_eq!(super::super::normalize_player_model_name(None), b"baster");
    let skins = super::super::parse_skins_ini(b"[TotalSkins]\nNum=2\n[Skin0]\nModel=players/baster\nColor=0\n[Skin1]\nModel=players/lr300\nColor=2\n");
    assert_eq!(skins.len(), 2);
    assert_eq!(skins[1].model, b"lr300");
    assert_eq!(skins[1].color, 2);
    if let Ok(data) = std::env::var("SHINE_TEST_DATA_DIRECTORY") {
        let sounds = std::path::Path::new(&data).join("Sounds");
        for path in [
            "misc/glass_1.wav",
            "misc/glass_2.wav",
            "misc/gib_sound.wav",
            "misc/gib_sound_2.wav",
            "weapon/brass.wav",
            "misc/spawn.wav",
            "coment/fight.wav",
            "coment/start.wav",
            "coment/gamebegin.wav",
            "player/water_in.wav",
            "player/water_out.wav",
            "player/player_underwater.wav",
            "player/stepwade.wav",
            "player/beton_jump.wav",
            "player/beton_run_1_l.wav",
            "player/beton_run_1_r.wav",
            "player/metal_jump.wav",
            "player/metal_run_1_l.wav",
            "player/metal_run_1_r.wav",
            "player/wood_jump.wav",
            "player/wood_run_1_l.wav",
            "player/wood_run_1_r.wav",
            "player/sand_jump.wav",
            "player/sand_run_1_l.wav",
            "player/sand_run_1_r.wav",
            "player/mud_jump.wav",
            "player/mud_run_1_l.wav",
            "player/mud_run_1_r.wav",
            "player/baster/pain_1.wav",
            "player/baster/pain_2.wav",
            "player/baster/gurp1.wav",
            "player/baster/gurp2.wav",
            "player/baster/drown.wav",
            "player/baster/death2.wav",
            "player/baster/death3.wav",
            "player/stepladder.wav",
            "player/stepwade.wav",
            "weapon/mg/mg_1.wav",
            "weapon/mg/mg_2.wav",
            "weapon/gl/Hgrenb1a.wav",
            "weapon/gl/Hgrenb2a.wav",
            "weapon/gl/expl.wav",
            "weapon/gl/expl_1.wav",
            "weapon/rl/rl_expl_1.wav",
            "weapon/rl/rl_expl_2.wav",
            "weapon/rl/rl_4_1.wav",
            "weapon/rl/rl_6_1.wav",
            "weapon/rl/fly.wav",
            "weapon/supersonic/fly1.wav",
            "weapon/hyperblaster/expl.wav",
            "weapon/hyperblaster/expl_2.wav",
            "ambient/dsthund1.wav",
            "ambient/dsthund2.wav",
            "ambient/dsthund3.wav",
            "items/fatality.wav",
            "items/protector.wav",
            "items/boomer.wav",
            "items/poweruprespawn.wav",
            "items/poweruprespawn1.wav",
            "coment/blueret.wav",
            "coment/redret.wav",
            "weapon/ricochet1.wav",
            "weapon/ricochet2.wav",
            "elevator/big_start.wav",
            "elevator/big_go.wav",
            "elevator/big_end.wav",
            "elevator/slow_platf_start.wav",
            "elevator/slow_platf_go.wav",
            "elevator/slow_platf_end.wav",
        ] {
            assert!(
                !super::super::SfxPlayer::load_wav(&sounds, path).unwrap_or_else(|| panic!("missing {path}")).pcm.is_empty(),
                "{path}"
            );
        }
        for weapon_idx in 0..9 {
            for path in super::super::weapon_fire_sound_candidates(weapon_idx) {
                assert!(
                    !super::super::SfxPlayer::load_wav(&sounds, path).unwrap_or_else(|| panic!("missing {path}")).pcm.is_empty(),
                    "weapon {weapon_idx}: {path}"
                );
            }
        }
    }
}

#[test]
fn bot_shot_attenuation_is_bounded_and_distance_based() {
    let listener = [0.0; 3];
    assert_eq!(super::super::bot_shot_gain([0.0; 3], listener), 1.0);
    assert_eq!(super::super::bot_shot_gain([128.0, 0.0, 0.0], listener), 1.0);
    assert_eq!(super::super::bot_shot_gain([1088.0, 0.0, 0.0], listener), 0.5);
    assert_eq!(super::super::bot_shot_gain([2048.0, 0.0, 0.0], listener), 0.0);
    assert_eq!(super::super::bot_shot_gain([f32::NAN, 0.0, 0.0], listener), 0.0);
    if let Ok(data) = std::env::var("SHINE_TEST_DATA_DIRECTORY") {
        let sounds = std::path::Path::new(&data).join("Sounds");
        let wav = super::super::SfxPlayer::load_wav(&sounds, "weapon/pistol/shot_2.wav").unwrap();
        assert!(!wav.pcm.is_empty());
        for path in ["player/lr300/pain25.wav", "player/lr300/pain50.wav",
            "player/lr300/pain75.wav", "player/lr300/pain100.wav", "player/lr300/death1.wav",
            "player/default/pain25.wav", "player/default/death1.wav"] {
            assert!(!super::super::SfxPlayer::load_wav(&sounds, path).unwrap().pcm.is_empty(), "{path}");
        }
    }
}


#[test]
fn domination_limits_countdown_and_results() {
    use MatchResult::*;
    let profiles = parse_mission_limits(b".Profile 'Test'\nVars (FragLimit = 5 PointsOfVictory = 12 TimeLimit = 3)\n.Profile 'Off'\nVars (pointsofvictory = 0)\n");
    let limit = mission_score_limit(b"Domination", profiles.first());
    assert_eq!(limit, Some(12));
    assert_eq!(mission_score_limit(b"Domination", profiles.get(1)), None);
    assert_eq!(mission_score_limit(b"Domination", None), Some(100));
    assert_eq!(mission_score_limit(b"Assault", None), Some(100));
    assert_eq!(point_match_result(limit, [11, 11], false), None);
    assert_eq!(point_match_result(limit, [12, 12], true), Some((Win, "BlueHit")));
    assert_eq!(point_match_result(limit, [11, 12], false), Some((Loss, "RedHit")));
    assert_eq!(point_match_result(None, [120, 110], false), None);
    assert_eq!(point_match_result(limit, [1, 0], true), Some((Win, "TimeLimitHit")));
    assert_eq!(point_match_result(limit, [1, 2], true), Some((Loss, "TimeLimitHit")));
    assert_eq!(point_match_result(limit, [1, 1], true), Some((Draw, "TimeLimitHit")));
    assert_eq!(match_clock_seconds(Some(1200.0), 0.1), 1200);
    assert_eq!(match_clock_seconds(Some(1200.0), 1.0), 1199);
    assert_eq!(match_clock_seconds(Some(1200.0), 1199.99), 1);
    assert_eq!(match_clock_seconds(Some(1200.0), 1200.1), 0);
    assert_eq!(match_clock_seconds(None, 61.2), 61);
}

#[test]
fn shipped_mission_rosters_parse() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let missions = super::super::parse_single_missions(Some(&std::path::Path::new(&dir).join("Scripts")));
    assert!(!missions.is_empty());
    assert_eq!(missions[0].score_limit, Some(10));
    assert_eq!(missions[3].score_limit, Some(5));
    assert_eq!(missions[5].score_limit, Some(5));
    for map in [b"rng".as_slice(), b"tmm_dom"] {
        let mission = missions.iter().find(|m| m.map.eq_ignore_ascii_case(map)
            && m.task_type.eq_ignore_ascii_case(b"Domination")).unwrap();
        assert_eq!((mission.score_limit, mission.time_limit_minutes), (Some(100), Some(20)));
    }
    for mission in missions {
        assert_eq!(super::super::mission_bot_roster(&mission, 3), super::super::mission_bot_roster(&mission, 2));
        for entry in mission.bots.iter().flatten() {
            assert!(crate::engine::bot_logic::BotRosterEntry::parse(entry).is_some(),
                "invalid roster entry: {:?}", String::from_utf8_lossy(entry));
        }
    }
}

#[test]
fn shipped_default_door_sounds_are_loadable() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    for path in ["elevator/fast_platf_start.wav", "elevator/fast_platf_go.wav", "elevator/fast_platf_end.wav"] {
        let wav = SfxPlayer::load_wav(&Path::new(&data).join("Sounds"), path)
            .expect("default door sound");
        assert!(wav.freq > 0 && wav.channels > 0 && !wav.pcm.is_empty());
    }
}

#[test]
fn translates_sdl3_quit_window_and_input_events() {
    let mut loop_state = MainLoopState::default();
    let mut queue = InputEventQueue::default();

    let key = RawSdlEvent {
        key: SdlKeyboardEvent {
            r#type: SDL_EVENT_KEY_DOWN,
            reserved: 0,
            timestamp: 0,
            window_id: 1,
            which: 0,
            scancode: 0,
            key: b'w' as u32,
            r#mod: 1,
            raw: 0,
            down: true,
            repeat: false,
        },
    };
    apply_sdl3_event(&key, &mut loop_state, &mut queue);
    assert_eq!(
        queue.events,
        vec![QueuedInputEvent::KeyDown { key: b'w' as u32, modifiers: 1 }]
    );

    let min = RawSdlEvent {
        padding: {
            let mut buf = [0u8; 128];
            buf[..4].copy_from_slice(&SDL_EVENT_WINDOW_MINIMIZED.to_le_bytes());
            buf
        },
    };
    apply_sdl3_event(&min, &mut loop_state, &mut queue);
    assert!(loop_state.minimized);

    let quit = RawSdlEvent {
        padding: {
            let mut buf = [0u8; 128];
            buf[..4].copy_from_slice(&SDL_EVENT_QUIT.to_le_bytes());
            buf
        },
    };
    apply_sdl3_event(&quit, &mut loop_state, &mut queue);
    assert!(loop_state.quit_requested);
}

#[test]
fn fire_uv_for_face_fixes_degenerate_side_walls_and_preserves_front_faces() {
    let front_tc = [[0.0, 0.0], [0.5, 0.0], [0.0, 0.5]];
    let kept = fire_uv_for_face([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], front_tc, 0.5);
    assert_eq!(kept, front_tc);

    // Extruded X-facing side wall where front/back share (u, v) = (0.25, 0.25)/(0.25, 0.75)
    let side_tc = [[0.25, 0.25], [0.25, 0.25], [0.25, 0.75]];
    let fixed = fire_uv_for_face([1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [1.0, 1.0, 0.0], side_tc, 0.5);
    let area = 0.5
        * ((fixed[1][0] - fixed[0][0]) * (fixed[2][1] - fixed[0][1])
            - (fixed[2][0] - fixed[0][0]) * (fixed[1][1] - fixed[0][1]))
            .abs();
    assert!(area > 0.05, "expected non-zero 2D UV area on side wall, got {area}");
}

#[test]
fn wrap_text_lines_preserves_cp1250_bytes_verbatim() {
    // "Souboj začal. Úkolem mise je zabít nepřítele" in Windows-1250
    let cp1250 = b"Souboj za\xe8al. \xdakolem mise je zab\xedt nep\xf8\xedtele";
    let lines = wrap_text_lines(cp1250, 20);
    assert_eq!(
        lines,
        vec![
            b"Souboj za\xe8al. \xdakolem".to_vec(),
            b"mise je zab\xedt".to_vec(),
            b"nep\xf8\xedtele".to_vec(),
        ]
    );
}

#[test]
fn menu_music_player_clamps_volume_and_respects_disabled_flag() {
    let cfg = Config::parse_text(b"[Sound]\ncdvolume = 0.75\nNoSound = 0\n").unwrap();
    let vol = parse_ini_f32(&cfg, b"Sound", b"cdvolume", 1.0);
    assert!((vol - 0.75).abs() < 1e-6);

    let mut disabled = MenuMusicPlayer::new(Some(PathBuf::from("Data/Music")), false, 2.5);
    assert!((disabled.volume - 1.0).abs() < 1e-6);
    disabled.play(2, true);
    assert_eq!(disabled.current_track, None);
    assert!(disabled.pending_decode.is_none());

    let mut player = MenuMusicPlayer::new(Some(PathBuf::from("Data/Music")), true, -0.5);
    assert_eq!(player.volume, 0.0);
    player.play(1, true); // track 1 is data track, not audio
    assert_eq!(player.current_track, None);
    player.set_volume(0.4);
    assert!((player.volume - 0.4).abs() < 1e-6);
}

#[test]
fn measure_and_wrap_font_text_respects_pixel_width_and_escapes() {
    let font = BitmapFont {
        texture: GlTexture { id: 0, width: 256, height: 256 },
        glyphs: vec![crate::renderer::formats::font::FontGlyph32 { x: 0, y: 0, width: 8, height: 12 }; 96],
    };
    // Each glyph is 8 + 2 = 10px, space is 4px.
    // "abcd efgh" = 40 + 4 + 40 = 84px -> wraps at space when max_width = 60.0.
    let lines = measure_and_wrap_font_text(&font, b"\\b255/0/0/255|abcd efgh", 60.0);
    assert_eq!(lines, vec![b"\\b255/0/0/255|abcd".to_vec(), b"efgh".to_vec()]);
    // Color escapes do not add to measured pixel width.
    assert_eq!(measure_bitmap_text_width(&font, b"\\c7/0/0/7|ab cd", 1.0), 44.0);
}

#[test]
fn console_autocomplete_matches_prefix_and_color_codes() {
    let matches = super::super::console::console_autocomplete_matches("r_port");
    assert_eq!(matches, vec![("r_portalsrecursive", super::super::console::ConsoleItemKind::ArchiveCvar)]);
    assert_eq!(super::super::console::ConsoleItemKind::Command.color(), [1.0, 1.0, 0.0, 1.0]);
    assert_eq!(super::super::console::ConsoleItemKind::ArchiveCvar.color(), [0.0, 1.0, 0.0, 1.0]);
}

#[test]
fn font_effector_texture_names_match_shipped_effectors() {
    let Ok(data_dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data_path = std::path::Path::new(&data_dir);
    assert_eq!(
        super::super::gl_textures::resolve_font_effector_texture(Some(data_path), "Font_medium", b"fallback"),
        b"interface/font_menu"
    );
    assert_eq!(
        super::super::gl_textures::resolve_font_effector_texture(Some(data_path), "Font_menu", b"fallback"),
        b"interface/stfont1"
    );
    assert_eq!(
        super::super::gl_textures::resolve_font_effector_texture(Some(data_path), "Font_boldmenu", b"fallback"),
        b"interface/stfont2"
    );
}

#[test]
fn demo_text_expands_localized_tokens_without_recoding_names() {
    let table = super::super::settings::LocalizationTable::parse_section(
        b"[English]\nNMOD2 = Trophy:\nNMODC3 = Machine gun\n", "English");
    assert_eq!(table.demo_text(b"$nmod2$ \xe8en $NMODC3$\xfeignored"), b"Trophy: \xe8en Machine gun");
    assert_eq!(table.demo_text(b"$unknown$"), b"unknown");
    assert_eq!(table.demo_text(b"$NMOD2$ $NMODC3\xfe"), b"Trophy: NMODC3");
    assert_eq!(table.demo_text(&b"$NMODC3$".repeat(300)).len(), 2047);
}

#[test]
fn localization_table_parses_section_and_falls_back_to_english() {
    let ini = b"[English]\nEASY = Easy\nQuit = Quit\n[Czech]\nEASY = Lehka\n";
    let cz = super::super::settings::LocalizationTable::parse_section(ini, "Czech");
    assert_eq!(cz.get_or("easy", b"fallback"), b"Lehka");
    let fr = super::super::settings::LocalizationTable::parse_section(ini, "French");
    assert_eq!(fr.get_or("EASY", b"fallback"), b"Easy");
    assert_eq!(fr.get_or("MissingKey", b"Fallback"), b"Fallback");
}

#[test]
fn credits_ini_parses_entries_from_total_count() {
    let ini = b"[Total]\nNums = 2\n[0]\nName = Alice\nJ1 = Lead\nJ2 = Engine\n[1]\nName = Bob\nJ1 = Art\nJ2 =\n";
    let credits = super::super::settings::parse_credits_ini(ini);
    assert_eq!(credits.len(), 2);
    assert_eq!(credits[0].name, b"Alice");
    assert_eq!(credits[0].j1, b"Lead");
    assert_eq!(credits[0].j2, b"Engine");
    assert_eq!(credits[1].name, b"Bob");
    assert_eq!(credits[1].j2, b"");
}

#[test]
fn console_autocomplete_includes_fraglimit_and_timelimit() {
    assert_eq!(
        super::super::console::console_autocomplete_matches("pointsof"),
        vec![("pointsofvictory", super::super::console::ConsoleItemKind::ClientCvar)],
    );
    assert_eq!(
        super::super::console::console_autocomplete_matches("fraglim"),
        vec![("fraglimit", super::super::console::ConsoleItemKind::ClientCvar)],
    );
    assert_eq!(
        super::super::console::console_autocomplete_matches("timelim"),
        vec![("timelimit", super::super::console::ConsoleItemKind::ClientCvar)],
    );
    assert_eq!(
        super::super::console::console_autocomplete_matches("og_inacc"),
        vec![("og_inaccuracy", super::super::console::ConsoleItemKind::ClientCvar)],
    );
}

#[test]
fn ui_title_bar_hit_test_matches_og_inclusive_20px_strip() {
    use super::super::settings::{UI_TITLE_BAR_HEIGHT, hit_test_title_bar};

    assert_eq!(UI_TITLE_BAR_HEIGHT, 20.0);
    // Inclusive corners of a 270px window at (62, 32).
    assert!(hit_test_title_bar(62.0, 32.0, 62.0, 32.0, 270.0));
    assert!(hit_test_title_bar(332.0, 52.0, 62.0, 32.0, 270.0));
    // Outside horizontally or below the 20px title bar.
    assert!(!hit_test_title_bar(61.9, 40.0, 62.0, 32.0, 270.0));
    assert!(!hit_test_title_bar(332.1, 40.0, 62.0, 32.0, 270.0));
    assert!(!hit_test_title_bar(100.0, 31.9, 62.0, 32.0, 270.0));
    assert!(!hit_test_title_bar(100.0, 52.1, 62.0, 32.0, 270.0));
}

#[test]
fn welcome_checkbox_gets_clicks_over_console_at_640x480() {
    let loc = super::super::settings::LocalizationTable::default();
    let mut layout = super::super::settings::load_menu_layout_for_language(480, "English", &loc);
    let x = layout.welcome.cb_x + 6.0;
    let y = layout.welcome.cb_y + 8.0;
    assert!(layout.console_button_hit(x, y, false));
    assert!(!layout.console_button_hit(x, y, true));
    assert!(layout.console_button_hit(40.0, y, true));
    layout.move_welcome_to(150.0, 100.0);
    assert!(layout.console_button_hit(x, y, true));
}

#[test]
fn menu_layout_drag_moves_windows_and_child_widgets_by_delta() {
    let loc = super::super::settings::LocalizationTable::default();
    let mut layout = super::super::settings::load_menu_layout_for_language(768, "English", &loc);

    // Settings sub-window (idx 2)
    let (sx0, sy0) = (layout.sub_windows[2].x, layout.sub_windows[2].y);
    let sb0 = (layout.settings_buttons[0].x, layout.settings_buttons[0].y);
    layout.move_sub_window_to(2, sx0 + 120.0, sy0 + 48.0);
    assert_eq!((layout.sub_windows[2].x, layout.sub_windows[2].y), (sx0 + 120.0, sy0 + 48.0));
    assert_eq!(
        (layout.settings_buttons[0].x, layout.settings_buttons[0].y),
        (sb0.0 + 120.0, sb0.1 + 48.0),
    );

    // Single-player sub-window (idx 0)
    let (px0, py0) = (layout.sub_windows[0].x, layout.sub_windows[0].y);
    let sp0 = (layout.single_player.start_btn.x, layout.single_player.start_btn.y);
    let lbl0 = (layout.single_player.mission_label_x, layout.single_player.mission_label_y);
    layout.move_sub_window_to(0, px0 + 20.0, py0 + 30.0);
    assert_eq!((layout.single_player.start_btn.x, layout.single_player.start_btn.y), (sp0.0 + 20.0, sp0.1 + 30.0));
    assert_eq!((layout.single_player.mission_label_x, layout.single_player.mission_label_y), (lbl0.0 + 20.0, lbl0.1 + 30.0));

    // Welcome & pause menu
    let (wx0, wy0) = (layout.welcome.x, layout.welcome.y);
    let ok0 = (layout.welcome.ok_btn.x, layout.welcome.ok_btn.y);
    layout.move_welcome_to(wx0 - 15.0, wy0 + 25.0);
    assert_eq!((layout.welcome.ok_btn.x, layout.welcome.ok_btn.y), (ok0.0 - 15.0, ok0.1 + 25.0));

    let (gx0, gy0) = (layout.pause_menu.x, layout.pause_menu.y);
    let gb0 = (layout.pause_menu.buttons[0].x, layout.pause_menu.buttons[0].y);
    layout.move_pause_menu_to(gx0 + 50.0, gy0 + 10.0);
    assert_eq!((layout.pause_menu.buttons[0].x, layout.pause_menu.buttons[0].y), (gb0.0 + 50.0, gb0.1 + 10.0));
}

#[test]
fn welcome_win_preference_updates_and_persists_shine_ini() {
    use super::super::settings::{save_welcome_win_preference, update_ini_section_key};

    // Updates existing key inside [player] case-insensitively and preserves CRLF.
    let existing = b"[Render]\r\nwidth = 1024\r\n[player]\r\nName = Hero\r\nWelcomeWin = 1\r\n[Sound]\r\nVolume = 100\r\n";
    let updated = update_ini_section_key(existing, b"Player", b"WelcomeWin", b"0");
    assert_eq!(
        updated,
        b"[Render]\r\nwidth = 1024\r\n[player]\r\nName = Hero\r\nWelcomeWin = 0\r\n[Sound]\r\nVolume = 100\r\n"
    );

    // Inserts key at end of [Player] when section exists without WelcomeWin.
    let no_key = b"[Player]\nName = Hero\n[Sound]\nVolume = 50\n";
    let inserted = update_ini_section_key(no_key, b"Player", b"WelcomeWin", b"0");
    assert_eq!(
        inserted,
        b"[Player]\nName = Hero\nWelcomeWin = 0\n[Sound]\nVolume = 50\n"
    );

    // Appends [Player] section when missing entirely and round-trips through disk.
    let tmp = std::env::temp_dir().join(format!(
        "shine_welcome_win_test_{}.ini",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&tmp);
    save_welcome_win_preference(&tmp, false).unwrap();
    let cfg = crate::engine::startup::Config::parse_text_lenient(&std::fs::read(&tmp).unwrap());
    assert_eq!(super::super::settings::parse_ini_i32(&cfg, b"Player", b"WelcomeWin", 1), 0);

    save_welcome_win_preference(&tmp, true).unwrap();
    let cfg = crate::engine::startup::Config::parse_text_lenient(&std::fs::read(&tmp).unwrap());
    assert_eq!(super::super::settings::parse_ini_i32(&cfg, b"Player", b"WelcomeWin", 0), 1);
    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn sfx_player_prefers_overlay_sounds_and_clears_cache_on_switch() {
    let make_wav = |samples: &[i16]| -> Vec<u8> {
        let data_len = (samples.len() * 2) as u32;
        let mut out = Vec::with_capacity(44 + data_len as usize);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + data_len).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes()); // PCM
        out.extend_from_slice(&1u16.to_le_bytes()); // mono
        out.extend_from_slice(&22050u32.to_le_bytes());
        out.extend_from_slice(&(22050u32 * 2).to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&data_len.to_le_bytes());
        for s in samples {
            out.extend_from_slice(&s.to_le_bytes());
        }
        out
    };

    let tmp = std::env::temp_dir().join(format!("shine_sfx_overlay_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let base = tmp.join("base");
    let ovr = tmp.join("ovr");
    std::fs::create_dir_all(base.join("ambient")).unwrap();
    std::fs::create_dir_all(ovr.join("ambient")).unwrap();
    std::fs::write(base.join("ambient/test.wav"), make_wav(&[100, 100])).unwrap();
    std::fs::write(ovr.join("ambient/test.wav"), make_wav(&[500, 500, 500])).unwrap();
    std::fs::write(ovr.join("ambient/only_ovr.wav"), make_wav(&[300])).unwrap();

    let mut sfx = SfxPlayer::new(Some(base), 0.0);
    assert!(sfx.has_sound("ambient/test.wav"));
    assert!(!sfx.has_sound("ambient/only_ovr.wav"));
    assert_eq!(sfx.cache.get("ambient/test.wav").unwrap().as_ref().unwrap().pcm.len(), 4);

    sfx.set_overlay_sounds_dirs(vec![ovr]);
    assert!(sfx.cache.is_empty(), "cache should clear when overlay dirs change");
    assert!(sfx.has_sound("ambient/test.wav"));
    assert!(sfx.has_sound("ambient/only_ovr.wav"));
    assert_eq!(sfx.cache.get("ambient/test.wav").unwrap().as_ref().unwrap().pcm.len(), 6);

    sfx.set_overlay_sounds_dirs(Vec::new());
    assert!(!sfx.has_sound("ambient/only_ovr.wav"));
    let _ = std::fs::remove_dir_all(&tmp);
}
