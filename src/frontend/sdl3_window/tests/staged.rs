//! Staged runtime integration tests for console, rotation, scripts, and death cooldown.

use crate::engine::runtime::MainLoopState;
use super::super::*;
use super::super::ffi::*;
use super::super::settings::*;

#[test]
#[cfg(target_os = "linux")]
#[ignore = "run with python3 scripts/test-demo-playback.py in an isolated stage"]
fn staged_demo_playback() {
    use crate::engine::demo::DemoRecorder;
    unsafe extern "C" {
        fn SDL_PushEvent(event: *mut RawSdlEvent) -> bool;
    }
    let mut engine = super::staged_engine();
    let mut state = MainLoopState::default();
    let mut window = Sdl3Window::open("Demo playback", 800, 600, false, 24, 8).unwrap();
    assert!(window.game_options.smoke_trails, "demo playback test expects smoke trails enabled");
    assert!(window.brass_trail, "demo playback test expects brass trail enabled");
    assert_eq!(active_backend(), requested_backend_with_setting(GlBackendKind::Legacy));
    let render = |window: &mut Sdl3Window| {
        window.clear_and_swap();
        assert_eq!(unsafe { glGetError() }, 0);
    };
    let assert_menu = |window: &Sdl3Window| {
        assert!(window.active_map.is_none());
        assert!(window.demo_player.is_none());
        assert!(window.demo_last_snapshot.is_none());
        assert!(window.demo_impacts.is_empty());
        assert!(window.demo_center_print.is_none());
        assert!(window.demo_timedemo.is_none());
        assert!(window.demo_scores.is_empty());
        assert_eq!(window.demo_match_flags, 0);
        assert!(window.game_session.is_none());
    };

    assert_eq!(window.sub_menu.demos, ["enter-sp-2bots.sdm"]);
    window.selected_button = Some(3);
    let (x, y, _, h) = window.active_sub_window_rect(3);
    window.handle_sub_menu_click(3, x + 20.0, y + 38.0, &mut engine);
    window.handle_sub_menu_click(3, x + 20.0, y + h - 20.0, &mut engine);
    window.update_demo(0.0, &mut engine);
    render(&mut window);
    // Both 0x148 and 0x248 arrive in this single update. Keep the newer shot.
    window.update_demo(1.5625, &mut engine);
    let player = window.demo_player.as_ref().unwrap();
    let shot = player.local_shot().unwrap();
    assert_eq!((shot.weapon, shot.time), (0, 2.5518672));
    assert!(shot.age(player.clock().unwrap()) < 0.06);
    render(&mut window);
    window.update_demo(3.4375, &mut engine);
    assert_eq!(window.demo_player.as_ref().unwrap().clock(), Some(6.0));
    assert!(!engine.server_active && window.game_session.is_none());
    let map = window.active_map.as_ref().unwrap();
    assert!(map.bots.is_empty() && map.pickups.is_empty());
    assert!(!map.demo_entities.is_empty());
    render(&mut window);

    // At 6.8125 s the two halves of the lobby door are moving apart.
    window.update_demo(0.8125, &mut engine);
    let map = window.active_map.as_ref().unwrap();
    let left = map.demo_brush_translation(2).unwrap()[0];
    let right = map.demo_brush_translation(3).unwrap()[0];
    assert!((left + 35.895).abs() < 0.01 && (right - 35.895).abs() < 0.01);
    render(&mut window);
    window.update_demo(0.4375, &mut engine);
    assert_eq!(window.active_map.as_ref().unwrap().demo_brush_translation(2).unwrap()[0], -82.0);
    window.update_demo(3.0, &mut engine);
    let closing = window.active_map.as_ref().unwrap().demo_brush_translation(2).unwrap()[0];
    assert!((-45.0..-42.0).contains(&closing), "{closing}");
    window.update_demo(15.75, &mut engine);
    window.update_demo(10.75, &mut engine);
    let height = window.active_map.as_ref().unwrap().demo_brush_translation(13).unwrap()[2];
    assert!((height - 61.733).abs() < 0.01, "{height}");
    render(&mut window);

    // Cross the death and its short-lived event in one update.
    window.update_demo(1.25, &mut engine);
    assert_eq!(window.active_map.as_ref().unwrap().demo_brush_translation(13), Some([0.0, 0.0, 182.0]));
    assert!(window.demo_last_snapshot.as_ref().unwrap().server_time > 37.98);
    assert!(window.demo_player.as_ref().unwrap().actor_death(462, 38.0).is_some());
    assert!(window.active_map.as_ref().unwrap().demo_mark_count() > 0);
    let count = window.active_map.as_ref().unwrap().demo_mark_count();
    window.update_demo(0.0, &mut engine);
    assert_eq!(window.active_map.as_ref().unwrap().demo_mark_count(), count);
    let (falling, armed) = window.active_map.as_ref().unwrap().demo_player_pose(462).unwrap();
    assert!(armed);
    render(&mut window);
    window.update_demo(0.25, &mut engine);
    let (later, armed) = window.active_map.as_ref().unwrap().demo_player_pose(462).unwrap();
    assert!(armed && later != falling && later.iter().flatten().all(|v| v.is_finite()));
    window.update_demo(1.375, &mut engine);
    let (body, armed) = window.active_map.as_ref().unwrap().demo_player_pose(457).unwrap();
    assert!(armed && body != falling && body.iter().flatten().all(|v| v.is_finite()));
    render(&mut window);

    // At 51 seconds actor 465 has switched from pistol to shotgun.
    window.update_demo(11.375, &mut engine);
    let mut previous = None;
    let mut animated = false;
    for _ in 0..20 {
        window.update_demo(0.05, &mut engine);
        let pose = window.active_map.as_ref().unwrap().demo_player_pose(465);
        if let (Some((old, _)), Some((vertices, has_weapon))) = (&previous, &pose)
            && old != vertices
        {
            assert!(vertices.iter().flatten().all(|v| v.is_finite()));
            assert!(*has_weapon);
            render(&mut window);
            animated = true;
            break;
        }
        previous = pose;
    }
    assert!(animated, "expected a changing skeletal pose with a weapon bone");
    for _ in 0..400 {
        window.update_demo(0.05, &mut engine);
        if window.active_map.as_ref().unwrap().demo_entities.iter().any(|e| e.firing_pose()) {
            break;
        }
    }
    assert!(window.active_map.as_ref().unwrap().demo_entities.iter().any(|e| e.firing_pose()));
    render(&mut window);

    let mut tab = RawSdlEvent { padding: [0; 128] };
    tab.r#type = SDL_EVENT_KEY_DOWN;
    tab.key.key = SDLK_TAB;
    tab.key.down = true;
    assert!(unsafe { SDL_PushEvent(&mut tab) });
    window.poll_events(&mut state, &mut engine);
    assert!(window.keys_held.contains(&SDLK_TAB));
    assert!(!window.demo_standings().is_empty());
    render(&mut window);
    tab.r#type = SDL_EVENT_KEY_UP;
    tab.key.down = false;
    assert!(unsafe { SDL_PushEvent(&mut tab) });
    window.poll_events(&mut state, &mut engine);
    assert!(!window.keys_held.contains(&SDLK_TAB));
    let mut escape = RawSdlEvent { padding: [0; 128] };
    escape.r#type = SDL_EVENT_KEY_DOWN;
    escape.key.key = SDLK_ESCAPE;
    escape.key.down = true;
    assert!(unsafe { SDL_PushEvent(&mut escape) });
    window.poll_events(&mut state, &mut engine);
    assert!(!state.quit_requested);
    assert_menu(&window);
    render(&mut window);

    let path = Path::new("Data/Demos/single.sdm");
    let mut recorder = DemoRecorder::create(path, "enter").unwrap();
    recorder.record_snapshot(1.0, [-32.0, -128.0, 10.0], [0.0, 270.0, 0.0], 50).unwrap();
    recorder.finish().unwrap();
    window.console_input = "timedemo single".into();
    window.execute_console_line(&mut state, &mut engine);
    window.update_demo(0.0, &mut engine);
    assert_eq!(window.cam_pos, [-32.0, -128.0, 60.0]);
    assert_eq!(window.cam_yaw, 180.0);
    assert_eq!(window.demo_timedemo.unwrap().1, 1);
    render(&mut window);
    window.update_demo(0.0, &mut engine);
    assert_menu(&window);
    assert!(window.sub_menu.status_line.starts_with("Timedemo: 1 frames,"));

    // The first 50 ms sample and final endpoint should reach the renderer,
    // even with a wall-clock delta much larger than the whole recording.
    let path = Path::new("Data/Demos/motion.sdm");
    let mut recorder = DemoRecorder::create(path, "enter").unwrap();
    recorder.record_snapshot(0.0, [-32.0, -128.0, 10.0], [0.0, 270.0, 0.0], 50).unwrap();
    // Fragmented 0x15 (duration 0.1 s) follows the inline 0x14 on completion.
    recorder.record_test_commands(b"\x18\x03\0\x15\xcd\xcc").unwrap();
    recorder.record_test_commands(b"\x19\x06\0\xcc\x3dHUD\0\x14first\0").unwrap();
    recorder.record_test_commands(b"\x08\x01bot\0\x08\x05\xe8en\0\x09\x05\0\0\x82\x42\
        \x0a\x02\0\x05\x07\0\0\0\0\x3e\x0f\x05\x02\x02\0\x16\0\x81\0").unwrap();
    recorder.record_snapshot(0.1, [-16.0, -128.0, 10.0], [0.0, 290.0, 0.0], 50).unwrap();
    recorder.record_test_commands(b"\x08\x05unconnected\0\x16\0\0\0").unwrap();
    recorder.finish().unwrap();
    window.console_input = "timedemo motion".into();
    window.execute_console_line(&mut state, &mut engine);
    for i in 1..=2 {
        window.update_demo(2.0, &mut engine);
        render(&mut window);
        assert_eq!(window.cam_pos[0], -32.0 + 8.0 * i as f32);
        assert_eq!(window.cam_yaw, 180.0 + 10.0 * i as f32);
        let player = window.demo_player.as_ref().unwrap();
        assert_eq!(player.scene_time(window.demo_last_snapshot.as_ref().unwrap()), i as f32 * 0.05);
        assert_eq!(window.demo_center_print.as_ref().map(|(text, _)| text.as_slice()),
            (i == 1).then_some(&b"HUD"[..]));
        let rows = window.demo_standings();
        if i == 1 {
            assert_eq!(window.demo_match_flags, 0x81);
            assert_eq!(rows.len(), 2);
            assert_eq!(rows[0].name, b"\xe8en");
            assert_eq!((rows[0].score, rows[0].ping_ms, rows[0].team), (7, 125, 2));
            assert_eq!(rows[0].elapsed_seconds(64.0), 0);
            assert_eq!(rows[0].elapsed_seconds(126.9), 61);
        } else {
            assert_eq!(window.demo_match_flags, 0);
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].name, b"bot");
        }
    }
    window.update_demo(2.0, &mut engine);
    assert_menu(&window);
    assert!(window.sub_menu.status_line.starts_with("Timedemo: 2 frames,"));

    // Truncate the stop payload after a valid second snapshot. The first
    // frame loads a real map before the second update encounters the error.
    let mut truncated = std::fs::read(path).unwrap();
    truncated.pop();
    std::fs::write("Data/Demos/broken.sdm", truncated).unwrap();
    window.console_input = "play broken".into();
    window.execute_console_line(&mut state, &mut engine);
    window.update_demo(0.0, &mut engine);
    assert!(window.active_map.is_some());
    window.update_demo(0.2, &mut engine);
    assert_menu(&window);
    assert!(window.sub_menu.status_line.starts_with("Demo playback failed:"));
    render(&mut window);
}

#[test]
#[cfg(target_os = "linux")]
#[ignore = "requires a staged game root, isolated XDG directories and an SDL display"]
fn staged_console_rotation() {
    let mut engine = super::staged_engine();
    let mut window = Sdl3Window::open("Rotation", 800, 600, false, 24, 8).unwrap();
    let mut run = |w: &mut Sdl3Window, cmd: &str| {
        w.console_input = cmd.into();
        w.execute_console_line(&mut MainLoopState::default(), &mut engine);
    };
    run(&mut window, "lev enter");
    assert_eq!(window.game_session.as_ref().unwrap().match_state.task_type, "SinglePlayer");
    run(&mut window, "lev enter Team");
    run(&mut window, "restart");
    assert_eq!(window.game_session.as_ref().unwrap().match_state.task_type, "Team");
    run(&mut window, "changelevel rng");
    assert_eq!(window.restart_source.as_ref().unwrap().name, "rng");
    assert_eq!(window.game_session.as_ref().unwrap().match_state.task_type, "Team");
    std::fs::write("Data/Scripts/ConsoleRotation.txt",
        "Map = enter\nGameType = Deathmatch\nMap = rng\nGameType = Domination\nPointsOfVictory = 25\n").unwrap();
    run(&mut window, "mapsloop consolerotation");
    assert_eq!(window.restart_source.as_ref().unwrap().name, "enter");
    run(&mut window, "nextmap");
    assert_eq!(window.game_session.as_ref().unwrap().match_state.score_limit, Some(25));
    run(&mut window, "nextmap");
    assert_eq!(window.restart_source.as_ref().unwrap().name, "enter");
    run(&mut window, "lev missing-no-such-map");
    assert_eq!(window.restart_source.as_ref().unwrap().name, "enter");
}

#[test]
fn zoom_interpolates_horizontal_angles_and_restores_fov() {
    let mut zoom = super::super::session::ViewZoom::default();
    let fov = |zoom: &super::super::session::ViewZoom| {
        zoom.view_fov(90.0, 22.0, 1600, 900, false, false, 0.0)
    };
    let normal = fov(&zoom);
    assert_eq!(normal.x, 90.0);
    assert!((normal.y - 58.71551).abs() < 0.001);
    zoom.enabled = true;
    zoom.advance(0.075);
    let mid = fov(&zoom);
    assert!((mid.x - (90.0 + 22.0) * 0.5).abs() < 0.001);
    zoom.advance(0.075);
    let zoomed = fov(&zoom);
    assert!((zoomed.x - 22.0).abs() < 0.001);
    zoom.enabled = false;
    zoom.advance(0.15);
    assert_eq!(fov(&zoom), normal);
}

#[test]
fn player_eye_height_matches_og_standing_and_crouching() {
    let mut p = crate::frontend::match_sim::PlayerState::new_spawned([0.0; 3], b"baster".to_vec(), None, None);
    assert_eq!(p.eye_height(), 55.0);
    p.crouching = true;
    assert_eq!(p.eye_height(), 35.0);
    p.reset_death_loadout(0.0);
    assert!(!p.crouching);
    assert_eq!(p.eye_height(), 55.0);
}

#[test]
#[cfg(target_os = "linux")]
#[ignore = "requires a staged game root, isolated XDG directories and an SDL display"]
fn staged_console_scripts() {
    let mut engine = super::staged_engine();
    let mut state = MainLoopState::default();
    let mut window = Sdl3Window::open("Scripts", 800, 600, false, 24, 8).unwrap();
    let scripts = super::super::settings::native_progress_dir().unwrap().parent().unwrap().join("Scripts");
    std::fs::create_dir_all(&scripts).unwrap();
    std::fs::write(scripts.join("test script.cfg"),
        "\u{feff}// ignored; quit\r\nalias greet \"echo first; wait; echo second\"\r\nGREET").unwrap();
    window.console_input = "exec \"test script.cfg\"; echo \"third; part\"".into();
    window.execute_console_line(&mut state, &mut engine);
    assert_eq!(window.console_lines.last().unwrap(), b"first");
    assert!(!state.quit_requested);
    window.console_input = "unfinished input".into();
    window.poll_events(&mut state, &mut engine);
    assert!(window.console_lines.ends_with(&[b"second".to_vec(), b"third; part".to_vec()]));
    assert_eq!(window.console_input, "unfinished input");
    assert_eq!(window.console_history.len(), 1);
    window.console_input = "alias greet echo replaced; greet".into();
    window.execute_console_line(&mut state, &mut engine);
    assert_eq!(window.console_lines.last().unwrap(), b"replaced");
    window.console_input = "alias a b; alias b a; a; echo recovered".into();
    window.execute_console_line(&mut state, &mut engine);
    assert!(window.console_lines.ends_with(&[
        b"Console expansion limit reached.".to_vec(), b"recovered".to_vec(),
    ]));
    window.console_input = "exec ../outside.cfg".into();
    window.execute_console_line(&mut state, &mut engine);
    assert!(window.console_lines.last().unwrap().starts_with(b"Usage: exec"));
}

#[test]
#[cfg(target_os = "linux")]
#[ignore = "requires a staged game root, isolated XDG directories and an SDL display"]
fn staged_console_commands() {
    let mut engine = super::staged_engine();
    let mut window = Sdl3Window::open("Console", 800, 600, false, 24, 8).unwrap();
    let mut run = |w: &mut Sdl3Window, cmd: &str| {
        w.console_input = cmd.into();
        w.execute_console_line(&mut MainLoopState::default(), &mut engine);
    };
    for cmd in ["path", "LOAD slot", "save slot"] {
        run(&mut window, cmd);
        assert_eq!(window.console_lines.last().unwrap(), format!("> {cmd}").as_bytes());
    }
    run(&mut window, "EcHo   \"one  two\" three");
    assert_eq!(window.console_lines.last().unwrap(), b"one  two three");
    run(&mut window, "echo");
    assert!(window.console_lines.last().unwrap().is_empty());
    run(&mut window, "restart");
    assert_eq!(window.console_lines.last().unwrap(), b"No active game to restart.");
    run(&mut window, "DIR");
    assert!(window.console_lines.iter().any(|line| {
        line.to_ascii_lowercase().starts_with(b"enter.slv ") && line.contains(&b'k')
            && !line.ends_with(b"[invalid or unreadable SLV]")
    }));
    run(&mut window, "map enter");
    let before = window.active_map.as_ref().unwrap().bots.len();
    window.game_session.as_mut().unwrap().local_player_mut().frags = 7;
    run(&mut window, "bot mario n=Alice; bornbot Gregor n=Bob; ai_botsdump");
    assert_eq!(window.active_map.as_ref().unwrap().bots.len(), before + 2, "{:?}", window.console_lines);
    assert!(window.console_lines.last().unwrap().windows(3).any(|s| s == b"Bob"));
    run(&mut window, "ClearMGMFrames; RecalcJumpPads; loadrmap");
    assert!(window.console_lines.last().unwrap().ends_with(b"waypoints."));
    run(&mut window, "removebot Alice; kick Bob");
    assert_eq!(window.active_map.as_ref().unwrap().bots.len(), before);
    assert_eq!(window.game_session.as_ref().unwrap().local_player().frags, 7);
    run(&mut window, "give weapon_shotgun; statmem");
    assert!(window.game_session.as_ref().unwrap().local_player().owned_weapons[2]);
    assert!(window.console_lines.last().unwrap().starts_with(b"Sound cache:"));
    run(&mut window, "ClearCache");
    assert!(window.sfx.cache.is_empty());
    run(&mut window, "aviplay no-such-movie.avi");
    assert!(window.console_lines.last().unwrap().starts_with(b"Cannot play"));
    run(&mut window, "PlayIntro");
    assert!(window.console_lines.last().unwrap().starts_with(b"PlayIntro requires"));
    run(&mut window, "cd off; cd eject; cd remap 1 4; cd info");
    assert!(window.cd_disabled && window.cd_ejected);
    assert_eq!(window.cd_remap[2], 4);
    run(&mut window, "cd remap 3 invalid");
    assert_eq!(window.cd_remap[1], 1);
    run(&mut window, "cd on; cd close; cd reset");
    assert!(!window.cd_disabled && !window.cd_ejected);
    assert_eq!(window.cd_remap[2], 2);
    run(&mut window, "sizedown");
    assert_eq!(window.view_size, 90);
    window.clear_and_swap();
    assert_eq!(unsafe { glGetError() }, 0);
    run(&mut window, "viewsize 1; sizeup");
    assert_eq!(window.view_size, 40);
    run(&mut window, "viewsize 100");
    run(&mut window, "pause");
    assert!(window.pause_menu_open);
    run(&mut window, "Togglemenu");
    assert!(!window.pause_menu_open);
    run(&mut window, "taunt");
    assert!(window.taunt_menu_open);
    run(&mut window, "taunt");
    let task = std::mem::replace(&mut window.game_session.as_mut().unwrap().match_state.task_type, "CTF".into());
    run(&mut window, "botcommand");
    assert_eq!(window.radio_menu_stage, Some(1));
    run(&mut window, "botcommand");
    run(&mut window, "color 7; color");
    assert_eq!(window.console_lines.last().unwrap(), b"\"color\" is \"1\"");
    window.game_session.as_mut().unwrap().match_state.task_type = task;
    run(&mut window, "name \"Test Player\"; name");
    assert_eq!(window.console_lines.last().unwrap(), b"\"name\" is \"Test Player\"");
    run(&mut window, "message");
    assert_eq!(window.chat_prompt, Some(false));
    run(&mut window, "hello; kill");
    assert_eq!(window.hud_feed.last().unwrap().0, b"Test Player: hello; kill");
    assert!(window.game_session.as_ref().unwrap().local_player().health > 0);
    run(&mut window, "teammessage");
    run(&mut window, "ready");
    assert_eq!(window.hud_feed.last().unwrap().0, b"[team] Test Player: ready");
    run(&mut window, "tell \"Test Player\" received");
    assert_eq!(window.hud_feed.last().unwrap().0, b"[to Test Player] Test Player: received");
    run(&mut window, "say hello; say_team go; score; getscore 0");
    assert!(window.console_lines.last().unwrap().starts_with(b"0 Test Player:"));
    run(&mut window, "ping");
    assert!(window.console_lines.last().unwrap().ends_with(b"local (0 ms)"));
    run(&mut window, "bind K \"echo bound; echo key\"; isbinded k");
    assert!(window.console_lines.last().unwrap().ends_with(b"\"echo bound; echo key\""));
    let press_k = |w: &mut Sdl3Window| {
        unsafe extern "C" { fn SDL_PushEvent(event: *mut RawSdlEvent) -> bool; }
        let mut key = RawSdlEvent { padding: [0; 128] };
        key.r#type = SDL_EVENT_KEY_DOWN;
        key.key.key = b'k' as u32;
        key.key.down = true;
        assert!(unsafe { SDL_PushEvent(&mut key) });
        w.poll_events(&mut MainLoopState::default(), &mut super::staged_engine());
    };
    press_k(&mut window);
    assert!(window.console_lines.ends_with(&[b"bound".to_vec(), b"key".to_vec()]));
    run(&mut window, "unbind k; isbinded K");
    press_k(&mut window);
    assert!(window.console_lines.last().unwrap().ends_with(b"is not bound"));
    run(&mut window, "v_zoomfov");
    assert_eq!(window.console_lines.last().unwrap(), b"\"v_zoomfov\" is \"22\" default is \"22\"");
    run(&mut window, "Developer");
    assert_eq!(window.console_lines.last().unwrap(), b"\"Developer\" is \"0\" default is \"0\"");
    run(&mut window, "developer 2; developer");
    assert_eq!(window.console_lines.last().unwrap(), b"\"Developer\" is \"2\" default is \"0\"");
    run(&mut window, "developer 0");
    run(&mut window, "cl_color");
    assert_eq!(window.console_lines.last().unwrap(), b"\"cl_Color\" is \"1\" default is \"0\"");
    run(&mut window, "cl_name");
    assert_eq!(window.console_lines.last().unwrap(), b"\"cl_Name\" is \"Test Player\" default is \"player\"");
    run(&mut window, "r_drawworld");
    assert_eq!(window.console_lines.last().unwrap(), b"\"r_DrawWorld\" is \"1\" default is \"1\"");
    run(&mut window, "v_thirdperson");
    assert_eq!(window.console_lines.last().unwrap(), b"\"v_ThirdPerson\" is \"0\" default is \"0\"");
    run(&mut window, "v_thirdperson 1");
    assert!(window.game_session.as_ref().unwrap().presentation.third_person);
    run(&mut window, "v_thirdperson");
    assert_eq!(window.console_lines.last().unwrap(), b"\"v_ThirdPerson\" is \"1\" default is \"0\"");
    run(&mut window, "v_thirdperson 0");
    assert!(!window.game_session.as_ref().unwrap().presentation.third_person);
    run(&mut window, "sv_gravity");
    assert_eq!(window.console_lines.last().unwrap(), b"\"sv_gravity\" is \"800\" default is \"800\"");
    run(&mut window, "sv_gravity 400; sv_gravity");
    assert_eq!(window.console_lines.last().unwrap(), b"\"sv_gravity\" is \"400\" default is \"800\"");
    run(&mut window, "sv_gravity 800");
    run(&mut window, "w_pistol_damage");
    assert!(window.console_lines.last().unwrap().ends_with(b"default is \"8\""));
    run(&mut window, "w_pistol_damage 12; w_pistol_damage");
    assert_eq!(window.console_lines.last().unwrap(), b"\"w_pistol_damage\" is \"12\" default is \"8\"");
    run(&mut window, "r_coronas");
    assert_eq!(window.console_lines.last().unwrap(), b"\"r_Coronas\" is \"1\" default is \"1\"");
    run(&mut window, "r_coronas 0; r_coronas");
    assert_eq!(window.console_lines.last().unwrap(), b"\"r_Coronas\" is \"0\" default is \"1\"");
    run(&mut window, "r_coronas 1");
    run(&mut window, "w_grenade_speed 850; w_grenade_speed");
    assert_eq!(window.console_lines.last().unwrap(), b"\"w_grenade_speed\" is \"850\" default is \"700\"");
    run(&mut window, "w_grenade_speed 700");
    run(&mut window, "bot_damage_factor 1.5; bot_damage_factor");
    assert_eq!(window.console_lines.last().unwrap(), b"\"bot_damage_factor\" is \"1.5\" default is \"1\"");
    run(&mut window, "bot_damage_factor 1");
    run(&mut window, "i_Respawn_Armor 15; i_Respawn_Armor");
    assert_eq!(window.console_lines.last().unwrap(), b"\"i_Respawn_Armor\" is \"15\" default is \"20\"");
    run(&mut window, "i_Respawn_Armor 20");
    run(&mut window, "pl_jump_speed 420; pl_jump_speed");
    assert_eq!(window.console_lines.last().unwrap(), b"\"pl_jump_speed\" is \"420\" default is \"300\"");
    run(&mut window, "pl_jump_speed 300");
    run(&mut window, "sv_Speed 400; sv_Speed");
    assert_eq!(window.console_lines.last().unwrap(), b"\"sv_Speed\" is \"400\" default is \"320\"");
    run(&mut window, "sv_Speed 320");
    run(&mut window, "sv_NoPhysics 1; sv_NoPhysics");
    assert_eq!(window.console_lines.last().unwrap(), b"\"sv_NoPhysics\" is \"1\" default is \"0\"");
    run(&mut window, "sv_NoPhysics 0");
    run(&mut window, "bodyque_time 25; bodyque_time");
    assert_eq!(window.console_lines.last().unwrap(), b"\"bodyque_time\" is \"25\" default is \"10\"");
    run(&mut window, "bodyque_time 10");
    run(&mut window, "Pausable 0; Pausable");
    assert_eq!(window.console_lines.last().unwrap(), b"\"Pausable\" is \"0\" default is \"1\"");
    run(&mut window, "Pausable 1");
    run(&mut window, "maxFPS 60; maxFPS");
    assert_eq!(window.console_lines.last().unwrap(), b"\"maxFPS\" is \"60\" default is \"90\"");
    run(&mut window, "maxFPS 90");
    run(&mut window, "m_filter 1; m_filter");
    assert_eq!(window.console_lines.last().unwrap(), b"\"m_filter\" is \"1\" default is \"0\"");
    run(&mut window, "m_filter 0");
    run(&mut window, "cg_MarkTime 50; cg_MarkTime");
    assert_eq!(window.console_lines.last().unwrap(), b"\"cg_MarkTime\" is \"50\" default is \"200\"");
    run(&mut window, "cg_MarkTime 200");
    run(&mut window, "sv_ambient_volume 0.25; sv_ambient_volume");
    assert_eq!(window.console_lines.last().unwrap(), b"\"sv_ambient_volume\" is \"0.25\" default is \"0.5\"");
    run(&mut window, "sv_ambient_volume 0.5");
    run(&mut window, "sv_RuleModGame Tactical; sv_RuleModGame");
    assert_eq!(window.console_lines.last().unwrap(), b"\"sv_RuleModGame\" is \"Tactical\" default is \"Arcade\"");
    run(&mut window, "sv_RuleModGame Arcade");
    run(&mut window, "sv_weaponstay 1; sv_weaponstay");
    assert_eq!(window.console_lines.last().unwrap(), b"\"sv_weaponstay\" is \"1\" default is \"0\"");
    run(&mut window, "sv_weaponstay 0");
    run(&mut window, "cg_NoFootSteps 1; cg_NoFootSteps");
    assert_eq!(window.console_lines.last().unwrap(), b"\"cg_NoFootSteps\" is \"1\" default is \"0\"");
    run(&mut window, "cg_NoFootSteps 0");
    run(&mut window, "cg_NoSound 1; cg_NoSound");
    assert_eq!(window.console_lines.last().unwrap(), b"\"cg_NoSound\" is \"1\" default is \"0\"");
    run(&mut window, "cg_NoSound 0");
    run(&mut window, "r_DrawObjects 0; r_DrawObjects");
    assert_eq!(window.console_lines.last().unwrap(), b"\"r_DrawObjects\" is \"0\" default is \"1\"");
    run(&mut window, "r_DrawObjects 1");
    run(&mut window, "r_Curves 0; r_Curves");
    assert_eq!(window.console_lines.last().unwrap(), b"\"r_Curves\" is \"0\" default is \"1\"");
    run(&mut window, "r_Curves 1");
    run(&mut window, "r_SkyColor Red; r_SkyColor");
    assert_eq!(window.console_lines.last().unwrap(), b"\"r_SkyColor\" is \"Red\" default is \"Black\"");
    assert_eq!(window.sky_color, [1.0, 0.0, 0.0]);
    run(&mut window, "r_SkyColor Black");
    run(&mut window, "r_NormalsLength 20; r_NormalsLength");
    assert_eq!(window.console_lines.last().unwrap(), b"\"r_NormalsLength\" is \"20\" default is \"10\"");
    run(&mut window, "r_NormalsLength 10");
    run(&mut window, "r_LightMap 1; r_LightMap");
    assert_eq!(window.console_lines.last().unwrap(), b"\"r_LightMap\" is \"1\" default is \"0\"");
    run(&mut window, "r_LightMap 0");
    run(&mut window, "gl_TextureFilter GL_LINEAR; gl_TextureFilter");
    assert_eq!(window.console_lines.last().unwrap(), b"\"gl_TextureFilter\" is \"GL_LINEAR\" default is \"GL_LINEAR_MIPMAP_NEAREST\"");
    run(&mut window, "gl_TextureFilter GL_LINEAR_MIPMAP_NEAREST");
    run(&mut window, "gl_OffsetFactor -2; gl_OffsetFactor");
    assert_eq!(window.console_lines.last().unwrap(), b"\"gl_OffsetFactor\" is \"-2\" default is \"-1\"");
    run(&mut window, "gl_OffsetFactor -1");
    run(&mut window, "gl_Finish 1; gl_Finish");
    assert_eq!(window.console_lines.last().unwrap(), b"\"gl_Finish\" is \"1\" default is \"1\"");
    run(&mut window, "gl_Finish 0");
    run(&mut window, "g_dropableItems 0");
    assert_eq!(window.drop_weapon_command(None), "Dropping items is disabled.");
    run(&mut window, "g_dropableItems 1");
    let ac_r = console::console_autocomplete_matches("r_");
    assert!(!ac_r.iter().any(|(n, _)| matches!(*n, "r_ambient_light_scale" | "r_detail_distance" | "r_detail_nums" | "r_detail_scale" | "r_direct_light_scale" | "r_draw_world" | "r_wave_scale")));
    assert!(ac_r.iter().any(|(n, _)| *n == "r_drawobjects"));
    for (cmd, expected) in [
        ("con_predict 0; con_predict", "\"con_predict\" is \"0\" default is \"2\""),
        ("con_predict 2; con_predict", "\"con_predict\" is \"2\" default is \"2\""),
        ("con_Enable 0; con_Enable", "\"con_Enable\" is \"0\" default is \"0\""),
        ("con_Enable 1", "\"con_Enable\" is \"1\""),
        ("con_ScreenStatFont 2; con_ScreenStatFont", "\"con_ScreenStatFont\" is \"2\" default is \"0\""),
        ("scr_printrenderstatus 1; scr_printrenderstatus", "\"scr_printrenderstatus\" is \"1\" default is \"0\""),
        ("cg_ShowEvents 1; cg_ShowEvents", "\"cg_ShowEvents\" is \"1\" default is \"0\""),
        ("ShowActivate 1; ShowActivate", "\"ShowActivate\" is \"1\" default is \"0\""),
        ("in_initmouse 0; in_initmouse", "\"in_initmouse\" is \"0\" default is \"1\""),
        ("hostname \"MyServer\"; hostname", "\"hostname\" is \"MyServer\" default is \"UNNAMED\""),
        ("NoExit 1; NoExit", "\"NoExit\" is \"1\" default is \"0\""),
        ("TeamPlay 1; TeamPlay", "\"TeamPlay\" is \"1\" default is \"0\""),
        ("FilterTime 1; FilterTime", "\"FilterTime\" is \"1\" default is \"0\""),
        ("temp1 3.5; temp1", "\"temp1\" is \"3.5\" default is \"0\""),
        ("g_usedefaultMGMsounds 0; g_usedefaultMGMsounds", "\"g_usedefaultMGMsounds\" is \"0\" default is \"1\""),
        ("g_DefaultDoorStartSound \"doors/s.wav\"; g_DefaultDoorStartSound", "\"g_DefaultDoorStartSound\" is \"doors/s.wav\" default is \"elevator/fast_platf_start.wav\""),
        ("pl_ladder_h_deccel 200; pl_ladder_h_deccel", "\"pl_ladder_h_deccel\" is \"200\" default is \"150\""),
        ("pl_smooth_move 0; pl_smooth_move", "\"pl_smooth_move\" is \"0\" default is \"1\""),
        ("sv_floor_stopvelocity 80; sv_floor_stopvelocity", "\"sv_floor_stopvelocity\" is \"80\" default is \"100\""),
        ("sv_laddercontrol 0.5; sv_laddercontrol", "\"sv_laddercontrol\" is \"0.5\" default is \"0.33\""),
        ("r_VertexLight 1; r_VertexLight", "\"r_VertexLight\" is \"1\" default is \"0\""),
        ("r_Intensity 1.5; r_Intensity", "\"r_Intensity\" is \"1.5\" default is \"1\""),
        ("r_OverbrightBits 2; r_OverbrightBits", "\"r_OverbrightBits\" is \"2\" default is \"1\""),
        ("r_ShowLightInfo 1; r_ShowLightInfo", "\"r_ShowLightInfo\" is \"1\" default is \"0\""),
        ("r_LogUsedTextures 1; r_LogUsedTextures", "\"r_LogUsedTextures\" is \"1\" default is \"0\""),
        ("r_MotModelLodBias 300; r_MotModelLodBias", "\"r_MotModelLodBias\" is \"300\" default is \"250\""),
        ("r_MotModelNoDeform 1; r_MotModelNoDeform", "\"r_MotModelNoDeform\" is \"1\" default is \"0\""),
        ("r_Shininess 24; r_Shininess", "\"r_Shininess\" is \"24\" default is \"15\""),
        ("r_DetailDefault \"Detail/alt\"; r_DetailDefault", "\"r_DetailDefault\" is \"Detail/alt\" default is \"Detail/dirty\""),
        ("r_BorderTexture \"Detail/brd\"; r_BorderTexture", "\"r_BorderTexture\" is \"Detail/brd\" default is \"Detail/darkgrn\""),
        ("r_Custom_Offs_Viewmodel 1; r_Custom_Offs_Viewmodel", "\"r_Custom_Offs_Viewmodel\" is \"1\" default is \"0\""),
        ("r_Terrains 0; r_Terrains", "\"r_Terrains\" is \"0\" default is \"1\""),
        ("gl_NoHWfog 1; gl_NoHWfog", "\"gl_NoHWfog\" is \"1\" default is \"0\""),
        ("gl_Ignore_Errors 1; gl_Ignore_Errors", "\"gl_Ignore_Errors\" is \"1\" default is \"0\""),
        ("gl_Log 2; gl_Log", "\"gl_Log\" is \"2\" default is \"0\""),
        ("gl_BumpMode 0; gl_BumpMode", "\"gl_BumpMode\" is \"0\" default is \"1\""),
        ("gl_BumpShadowing 1; gl_BumpShadowing", "\"gl_BumpShadowing\" is \"1\" default is \"0\""),
        ("gl_MaxTextureSize 512; gl_MaxTextureSize", "\"gl_MaxTextureSize\" is \"512\" default is \"0\""),
        ("GL_EXT_texture_filter_anisotropic 1; GL_EXT_texture_filter_anisotropic", "\"GL_EXT_texture_filter_anisotropic\" is \"1\" default is \"0\""),
    ] {
        run(&mut window, cmd);
        if cmd == "r_LogUsedTextures 1; r_LogUsedTextures" {
            assert!(window.console_lines.iter().any(|l| l.starts_with(b"Textures (")));
        } else {
            assert_eq!(
                String::from_utf8_lossy(window.console_lines.last().unwrap()),
                expected,
                "failed for {cmd}"
            );
        }
    }
    run(&mut window, "vid_XPos 10");
    assert_eq!(window.vid_x_pos, 10);
    run(&mut window, "vid_YPos 20");
    assert_eq!(window.vid_y_pos, 20);
    run(&mut window, "status");
    assert!(window.console_lines.iter().any(|l| l == b"hostname: MyServer"));
    // con_predict 0 disables Tab completion.
    window.console_input = "r_dra".to_string();
    window.console_cursor = 5;
    window.con_predict = 0;
    window.complete_console_input();
    assert_eq!(window.console_input, "r_dra");
    window.con_predict = 2;
    window.complete_console_input();
    assert!(window.console_input.starts_with("r_draw"));
    // Reset mutated cvars.
    for reset in [
        "r_Intensity 1", "r_VertexLight 0", "gl_NoHWfog 0", "gl_BumpMode 1",
        "gl_Log 0", "gl_Ignore_Errors 0", "r_ShowLightInfo 0", "r_LogUsedTextures 0",
        "r_Custom_Offs_Viewmodel 0", "r_MotModelNoDeform 0", "scr_printrenderstatus 0",
        "cg_ShowEvents 0", "ShowActivate 0", "in_initmouse 1", "FilterTime 0",
        "GL_EXT_texture_filter_anisotropic 0", "con_ScreenStatFont 0",
    ] {
        run(&mut window, reset);
    }
    run(&mut window, "s_sfxvolume");
    assert!(window.console_lines.last().unwrap().ends_with(b"default is \"0.8\""));
    run(&mut window, "vid_gamma");
    assert!(window.console_lines.last().unwrap().ends_with(b"default is \"1.2\""));
    run(&mut window, "v_zoomfov 200");
    assert_eq!(window.zoom_fov, 160.0);
    run(&mut window, "v_zoomfov 22");
    run(&mut window, "v_zoomfov NaN");
    assert_eq!(window.zoom_fov, 22.0);
    run(&mut window, "ZOOMON");
    for _ in 0..4 { window.update_player_movement(0.05); }
    assert_eq!(window.game_session.as_ref().unwrap().presentation.zoom.fraction, 1.0);
    let shots = super::super::settings::native_progress_dir().unwrap().parent().unwrap().join("Screenshots");
    std::fs::create_dir_all(&shots).unwrap();
    std::fs::write(shots.join("Shine00.tga"), b"keep").unwrap();
    run(&mut window, "screenshot");
    window.clear_and_swap();
    assert_eq!(std::fs::read(shots.join("Shine00.tga")).unwrap(), b"keep");
    let shot = std::fs::read(shots.join("Shine01.tga")).unwrap();
    let (_, _, w, h) = unsafe { window.game_viewport_pixels() };
    assert_eq!(shot.len(), 18 + (w * h * 3) as usize);
    assert!(shot[18..].windows(2).any(|p| p[0] != p[1]));
    assert!(!window.screenshot_pending);
    assert_eq!(unsafe { glGetError() }, 0);
    run(&mut window, "zoomoff");
    for _ in 0..4 { window.update_player_movement(0.05); }
    assert_eq!(window.game_session.as_ref().unwrap().presentation.zoom.fraction, 0.0);

    // Hold-to-zoom via V key (default Zoom binding), console/pause clear, rebind, and console bind override.
    let push_key = |w: &mut Sdl3Window, event_type: u32, key_code: u32| {
        unsafe extern "C" { fn SDL_PushEvent(event: *mut RawSdlEvent) -> bool; }
        let mut ev = RawSdlEvent { padding: [0; 128] };
        ev.r#type = event_type;
        ev.key.key = key_code;
        ev.key.down = event_type == SDL_EVENT_KEY_DOWN;
        assert!(unsafe { SDL_PushEvent(&mut ev) });
        w.poll_events(&mut MainLoopState::default(), &mut super::staged_engine());
    };
    run(&mut window, "isbinded v");
    assert_eq!(window.console_lines.last().unwrap(), b"\"v\" is bound to \"Zoom\"");
    push_key(&mut window, SDL_EVENT_KEY_DOWN, SDLK_V);
    for _ in 0..4 { window.update_player_movement(0.05); }
    {
        let zoom = &window.game_session.as_ref().unwrap().presentation.zoom;
        assert!(zoom.enabled && zoom.fraction == 1.0);
    }
    push_key(&mut window, SDL_EVENT_KEY_UP, SDLK_V);
    for _ in 0..4 { window.update_player_movement(0.05); }
    {
        let zoom = &window.game_session.as_ref().unwrap().presentation.zoom;
        assert!(!zoom.enabled && zoom.fraction == 0.0);
    }
    push_key(&mut window, SDL_EVENT_KEY_DOWN, SDLK_V);
    assert!(window.game_session.as_ref().unwrap().presentation.zoom.enabled);
    push_key(&mut window, SDL_EVENT_KEY_DOWN, SDLK_GRAVE);
    assert!(window.console_open && !window.game_session.as_ref().unwrap().presentation.zoom.enabled);
    push_key(&mut window, SDL_EVENT_KEY_DOWN, SDLK_GRAVE);
    assert!(!window.console_open);
    push_key(&mut window, SDL_EVENT_KEY_DOWN, SDLK_V);
    assert!(window.game_session.as_ref().unwrap().presentation.zoom.enabled);
    push_key(&mut window, SDL_EVENT_KEY_DOWN, SDLK_ESCAPE);
    assert!(window.pause_menu_open && !window.game_session.as_ref().unwrap().presentation.zoom.enabled);
    push_key(&mut window, SDL_EVENT_KEY_DOWN, SDLK_ESCAPE);
    assert!(!window.pause_menu_open);

    window.controls_settings.rebind(ZOOM_BIND_INDEX, b'z' as u32);
    push_key(&mut window, SDL_EVENT_KEY_DOWN, SDLK_V);
    assert!(!window.game_session.as_ref().unwrap().presentation.zoom.enabled);
    push_key(&mut window, SDL_EVENT_KEY_UP, SDLK_V);
    push_key(&mut window, SDL_EVENT_KEY_DOWN, b'z' as u32);
    assert!(window.game_session.as_ref().unwrap().presentation.zoom.enabled);
    push_key(&mut window, SDL_EVENT_KEY_UP, b'z' as u32);
    assert!(!window.game_session.as_ref().unwrap().presentation.zoom.enabled);
    window.controls_settings.rebind(ZOOM_BIND_INDEX, SDLK_V);

    // Regression: focus loss clears stuck inputs and zoom.
    push_key(&mut window, SDL_EVENT_KEY_DOWN, SDLK_V);
    window.mouse_left_held = true;
    assert!(window.keys_held.contains(&SDLK_V));
    assert!(window.game_session.as_ref().unwrap().presentation.zoom.enabled);
    {
        unsafe extern "C" { fn SDL_PushEvent(event: *mut RawSdlEvent) -> bool; }
        let mut ev = RawSdlEvent { padding: [0; 128] };
        ev.r#type = SDL_EVENT_WINDOW_FOCUS_LOST;
        assert!(unsafe { SDL_PushEvent(&mut ev) });
        window.poll_events(&mut MainLoopState::default(), &mut super::staged_engine());
    }
    assert!(window.keys_held.is_empty());
    assert!(!window.mouse_left_held);
    assert!(!window.game_session.as_ref().unwrap().presentation.zoom.enabled);

    // Regression: opening console clears mouse_left_held.
    window.mouse_left_held = true;
    push_key(&mut window, SDL_EVENT_KEY_DOWN, SDLK_GRAVE);
    assert!(window.console_open && !window.mouse_left_held);
    push_key(&mut window, SDL_EVENT_KEY_DOWN, SDLK_GRAVE);
    assert!(!window.console_open);

    // Regression: repeated F6 does not flicker third_person; non-repeat toggles it.
    let initial_tp = window.game_session.as_ref().unwrap().presentation.third_person;
    {
        unsafe extern "C" { fn SDL_PushEvent(event: *mut RawSdlEvent) -> bool; }
        let mut ev = RawSdlEvent { padding: [0; 128] };
        ev.r#type = SDL_EVENT_KEY_DOWN;
        ev.key.key = SDLK_F6;
        ev.key.down = true;
        ev.key.repeat = true;
        assert!(unsafe { SDL_PushEvent(&mut ev) });
        window.poll_events(&mut MainLoopState::default(), &mut super::staged_engine());
    }
    assert_eq!(window.game_session.as_ref().unwrap().presentation.third_person, initial_tp);
    push_key(&mut window, SDL_EVENT_KEY_DOWN, SDLK_F6);
    assert_eq!(window.game_session.as_ref().unwrap().presentation.third_person, !initial_tp);
    push_key(&mut window, SDL_EVENT_KEY_DOWN, SDLK_F6);
    assert_eq!(window.game_session.as_ref().unwrap().presentation.third_person, initial_tp);

    // Regression: rebinding Zoom to G is not hijacked by hardcoded drop-weapon.
    let lines_before_g = window.console_lines.len();
    window.controls_settings.rebind(ZOOM_BIND_INDEX, SDLK_G);
    push_key(&mut window, SDL_EVENT_KEY_DOWN, SDLK_G);
    assert!(window.game_session.as_ref().unwrap().presentation.zoom.enabled);
    assert_eq!(window.console_lines.len(), lines_before_g);
    push_key(&mut window, SDL_EVENT_KEY_UP, SDLK_G);
    assert!(!window.game_session.as_ref().unwrap().presentation.zoom.enabled);
    window.controls_settings.rebind(ZOOM_BIND_INDEX, SDLK_V);

    // Regression: isbinded reports newly listed built-in keys.
    run(&mut window, "isbinded h");
    assert_eq!(window.console_lines.last().unwrap(), b"\"h\" is bound to \"usemedipack\"");
    run(&mut window, "isbinded 1");
    assert_eq!(window.console_lines.last().unwrap(), b"\"1\" is bound to \"weapon 0\"");

    run(&mut window, "bind v \"echo custom_v\"");
    push_key(&mut window, SDL_EVENT_KEY_DOWN, SDLK_V);
    assert!(!window.game_session.as_ref().unwrap().presentation.zoom.enabled);
    assert_eq!(window.console_lines.last().unwrap(), b"custom_v");
    run(&mut window, "zoomon");
    push_key(&mut window, SDL_EVENT_KEY_UP, SDLK_V);
    assert!(window.game_session.as_ref().unwrap().presentation.zoom.enabled);
    run(&mut window, "unbind v; zoomoff");
    for _ in 0..4 { window.update_player_movement(0.05); }
    assert!(!window.game_session.as_ref().unwrap().presentation.zoom.enabled);
    let s = window.game_session.as_mut().unwrap().local_player_mut();
    s.active_weapon = 0;
    s.owned_weapons = [true, true, true, true, false, false, false, false, false];
    s.ammo = [0, 0, 20, 10, 0, 0, 0, 0, 0];
    s.weapon_switch = None;
    for cmd in ["weapon 8", "weapon 9", "weapon -1", "weapon 2 3", "weapon"] {
        run(&mut window, cmd);
        assert_eq!(window.game_session.as_ref().unwrap().local_player().weapon_switch, None);
    }
    for (cmd, target) in [("WEAPNEXT", 2), ("weapprev", 3), ("weapon \"1\"", 1)] {
        run(&mut window, cmd);
        assert_eq!(window.game_session.as_ref().unwrap().local_player().weapon_switch,
            Some(super::super::session::WeaponSwitchState::Holster { target, elapsed: 0.0 }));
    }
    window.game_session.as_mut().unwrap().local_player_mut().frags = 42;
    run(&mut window, "restart");
    assert_eq!(window.game_session.as_ref().unwrap().local_player().frags, 0);
    assert_eq!(window.restart_source.as_ref().unwrap().name, "enter");
    run(&mut window, "god; fly; notarget");
    let sess = window.game_session.as_mut().unwrap();
    sess.match_state.weapon_rules.tactical_mode = true;
    sess.match_state.weapon_rules.tct_critical_piersing = 0.0;
    sess.match_state.weapon_rules.tct_piersing_damage = 20.0;
    let s = sess.local_player_mut();
    assert!(s.god && s.fly && s.notarget && !s.noclip);
    let z = s.feet_pos[2];
    s.health = 10;
    s.tactical_bleed = [1, 0, 0, 0];
    window.keys_held.insert(window.controls_settings.keys[4]);
    window.update_player_movement(0.0625);
    window.keys_held.clear();
    let s = window.game_session.as_ref().unwrap().local_player();
    assert_eq!(s.health, 10);
    assert!(s.feet_pos[2] > z);
    run(&mut window, "god; notarget; noclip; noclip");
    window.update_player_movement(0.0625);
    let s = window.game_session.as_ref().unwrap().local_player();
    assert!(!s.fly && !s.notarget && !s.god);
    assert!(s.health < 10);
    std::fs::create_dir_all("Data/Demos").unwrap();
    run(&mut window, "record console-test");
    run(&mut window, "stopdemo");
    assert!(window.demo_recorder.is_some());
    run(&mut window, "stop");
    run(&mut window, "timedemo console-test");
    assert!(window.demo_player.is_some());
    run(&mut window, "STOPDEMO");
    assert!(window.demo_player.is_none() && window.demo_timedemo.is_none());
    assert!(window.active_map.is_none() && window.restart_source.is_none());
    std::fs::copy("Data/Demos/console-test.sdm", "Data/Demos/second.sdm").unwrap();
    run(&mut window, "startdemos console-test second");
    assert_eq!(window.demo_next, Some(1));
    window.update_demo(0.0, &mut super::staged_engine());
    assert_eq!(window.demo_playing_name.as_deref(), Some("second.sdm"));
    window.update_demo(0.0, &mut super::staged_engine());
    assert_eq!(window.demo_next, Some(1));
    run(&mut window, "stopdemo");
    assert_eq!(window.demo_next, None);
    run(&mut window, "demos");
    assert_eq!(window.demo_next, Some(1));
}

#[test]
#[cfg(target_os = "linux")]
#[ignore = "requires a staged game root, isolated XDG directories and an SDL display"]
fn staged_death_cooldown() {
    let mut engine = super::staged_engine();
    let mut window = Sdl3Window::open("Respawn", 800, 600, false, 24, 8).unwrap();
    window.load_map("enter", None, &mut engine);
    let bleed_out = |window: &mut Sdl3Window| {
        let sess = window.game_session.as_mut().unwrap();
        sess.match_state.weapon_rules.tactical_mode = true;
        sess.match_state.weapon_rules.tct_critical_piersing = 0.0;
        sess.match_state.weapon_rules.tct_piersing_damage = 20.0;
        let s = sess.local_player_mut();
        s.health = 1;
        s.tactical_bleed = [1, 0, 0, 0];
        window.update_player_movement(0.0625);
        assert!(window.game_session.as_ref().unwrap().local_player().death_cam.is_some());
    };
    bleed_out(&mut window);
    window.mouse_left_held = true;
    for _ in 0..32 { window.update_player_movement(0.0625); }
    let s = window.game_session.as_ref().unwrap().local_player();
    assert_eq!((s.health, s.deaths), (0, 1));
    window.mouse_left_held = false;
    window.keys_held.insert(window.controls_settings.keys[4]);
    for _ in 0..16 { window.update_player_movement(0.0625); }
    assert_eq!(window.game_session.as_ref().unwrap().local_player().health, 0);
    window.mouse_left_held = true;
    window.update_player_movement(0.0625);
    assert_eq!(window.game_session.as_ref().unwrap().local_player().health, 100);
    window.update_player_movement(0.0625);
    assert!(window.game_session.as_ref().unwrap().local_player().weapon_fire_animation.is_none());
    window.keys_held.clear();
    window.mouse_left_held = false;
    window.update_player_movement(0.0625);
    assert!(!window.game_session.as_ref().unwrap().local_player().respawn_input_locked);
    window.console_input = "g_forceRespawn 0.5".into();
    window.execute_console_line(&mut MainLoopState::default(), &mut engine);
    for cmd in ["kill", "kill", "give all", "respawn"] {
        window.console_input = cmd.into();
        window.execute_console_line(&mut MainLoopState::default(), &mut engine);
    }
    for _ in 0..40 { window.update_player_movement(0.0625); }
    assert_eq!(window.game_session.as_ref().unwrap().local_player().health, 0);
    window.update_player_movement(0.0625);
    let s = window.game_session.as_ref().unwrap().local_player();
    assert_eq!((s.health, s.deaths), (100, 2));
}

#[test]
#[cfg(target_os = "linux")]
#[ignore = "run the test binary from a staged game root with isolated XDG directories and an SDL display"]
fn staged_domination_campaign() {
    let mut engine = super::staged_engine();
    let mut window = Sdl3Window::open("Domination", 800, 600, false, 24, 8).unwrap();
    window.console_input = "NoSuchCommand 42".into();
    window.execute_console_line(&mut MainLoopState::default(), &mut engine);
    assert_eq!(window.console_lines.last().unwrap(), b"Command 'NoSuchCommand' does not exist.");
    assert!(engine.command_buffer.is_empty());
    for (name, win) in [("tmm_dom", true), ("rng", false)] {
        let i = window.sub_menu.missions.iter().position(|m| m.map.eq_ignore_ascii_case(name.as_bytes())).unwrap();
        let mission = &window.sub_menu.missions[i];
        let target = mission.score_limit.unwrap();
        let seconds = mission.time_limit_minutes.unwrap() as u32 * 60;
        eprintln!("{name}: target {target}, clock {seconds}s");
        window.load_map(name, Some(i), &mut engine);
        window.clear_and_swap();
        let s = window.game_session.as_ref().unwrap();
        assert_eq!((s.match_state.score_limit, s.hud_clock()), (Some(target), seconds));
        let map = window.active_map.as_mut().unwrap();
        assert!(!map.dom_points.is_empty());
        let origin = map.dom_points[0].origin;
        map.step_domination(origin, true, 0.1);
        assert_eq!(map.dom_points[0].owner_team, 1);
        window.game_session.as_mut().unwrap().match_state.match_elapsed = 65.2;
        window.clear_and_swap();
        assert_eq!(window.game_session.as_ref().unwrap().hud_clock(), seconds - 65);
        if win {
            let map = window.active_map.as_mut().unwrap();
            map.dom_scores[0] = target - 1;
            map.step_domination(origin, true, 5.0);
            map.step_domination(origin, true, 30.0);
        } else {
            let s = window.game_session.as_mut().unwrap();
            s.local_player_mut().frags = 50;
            s.match_state.match_elapsed = seconds as f32;
            window.active_map.as_mut().unwrap().dom_scores = [1, 2];
        }
        window.clear_and_swap();
        let s = window.game_session.as_mut().unwrap();
        assert_eq!(s.match_result(), Some(if win { MatchResult::Win } else { MatchResult::Loss }));
        assert_eq!(s.match_end_reason(), Some(if win { "BlueHit" } else { "TimeLimitHit" }));
        let end = s.match_state.match_elapsed;
        s.presentation.announcement_remaining = 0.0;
        window.clear_and_swap();
        assert_eq!(window.game_session.as_ref().unwrap().match_state.match_elapsed, end);
        if win { assert!(window.sub_menu.unlocked_missions.contains(mission_progress_key(&window.sub_menu.missions[i+1]))); }
        window.exit_to_menu();
    }
    let unlocked = window.sub_menu.unlocked_missions.clone();
    window.load_map("rng", None, &mut engine);
    let target = window.game_session.as_ref().unwrap().match_state.score_limit.unwrap();
    window.active_map.as_mut().unwrap().dom_scores = [target, 0];
    window.clear_and_swap();
    assert_eq!(window.game_session.as_ref().unwrap().match_result(), Some(MatchResult::Win));
    assert_eq!(window.sub_menu.unlocked_missions, unlocked);
}

