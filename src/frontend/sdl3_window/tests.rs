use crate::engine::runtime::{InputEventQueue, QueuedInputEvent};
use crate::engine::startup::Config;
use super::*;
use super::audio::*;
use super::ffi::*;
use super::gl_textures::*;
use super::settings::*;

#[cfg(target_os = "linux")]
pub(super) fn staged_engine() -> EngineFrameState {
    use crate::engine::runtime::*;
    let stage = std::env::current_dir().unwrap();
    assert!(stage.join("Data/Maps").is_dir());
    for key in ["XDG_CONFIG_HOME", "XDG_DATA_HOME"] {
        assert!(std::path::PathBuf::from(std::env::var_os(key).unwrap()).starts_with(&stage));
    }
    EngineFrameState {
        timer: FrameTimer::new(),
        input_queue: InputEventQueue::default(),
        command_buffer: Vec::new(),
        display_mode: VideoDisplayModeState { width: 800, height: 600, ..Default::default() },
        net_callbacks: Vec::new(),
        server: ServerFrameState::default(),
        client: ClientFrameState::default(),
        mci: MciPlaybackState { initialized: false, last_volume: 0.0, mixer_enabled: false, min_volume: 0.0 },
        total_time: 0.0, frame_count: 0, server_active: false, dedicated: false,
    }
}

#[test]
#[cfg(target_os = "linux")]
#[ignore = "run with python3 scripts/test-demo-playback.py in an isolated stage"]
fn staged_demo_playback() {
    use crate::engine::demo::DemoRecorder;
    unsafe extern "C" {
        fn SDL_PushEvent(event: *mut RawSdlEvent) -> bool;
    }
    let mut engine = staged_engine();
    let mut state = MainLoopState::default();
    let mut window = Sdl3Window::open("Demo playback", 800, 600, false, 24, 8).unwrap();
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
    assert!(!armed);
    render(&mut window);
    window.update_demo(0.25, &mut engine);
    let (later, armed) = window.active_map.as_ref().unwrap().demo_player_pose(462).unwrap();
    assert!(!armed && later != falling && later.iter().flatten().all(|v| v.is_finite()));
    window.update_demo(1.375, &mut engine);
    let (body, armed) = window.active_map.as_ref().unwrap().demo_player_pose(457).unwrap();
    assert!(!armed && body != falling && body.iter().flatten().all(|v| v.is_finite()));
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
    let mut engine = staged_engine();
    let mut window = Sdl3Window::open("Rotation", 800, 600, false, 24, 8).unwrap();
    let mut run = |w: &mut Sdl3Window, cmd: &str| {
        w.console_input = cmd.into();
        w.execute_console_line(&mut MainLoopState::default(), &mut engine);
    };
    run(&mut window, "lev enter");
    assert_eq!(window.game_session.as_ref().unwrap().task_type, "SinglePlayer");
    run(&mut window, "lev enter Team");
    run(&mut window, "restart");
    assert_eq!(window.game_session.as_ref().unwrap().task_type, "Team");
    run(&mut window, "changelevel rng");
    assert_eq!(window.restart_source.as_ref().unwrap().name, "rng");
    assert_eq!(window.game_session.as_ref().unwrap().task_type, "Team");
    std::fs::write("Data/Scripts/ConsoleRotation.txt",
        "Map = enter\nGameType = Deathmatch\nMap = rng\nGameType = Domination\nPointsOfVictory = 25\n").unwrap();
    run(&mut window, "mapsloop consolerotation");
    assert_eq!(window.restart_source.as_ref().unwrap().name, "enter");
    run(&mut window, "nextmap");
    assert_eq!(window.game_session.as_ref().unwrap().score_limit, Some(25));
    run(&mut window, "nextmap");
    assert_eq!(window.restart_source.as_ref().unwrap().name, "enter");
    run(&mut window, "lev missing-no-such-map");
    assert_eq!(window.restart_source.as_ref().unwrap().name, "enter");
}

#[test]
fn zoom_interpolates_horizontal_angles_and_restores_vertical_fov() {
    let mut zoom = super::session::ViewZoom::default();
    let horizontal = |zoom: &super::session::ViewZoom| {
        let y = zoom.vertical_fov(90.0, 22.0, 1600, 900);
        2.0 * ((y * 0.5).to_radians().tan() * 16.0 / 9.0).atan().to_degrees()
    };
    let normal = horizontal(&zoom);
    zoom.enabled = true;
    zoom.advance(0.075);
    assert!((horizontal(&zoom) - (normal + 22.0) * 0.5).abs() < 0.001);
    zoom.advance(0.075);
    assert!((horizontal(&zoom) - 22.0).abs() < 0.001);
    zoom.enabled = false;
    zoom.advance(0.15);
    assert_eq!(zoom.vertical_fov(90.0, 22.0, 1600, 900), 90.0);
}

#[test]
#[cfg(target_os = "linux")]
#[ignore = "requires a staged game root, isolated XDG directories and an SDL display"]
fn staged_console_scripts() {
    let mut engine = staged_engine();
    let mut state = MainLoopState::default();
    let mut window = Sdl3Window::open("Scripts", 800, 600, false, 24, 8).unwrap();
    let scripts = super::settings::native_progress_dir().unwrap().parent().unwrap().join("Scripts");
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
    let mut engine = staged_engine();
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
    window.game_session.as_mut().unwrap().frags = 7;
    run(&mut window, "bot mario n=Alice; bornbot Gregor n=Bob; ai_botsdump");
    assert_eq!(window.active_map.as_ref().unwrap().bots.len(), before + 2, "{:?}", window.console_lines);
    assert!(window.console_lines.last().unwrap().windows(3).any(|s| s == b"Bob"));
    run(&mut window, "ClearMGMFrames; RecalcJumpPads; loadrmap");
    assert!(window.console_lines.last().unwrap().ends_with(b"waypoints."));
    run(&mut window, "removebot Alice; kick Bob");
    assert_eq!(window.active_map.as_ref().unwrap().bots.len(), before);
    assert_eq!(window.game_session.as_ref().unwrap().frags, 7);
    run(&mut window, "give weapon_shotgun; statmem");
    assert!(window.game_session.as_ref().unwrap().owned_weapons[2]);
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
    let task = std::mem::replace(&mut window.game_session.as_mut().unwrap().task_type, "CTF".into());
    run(&mut window, "botcommand");
    assert_eq!(window.radio_menu_stage, Some(1));
    run(&mut window, "botcommand");
    run(&mut window, "color 7; color");
    assert_eq!(window.console_lines.last().unwrap(), b"\"color\" is \"1\"");
    window.game_session.as_mut().unwrap().task_type = task;
    run(&mut window, "name \"Test Player\"; name");
    assert_eq!(window.console_lines.last().unwrap(), b"\"name\" is \"Test Player\"");
    run(&mut window, "message");
    assert_eq!(window.chat_prompt, Some(false));
    run(&mut window, "hello; kill");
    assert_eq!(window.hud_feed.last().unwrap().0, b"Test Player: hello; kill");
    assert!(window.game_session.as_ref().unwrap().health > 0);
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
        w.poll_events(&mut MainLoopState::default(), &mut staged_engine());
    };
    press_k(&mut window);
    assert!(window.console_lines.ends_with(&[b"bound".to_vec(), b"key".to_vec()]));
    run(&mut window, "unbind k; isbinded K");
    press_k(&mut window);
    assert!(window.console_lines.last().unwrap().ends_with(b"is not bound"));
    run(&mut window, "v_zoomfov");
    assert_eq!(window.console_lines.last().unwrap(), b"\"v_zoomfov\" is \"22\"");
    run(&mut window, "v_zoomfov 200");
    assert_eq!(window.zoom_fov, 160.0);
    run(&mut window, "v_zoomfov 22");
    run(&mut window, "v_zoomfov NaN");
    assert_eq!(window.zoom_fov, 22.0);
    run(&mut window, "ZOOMON");
    for _ in 0..4 { window.update_player_movement(0.05); }
    assert_eq!(window.game_session.as_ref().unwrap().zoom.fraction, 1.0);
    let shots = super::settings::native_progress_dir().unwrap().parent().unwrap().join("Screenshots");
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
    assert_eq!(window.game_session.as_ref().unwrap().zoom.fraction, 0.0);
    let s = window.game_session.as_mut().unwrap();
    s.active_weapon = 0;
    s.owned_weapons = [true, true, true, true, false, false, false, false, false];
    s.ammo = [0, 0, 20, 10, 0, 0, 0, 0, 0];
    s.weapon_switch = None;
    for cmd in ["weapon 8", "weapon 9", "weapon -1", "weapon 2 3", "weapon"] {
        run(&mut window, cmd);
        assert_eq!(window.game_session.as_ref().unwrap().weapon_switch, None);
    }
    for (cmd, target) in [("WEAPNEXT", 2), ("weapprev", 3), ("weapon \"1\"", 1)] {
        run(&mut window, cmd);
        assert_eq!(window.game_session.as_ref().unwrap().weapon_switch,
            Some(super::session::WeaponSwitchState::Holster { target, elapsed: 0.0 }));
    }
    window.game_session.as_mut().unwrap().frags = 42;
    run(&mut window, "restart");
    assert_eq!(window.game_session.as_ref().unwrap().frags, 0);
    assert_eq!(window.restart_source.as_ref().unwrap().name, "enter");
    run(&mut window, "god; fly; notarget");
    let s = window.game_session.as_mut().unwrap();
    assert!(s.god && s.fly && s.notarget && !s.noclip);
    let z = s.feet_pos[2];
    s.health = 10;
    s.weapon_rules.tactical_mode = true;
    s.weapon_rules.tct_critical_piersing = 0.0;
    s.weapon_rules.tct_piersing_damage = 20.0;
    s.tactical_bleed = [1, 0, 0, 0];
    window.keys_held.insert(window.controls_settings.keys[4]);
    window.update_player_movement(0.0625);
    window.keys_held.clear();
    let s = window.game_session.as_ref().unwrap();
    assert_eq!(s.health, 10);
    assert!(s.feet_pos[2] > z);
    run(&mut window, "god; notarget; noclip; noclip");
    window.update_player_movement(0.0625);
    let s = window.game_session.as_ref().unwrap();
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
    window.update_demo(0.0, &mut staged_engine());
    assert_eq!(window.demo_playing_name.as_deref(), Some("second.sdm"));
    window.update_demo(0.0, &mut staged_engine());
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
    let mut engine = staged_engine();
    let mut window = Sdl3Window::open("Respawn", 800, 600, false, 24, 8).unwrap();
    window.load_map("enter", None, &mut engine);
    let bleed_out = |window: &mut Sdl3Window| {
        let s = window.game_session.as_mut().unwrap();
        s.health = 1;
        s.weapon_rules.tactical_mode = true;
        s.weapon_rules.tct_critical_piersing = 0.0;
        s.weapon_rules.tct_piersing_damage = 20.0;
        s.tactical_bleed = [1, 0, 0, 0];
        window.update_player_movement(0.0625);
        assert!(window.game_session.as_ref().unwrap().death_cam.is_some());
    };
    bleed_out(&mut window);
    window.mouse_left_held = true;
    for _ in 0..32 { window.update_player_movement(0.0625); }
    let s = window.game_session.as_ref().unwrap();
    assert_eq!((s.health, s.deaths), (0, 1));
    window.mouse_left_held = false;
    window.keys_held.insert(window.controls_settings.keys[4]);
    for _ in 0..16 { window.update_player_movement(0.0625); }
    assert_eq!(window.game_session.as_ref().unwrap().health, 0);
    window.mouse_left_held = true;
    window.update_player_movement(0.0625);
    assert_eq!(window.game_session.as_ref().unwrap().health, 100);
    window.update_player_movement(0.0625);
    assert!(window.game_session.as_ref().unwrap().weapon_fire_animation.is_none());
    window.keys_held.clear();
    window.mouse_left_held = false;
    window.update_player_movement(0.0625);
    assert!(!window.game_session.as_ref().unwrap().respawn_input_locked);
    window.console_input = "g_forceRespawn 0.5".into();
    window.execute_console_line(&mut MainLoopState::default(), &mut engine);
    for cmd in ["kill", "kill", "give all", "respawn"] {
        window.console_input = cmd.into();
        window.execute_console_line(&mut MainLoopState::default(), &mut engine);
    }
    for _ in 0..40 { window.update_player_movement(0.0625); }
    assert_eq!(window.game_session.as_ref().unwrap().health, 0);
    window.update_player_movement(0.0625);
    let s = window.game_session.as_ref().unwrap();
    assert_eq!((s.health, s.deaths), (100, 2));
}

#[test]
#[cfg(target_os = "linux")]
#[ignore = "run the test binary from a staged game root with isolated XDG directories and an SDL display"]
fn staged_domination_campaign() {
    let mut engine = staged_engine();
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
        assert_eq!((s.score_limit, s.hud_clock()), (Some(target), seconds));
        let map = window.active_map.as_mut().unwrap();
        assert!(!map.dom_points.is_empty());
        let origin = map.dom_points[0].origin;
        map.step_domination(origin, true, 0.1);
        assert_eq!(map.dom_points[0].owner_team, 1);
        window.game_session.as_mut().unwrap().match_elapsed = 65.2;
        window.clear_and_swap();
        assert_eq!(window.game_session.as_ref().unwrap().hud_clock(), seconds - 65);
        if win {
            let map = window.active_map.as_mut().unwrap();
            map.dom_scores[0] = target - 1;
            map.step_domination(origin, true, 5.0);
            map.step_domination(origin, true, 30.0);
        } else {
            let s = window.game_session.as_mut().unwrap();
            s.frags = 50;
            s.match_elapsed = seconds as f32;
            window.active_map.as_mut().unwrap().dom_scores = [1, 2];
        }
        window.clear_and_swap();
        let s = window.game_session.as_mut().unwrap();
        assert_eq!(s.match_result, Some(if win { MatchResult::Win } else { MatchResult::Loss }));
        assert_eq!(s.match_end_reason, Some(if win { "BlueHit" } else { "TimeLimitHit" }));
        let end = s.match_elapsed;
        s.announcement_remaining = 0.0;
        window.clear_and_swap();
        assert_eq!(window.game_session.as_ref().unwrap().match_elapsed, end);
        if win { assert!(window.sub_menu.unlocked_missions.contains(mission_progress_key(&window.sub_menu.missions[i+1]))); }
        window.exit_to_menu();
    }
    let unlocked = window.sub_menu.unlocked_missions.clone();
    window.load_map("rng", None, &mut engine);
    let target = window.game_session.as_ref().unwrap().score_limit.unwrap();
    window.active_map.as_mut().unwrap().dom_scores = [target, 0];
    window.clear_and_swap();
    assert_eq!(window.game_session.as_ref().unwrap().match_result, Some(MatchResult::Win));
    assert_eq!(window.sub_menu.unlocked_missions, unlocked);
}

#[test]
fn demo_sound_paths_stay_under_sounds_directory() {
    assert_eq!(super::demo_sound_path("Sounds\\Weapon\\shot.wav").as_deref(), Some("Weapon/shot.wav"));
    assert_eq!(super::demo_sound_path("weapon/shot").as_deref(), Some("weapon/shot.wav"));
    for path in ["../secret.wav", "/tmp/file.wav", "x/../../file.wav", "C:\\file.wav", "x.ogg"] {
        assert!(super::demo_sound_path(path).is_none(), "{path}");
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
                if let Some(path) = super::demo_sound_path(&name) {
                    if super::SfxPlayer::load_wav(&sounds, &path).is_some() { found = true; break; }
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
        assert_eq!(super::player_voice_directory(model), expected);
    }
    for (value, file) in [(24, "pain25.wav"), (25, "pain50.wav"),
        (49, "pain50.wav"), (50, "pain75.wav"), (74, "pain75.wav"), (75, "pain100.wav"),
        (76, "pain100.wav")] {
        assert_eq!(super::bot_voice_filename(BotVoice::Pain(value)), file);
    }
    assert_eq!(super::bot_voice_filename(BotVoice::Death), "death1.wav");
}

#[test]
fn spatial_pan_and_attenuation_match_og_formula() {
    let mut sfx = super::SfxPlayer::new(None, 1.0);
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
    let stereo = super::SfxPlayer::pan_pcm_to_stereo(&mono, 1, 0.25, 0.75);
    assert_eq!(stereo.len(), 4);
    assert_eq!(i16::from_le_bytes([stereo[0], stereo[1]]), 250);
    assert_eq!(i16::from_le_bytes([stereo[2], stereo[3]]), 750);
}

#[test]
fn newly_wired_sound_helpers_and_assets_are_valid() {
    assert_eq!(super::player_pain_filename(10), "pain25.wav");
    assert_eq!(super::player_pain_filename(40), "pain50.wav");
    assert_eq!(super::player_pain_filename(60), "pain75.wav");
    assert_eq!(super::player_pain_filename(90), "pain100.wav");
    assert_eq!(super::normalize_player_model_name(Some(b"players/fatman")), b"fatman");
    assert_eq!(super::normalize_player_model_name(Some(b"Players\\lr300.smd")), b"lr300");
    assert_eq!(super::normalize_player_model_name(None), b"baster");
    let skins = super::parse_skins_ini(b"[TotalSkins]\nNum=2\n[Skin0]\nModel=players/baster\nColor=0\n[Skin1]\nModel=players/lr300\nColor=2\n");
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
                !super::SfxPlayer::load_wav(&sounds, path).unwrap_or_else(|| panic!("missing {path}")).pcm.is_empty(),
                "{path}"
            );
        }
        for weapon_idx in 0..9 {
            for path in super::weapon_fire_sound_candidates(weapon_idx) {
                assert!(
                    !super::SfxPlayer::load_wav(&sounds, path).unwrap_or_else(|| panic!("missing {path}")).pcm.is_empty(),
                    "weapon {weapon_idx}: {path}"
                );
            }
        }
    }
}

#[test]
fn bot_shot_attenuation_is_bounded_and_distance_based() {
    let listener = [0.0; 3];
    assert_eq!(super::bot_shot_gain([0.0; 3], listener), 1.0);
    assert_eq!(super::bot_shot_gain([128.0, 0.0, 0.0], listener), 1.0);
    assert_eq!(super::bot_shot_gain([1088.0, 0.0, 0.0], listener), 0.5);
    assert_eq!(super::bot_shot_gain([2048.0, 0.0, 0.0], listener), 0.0);
    assert_eq!(super::bot_shot_gain([f32::NAN, 0.0, 0.0], listener), 0.0);
    if let Ok(data) = std::env::var("SHINE_TEST_DATA_DIRECTORY") {
        let sounds = std::path::Path::new(&data).join("Sounds");
        let wav = super::SfxPlayer::load_wav(&sounds, "weapon/pistol/shot_2.wav").unwrap();
        assert!(!wav.pcm.is_empty());
        for path in ["player/lr300/pain25.wav", "player/lr300/pain50.wav",
            "player/lr300/pain75.wav", "player/lr300/pain100.wav", "player/lr300/death1.wav",
            "player/default/pain25.wav", "player/default/death1.wav"] {
            assert!(!super::SfxPlayer::load_wav(&sounds, path).unwrap().pcm.is_empty(), "{path}");
        }
    }
}

#[test]
fn mouse_controls_round_trip_and_transform_both_axes() {
    let settings = super::ControlsSettings { sensitivity: 200, invert_y: true, capture_mouse: false, ..Default::default() };
    let loaded = super::ControlsSettings::parse(settings.serialize().as_bytes());
    assert_eq!((loaded.sensitivity, loaded.invert_y, loaded.capture_mouse), (200, true, false));
    let (yaw, pitch) = loaded.look(0.0, 0.0, 10.0, 10.0);
    assert!((yaw + 4.4).abs() < 0.0001);
    assert!((pitch + 4.4).abs() < 0.0001);
    assert_eq!(loaded.look(0.0, -88.0, 0.0, 100.0).1, -89.0);
    let defaults = super::ControlsSettings::parse(b"[Controls]\nSensitivity=0\nInvertY=2\nCaptureMouse=no\n");
    assert_eq!((defaults.sensitivity, defaults.invert_y, defaults.capture_mouse), (100, false, true));
    assert_eq!(defaults.look(0.0, 88.0, 0.0, 100.0).1, 89.0);
    let (_, up) = defaults.look(0.0, 0.0, 0.0, -10.0);
    assert!(up < 0.0 && crate::frontend::map_view::camera_axes(0.0, up).0[2] > 0.0);
}

#[test]
fn movement_bindings_swap_conflicts_and_reject_invalid_saved_layouts() {
    let mut settings = super::ControlsSettings::default();
    settings.rebind(0, super::SDLK_S);
    assert_eq!(settings.keys[0], super::SDLK_S);
    assert_eq!(settings.keys[1], super::SDLK_W);
    settings.rebind(4, b'q' as u32);
    let restored = super::ControlsSettings::parse(settings.serialize().as_bytes());
    assert_eq!(restored.keys, settings.keys);
    let duplicate = super::ControlsSettings::parse(b"[Controls]\nForward=115\n");
    assert_eq!(duplicate.keys, super::DEFAULT_BINDINGS);
    assert!(!super::bindable_key(super::SDLK_ESCAPE));
    assert!(!super::bindable_key(super::SDLK_TAB));
    assert!(!super::bindable_key(b'1' as u32));
    assert!(super::bindable_key(super::SDLK_SPACE));
}

#[test]
fn audio_settings_validate_values_and_mute_without_losing_volumes() {
    let defaults = super::AudioSettings { music: 75, effects: 65, muted: false, sound_3d: true, reverse_stereo: false, cd_audio: true };
    let settings = super::AudioSettings::parse(b"[Audio]\nMusic=20\nEffects=90\nMute=1\n", defaults);
    assert_eq!((settings.music, settings.effects, settings.muted), (20, 90, true));
    assert_eq!(settings.effective(settings.music), 0.0);
    let restored = super::AudioSettings::parse(settings.serialize().as_bytes(), defaults);
    assert_eq!((restored.music, restored.effects, restored.muted), (20, 90, true));
    let invalid = super::AudioSettings::parse(b"[Audio]\nMusic=101\nEffects=-1\nMute=maybe\n", defaults);
    assert_eq!((invalid.music, invalid.effects, invalid.muted), (75, 65, false));
    assert!((invalid.effective(invalid.effects) - 0.65).abs() < 0.001);
}

#[test]
fn sound_rows_match_controls_and_exclude_gaps() {
    for row in 0..3 {
        let y = 60.0 + row as f32 * 28.0;
        assert_eq!(super::audio_row(12.0, y), Some((row, false)));
        assert_eq!(super::audio_row(248.0, y + 24.0), Some((row, true)));
        assert_eq!(super::audio_row(20.0, y + 26.0), None);
    }
    assert_eq!(super::audio_row(20.0, 144.0), None);
    assert_eq!(super::audio_row(11.0, 60.0), None);
}

#[test]
fn display_rows_match_visible_controls_and_exclude_gaps() {
    for row in 0..8 {
        let y = 32.0 + row as f32 * 28.0;
        assert_eq!(super::display_row(12.0, y), Some((row, false)));
        assert_eq!(super::display_row(248.0, y + 24.0), Some((row, true)));
        assert_eq!(super::display_row(20.0, y + 26.0), None);
    }
    assert_eq!(super::display_row(11.0, 32.0), None);
    assert_eq!(super::display_row(249.0, 32.0), None);
    assert_eq!(super::display_row(20.0, 256.0), None);
}

#[test]
fn display_settings_round_trip_and_reject_invalid_values() {
    use crate::frontend::gl_backend::GlBackendKind;
    let settings = super::DisplaySettings {
        vsync: false,
        linear_filter: false,
        lightmaps: false,
        fov: 110,
        brightness: 130,
        gl_backend: GlBackendKind::Modern,
    };
    let restored = super::DisplaySettings::parse(settings.serialize().as_bytes());
    assert!(!restored.vsync);
    assert!(!restored.linear_filter);
    assert!(!restored.lightmaps);
    assert_eq!(restored.fov, 110);
    assert_eq!(restored.brightness, 130);
    assert_eq!(restored.gl_backend, GlBackendKind::Modern);
    let invalid = super::DisplaySettings::parse(
        b"[Display]\nVSync=2\nLinearFilter=no\nFOV=900\nBrightness=-1\nRenderer=dx9\n",
    );
    assert!(invalid.vsync);
    assert!(invalid.linear_filter);
    assert_eq!(invalid.fov, 75);
    assert_eq!(invalid.brightness, 100);
    assert_eq!(invalid.gl_backend, GlBackendKind::default_for_platform());
}

#[test]
fn display_settings_are_written_to_the_requested_file() {
    let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("shine-display-{}-{unique}", std::process::id()));
    let path = dir.join("display.ini");
    let settings = super::DisplaySettings { brightness: 70, ..Default::default() };
    super::save_display_settings(&path, settings).unwrap();
    let restored = super::DisplaySettings::parse(&std::fs::read(&path).unwrap());
    assert_eq!(restored.brightness, 70);
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn brightness_to_gamma_matches_shine_ini_scale() {
    assert!((super::brightness_to_gamma(50) - 0.5).abs() < 1e-6);
    assert!((super::brightness_to_gamma(100) - 1.0).abs() < 1e-6);
    assert!((super::brightness_to_gamma(120) - 1.8).abs() < 1e-6);
    assert!((super::brightness_to_gamma(150) - 3.0).abs() < 1e-6);
    assert!((super::brightness_to_gamma(0) - 0.5).abs() < 1e-6);
    assert!((super::brightness_to_gamma(200) - 3.0).abs() < 1e-6);

    for (gamma_str, expected_pct, expected_gamma) in [
        ("0.500000", 50, 0.5),
        ("0.750000", 75, 0.75),
        ("1.000000", 100, 1.0),
        ("1.800000", 120, 1.8),
        ("3.000000", 150, 3.0),
    ] {
        let ini = format!("[Video]\ngamma = {gamma_str}\n");
        let cfg = Config::parse_text(ini.as_bytes()).unwrap();
        let ds = super::DisplaySettings::from_shine_ini(&cfg);
        assert_eq!(ds.brightness, expected_pct);
        assert!((super::brightness_to_gamma(ds.brightness) - expected_gamma).abs() < 1e-6);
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
    let adv = super::AdvancedGraphicsSettings::from_shine_ini(&cfg);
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
    let high = super::AdvancedGraphicsSettings::high_preset();
    assert!(high.sky_texture && high.portals && high.detail_textures && high.bump_mapping);
    assert!(high.trilinear_filter && high.anisotropic_filtering && high.fog_quality_high && high.sky_quality_high);
    assert_eq!(high.world_detail, 0);

    let adv_round = super::AdvancedGraphicsSettings::parse_with_default(adv.serialize().as_bytes(), Default::default());
    assert_eq!(adv_round, adv);

    let go = super::GameOptionsSettings::from_shine_ini(&cfg);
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

    let go_round = super::GameOptionsSettings::parse_with_default(go.serialize().as_bytes(), Default::default());
    assert_eq!(go_round, go);
}

#[test]
fn player_setup_roundtrips_crosshair_type_and_clamps_range() {
    let cfg = crate::engine::startup::Config::parse_text_lenient(
        b"[Client]\nname = Tester\nmodel = players/fatman\ncolor = 3\ncrosshairetype = 7\n",
    );
    let setup = super::PlayerSetupSettings::from_shine_ini(&cfg);
    assert_eq!(setup.crosshair_type, 7);
    let round = super::PlayerSetupSettings::parse_with_default(setup.serialize().as_bytes(), setup.clone());
    assert_eq!(round.crosshair_type, 7);
    let clamped = super::PlayerSetupSettings::parse_with_default(b"[Client]\ncrosshairetype = 99\n", setup);
    assert_eq!(clamped.crosshair_type, 12);
}

#[test]
fn team_limit_ends_match_without_unlocking_a_tie() {
    use super::MatchResult::*;
    assert_eq!(super::team_match_result(None, 100, 0), None);
    assert_eq!(super::team_match_result(Some(0), 0, 0), None);
    assert_eq!(super::team_match_result(Some(10), 9, 9), None);
    assert_eq!(super::team_match_result(Some(10), 10, 9), Some(Win));
    assert_eq!(super::team_match_result(Some(10), 9, 10), Some(Loss));
    assert_eq!(super::team_match_result(Some(10), 10, 10), Some(Draw));
}

#[test]
fn deathmatch_limit_requires_a_unique_player_lead_to_win() {
    use super::MatchResult::*;
    assert_eq!(super::deathmatch_result(Some(10), 9, [8, 9].into_iter()), None);
    assert_eq!(super::deathmatch_result(Some(10), 10, [8, 9].into_iter()), Some(Win));
    assert_eq!(super::deathmatch_result(Some(10), 9, [10, 4].into_iter()), Some(Loss));
    assert_eq!(super::deathmatch_result(Some(10), 10, [10].into_iter()), Some(Draw));
}

#[test]
fn mission_unlock_paths_are_safe_and_distinct() {
    let dir = std::path::Path::new("/progress");
    assert_eq!(super::mission_unlock_path(dir, b"../x"), dir.join("2e2e2f78.unlocked"));
    assert_ne!(super::mission_unlock_path(dir, b"Mission1"), super::mission_unlock_path(dir, b"Mission2"));
}
#[test]
fn mission_limits_parse_inline_and_multiline_profiles() {
    let limits = super::parse_mission_limits(b".Profile 'One'\n(\n ModGame = Tactical\n Vars (FragLimit = 10 TimeLimit = 5)\n)\n.Task 'One'\n{}\n.Profile 'Two'\n(\n Vars\n (\n CaptureLimit = 5\n )\n)\n");
    assert_eq!(limits, vec![
        super::MissionLimits { name: b"One".to_vec(), frag_limit: Some(10), capture_limit: None, points_of_victory: None, time_limit: Some(5), mod_game: b"Tactical".to_vec() },
        super::MissionLimits { name: b"Two".to_vec(), frag_limit: None, capture_limit: Some(5), points_of_victory: None, time_limit: None, mod_game: Vec::new() },
    ]);
}
#[test]
fn preview_standings_sort_stably_and_reserve_overflow_row() {
    assert_eq!(super::preview_standings(&[(2, 4), (5, 2), (5, 1), (5, 1)]), [2, 3, 1, 0]);
    assert_eq!(super::visible_standings(4, 4), (4, 0));
    assert_eq!(super::visible_standings(5, 4), (3, 2));
    assert_eq!(super::visible_standings(5, 1), (0, 5));
    assert_eq!(super::visible_standings(5, 0), (0, 5));
}
#[test]
fn preview_scores_distinguish_team_kills_and_unknown_teams() {
    assert_eq!(super::player_frag_delta(true, Some(b"1")), -1);
    assert_eq!(super::player_frag_delta(true, Some(b"2")), 1);
    assert_eq!(super::player_frag_delta(false, Some(b"1")), 1);
    assert_eq!(super::preview_team_scores(2, &[(Some(b"1"), 3), (Some(b"2"), 4), (None, 99)]), (5, 4));
}
#[test]
fn viewport_stretches_to_full_framebuffer_and_scales_mouse_coords() {
    assert_eq!(super::game_viewport((800, 600), (1920, 1080), (1920, 1080)), (0, 0, 1920, 1080));
    assert_eq!(super::game_viewport((800, 600), (1920, 1080), (3840, 2160)), (0, 0, 3840, 2160));
    assert_eq!(super::game_viewport((800, 600), (800, 600), (800, 600)), (0, 0, 800, 600));
    assert_eq!(super::window_to_game_coords(960.0, 540.0, (1920, 1080), (800, 600)), (400.0, 300.0));
    assert_eq!(super::window_to_game_coords(123.0, 456.0, (800, 600), (800, 600)), (123.0, 456.0));
}

#[test]
fn display_slider_math_clamps_and_maps_endpoints() {
    assert!((super::slider_fraction(50, 50, 120) - 0.0).abs() < 1e-6);
    assert!((super::slider_fraction(85, 50, 120) - 0.5).abs() < 1e-6);
    assert!((super::slider_fraction(120, 50, 120) - 1.0).abs() < 1e-6);
    assert!((super::slider_fraction(10, 50, 120) - 0.0).abs() < 1e-6);
    assert!((super::slider_fraction(200, 50, 120) - 1.0).abs() < 1e-6);

    assert_eq!(super::slider_value_from_x(0.0, 100.0, 100.0, 50, 120), 50);
    assert_eq!(super::slider_value_from_x(100.0, 100.0, 100.0, 50, 120), 50);
    assert_eq!(super::slider_value_from_x(150.0, 100.0, 100.0, 50, 120), 85);
    assert_eq!(super::slider_value_from_x(200.0, 100.0, 100.0, 50, 120), 120);
    assert_eq!(super::slider_value_from_x(500.0, 100.0, 100.0, 50, 150), 150);
}

#[test]
fn combined_display_panel_clamps_inside_viewport() {
    let loc = super::LocalizationTable::default();
    let layout = super::load_menu_layout_for_language(768, "English", &loc);
    let (x, y, w, h) = layout.sub_window_rect(2, Some(2), false, 1024.0, 768.0);
    assert_eq!((w, h), (super::DISPLAY_PANEL_W, super::DISPLAY_PANEL_H));
    assert!(x >= 0.0 && y >= 0.0);
    assert!(x + w <= 1024.0);
    assert!(y + h <= 768.0);
}

#[test]
fn sound_settings_controls_fit_inside_window_without_overlap() {
    let loc = super::LocalizationTable::default();
    let layout = super::load_menu_layout_for_language(768, "English", &loc);
    let (pw, ph) = layout.sub_window_size(2, Some(1), false);
    let title_bar_h = 20.0;

    let mut rects: Vec<(&str, f32, f32, f32, f32)> = Vec::new();
    // Header label ("System default output")
    rects.push(("header", 14.0, 32.0, 200.0, 14.0));
    // 6 sound rows (Music slider, Effects slider, Mute, 3D Sound, Reverse Stereo, CD Audio)
    for row in 0..super::SOUND_ROW_COUNT {
        let (rx, ry, rw, rh) = super::sound_settings_row_rect(row);
        rects.push(("row", rx, ry, rw, rh));
        assert_eq!(super::sound_settings_row(rx, ry), Some((row, false)));
        assert_eq!(super::sound_settings_row(rx + rw, ry + rh), Some((row, true)));
        assert_eq!(super::sound_settings_row(rx + 10.0, ry + rh + 2.0), None);
    }
    // Status line and Back button
    let status_y = ph - super::SOUND_STATUS_OFFSET_FROM_BOTTOM;
    rects.push(("status", 14.0, status_y, pw - 28.0, 14.0));
    let back_y = ph - super::SETTINGS_BACK_BTN_OFFSET_FROM_BOTTOM;
    rects.push((
        "back",
        super::SETTINGS_BACK_BTN_X,
        back_y,
        super::SETTINGS_BACK_BTN_W,
        super::SETTINGS_BACK_BTN_H,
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
    assert_eq!(super::auto_game_dimensions(3840, 2160), (3840, 2160));
    assert_eq!(super::auto_game_dimensions(320, 240), (640, 480));
    assert_eq!(super::auto_game_dimensions(360, 720), (640, 1280));
    assert_eq!(super::auto_game_dimensions(800, 400), (960, 480));
}

#[test]
fn auto_resolution_survives_config_round_trip() {
    use super::config_toml::ShineConfig;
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
    let (dx, dy, dw, dh, visible) = super::resolution_dropdown_rect(px, py, 14);
    assert_eq!(visible, super::RES_DROPDOWN_MAX_VISIBLE);
    assert!(dx >= px && dx + dw <= px + super::DISPLAY_PANEL_W);
    assert!(dy >= py + 84.0 && dy + dh <= py + super::DISPLAY_PANEL_H);

    // Unscrolled hits
    assert_eq!(super::resolution_dropdown_hit(dx + 10.0, dy + 2.0, px, py, 14, 0), Some(0));
    assert_eq!(
        super::resolution_dropdown_hit(dx + 10.0, dy + 9.0 * super::RES_DROPDOWN_ITEM_H + 5.0, px, py, 14, 0),
        Some(9)
    );
    // Scrolled past end clamps cleanly to max_scroll = 4
    assert_eq!(super::resolution_dropdown_hit(dx + 10.0, dy + 2.0, px, py, 14, 99), Some(4));
    assert_eq!(
        super::resolution_dropdown_hit(dx + 10.0, dy + 9.0 * super::RES_DROPDOWN_ITEM_H + 5.0, px, py, 14, 99),
        Some(13)
    );
    // Outside returns None
    assert_eq!(super::resolution_dropdown_hit(dx - 1.0, dy + 5.0, px, py, 14, 0), None);
    assert_eq!(super::resolution_dropdown_hit(dx + dw + 1.0, dy + 5.0, px, py, 14, 0), None);
    assert_eq!(super::resolution_dropdown_hit(dx + 5.0, dy - 1.0, px, py, 14, 0), None);
    assert_eq!(super::resolution_dropdown_hit(dx + 5.0, dy + dh + 1.0, px, py, 14, 0), None);
    assert_eq!(super::resolution_dropdown_hit(dx + 5.0, dy + 5.0, px, py, 0, 0), None);
}

#[test]
fn audio_sliders_map_full_percentage_range() {
    assert_eq!(super::ActiveSlider::Music.range(), (0, 100));
    assert_eq!(super::ActiveSlider::Effects.range(), (0, 100));
    let start = super::DISPLAY_SLIDER_ROW_X + super::DISPLAY_SLIDER_TRACK_OFFSET_X;
    let width = super::DISPLAY_SLIDER_TRACK_W;
    assert_eq!(super::slider_value_from_x(start, start, width, 0, 100), 0);
    assert_eq!(super::slider_value_from_x(start + width * 0.5, start, width, 0, 100), 50);
    assert_eq!(super::slider_value_from_x(start + width, start, width, 0, 100), 100);
    assert!((super::slider_fraction(0, 0, 100) - 0.0).abs() < 1e-6);
    assert!((super::slider_fraction(75, 0, 100) - 0.75).abs() < 1e-6);
    assert!((super::slider_fraction(100, 0, 100) - 1.0).abs() < 1e-6);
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
            super::BitmapFont {
                texture: super::GlTexture { id: 0, width: 1, height: 1 },
                glyphs,
            }
        });

    let measure = |text: &[u8]| -> f32 {
        font.as_ref().map_or(text.len() as f32 * 7.0, |f| {
            super::measure_bitmap_text_width(f, text, 1.0)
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
        let layout = super::AdvancedGraphicsLayout::compute(measure, yes_lbl, no_lbl, low_lbl, med_lbl, high_lbl);
        let right_pane_w = layout.panel_w - super::DISPLAY_ADV_X;

        // Top 9x2 checkbox rows: label -> Yes -> No -> right label -> Yes -> No -> right edge
        for row in 0..9 {
            let l_end = measure(super::ADV_LEFT_LABELS[row]);
            assert!(
                l_end <= layout.left_yes_x - 4.0,
                "[{locale}] left row {row} label overlaps Yes: {l_end} > {}",
                layout.left_yes_x - 4.0
            );
            let l_yes_end = layout.left_yes_x + super::ADV_CHECKBOX_TEXT_OFFSET + measure(yes_lbl);
            assert!(
                l_yes_end <= layout.left_no_x - 4.0,
                "[{locale}] left row {row} Yes overlaps No: {l_yes_end} > {}",
                layout.left_no_x - 4.0
            );
            let l_no_end = layout.left_no_x + super::ADV_CHECKBOX_TEXT_OFFSET + measure(no_lbl);
            assert!(
                l_no_end <= layout.right_label_x - 8.0,
                "[{locale}] left row {row} No overlaps right label: {l_no_end} > {}",
                layout.right_label_x - 8.0
            );
            let r_end = layout.right_label_x + measure(super::ADV_RIGHT_LABELS[row]);
            assert!(
                r_end <= layout.right_yes_x - 4.0,
                "[{locale}] right row {row} label overlaps Yes: {r_end} > {}",
                layout.right_yes_x - 4.0
            );
            let r_yes_end = layout.right_yes_x + super::ADV_CHECKBOX_TEXT_OFFSET + measure(yes_lbl);
            assert!(
                r_yes_end <= layout.right_no_x - 4.0,
                "[{locale}] right row {row} Yes overlaps No: {r_yes_end} > {}",
                layout.right_no_x - 4.0
            );
            let r_no_end = layout.right_no_x + super::ADV_CHECKBOX_TEXT_OFFSET + measure(no_lbl);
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
            let lbl_end = measure(super::ADV_BOTTOM_LABELS[i]);
            assert!(
                lbl_end <= layout.quality_opt_x - 4.0,
                "[{locale}] quality row {i} label overlaps option 0: {lbl_end} > {}",
                layout.quality_opt_x - 4.0
            );
            for (j, opt) in opts.iter().enumerate() {
                let ox = layout.quality_opt_x + j as f32 * layout.quality_opt_step;
                let o_end = ox + super::ADV_CHECKBOX_TEXT_OFFSET + measure(opt);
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
    let half_thumb = super::DISPLAY_SLIDER_THUMB_W * 0.5;
    let sliders: &[(&[u8], &[u8])] = &[
        (b"FOV", b"120"),
        (b"Brightness", b"150%"),
        (b"Music", b"100%"),
        (b"Effects", b"100%"),
    ];
    for &(label, max_val) in sliders {
        let lbl_end = 6.0 + measure(label);
        let track_min_x = super::DISPLAY_SLIDER_TRACK_OFFSET_X - half_thumb;
        assert!(
            lbl_end <= track_min_x - 4.0,
            "slider {:?} label overlaps thumb at 0%: {lbl_end} > {}",
            String::from_utf8_lossy(label),
            track_min_x - 4.0
        );
        let track_max_x = super::DISPLAY_SLIDER_TRACK_OFFSET_X + super::DISPLAY_SLIDER_TRACK_W + half_thumb;
        let val_start = super::DISPLAY_SLIDER_ROW_W - 6.0 - measure(max_val);
        assert!(
            track_max_x <= val_start - 4.0,
            "slider {:?} thumb at 100% overlaps value readout: {track_max_x} > {}",
            String::from_utf8_lossy(label),
            val_start - 4.0
        );
    }

    // Verify slider_track_layout keeps long localized labels clear of the track
    let (ox, tw) = super::slider_track_layout(super::DISPLAY_SLIDER_ROW_W, 100.0, 32.0);
    assert!(ox - half_thumb >= 6.0 + 100.0 + 8.0);
    assert!(tw >= 32.0);
}

#[test]
fn resolution_dropdown_scrollbar_drag_and_hit_exclusion() {
    let px = 62.0;
    let py = 32.0;
    let total = 15usize;
    let visible = super::RES_DROPDOWN_MAX_VISIBLE;

    // Non-scrollable list has no scrollbar
    assert!(super::resolution_dropdown_scrollbar_rect(px, py, 5, 0).is_none());

    // Scrollable list returns a valid thumb strictly inside the track
    let (sb_x, sb_y, sb_w, sb_h, thumb_y0, thumb_h) =
        super::resolution_dropdown_scrollbar_rect(px, py, total, 0).expect("scrollbar present");
    assert!(thumb_y0 >= sb_y && thumb_y0 + thumb_h <= sb_y + sb_h);
    assert!(sb_w >= 8.0);

    // Clicking on the scrollbar column does NOT trigger a resolution selection
    assert_eq!(
        super::resolution_dropdown_hit(sb_x + sb_w * 0.5, sb_y + 10.0, px, py, total, 0),
        None
    );

    // Dragging thumb to top / middle / bottom maps cleanly to 0..=max_scroll
    let max_scroll = total - visible;
    assert_eq!(
        super::resolution_dropdown_scroll_from_y(sb_y + 1.0, sb_y, sb_h, thumb_h, total, visible),
        0
    );
    assert_eq!(
        super::resolution_dropdown_scroll_from_y(sb_y + sb_h, sb_y, sb_h, thumb_h, total, visible),
        max_scroll
    );
    let mid = super::resolution_dropdown_scroll_from_y(
        sb_y + (sb_h - thumb_h) * 0.5,
        sb_y,
        sb_h,
        thumb_h,
        total,
        visible,
    );
    assert!(mid > 0 && mid < max_scroll);
    let (_, _, _, _, thumb_y_end, _) =
        super::resolution_dropdown_scrollbar_rect(px, py, total, max_scroll).unwrap();
    assert!((thumb_y_end + thumb_h - (sb_y + sb_h - 1.0)).abs() < 0.01);
}

#[test]
fn player_settings_controls_fit_inside_window_without_overlap() {
    let loc = super::LocalizationTable::default();
    let layout = super::load_menu_layout_for_language(768, "English", &loc);
    let (pw, ph) = layout.sub_window_size(2, Some(4), false);
    assert_eq!((pw, ph), (super::PLAYER_PANEL_W, super::PLAYER_PANEL_H));
    let title_bar_h = 20.0;

    let rects: Vec<(&str, f32, f32, f32, f32)> = vec![
        ("profile", super::PLAYER_LEFT_X, super::PLAYER_PROFILE_Y, super::PLAYER_LEFT_W, 14.0),
        ("language", super::PLAYER_LANG_RECT.0, super::PLAYER_LANG_RECT.1, super::PLAYER_LANG_RECT.2, super::PLAYER_LANG_RECT.3),
        ("name_label", super::PLAYER_LEFT_X, super::PLAYER_NAME_LABEL_Y, super::PLAYER_LEFT_W, 14.0),
        ("name_input", super::PLAYER_NAME_RECT.0, super::PLAYER_NAME_RECT.1, super::PLAYER_NAME_RECT.2, super::PLAYER_NAME_RECT.3),
        ("model_label", super::PLAYER_LEFT_X, super::PLAYER_MODEL_LABEL_Y, super::PLAYER_LEFT_W, 14.0),
        ("model_picker", super::PLAYER_MODEL_RECT.0, super::PLAYER_MODEL_RECT.1, super::PLAYER_MODEL_RECT.2, super::PLAYER_MODEL_RECT.3),
        ("color_label", super::PLAYER_LEFT_X, super::PLAYER_COLOR_LABEL_Y, super::PLAYER_LEFT_W, 14.0),
        ("color_picker", super::PLAYER_COLOR_RECT.0, super::PLAYER_COLOR_RECT.1, super::PLAYER_COLOR_RECT.2, super::PLAYER_COLOR_RECT.3),
        ("crosshair_label", super::PLAYER_LEFT_X, super::PLAYER_CROSSHAIR_LABEL_Y, super::PLAYER_LEFT_W, 14.0),
        (
            "crosshair_preview",
            super::PLAYER_CROSSHAIR_PREVIEW_RECT.0,
            super::PLAYER_CROSSHAIR_PREVIEW_RECT.1,
            super::PLAYER_CROSSHAIR_PREVIEW_RECT.2,
            super::PLAYER_CROSSHAIR_PREVIEW_RECT.3,
        ),
        (
            "crosshair_slider",
            super::PLAYER_CROSSHAIR_SLIDER_RECT.0,
            super::PLAYER_CROSSHAIR_SLIDER_RECT.1,
            super::PLAYER_CROSSHAIR_SLIDER_RECT.2,
            super::PLAYER_CROSSHAIR_SLIDER_RECT.3,
        ),
        (
            "model_preview_3d",
            super::PLAYER_PREVIEW_RECT.0,
            super::PLAYER_PREVIEW_RECT.1,
            super::PLAYER_PREVIEW_RECT.2,
            super::PLAYER_PREVIEW_RECT.3,
        ),
        ("model_caption", super::PLAYER_PREVIEW_RECT.0, super::PLAYER_PREVIEW_CAPTION_Y, super::PLAYER_PREVIEW_RECT.2, 14.0),
        (
            "back_btn",
            super::SETTINGS_BACK_BTN_X,
            ph - super::SETTINGS_BACK_BTN_OFFSET_FROM_BOTTOM,
            super::SETTINGS_BACK_BTN_W,
            super::SETTINGS_BACK_BTN_H,
        ),
        ("ok_btn", super::PLAYER_OK_BTN_RECT.0, super::PLAYER_OK_BTN_RECT.1, super::PLAYER_OK_BTN_RECT.2, super::PLAYER_OK_BTN_RECT.3),
        ("status_line", super::PLAYER_STATUS_POS.0, super::PLAYER_STATUS_POS.1, super::PLAYER_OK_BTN_RECT.0 - super::PLAYER_STATUS_POS.0 - 8.0, 14.0),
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
    assert!(icon_sz <= super::PLAYER_CROSSHAIR_PREVIEW_RECT.2);
    assert!(icon_sz <= super::PLAYER_CROSSHAIR_PREVIEW_RECT.3);

    // Verify skin grouping & effector lookup
    let skins = super::parse_skins_ini(
        b"[TotalSkins]\nNum=3\n[Skin0]\nModel=players/baster\nColor=0\nEffector=BasterSkin0\n[Skin1]\nModel=players/baster\nColor=2\nEffector=BasterSkin2\n[Skin2]\nModel=players/cat\nColor=0\nEffector=CatSkin3\n",
    );
    assert_eq!(super::unique_player_models(&skins), vec![b"baster".to_vec(), b"cat".to_vec()]);
    assert_eq!(super::skin_colors_for_model(&skins, b"baster"), vec![0, 2]);
    assert_eq!(super::find_skin_effector(&skins, b"baster", 2).as_deref(), Some(b"BasterSkin2".as_slice()));
}

#[test]
fn aspect_ratio_labels_handle_common_and_ultrawide_modes() {
    assert_eq!(super::format_aspect_ratio(640, 480), "4:3");
    assert_eq!(super::format_aspect_ratio(1024, 768), "4:3");
    assert_eq!(super::format_aspect_ratio(1600, 1200), "4:3");
    assert_eq!(super::format_aspect_ratio(1280, 1024), "5:4");
    assert_eq!(super::format_aspect_ratio(1280, 720), "16:9");
    assert_eq!(super::format_aspect_ratio(1366, 768), "16:9");
    assert_eq!(super::format_aspect_ratio(1920, 1080), "16:9");
    assert_eq!(super::format_aspect_ratio(2560, 1440), "16:9");
    assert_eq!(super::format_aspect_ratio(3840, 2160), "16:9");
    assert_eq!(super::format_aspect_ratio(1280, 800), "16:10");
    assert_eq!(super::format_aspect_ratio(2560, 1600), "16:10");
    assert_eq!(super::format_aspect_ratio(2560, 1080), "21:9");
    assert_eq!(super::format_aspect_ratio(3440, 1440), "21:9");
    assert_eq!(super::format_aspect_ratio(5120, 1440), "32:9");
    assert_eq!(super::format_aspect_ratio(1920, 1280), "3:2");
}

#[test]
fn shine_toml_round_trips_all_sections_atomically() {
    let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("shine-toml-{}-{unique}", std::process::id()));
    let path = dir.join("Shine.toml");

    let mut cfg = super::ShineConfig::default();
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

    super::save_shine_toml(&path, &cfg).unwrap();
    let loaded = super::load_shine_toml(&path);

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
    let bad = super::ShineConfig::parse("[display]\nfov = 999\nbrightness = -5\n[player]\ncrosshair_type = 42\n");
    assert_eq!(bad.display.fov, 75);
    assert_eq!(bad.display.brightness, 100);
    assert_eq!(bad.player.crosshair_type, 3);

    std::fs::remove_file(&path).unwrap();
    std::fs::remove_dir(&dir).unwrap();
}

#[test]
fn mission_unlock_marker_is_persistent_and_idempotent() {
    let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("shine-unlock-{}-{unique}", std::process::id()));
    super::persist_mission_unlock(&dir, b"Mission2").unwrap();
    super::persist_mission_unlock(&dir, b"Mission2").unwrap();
    assert!(super::mission_unlock_path(&dir, b"Mission2").is_file());
    assert!(!super::mission_unlock_path(&dir, b"Mission3").exists());
    std::fs::remove_file(super::mission_unlock_path(&dir, b"Mission2")).unwrap();
    std::fs::remove_dir(dir).unwrap();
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
    let missions = super::parse_single_missions(Some(&std::path::Path::new(&dir).join("Scripts")));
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
        assert_eq!(super::mission_bot_roster(&mission, 3), super::mission_bot_roster(&mission, 2));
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
    let matches = super::console::console_autocomplete_matches("r_port");
    assert_eq!(matches, vec![("r_portalsrecursive", super::console::ConsoleItemKind::ArchiveCvar)]);
    assert_eq!(super::console::ConsoleItemKind::Command.color(), [1.0, 1.0, 0.0, 1.0]);
    assert_eq!(super::console::ConsoleItemKind::ArchiveCvar.color(), [0.0, 1.0, 0.0, 1.0]);
}

#[test]
fn font_effector_texture_names_match_shipped_effectors() {
    let Ok(data_dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data_path = std::path::Path::new(&data_dir);
    assert_eq!(
        super::gl_textures::resolve_font_effector_texture(Some(data_path), "Font_medium", b"fallback"),
        b"interface/font_menu"
    );
    assert_eq!(
        super::gl_textures::resolve_font_effector_texture(Some(data_path), "Font_menu", b"fallback"),
        b"interface/stfont1"
    );
    assert_eq!(
        super::gl_textures::resolve_font_effector_texture(Some(data_path), "Font_boldmenu", b"fallback"),
        b"interface/stfont2"
    );
}

#[test]
fn demo_text_expands_localized_tokens_without_recoding_names() {
    let table = super::settings::LocalizationTable::parse_section(
        b"[English]\nNMOD2 = Trophy:\nNMODC3 = Machine gun\n", "English");
    assert_eq!(table.demo_text(b"$nmod2$ \xe8en $NMODC3$\xfeignored"), b"Trophy: \xe8en Machine gun");
    assert_eq!(table.demo_text(b"$unknown$"), b"unknown");
    assert_eq!(table.demo_text(b"$NMOD2$ $NMODC3\xfe"), b"Trophy: NMODC3");
    assert_eq!(table.demo_text(&b"$NMODC3$".repeat(300)).len(), 2047);
}

#[test]
fn localization_table_parses_section_and_falls_back_to_english() {
    let ini = b"[English]\nEASY = Easy\nQuit = Quit\n[Czech]\nEASY = Lehka\n";
    let cz = super::settings::LocalizationTable::parse_section(ini, "Czech");
    assert_eq!(cz.get_or("easy", b"fallback"), b"Lehka");
    let fr = super::settings::LocalizationTable::parse_section(ini, "French");
    assert_eq!(fr.get_or("EASY", b"fallback"), b"Easy");
    assert_eq!(fr.get_or("MissingKey", b"Fallback"), b"Fallback");
}

#[test]
fn credits_ini_parses_entries_from_total_count() {
    let ini = b"[Total]\nNums = 2\n[0]\nName = Alice\nJ1 = Lead\nJ2 = Engine\n[1]\nName = Bob\nJ1 = Art\nJ2 =\n";
    let credits = super::settings::parse_credits_ini(ini);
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
        super::console::console_autocomplete_matches("pointsof"),
        vec![("pointsofvictory", super::console::ConsoleItemKind::ClientCvar)],
    );
    assert_eq!(
        super::console::console_autocomplete_matches("fraglim"),
        vec![("fraglimit", super::console::ConsoleItemKind::ClientCvar)],
    );
    assert_eq!(
        super::console::console_autocomplete_matches("timelim"),
        vec![("timelimit", super::console::ConsoleItemKind::ClientCvar)],
    );
    assert_eq!(
        super::console::console_autocomplete_matches("og_inacc"),
        vec![("og_inaccuracy", super::console::ConsoleItemKind::ClientCvar)],
    );
}

#[test]
fn ui_title_bar_hit_test_matches_og_inclusive_20px_strip() {
    use super::settings::{UI_TITLE_BAR_HEIGHT, hit_test_title_bar};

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
    let loc = super::settings::LocalizationTable::default();
    let mut layout = super::settings::load_menu_layout_for_language(480, "English", &loc);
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
    let loc = super::settings::LocalizationTable::default();
    let mut layout = super::settings::load_menu_layout_for_language(768, "English", &loc);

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
    use super::settings::{save_welcome_win_preference, update_ini_section_key};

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
    assert_eq!(super::settings::parse_ini_i32(&cfg, b"Player", b"WelcomeWin", 1), 0);

    save_welcome_win_preference(&tmp, true).unwrap();
    let cfg = crate::engine::startup::Config::parse_text_lenient(&std::fs::read(&tmp).unwrap());
    assert_eq!(super::settings::parse_ini_i32(&cfg, b"Player", b"WelcomeWin", 0), 1);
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
