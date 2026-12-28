use super::*;
use std::path::PathBuf;
use crate::engine::startup::Config;
use super::config_vars::{GAME_COMMANDS, VIDEO_VARIABLES};

#[test]
fn winsock_disable_matches_raw_command_line_substrings() {
    assert!(raw_command_line_disables_tcp(b"\"C:\\games\\-notcp.exe\""));
    assert!(raw_command_line_disables_tcp(b"shine.exe -NOTCPmore"));
    assert!(!raw_command_line_disables_tcp(b"shine.exe -NoTcp"));
    assert!(!raw_command_line_disables_tcp(b"shine.exe\0-notcp"));
    assert!(!raw_command_line_disables_tcp(b"shine.exe"));
}

#[test]
fn online_network_server_prefix_and_screen_init_match_dll_constants() {
    let default_net = prepare_online_network(&[b"Shine.exe".to_vec()]);
    assert_eq!(default_net.driver_command, CommandEntry { name: b"net_stats", handler_rva: 0x4670 });
    assert!(!default_net.nolan);
    assert_eq!(default_net.udp_port, Some(29199));
    assert_eq!(default_net.registration_attempts.len(), 3);

    let custom_port = prepare_online_network(&[b"Shine.exe".to_vec(), b"-udpport".to_vec(), b"28000".to_vec()]);
    assert_eq!(custom_port.udp_port, Some(28000));

    let nolan = prepare_online_network(&[b"Shine.exe".to_vec(), b"-nolan".to_vec()]);
    assert!(nolan.nolan);
    assert_eq!(nolan.udp_port, None);

    let server = initialize_server_prefix();
    assert_eq!(server.protocol_version, 7.0);
    assert_eq!(server.variables.len(), 8);
    assert_eq!(server.variables[0].name, b"sv_numplayers");
    assert_eq!(server.variables[0].integer, 2);
    assert_eq!(server.variables[7].name, b"sv_PrecacheModels");
    assert_eq!(server.variables[7].integer, 1);

    let full_server = initialize_server_state(std::path::Path::new("missing-data-dir"));
    assert_eq!(full_server.game_variables.len(), 93);
    assert_eq!(full_server.physics_variables.len(), 25);
    assert_eq!(full_server.rules.variables.len(), 22);
    assert_eq!(full_server.rules.rule_sets.len(), 6);
    assert!(full_server.rules.rule_sets.iter().all(|r| !r.loaded));
    assert_eq!(full_server.record_5c_count, 0x400);
    assert_eq!((full_server.slot_indices[0], full_server.slot_indices[0x3ff]), (1, 0x400));
    assert_eq!(full_server.entity_slots.len(), 0x400);

    if let Some(data_dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") {
        let shipped = initialize_server_rules(std::path::Path::new(&data_dir));
        assert!(shipped.rule_sets.iter().all(|r| r.loaded && r.sections > 0));
    }

    let screen = initialize_screen();
    assert_eq!(screen.variables.len(), 12);
    assert_eq!((screen.variables[0].name.as_slice(), screen.variables[0].flags), (b"fov".as_slice(), 0x1002));
    assert_eq!(screen.commands, vec![
        CommandEntry { name: b"sizeup", handler_rva: 0x45f70 },
        CommandEntry { name: b"sizedown", handler_rva: 0x45f90 },
    ]);
    assert_eq!((screen.initialized, screen.state), (1, 0));

    let client = initialize_client();
    assert_eq!(client.buffer_capacity, 0x400);
    assert_eq!(client.cg_variables.len(), 18);
    assert_eq!(client.view_variables.len(), 19);
    assert_eq!(client.movement_variables.len(), 9);
    assert_eq!(client.client_variables.len(), 15);
    assert_eq!(client.commands.len(), 5);
    assert_eq!(client.initialized, 1);

    let startup_cfg = Config::parse_text(b"[StartUp]\nCommand=exec autoexec.cfg\nother=ignored\nCOMMAND=echo hi\n").unwrap();
    assert_eq!(
        enumerate_startup_commands(&startup_cfg),
        vec![b"exec autoexec.cfg\n".to_vec(), b"echo hi\n".to_vec()]
    );
    let map_noareas = register_map_noareas_variable();
    assert_eq!((map_noareas.name.as_slice(), map_noareas.flags), (b"map_noareas".as_slice(), 0x1002));
    let (sqrt_low, sqrt_high) = build_fast_sqrt_tables();
    assert_eq!((sqrt_low.len(), sqrt_high.len()), (0x8000, 0x8000));
    assert_eq!(sqrt_low[0], f32::from_bits(0x3f80_0000).sqrt().to_bits() & 0x007f_ffff);

    let sound_default = initialize_sound_config(&Config::parse_text(b"").unwrap());
    assert_eq!(sound_default.variables.len(), 11);
    assert_eq!(sound_default.backend, AudioBackend::Auto);
    let sound_ds = initialize_sound_config(&Config::parse_text(b"[Engine]\nAudioDevice=DirectSound3D\n").unwrap());
    assert_eq!(sound_ds.backend, AudioBackend::DirectSound3D);

    let dev = select_system_devices(
        &Config::parse_text(b"[Engine]\nRenderDevice=OpenGL\n").unwrap(),
        &[b"Shine.exe".to_vec(), b"-nomouse".to_vec()],
    );
    assert_eq!(dev.render_device, b"OpenGL");
    assert!(dev.no_mouse);
    assert!(!dev.standard_video);

    assert_eq!(select_intro_movies(&Config::parse_text(b"").unwrap(), false).len(), 2);
    assert_eq!(select_intro_movies(&Config::parse_text(b"[Player]\nIntro_played=1\n").unwrap(), false).len(), 0);
    assert_eq!(select_intro_movies(&Config::parse_text(b"").unwrap(), true).len(), 0);
    let updated_ini = mark_intro_played_in_ini_text(b"[Player]\r\nIntro_played = 0\r\nWelcomeWin = 1\r\n");
    assert_eq!(updated_ini, b"[Player]\r\nIntro_played = 1\r\nWelcomeWin = 1\r\n");

    let cd_on = initialize_cd_audio_config(&[b"Shine.exe".to_vec()]);
    assert!(!cd_on.disabled);
    assert_eq!(cd_on.track_count, 100);
    assert_eq!(cd_on.command.unwrap().name, b"cd");
    assert!(initialize_cd_audio_config(&[b"Shine.exe".to_vec(), b"-nocdaudio".to_vec()]).disabled);

    let hud = plan_hud_resources();
    assert_eq!(hud.base_texture, "Interface/iface");
    assert_eq!(hud.weapon_icons.len(), 9);
    assert_eq!(hud.character_icons.len(), 10);
    assert_eq!(hud.initialized, 1);

    assert_eq!(update_ui_state_after_movie(false, 0, true, 0), (1, false));
    assert_eq!(update_ui_state_after_movie(true, 4, false, 0), (0, false));
    assert_eq!(update_ui_state_after_movie(true, 0, false, 0), (1, true));
    assert_eq!(update_ui_state_after_movie(true, 0, true, 3), (1, true));
    assert_eq!(update_ui_state_after_movie(true, 0, true, 1), (1, false));

    let mut timer = FrameTimer::new();
    assert_eq!(timer.step(0.005, false, true, 90.0, 0), None);
    assert_eq!(timer.step(0.01, false, true, 90.0, 0), Some(0.015));
    assert_eq!(timer.step(0.5, false, true, 90.0, 0), Some(0.2));
    assert_eq!(timer.step(0.002, false, false, 0.0, 0), Some(0.01));

    assert_eq!(plan_shutdown_sequence(false).len(), 5);
    assert_eq!(plan_shutdown_sequence(true).len(), 8);
    assert_eq!(plan_shutdown_sequence(true)[0], ShutdownStage::ClientClose);
}

#[test]
fn network_mode_preparations_preserve_branch_order_and_layout() {
    let NetworkModePreparation::Offline { buffers } = prepare_network_mode(false) else { panic!("wrong mode") };
    assert_eq!(buffers.iter().map(|b| (b.header_offset, b.data_offset, b.capacity))
        .collect::<Vec<_>>(), vec![(0x990, 0x9b0, 0x100), (0xab0, 0xad0, 0x100),
            (0xbd0, 0xbf0, 0x2000), (0x2bf0, 0x2c10, 0x2000)]);
    assert!(buffers.iter().all(|b| b.data.len() == b.capacity as usize && b.data.iter().all(|v| *v == 0)));
    let NetworkModePreparation::Transport { registration_attempts } = prepare_network_mode(true) else { panic!("wrong mode") };
    assert_eq!(registration_attempts, vec![
        CommandEntry { name: b"serlist", handler_rva: 0x2e60 },
        CommandEntry { name: b"listen", handler_rva: 0x2a90 },
        CommandEntry { name: b"maxplayers", handler_rva: 0x2b20 },
    ]);
}

#[test]
fn network_identity_defaults_overrides_and_dedicated_setter() {
    let empty = Config::parse_text(b"").unwrap();
    let defaults = register_network_identity(&empty, false).unwrap();
    assert_eq!((defaults.hostname.value.as_slice(), defaults.hostname.numeric), (b"UNNAMED".as_slice(), 0.0));
    assert_eq!((defaults.publish_status.value.as_slice(), defaults.publish_status.flags), (b"1".as_slice(), 0x88a));
    assert!(!defaults.status_modified);
    let config = Config::parse_text(b"[Host]\nhostname=My Server\n[Network]\npublishmystatus=off\n").unwrap();
    let identity = register_network_identity(&config, true).unwrap();
    assert_eq!(identity.hostname.value, b"My Server");
    assert_eq!((identity.publish_status.value.as_slice(), identity.publish_status.flags), (b"1.000000".as_slice(), 0x88b));
    assert!(identity.status_modified);
    let same = Config::parse_text(b"[Network]\npublishmystatus=1.000000\n").unwrap();
    assert!(!register_network_identity(&same, true).unwrap().status_modified);
    let bad = Config::parse_text(b"[Host]\nhostname=12abc\n").unwrap();
    assert!(matches!(register_network_identity(&bad, false), Err(StartupError::UnsupportedNetworkVariable(_))));
}

#[test]
fn network_timestamp_records_and_buffer_are_bounded() {
    let state = initialize_network_connections(0x1_0000_0002, 0.5, 3).unwrap();
    assert_eq!(state.timestamp_seconds, 2_147_483_649.0);
    assert_eq!(state.head, Some(2));
    assert_eq!(state.records.iter().map(|r| (r.next, r.initial_marker)).collect::<Vec<_>>(),
        vec![(None, 1), (Some(0), 1), (Some(1), 1)]);
    assert_eq!((state.buffer.len(), state.buffer_used, state.buffer_bit_offset), (0x2000, 0, 0));
    assert!(state.buffer.iter().all(|b| *b == 0));
    assert_eq!(initialize_network_connections(0, 1.0, 0).unwrap().head, None);
    assert!(matches!(initialize_network_connections(0, 1.0, 34), Err(StartupError::UnsupportedNetworkCapacity(34))));
    assert!(matches!(initialize_network_connections(0, f64::NAN, 1), Err(StartupError::UnsupportedNetworkTimer)));
}

#[test]
fn network_variables_use_network_section_and_bounded_values() {
    let defaults = register_network_variables(&Config::parse_text(b"").unwrap()).unwrap();
    assert_eq!((defaults[0].value.as_slice(), defaults[0].flags), (b"0".as_slice(), 2));
    assert_eq!((defaults[1].value.as_slice(), defaults[1].flags), (b"1".as_slice(), 2));
    let profile = Config::parse_text(b"[Network]\nshowObjsEfficiency=yes\ncrypt=off\n[Host]\nnet_crypt=1\n").unwrap();
    let vars = register_network_variables(&profile).unwrap();
    assert_eq!((vars[0].value.as_slice(), vars[0].flags), (b"1".as_slice(), 3));
    assert_eq!((vars[1].value.as_slice(), vars[1].flags), (b"0".as_slice(), 3));
    let bad = Config::parse_text(b"[Network]\ncrypt=0x1\n").unwrap();
    assert!(matches!(register_network_variables(&bad), Err(StartupError::UnsupportedNetworkVariable(_))));
}

#[test]
fn global_buffer_and_network_prefix_follow_slot_mode() {
    let buffer = initialize_global_startup_buffer().unwrap();
    assert_eq!(buffer.data.len(), 100_000);
    assert!(!buffer.allow_overflow);
    assert_eq!((buffer.used, buffer.bit_offset), (0, 0));
    let args = begin_app_initialization(&[b"-record".to_vec(), b"-listen".to_vec(), b"2".to_vec()]).arguments;
    let slots = initialize_server_slots(&args).unwrap();
    assert_eq!(network_startup_prefix(&args, &slots), NetworkStartupPrefix { record: true, listening: true, connection_capacity: 5 });
    let args = begin_app_initialization(&[b"-dedicated".to_vec(), b"2".to_vec()]).arguments;
    let slots = initialize_server_slots(&args).unwrap();
    assert_eq!(network_startup_prefix(&args, &slots), NetworkStartupPrefix { record: false, listening: true, connection_capacity: 4 });
    let args = begin_app_initialization(&[]).arguments;
    let slots = initialize_server_slots(&args).unwrap();
    assert_eq!(network_startup_prefix(&args, &slots), NetworkStartupPrefix { record: false, listening: false, connection_capacity: 17 });
}

#[test]
fn server_slots_select_counts_and_zero_storage() {
    fn args(values: &[&[u8]]) -> Vec<Vec<u8>> {
        std::iter::once(Vec::new()).chain(values.iter().map(|value| value.to_vec())).collect()
    }
    let default = initialize_server_slots(&args(&[])).unwrap();
    assert_eq!((default.client_enabled, default.max_clients, default.allocated_slots), (true, 16, 16));
    let dedicated = initialize_server_slots(&args(&[b"-DEDICATED", b"2"])).unwrap();
    assert_eq!((dedicated.client_enabled, dedicated.max_clients, dedicated.allocated_slots), (false, 2, 4));
    assert_eq!(dedicated.storage.len(), 4 * 0xf6f8);
    assert!(dedicated.storage.iter().all(|byte| *byte == 0));
    assert_eq!(initialize_server_slots(&args(&[b"-listen", b"99"])).unwrap().max_clients, 32);
    assert_eq!(initialize_server_slots(&args(&[b"-listen", b"bad"])).unwrap().max_clients, 16);
    assert_eq!(initialize_server_slots(&args(&[b"-listen"])).unwrap().max_clients, 16);
    assert_eq!(initialize_server_slots(&args(&[b"-dedicated", b"4", b"-listen"])), Err(StartupError::ConflictingServerOptions));
    assert!(matches!(initialize_server_slots(&args(&[b"-listen", b"999999999999999999999"])), Err(StartupError::UnsupportedServerCount(_))));
}

#[test]
fn game_variables_defaults_flags_overrides_and_boundaries() {
    let profile = Config::parse_text(b"[Host]\nRate=5000\nDeveloper=yes\nIntro_played=1\n[Player]\nIntro_played=0\n").unwrap();
    let values = register_game_variables(&profile).unwrap();
    assert_eq!(values.len(), 20);
    assert_eq!((values[0].value.as_slice(), values[0].flags), (b"90".as_slice(), 2));
    assert_eq!((values[1].value.as_slice(), values[1].flags), (b"5000".as_slice(), 11));
    assert_eq!((values[7].value.as_slice(), values[7].flags), (b"0".as_slice(), 6));
    assert_eq!(values[14].value, b"1");
    assert_eq!(values[19].value, b"1");
    let unsupported = Config::parse_text(b"[Host]\nmaxFPS=0x40\n").unwrap();
    assert!(matches!(register_game_variables(&unsupported), Err(StartupError::UnsupportedGameVariable(_))));
}

#[test]
fn game_commands_are_registered_in_original_prepend_order() {
    let profile = Config::parse_text(b"").unwrap();
    let mut system = initialize_command_system(&initialize_command_callbacks(&profile).unwrap());
    register_game_commands(&mut system);
    assert_eq!(GAME_COMMANDS.len(), 74);
    assert_eq!(system.commands.len(), 81);
    assert_eq!(system.commands[0], CommandEntry { name: b"aviplay", handler_rva: 0x19c30 });
    assert_eq!(system.commands[73], CommandEntry { name: b"status", handler_rva: 0x13e300 });
    assert_eq!(system.commands[74].name, b"wait");
    for (i, entry) in system.commands.iter().enumerate() {
        assert!(!system.commands[i + 1..].iter().any(|other| other.name == entry.name));
    }
}

#[test]
fn command_system_initializes_buffer_and_prepends_commands() {
    let profile = Config::parse_text(b"").unwrap();
    let callbacks = initialize_command_callbacks(&profile).unwrap();
    let state = initialize_command_system(&callbacks);
    assert_eq!(state.buffer.len(), 0x2000);
    assert_eq!((state.used, state.bit_offset), (0, 0));
    assert_eq!(state.commands.iter().map(|command| command.name).collect::<Vec<_>>(),
        vec![b"wait".as_slice(), b"cmd", b"alias", b"echo", b"exec", b"ParseCommandLine", b"path"]);
    assert_eq!(state.commands[0].handler_rva, 0x123b50);
    assert_eq!(state.commands[6].handler_rva, 0x41f0);
}

#[test]
fn console_finish_registers_variables_and_checks_timer() {
    let cfg = Config::parse_text(b"[Console]\npredict=2\nEnable=yes\n").unwrap();
    let state = finish_console(&cfg, [10, 11]).unwrap();
    assert_eq!(state.timestamps_ms, [10, 11]);
    assert!(state.predict_mode_two);
    assert_eq!(state.variables[1].value, b"0");
    assert_eq!(state.variables[2].value, b"1");
    assert_eq!(state.variables[2].flags, 3);
    assert_eq!(console_timestamp(1234, 0.001), Ok(1234));
    assert_eq!(console_timestamp(u64::MAX, 1.0), Err(StartupError::UnsupportedConsoleTimer));
    let cfg = Config::parse_text(b"[Console]\npredict=0x2\n").unwrap();
    assert!(matches!(finish_console(&cfg, [0, 0]), Err(StartupError::UnsupportedConsoleValue(_))));
}

#[test]
fn console_prefix_defaults_overrides_and_bounds() {
    let default = initialize_console_prefix(&Config::parse_text(b"").unwrap()).unwrap();
    assert_eq!((default.message_lines.len(), default.lines.len(), default.history.len()), (32, 128, 64));
    assert_eq!(default.foreground, [1.0; 3]);
    assert_eq!(default.background, [0.1; 3]);
    assert_eq!((default.font, default.selection, default.input_limit), (-1, -1, 511));
    assert!(default.lines.iter().all(|line| line[0] == 0));
    let cfg = Config::parse_text(b"[Console]\nMaxLines=4\nLineMessageMax=9\nLinesHistory=2\nFont=AUTO\nForeColor=0.2 0.3 0.4\n").unwrap();
    let state = initialize_console_prefix(&cfg).unwrap();
    assert_eq!((state.message_lines.len(), state.lines.len(), state.history.len()), (3, 4, 2));
    assert_eq!(state.foreground, [0.2, 0.3, 0.4]);
    let bad = Config::parse_text(b"[Console]\nMaxLines=999999\n").unwrap();
    assert!(matches!(initialize_console_prefix(&bad), Err(StartupError::UnsupportedConsoleValue(_))));
    let bad = Config::parse_text(b"[Console]\nFont=custom\n").unwrap();
    assert!(matches!(initialize_console_prefix(&bad), Err(StartupError::UnsupportedConsoleValue(_))));
    let bad = Config::parse_text(b"[Console]\nForeColor=1 2\n").unwrap();
    assert!(matches!(initialize_console_prefix(&bad), Err(StartupError::UnsupportedConsoleValue(_))));
}

#[test]
fn command_callbacks_register_default_and_host_override() {
    let empty = Config::parse_text(b"").unwrap();
    let callbacks = initialize_command_callbacks(&empty).unwrap();
    assert_eq!(callbacks.endian_flag, 0);
    assert_eq!(callbacks.callback_rvas, [0x124860, 0x124880, 0x124890, 0x1248d0, 0x1248e0, 0x124910]);
    assert_eq!(callbacks.registered.value, b"0");
    assert_eq!(callbacks.registered.flags, 2);
    assert_eq!(callbacks.command_name, b"path");
    assert_eq!(callbacks.command_handler_rva, 0x41f0);
    let configured = Config::parse_text(b"[Host]\nregistered=YES\n").unwrap();
    let callbacks = initialize_command_callbacks(&configured).unwrap();
    assert_eq!(callbacks.registered.value, b"1");
    assert_eq!(callbacks.registered.integer, 1);
    assert_eq!(callbacks.registered.flags, 3);
    let unsupported = Config::parse_text(b"[Host]\nregistered=0x10\n").unwrap();
    assert_eq!(initialize_command_callbacks(&unsupported), Err(StartupError::UnsupportedRegisteredValue(b"0x10".to_vec())));
}

#[test]
fn profile_list_interns_keys_and_handles_duplicates() {
    let mut names = NameTable::default();
    names.find_or_add(b"Shine", 1).unwrap();
    let values = load_profile_list(Ok(b"[Users]\nAlice=First\nALICE=FIRST\nalice=Second\nBob=File\n"), &mut names).unwrap();
    assert_eq!(values[2].as_deref(), Some(&b"Second"[..]));
    assert_eq!(values[3].as_deref(), Some(&b"File"[..]));
    let values = load_profile_list(Ok(b"[Users]\nAlice=First\nalice=FIRST\n"), &mut names).unwrap();
    assert_eq!(values[2].as_deref(), Some(&b"First"[..]));
    assert_eq!(load_profile_list(Err(io::ErrorKind::NotFound), &mut names).unwrap(), Vec::<Option<Vec<u8>>>::new());
    assert_eq!(load_profile_list(Err(io::ErrorKind::PermissionDenied), &mut names), Err(StartupError::ProfilesReadFailed(io::ErrorKind::PermissionDenied)));
    assert_eq!(load_profile_list(Ok(b"[Users]\nx=\xe9\nX=\xea\n"), &mut names), Err(StartupError::UnsupportedProfileListComparison(b"X".to_vec())));
    assert_eq!(load_profile_list(Ok(b"[Users]\nbad=\n"), &mut names), Err(StartupError::UnsupportedProfilesLine(2)));
}

#[test]
fn zero_size_does_not_call_allocator() {
    assert_eq!(allocate_wrapper::<u8>(0, |_| panic!("called allocator")), None);
}

#[test]
fn forwards_size_and_result_including_failure() {
    assert_eq!(allocate_wrapper(0x9c, Some), Some(0x9c));
    assert_eq!(allocate_wrapper::<u8>(1, |_| None), None);
}

#[test]
fn startup_stops_at_first_unimplemented_operation() {
    assert_eq!(select_profile(Err(io::ErrorKind::NotFound)), Ok(b"Shine.ini".to_vec()));
    assert_eq!(select_profile(Ok(b"[CurProfile]\nProfile=Alice\n")), Ok(b"Alice.ini".to_vec()));
    assert_eq!(select_profile(Ok(b"[CurProfile]\nProfile=\n")), Err(StartupError::UnsupportedProfilesLine(2)));
    assert_eq!(select_profile(Err(io::ErrorKind::PermissionDenied)), Err(StartupError::ProfilesReadFailed(io::ErrorKind::PermissionDenied)));
    assert!(matches!(load_selected_profile(b"../bad.ini"), Err(StartupError::UnsupportedProfileFilename(_))));
    assert!(matches!(load_selected_profile(b"\xe9.ini"), Err(StartupError::UnsupportedProfileFilename(_))));
}

#[test]
fn initializes_arguments_and_detects_dedicated() {
    let split = split_winmain_command_line(b" -safe \"two words\" -DEDICATED");
    let args = initialize_arguments(&split);
    assert_eq!(&args[..5], &[b"".to_vec(), b"-safe".to_vec(), b"\"two".to_vec(), b"words\"".to_vec(), b"-DEDICATED".to_vec()]);
    assert_eq!(args.len(), 11);
    let refs = args.iter().map(Vec::as_slice).collect::<Vec<_>>();
    assert_eq!(startup::find_option(&refs, b"-dedicated"), Some(4));
    assert_eq!(initialize_arguments(&vec![b"x".to_vec(); 80]).len(), 50);
    assert_eq!(initialize_arguments(&[b"-SAFE".to_vec()]).len(), 2);
}

#[test]
fn app_model_captures_directory_and_initial_fields() {
    let app = construct_app(Ok(PathBuf::from("sample"))).unwrap();
    assert_eq!(app.working_directory, PathBuf::from("sample"));
    assert_eq!(app.cleared_app_fields, [0; 5]);
    assert_eq!(construct_app(Err(io::ErrorKind::NotFound.into())), Err(StartupError::WorkingDirectoryFailed(io::ErrorKind::NotFound)));
}

#[test]
fn app_initializer_restores_original_arguments_and_models_stub() {
    let args = vec![b"-safe".to_vec()];
    assert_eq!(initialize_arguments(&args).len(), 8);
    let init = begin_app_initialization(&args);
    assert_eq!(init.arguments, [b"".to_vec(), b"-safe".to_vec()]);
    assert_eq!(init.package_path, b"../Data/Shine.spk");
}

#[test]
fn cpu_signature_and_flags_follow_leaf_one_bits() {
    assert_eq!(decode_cpu_features(0xffffabcd, 0), CpuFeatures { signature: 0x2bcd, flags: 0 });
    assert_eq!(decode_cpu_features(0, 1 << 23), CpuFeatures { signature: 0, flags: 2 });
    assert_eq!(decode_cpu_features(0, 1 << 25), CpuFeatures { signature: 0, flags: 8 });
    assert_eq!(decode_cpu_features(0, (1 << 23) | (1 << 25)), CpuFeatures { signature: 0, flags: 10 });
}

#[test]
fn calibration_uses_low_word_wrapping_and_rejects_invalid_inputs() {
    assert_eq!(seconds_per_tick(u32::MAX - 4, 5, 1.0), Some(0.1));
    assert_eq!(seconds_per_tick(1, 1, 1.0), None);
    assert_eq!(seconds_per_tick(0, 1, 0.0), None);
    assert_eq!(seconds_per_tick(0, 1, f64::NAN), None);
    assert_eq!(seconds_per_tick(0, 1, f64::INFINITY), None);
}

#[test]
fn startup_config_registers_before_directory_lookup() {
    let config = Config::parse_text(b"[Directories]\nmapspath=Custom\nCDPath=E:\n").unwrap();
    let mut names = Vec::new();
    let directories = system_startup_config(&config, |name| {
        names.push(name.to_vec());
        Ok::<_, ()>(())
    }).unwrap();
    assert_eq!(names, VIDEO_VARIABLES.map(|name| name.to_vec()));
    assert_eq!(directories.len(), 16);
    assert_eq!(directories[3], (b"MapsPath".to_vec(), b"Custom".to_vec()));
    assert_eq!(directories[15], (b"CDPath".to_vec(), b"E:".to_vec()));
    assert_eq!(directories[0].1, b"../Data/Save");
    let mut calls = 0;
    let result = system_startup_config(&config, |_| { calls += 1; Err::<(), _>("unavailable") });
    assert_eq!(result, Err("unavailable"));
    assert_eq!(calls, 1);
}

#[test]
fn video_registry_registers_defaults_and_screen_overrides() {
    let config = Config::parse_text(b"[Screen]\nFullscreen=YES\nWidth=800\nGamma=1.5\n").unwrap();
    let mut registry = VideoRegistry::default();
    system_startup_config(&config, |name| registry.register(&config, name)).unwrap();
    assert_eq!(registry.variables.len(), 10);
    assert_eq!(registry.variables[0].value, b"1");
    assert_eq!(registry.variables[0].flags, 3);
    assert_eq!(registry.variables[2].flags, 0x22);
    assert_eq!(registry.variables[5].numeric, 1.5);
    assert_eq!(registry.variables[8].integer, 800);
    assert_eq!(registry.variables[9].integer, 480);
    assert!(registry.register(&config, b"vid_Width").is_err());
}

#[test]
fn video_registry_rejects_unmodeled_values_without_insertion() {
    let config = Config::parse_text(b"[Screen]\nFullScreen=0x1\n").unwrap();
    let mut registry = VideoRegistry::default();
    assert!(registry.register(&config, b"vid_FullScreen").is_err());
    assert!(registry.variables.is_empty());
}

#[test]
fn argument_dispatch_uses_original_arguments_and_stops_for_help() {
    assert_eq!(dispatch_startup_arguments(&[]), Ok(()));
    assert_eq!(dispatch_startup_arguments(&[b"-help".to_vec()]), Ok(()));
    let init = begin_app_initialization(&[b"-safe".to_vec(), b"-HELP".to_vec()]);
    assert_eq!(dispatch_startup_arguments(&init.arguments), Err(StartupError::MissingHelpHandler));
    let init = begin_app_initialization(&[b"-dedicated".to_vec(), b"help".to_vec()]);
    assert_eq!(dispatch_startup_arguments(&init.arguments), Ok(()));
}

#[test]
fn render_device_uses_engine_configuration_or_auto() {
    let empty = Config::parse_text(b"").unwrap();
    assert_eq!(startup_render_device(&empty), b"auto");
    let config = Config::parse_text(b"[Engine]\nRenderDevice=OpenGL\n").unwrap();
    assert_eq!(startup_render_device(&config), b"OpenGL");
}

#[test]
fn input_initialization_clears_state_and_stops_before_binding_callback() {
    let config = Config::parse_text(b"[Input]\nLeftArrow=+left\nShift_a=cmd\nUnknownKey=noop\n").unwrap();
    let mut state = InputState { fields: [3, 5], binding_states: vec![1, 2, 3], bindings: Vec::new() };
    assert_eq!(initialize_input(&config, &mut state), Ok(()));
    assert_eq!(state.fields, [0, 0]);
    assert_eq!(state.binding_states, [0, 0, 0]);
    assert_eq!(state.bindings, vec![
        InputBinding { key_code: 1002, modifier_mask: 0, key_name: b"leftarrow".to_vec(), command: b"+left".to_vec() },
        InputBinding { key_code: i32::from(b'a' as i8), modifier_mask: 1, key_name: b"a".to_vec(), command: b"cmd".to_vec() },
    ]);
    let empty = Config::parse_text(b"[Input]\n[Engine]\nInputDevice=DirectInput\n").unwrap();
    assert_eq!(initialize_input(&empty, &mut state), Ok(()));
    assert!(state.bindings.is_empty());
    assert_eq!(startup_input_device(&empty), b"DirectInput");
    assert_eq!(startup_input_device(&Config::parse_text(b"").unwrap()), b"auto");
}

#[test]
fn msvcrt_random_candidate_has_wrapping_state_and_reseeds() {
    let mut random = MsvcrtRandom::seeded(1);
    assert_eq!([random.next_value(), random.next_value(), random.next_value()], [41, 18467, 6334]);
    assert_eq!(MsvcrtRandom::seeded(1).next_value(), 41);
    assert_eq!(MsvcrtRandom::seeded(u32::MAX).next_value(), 35);
}

#[test]
fn name_table_static_entry_lookup_modes_and_bounds() {
    let mut names = NameTable::default();
    assert_eq!(names.find_or_add(b"none", 0), Ok(0));
    assert_eq!(names.find_or_add(b"Shine", 1), Ok(1));
    assert_eq!(names.find_or_add(b"SHINE", 2), Ok(1));
    assert_eq!(names.entries[1].flags, 0);
    assert_eq!(names.find_or_add(b"missing", 0), Ok(0));
    assert_eq!(names.find_or_add(b"flagged", 2), Ok(2));
    assert_eq!(names.entries[2].flags, 1);
    assert!(names.find_or_add(&[b'x'; 64], 1).is_err());
    assert!(names.find_or_add(b"\xff", 1).is_err());
    assert!(names.find_or_add(b"bad\0name", 1).is_err());
    assert_eq!(names.entries.len(), 3);
}

#[test]
fn localization_selects_language_and_stores_entries_by_name() {
    let default = Config::parse_text(b"").unwrap();
    let mut names = NameTable::default();
    assert_eq!(initialize_localization(&default, Err(io::ErrorKind::NotFound), &mut names).unwrap().language, b"English");
    let result = initialize_localization(&default, Ok(b"[English]\nTitle=Hello\ntitle=HELLO\nTITLE=Bonjour\n"), &mut names).unwrap();
    assert_eq!(result.values[1], Some(b"Bonjour".to_vec()));
    assert_eq!(names.entries.len(), 2);
    let profile = Config::parse_text(b"[Engine]\nLanguage=French\n").unwrap();
    assert_eq!(initialize_localization(&profile, Ok(b"[English]\nTitle=Hello\n"), &mut names).unwrap().language, b"French");
    let result = initialize_localization(&profile, Ok(b"[FRENCH]\nTitre=Salut\n"), &mut names).unwrap();
    assert_eq!(result.values[2], Some(b"Salut".to_vec()));
    assert_eq!(initialize_localization(&default, Ok(b"[English]\nbad=\n"), &mut names), Err(StartupError::UnsupportedLocalizationLine(2)));
    assert_eq!(initialize_localization(&default, Err(io::ErrorKind::PermissionDenied), &mut names), Err(StartupError::LocalizationReadFailed(io::ErrorKind::PermissionDenied)));
    assert_eq!(initialize_localization(&default, Ok(b"[English]\nx=\xe9\nX=\xea\n"), &mut names), Err(StartupError::UnsupportedLocalizationComparison(b"X".to_vec())));
}

#[test]
fn shipped_localization_when_available() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../NMG/HTT/Bin/Strings.ini");
    let Ok(bytes) = std::fs::read(path) else { return };
    let profile = Config::parse_text(b"").unwrap();
    let mut names = NameTable::default();
    let strings = initialize_localization(&profile, Ok(&bytes), &mut names).unwrap();
    let id = names.find_or_add(b"Desktop", 0).unwrap() as usize;
    assert_eq!(strings.values[id].as_deref(), Some(&b"Hired Team: Trial 1.0g"[..]));
}

#[test]
fn menu_system_and_bot_definitions_match_dll_defaults() {
    let interface_ini = b"[Standart]\nCS=40\nOO=200\n";
    let bots_ini = b"[Bots]\nTotalBots=12\n[Bot0]\nName=Alpha\nRunName=alpha\nDesc=Scout\nPicture=p0\nEasy=1\nMedium=2\nHard=3\n";
    let profile = Config::parse_text(b"[p41]\nName=CustomCon\n").unwrap();
    let state = initialize_menu_system(Some(interface_ini), Some(bots_ini), &profile);
    assert!(state.initialized);
    assert_eq!((state.cs, state.os, state.co, state.oo, state.qs, state.qo), (40, 60, 71, 200, 60, 71));
    assert_eq!(state.console_name, b"CustomCon");
    assert_eq!(state.receiver_size, 0x688);
    assert_eq!(state.receiver_tint, [1.0, 1.0, 1.0, 1.0]);
    assert_eq!(state.total_bots, 12);
    assert_eq!(state.bots.len(), 10);
    assert_eq!(state.bots[0].name, b"Alpha");
    assert_eq!(state.bots[0].hard, b"3");

    let default_state = initialize_menu_system(None, None, &Config::parse_text(b"").unwrap());
    assert_eq!((default_state.cs, default_state.os, default_state.co, default_state.oo, default_state.qs, default_state.qo), (60, 60, 71, 141, 60, 71));
    assert_eq!(default_state.console_name, b"Comnsole");
    assert!(default_state.bots.is_empty());
}

#[test]
fn command_buffer_executes_unquoted_semicolons_and_newlines() {
    let mut buf = b"echo \"a;b\";next\nstop;after".to_vec();
    let mut ran = Vec::new();
    let count = execute_pending_commands(&mut buf, |cmd| {
        ran.push(cmd.to_vec());
        cmd != b"stop"
    });
    assert_eq!(count, 3);
    assert_eq!(ran, vec![b"echo \"a;b\"".to_vec(), b"next".to_vec(), b"stop".to_vec()]);
    assert_eq!(buf, b"after");
}

#[test]
fn display_mode_mci_and_engine_frame_step_match_dll() {
    let mut mode = VideoDisplayModeState {
        width: 320,
        height: 200,
        bpp: 19,
        fullscreen: true,
        fullscreen_dirty: false,
        width_dirty: true,
        height_dirty: false,
        bpp_dirty: true,
    };
    assert!(apply_changed_display_mode(&mut mode));
    assert_eq!((mode.width, mode.height, mode.bpp), (512, 384, 16));
    assert!(!apply_changed_display_mode(&mut mode));

    let mut frame = EngineFrameState {
        timer: FrameTimer::new(),
        input_queue: InputEventQueue::default(),
        command_buffer: b"echo hi".to_vec(),
        display_mode: mode,
        net_callbacks: vec![ScheduledNetCallback { due_time: 0.0, id: 7 }],
        server: ServerFrameState::default(),
        client: ClientFrameState::default(),
        mci: MciPlaybackState {
            initialized: true,
            last_volume: 1.0,
            mixer_enabled: true,
            min_volume: 0.1,
        },
        total_time: 0.0,
        frame_count: 0,
        server_active: false,
        dedicated: true,
    };
    let mut ran = Vec::new();
    assert!(run_engine_frame(&mut frame, 0.02, false, 0.0, 0, 0.0, |cmd| {
        ran.push(cmd.to_vec());
        true
    }));
    assert_eq!(ran, vec![b"echo hi".to_vec()]);
    assert!(frame.net_callbacks.is_empty());
    assert_eq!(frame.frame_count, 1);
    assert_eq!(frame.mci.last_volume, 0.1);
    assert!(frame.total_time > 0.0);
}

#[test]
fn input_dispatch_net_callbacks_and_client_frame_match_dll() {
    let mut queue = InputEventQueue {
        events: vec![
            QueuedInputEvent::KeyDown { key: 0x31, modifiers: 0 },
            QueuedInputEvent::MouseButtonDown { x: 1, y: 2, button: 0, modifiers: 2 },
            QueuedInputEvent::MouseMove { dx: 5, dy: -3 },
        ],
        inhibit_digit_keys: true,
        ..InputEventQueue::default()
    };
    let actions = dispatch_queued_input_events(&mut queue, &[(0x31, 0), (0x403, 2)]);
    assert_eq!(
        actions,
        vec![
            DispatchedInputAction::Binding { slot: 0x403, pressed: true },
            DispatchedInputAction::MouseMotionAxes { dx: 5, dy: -3 },
        ]
    );

    let mut cbs = vec![
        ScheduledNetCallback { due_time: 1.0, id: 1 },
        ScheduledNetCallback { due_time: 3.0, id: 2 },
    ];
    let (fired, poll) = run_scheduled_network_callbacks(2.0, &mut cbs, true, false);
    assert_eq!(fired, vec![1]);
    assert!(poll);
    assert_eq!(cbs.len(), 1);

    let mut client = ClientFrameState {
        client_mode: 2,
        game_state: 3,
        timeout_threshold: 0.25,
        ..ClientFrameState::default()
    };
    for _ in 0..5 {
        assert_eq!(
            run_client_frame_and_poll_server(&mut client, 0.5),
            ClientFrameOutcome::Updated { timed_out_warning: true }
        );
    }
    assert_eq!(
        run_client_frame_and_poll_server(&mut client, 0.5),
        ClientFrameOutcome::TimedOutDisconnect
    );
}

#[test]
fn command_execute_server_frame_and_match_limits_match_dll() {
    let mut buf = b"tail".to_vec();
    let mut cvars = vec![(b"sv_gravity".to_vec(), b"800".to_vec())];
    assert_eq!(
        execute_command_text(b"  ", &[b"quit"], &[], &mut cvars, &mut buf),
        CommandExecutionOutcome::Empty
    );
    assert_eq!(
        execute_command_text(b"QUIT", &[b"quit"], &[], &mut cvars, &mut buf),
        CommandExecutionOutcome::ExecutedCommand { name: b"quit".to_vec(), argc: 1 }
    );
    assert_eq!(
        execute_command_text(b"jump", &[], &[(b"jump", b"+moveup")], &mut cvars, &mut buf),
        CommandExecutionOutcome::ExpandedAlias { name: b"jump".to_vec(), body: b"+moveup".to_vec() }
    );
    assert_eq!(buf, b"+moveup\ntail");
    assert_eq!(
        execute_command_text(b"SV_GRAVITY \"400\"", &[], &[], &mut cvars, &mut buf),
        CommandExecutionOutcome::UpdatedCvar { name: b"sv_gravity".to_vec(), value: b"400".to_vec() }
    );
    assert_eq!(
        execute_command_text(b"missing", &[], &[], &mut cvars, &mut buf),
        CommandExecutionOutcome::UnknownCommand(b"missing".to_vec())
    );

    let mut server = ServerFrameState {
        active_clients: 1,
        menu_open: true,
        rules: MatchRulesState {
            mode: MatchMode::TeamDeathmatch,
            frag_limit: 20,
            time_limit_minutes: 5.0,
            player_scores: vec![(1, 12), (1, 9), (2, 10)],
            ..MatchRulesState::default()
        },
        ..ServerFrameState::default()
    };
    let paused = run_server_frame(&mut server, 1.0);
    assert!(paused.paused);
    assert!(!paused.simulated_world);
    assert_eq!(server.tick_count, 0);
    assert_eq!((server.rules.blue_score, server.rules.red_score), (21, 10));
    assert!(server.rules.frag_or_capture_limit_hit);

    server.menu_open = false;
    let step = run_server_frame(&mut server, 300.0);
    assert!(!step.paused);
    assert!(step.simulated_world);
    assert!(step.published_master_status);
    assert!(server.rules.time_limit_hit);
}

#[test]
fn server_object_frame_snapshot_time_and_client_game_match_dll() {
    let mut objs = vec![
        ServerObjectEntry {
            active: true,
            pending_destroy: true,
            is_primary_owner: true,
            spawn_time: 0.0,
            movetype: 10,
            remove_on_ttl: false,
            think_count: 0,
        },
        ServerObjectEntry {
            active: true,
            pending_destroy: false,
            is_primary_owner: true,
            spawn_time: 0.0,
            movetype: 0x30,
            remove_on_ttl: true,
            think_count: 0,
        },
        ServerObjectEntry {
            active: true,
            pending_destroy: false,
            is_primary_owner: true,
            spawn_time: 0.4,
            movetype: 5,
            remove_on_ttl: false,
            think_count: 0,
        },
    ];
    let (destroyed, thought) = run_server_object_frame(&mut objs, 0.5);
    assert_eq!((destroyed, thought), (2, 1));
    assert!(!objs[0].active);
    assert!(!objs[1].active);
    assert_eq!(objs[1].movetype, 0x20);
    assert_eq!(objs[2].think_count, 1);

    let mut game_state = 3;
    let mut demo_base = 0.0;
    let mut timing = ClientSnapshotTiming {
        new_snapshot_received: true,
        last_packet_server_time: 12.0,
        real_time: 2.0,
        ..ClientSnapshotTiming::default()
    };
    assert_eq!(
        update_client_server_time_from_snapshots(2, &mut game_state, 2.5, &mut demo_base, &mut timing),
        SnapshotTimeOutcome::EnteredGameState
    );
    assert_eq!((game_state, demo_base, timing.server_time_delta), (4, 12.0, 10.0));
    assert_eq!(
        update_client_server_time_from_snapshots(2, &mut game_state, 2.5, &mut demo_base, &mut timing),
        SnapshotTimeOutcome::Updated { extrapolated_warning: true }
    );
    assert_eq!(timing.snapshot_server_time, 12.5);

    let mut cg = ClientGameState {
        loaded: true,
        snapshot_valid: false,
        disconnect_pending: 0x1b,
        stereo_enabled: true,
        ..ClientGameState::default()
    };
    let mut cmd_buf = Vec::new();
    update_client_game_frame(&mut cg, 2, 4, 0.016, &mut cmd_buf);
    assert!(!cg.active);
    assert_eq!(cg.render_passes, 2);
    assert_eq!(cg.frame_count, 1);
    assert_eq!(cmd_buf, b"disconnect\n");
}

#[test]
fn render_layers_and_main_loop_match_dll() {
    let mut layers = ClientRenderLayersState {
        renderer_ready: true,
        skip_if_movie: true,
        view_enabled: true,
        hud_enabled: true,
        overlay_2d_enabled: false,
        avi_recording: false,
        warmup_frames: 0,
        paused: true,
    };
    let skipped = plan_render_frame_layers(&mut layers, 0x2);
    assert!(!skipped.rendered);
    let plan = plan_render_frame_layers(&mut layers, 0x1 | 0x4 | 0x8);
    assert!(plan.rendered);
    assert!(plan.render_view);
    assert_eq!(plan.warmup_step, Some(0));
    assert!(plan.draw_interface);
    assert!(plan.draw_menu);
    assert!(plan.draw_pause_overlay);
    assert!(!layers.skip_if_movie);

    let mut loop_state = MainLoopState {
        active: false,
        fullscreen: false,
        ..MainLoopState::default()
    };
    let mut engine = EngineFrameState {
        timer: FrameTimer::new(),
        input_queue: InputEventQueue::default(),
        command_buffer: b"echo tick".to_vec(),
        display_mode: VideoDisplayModeState::default(),
        net_callbacks: Vec::new(),
        server: ServerFrameState::default(),
        client: ClientFrameState::default(),
        mci: MciPlaybackState {
            initialized: false,
            last_volume: 0.0,
            mixer_enabled: false,
            min_volume: 0.0,
        },
        total_time: 0.0,
        frame_count: 0,
        server_active: false,
        dedicated: false,
    };
    let mut now = 0.0;
    let mut ran = Vec::new();
    run_main_loop(
        &mut loop_state,
        &mut engine,
        Some(3),
        |st, _| {
            if st.frames_run == 2 {
                st.quit_requested = true;
            }
        },
        || {
            now += 0.02;
            now
        },
        |cmd| {
            ran.push(cmd.to_vec());
            true
        },
    );
    assert_eq!(loop_state.frames_run, 2);
    assert_eq!(loop_state.idle_waits, 2);
    assert_eq!(ran, vec![b"echo tick".to_vec()]);
}
