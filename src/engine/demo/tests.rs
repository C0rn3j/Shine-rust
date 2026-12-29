use std::io;
use super::*;
use super::playback::DemoSoundCatalog;
use super::protocol::MAX_ASSEMBLED;

    #[test]
    fn reads_empty_messages_and_clean_eof() {
        let mut bytes = vec![0xff; 4];
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(&10u32.to_le_bytes());
        bytes.extend_from_slice(&[42; 10]);
        let mut reader = DemoReader::new(&bytes[..]).unwrap();
        assert_eq!(reader.header, u32::MAX);
        assert_eq!(reader.next_record().unwrap(), Some(DemoRecord::Empty));
        assert_eq!(reader.next_record().unwrap(), Some(DemoRecord::Message(vec![42; 10])));
        assert_eq!(reader.next_record().unwrap(), None);
    }

    #[test]
    fn rejects_truncation_and_invalid_lengths() {
        assert!(DemoReader::new(&[0; 3][..]).is_err());
        for bytes in [
            vec![0, 0, 0, 0, 10],
            vec![0, 0, 0, 0, 10, 0, 0, 0, 1],
            vec![0, 0, 0, 0, 1, 32, 0, 0],
            vec![0, 0, 0, 0, 255, 255, 255, 255],
        ] {
            assert!(DemoReader::new(&bytes[..]).unwrap().next_record().is_err());
        }
    }

    #[test]
    fn bit_reader_crosses_bytes_and_aligns_strings() {
        let mut reader = BitReader::new(&[0b1010_1101, 0b0000_0011, 0xff, b'o', b'k', 0]);
        assert_eq!(reader.read_bits(3).unwrap(), 5);
        assert_eq!(reader.read_bits(7).unwrap(), 0b1110101);
        assert_eq!(reader.read_string().unwrap(), b"ok");
        assert!(reader.read_bits(1).is_err());
    }

    #[test]
    fn failed_reads_do_not_advance() {
        let mut reader = BitReader::new(&[0x5a]);
        assert!(reader.read_bits(9).is_err());
        assert_eq!(reader.read_bits(8).unwrap(), 0x5a);
        let mut reader = BitReader::new(b"abc");
        assert!(reader.read_string().is_err());
        assert_eq!(reader.read_bits(8).unwrap(), b'a' as u32);
    }

    #[test]
    fn parses_bounded_game_context_prefix() {
        let mut bytes = 7f32.to_le_bytes().to_vec();
        bytes.extend_from_slice(&(-2i16).to_le_bytes());
        bytes.extend_from_slice(&[16, 0x84]);
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(b"Level\0<default>\0enter.slv\0\0");
        let context = parse_game_context_prefix(&mut BitReader::new(&bytes)).unwrap();
        assert_eq!((context.version, context.reset_mode, context.max_clients, context.game_type, context.game_mode), (7.0, -2, 16, 0x84, 1));
        assert_eq!(context.models, vec![b"<default>".as_slice(), b"enter.slv".as_slice()]);
        assert!(parse_game_context_prefix(&mut BitReader::new(&bytes[..bytes.len() - 1])).is_err());
    }

    #[test]
    fn parses_complete_context_and_rejects_bad_counts() {
        let mut bytes = 7f32.to_le_bytes().to_vec();
        bytes.extend_from_slice(&[0; 8]);
        bytes.extend_from_slice(b"level\0map.slv\0\0sound.wav\0\0");
        let count_offset = bytes.len();
        bytes.extend_from_slice(&1i32.to_le_bytes());
        bytes.extend_from_slice(b"effect\0");
        bytes.extend_from_slice(&42u32.to_le_bytes());
        let variable_count_offset = bytes.len();
        bytes.extend_from_slice(&1i16.to_le_bytes());
        bytes.extend_from_slice(b"key\0value\0sky\0");
        for value in [1.0f32, 2.0, 3.0, 4.0] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let mut followed = bytes.clone();
        followed.push(0x1b);
        let mut reader = BitReader::new(&followed);
        let context = parse_game_context(&mut reader).unwrap();
        assert_eq!(context.sounds, vec![b"sound.wav".as_slice()]);
        assert_eq!(context.effects, vec![(b"effect".as_slice(), 42)]);
        assert_eq!(context.variables, vec![(b"key".as_slice(), b"value".as_slice())]);
        assert_eq!(context.fog_mode, b"sky");
        assert_eq!(context.fog_color, [1.0, 2.0, 3.0]);
        assert_eq!(context.fog_density_or_distance, 4.0);
        assert_eq!(reader.read_bits(8).unwrap(), 0x1b);
        assert!(parse_game_context(&mut BitReader::new(&bytes[..bytes.len()-1])).is_err());
        bytes[variable_count_offset..variable_count_offset + 2].copy_from_slice(&(-1i16).to_le_bytes());
        assert_eq!(parse_game_context(&mut BitReader::new(&bytes)).unwrap_err().kind(), io::ErrorKind::InvalidData);
        bytes[count_offset..count_offset + 4].copy_from_slice(&i32::MAX.to_le_bytes());
        assert_eq!(parse_game_context(&mut BitReader::new(&bytes)).unwrap_err().kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn assembles_fragments_without_losing_state_on_error() {
        let mut assembler = FragmentAssembler::default();
        assert_eq!(assembler.push(false, b"abc").unwrap(), None);
        assert!(assembler.push(false, &[0; MAX_ASSEMBLED]).is_err());
        assert_eq!(assembler.push(true, b"de").unwrap(), Some(b"abcde".to_vec()));
        assert_eq!(assembler.push(true, b"x").unwrap(), Some(b"x".to_vec()));
    }

    #[test]
    fn dispatches_final_fragment_after_packet_commands() {
        let mut decoder = ServerMessageDecoder::default();
        let mut output = Vec::new();
        decoder.decode(b"\x18\x03\x00\x05a\0", |event| {
            if let ServerEvent::Command(text) = event { output.push(text.to_vec()); }
        }).unwrap();
        decoder.decode(b"\x19\x03\x00\x05b\0\x05c\0", |event| {
            if let ServerEvent::Command(text) = event { output.push(text.to_vec()); }
        }).unwrap();
        assert_eq!(output, vec![b"c".to_vec(), b"a".to_vec(), b"b".to_vec()]);
    }

    #[test]
    fn dispatcher_rejects_bad_fragments_and_unknown_commands() {
        assert_eq!(ServerMessageDecoder::default().decode(b"\x18\xff\xff", |_| {}).unwrap_err().kind(), io::ErrorKind::InvalidData);
        assert_eq!(ServerMessageDecoder::default().decode(b"\x18\x03\x00a", |_| {}).unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
        assert_eq!(ServerMessageDecoder::default().decode(b"\xff", |_| {}).unwrap_err().kind(), io::ErrorKind::Unsupported);
    }

    #[test]
    fn decodes_center_prints_and_help_without_losing_next_command() {
        let mut events = Vec::new();
        ServerMessageDecoder::default().decode(b"\x14one\0\x15\0\0\x20\x40two\0\x17\x12\x01", |event| {
            match event {
                ServerEvent::CenterPrint { text, duration } => events.push((text.to_vec(), duration)),
                ServerEvent::Help => events.push((b"help".to_vec(), None)),
                ServerEvent::Pause(1) => events.push((b"pause".to_vec(), None)),
                _ => panic!("unexpected event"),
            }
        }).unwrap();
        assert_eq!(events, vec![(b"one".to_vec(), None), (b"two".to_vec(), Some(2.5)),
            (b"help".to_vec(), None), (b"pause".to_vec(), None)]);
        for bad in [b"\x14abc".as_slice(), b"\x15\0\0", b"\x15\0\0\x20\x40abc"] {
            assert!(ServerMessageDecoder::default().decode(bad, |_| {}).is_err());
        }
    }

    #[test]
    fn dispatcher_reads_named_sound_volume_and_text() {
        let mut events = Vec::new();
        ServerMessageDecoder::default().decode(b"\x0d\x20tone\0\x7f\x04\x02\x03hi\0", |event| {
            match event {
                ServerEvent::NamedSound { flags, name, volume } => events.push((flags, volume, name.to_vec())),
                ServerEvent::Text { channel, level, text } => events.push((channel, level, text.to_vec())),
                _ => panic!("unexpected event"),
            }
        }).unwrap();
        assert_eq!(events, vec![(0x20, 127, b"tone".to_vec()), (2, 3, b"hi".to_vec())]);
    }

    #[test]
    fn dispatcher_reads_positional_sound_and_control_fields() {
        let payload = [
            0x0b, 0xef, 0xfe, 0xff, 5, 0,
            0xff, 0xff, 128, 2, 0, 0, 3, 0, 64,
            4, 0, 0, 5, 0, 0, 6, 0, 0,
            64, 0, 128, 0, 0xc0, 0xff,
            7, 8, 9,
            0x0c, 0xc0, 0xfd, 0xff, 11,
        ];
        let mut count = 0;
        ServerMessageDecoder::default().decode(&payload, |event| {
            match event {
                ServerEvent::PositionalSound(sound) => {
                    assert_eq!(sound.sound_index, -2);
                    assert_eq!(sound.object, Some(5));
                    assert_eq!(sound.vector_a, Some([-0.5, 2.0, 3.25]));
                    assert_eq!(sound.vector_b, Some([4.0, 5.0, 6.0]));
                    assert_eq!(sound.vector_c, Some([1.0, 2.0, -1.0]));
                    assert_eq!((sound.parameter_08, sound.parameter_20, sound.parameter_40), (Some(7), Some(8), Some(9)));
                }
                ServerEvent::SoundControl { flags, object, parameter } => {
                    assert_eq!((flags, object, parameter), (0xc0, Some(-3), Some(11)));
                }
                _ => panic!("unexpected event"),
            }
            count += 1;
        }).unwrap();
        assert_eq!(count, 2);
    }

    #[test]
    fn dispatcher_preserves_unaligned_baseline_commands() {
        let mut bytes = vec![0u8; 5];
        let mut bit = 0;
        for (value, width) in [(0x11u32, 8), (17, 10), (1, 1), (0x1b, 8)] {
            for i in 0..width {
                bytes[bit / 8] |= (((value >> i) & 1) as u8) << (bit % 8);
                bit += 1;
            }
        }
        let mut count = 0;
        ServerMessageDecoder::default().decode(&bytes, |event| {
            assert_eq!(event, ServerEvent::Baseline(object_state::ObjectDelta::Removed { number: 17 }));
            count += 1;
        }).unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn dispatcher_reaches_supplied_demo_context_when_available() {
        let Ok(file) = std::fs::File::open("demos/enter-sp-2bots.sdm") else { return };
        let mut reader = DemoReader::new(std::io::BufReader::new(file)).unwrap();
        let mut decoder = ServerMessageDecoder::default();
        let mut found = false;
        while !found {
            let record = reader.next_record().unwrap().expect("missing game context");
            let DemoRecord::Message(message) = record else { continue };
            if message.len() <= 10 { continue }
            let result = decoder.decode(&message[10..], |event| {
                if let ServerEvent::Context(context) = event {
                    assert_eq!(context.prefix.models[1], b"enter.slv");
                    found = true;
                }
            });
            result.unwrap();
        }
    }

    #[test]
    fn dispatcher_reaches_supplied_demo_baseline_when_available() {
        let Ok(file) = std::fs::File::open("demos/enter-sp-2bots.sdm") else { return };
        let mut reader = DemoReader::new(std::io::BufReader::new(file)).unwrap();
        let mut decoder = ServerMessageDecoder::default();
        let mut found = false;
        let mut baselines = Vec::new();
        while !found {
            let record = reader.next_record().unwrap().expect("missing object baseline");
            let DemoRecord::Message(message) = record else { continue };
            if message.len() <= 10 { continue }
            let result = decoder.decode(&message[10..], |event| {
                if let ServerEvent::Baseline(object_state::ObjectDelta::State(value)) = event {
                    found = true;
                    baselines.push(value.number);
                }
            });
            result.unwrap();
        }
        assert!(baselines.contains(&17));
    }

    #[test]
    fn dispatcher_reaches_supplied_demo_snapshots_when_available() {
        let Ok(file) = std::fs::File::open("demos/enter-sp-2bots.sdm") else { return };
        let mut reader = DemoReader::new(std::io::BufReader::new(file)).unwrap();
        let mut decoder = ServerMessageDecoder::default();
        let mut sequences = Vec::new();
        while sequences.len() < 100 {
            let record = reader.next_record().unwrap().expect("missing snapshots");
            let DemoRecord::Message(message) = record else { continue };
            if message.len() <= 10 { continue }
            decoder.decode(&message[10..], |event| {
                if let ServerEvent::Snapshot(state) = event { sequences.push(state.sequence); }
            }).unwrap();
        }
        assert_eq!(&sequences[..4], &[0, 0, 1, 2]);
    }

    #[test]
    fn scan_supplied_demo_protocol() {
        let Ok(file) = std::fs::File::open("demos/enter-sp-2bots.sdm") else { return };
        let mut session = DemoSession::new(std::io::BufReader::new(file)).unwrap();
        let mut polls = 0;
        let mut snapshots = 0;
        loop {
            let result = session.poll(|event| {
                if matches!(event, ServerEvent::Snapshot(_)) { snapshots += 1; }
            }).unwrap();
            if result == DemoPoll::Finished { break; }
            polls += 1;
        }
        assert_eq!(polls, 27569);
        assert_eq!(snapshots, 27533);
    }

    #[test]
    fn player_paces_supplied_snapshots_when_available() {
        let Ok(file) = std::fs::File::open("demos/enter-sp-2bots.sdm") else { return };
        let mut player = DemoPlayer::new(std::io::BufReader::new(file)).unwrap();
        let (first, done) = player.advance(0.0).unwrap();
        assert!(!done);
        assert!(first.iter().any(|e| matches!(e, PlaybackEvent::Map(name) if name.eq_ignore_ascii_case("enter.slv"))));
        assert_eq!(player.effect_name(8), Some(b"BurnYN03".as_slice()));
        assert_eq!(player.effect_name(0), None);
        let times: Vec<_> = first.iter().filter_map(|e| match e {
            PlaybackEvent::Snapshot(s) => Some(s.server_time),
            _ => None,
        }).collect();
        assert!(!times.is_empty());
        let (later, _) = player.advance(1.0).unwrap();
        let later_times: Vec<_> = later.iter().filter_map(|e| match e {
            PlaybackEvent::Snapshot(s) => Some(s.server_time),
            _ => None,
        }).collect();
        assert!(!later_times.is_empty());
        assert!(later_times.iter().all(|time| *time <= times[0] + 1.001));
    }

    #[test]
    fn timedemo_reaches_supplied_final_pose_when_available() {
        let Ok(file) = std::fs::File::open("demos/enter-sp-2bots.sdm") else { return };
        let mut player = DemoPlayer::new(std::io::BufReader::new(file)).unwrap();
        let mut snapshots = 0;
        let mut current: Option<snapshot::Snapshot> = None;
        let mut shots = [0; 4];
        let mut previous_token = 0;
        // First presentation 1.0666672, last snapshot 398.56296.
        for frame in 0..=7950 {
            let (events, done) = player.advance_timedemo(frame).unwrap();
            for event in events {
                if let PlaybackEvent::Snapshot(s) = event {
                    snapshots += 1;
                    let token = s.player.external_event();
                    if token != previous_token && token & 255 == 72 {
                        shots[s.player.active_weapon() as usize] += 1;
                    }
                    previous_token = token;
                    current = Some(s);
                }
            }
            let (eye, angles) = player.frame(current.as_ref().unwrap()).camera();
            if matches!(frame, 660 | 720 | 740) {
                let p = &current.as_ref().unwrap().player;
                assert_eq!(p.owned_weapons_mask(), 0b1011);
                assert_eq!(p.weapon_ammo(p.active_weapon() as usize), match frame {
                    660 => 128, 720 => 110, _ => 103,
                });
            }
            if frame == 0 {
                assert_eq!(player.clock(), Some(f64::from(1.0666672_f32)));
                assert_eq!(current.as_ref().unwrap().server_time, 1.0500017);
            }
            if frame == 30 {
                assert_eq!(player.clock(), Some(f64::from(2.5666673_f32)));
                assert_eq!(current.as_ref().unwrap().server_time, 2.5518672);
            }
            if frame == 660 {
                let ps = &current.as_ref().unwrap().player;
                assert_eq!(player.model_name(ps.model_index()), Some("players/lr300.smd"));
                assert_eq!((player.hud.game_type, player.hud.frag_limit, ps.hud_team()), (4, 10, 1));
                assert_eq!(player.clock(), Some(f64::from(34.06667_f32)));
                assert_eq!(current.as_ref().unwrap().server_time, 34.057983);
            }
            if frame == 3000 {
                let ps = &current.as_ref().unwrap().player;
                assert_eq!((player.hud.blue, player.hud.red, ps.hud_frags()), (6, 0, 6));
            }
            if frame == 740 {
                assert_ne!(current.as_ref().unwrap().player.client_entity_index(), 462);
                assert_eq!(player.model_name(50), Some("players/baster.smd"));
                let pose = player.actor_death(462, 38.0).unwrap();
                assert_eq!(pose.variant, 2);
                assert_eq!(pose.elapsed, Some(38.0 - 37.52465));
            }
            if frame == 780 {
                assert!(player.actor_death(462, 40.0).is_none());
                assert_eq!(player.actor_death(457, 40.0), Some(death::DeathPose { variant: 2, elapsed: None }));
            }
            assert!(eye.into_iter().chain(angles).all(f32::is_finite));
            assert_eq!(done, frame == 7950);
        }
        assert_eq!(snapshots, 27533);
        assert_eq!(current.unwrap().server_time, 398.56296);
        assert_eq!(shots, [245, 114, 11, 2]);
    }

    #[test]
    fn diag_frames_450_476() {
        let path = std::path::Path::new("demos/enter-sp-2bots.sdm");
        if !path.is_file() { return; }
        let mut player = DemoPlayer::new(std::io::BufReader::new(std::fs::File::open(path).unwrap())).unwrap();
        let mut current: Option<snapshot::Snapshot> = None;
        for frame in 0..=476 {
            let (events, _) = player.advance_timedemo(frame).unwrap();
            let mut fired = Vec::new();
            for event in events {
                if let PlaybackEvent::Snapshot(s) = event {
                    if let Some(old) = &current {
                        if s.player.external_event() != old.player.external_event() && s.player.external_event() & 255 == 72 {
                            fired.push(format!("LOCAL w={} ev={} t={:.4}", s.player.active_weapon(), s.player.external_event(), s.server_time));
                        }
                    }
                    current = Some(s);
                }
            }
            if frame >= 455 && frame <= 475 {
                let s = current.as_ref().unwrap();
                let now = player.presentation_time(s);
                let shot = player.local_shot();
                let (v, cyc) = player.frame(s).camera_motion();
                let horiz = v[0].hypot(v[1]);
                let f_nonzero: Vec<_> = (0..52).filter(|&i| s.player.fields[i] != 0 && !matches!(i, 6..=11 | 24..=26 | 32..=34)).map(|i| (i, s.player.fields[i])).collect();
                eprintln!("f={frame} w={} ammo={} ev={} v={horiz:.1} cyc={cyc:.2} shot={:?} age={:.4} ve={:?} f={f_nonzero:?}",
                    s.player.active_weapon(), s.player.weapon_ammo(1), s.player.external_event(), shot.map(|x| x.time), shot.map_or(-1.0, |x| x.age(now)), shot.and_then(|x| x.view_elapsed(now)));
            }
        }
    }

    #[test]
    fn player_holds_future_snapshots_until_their_recorded_time() {
        let session = DemoSession::new(&[0xff, 0xff, 0xff, 0xff][..]).unwrap();
        let snapshot = |time| snapshot::Snapshot {
            sequence: 1, server_time: time, delta_base: None, flags: 0,
            player: Default::default(), objects: Default::default(), areas: vec![],
        };
        let mut first = snapshot(10.0);
        first.player.fields[25] = 350.0f32.to_bits();
        let mut obj = object_state::ObjectState { number: 7, fields: [0; 54] };
        obj.fields[0] = 2;
        obj.fields[15] = 10.0f32.to_bits();
        first.objects.insert(7, obj.clone());
        let mut second = snapshot(10.5);
        second.player.fields[6] = 40.0f32.to_bits();
        second.player.fields[25] = 10.0f32.to_bits();
        second.player.fields[27] = 20;
        second.player.fields[22] = 328;
        obj.fields[48] = 584;
        obj.fields[5] = 30.0f32.to_bits();
        obj.fields[15] = 350.0f32.to_bits();
        second.objects.insert(7, obj);
        let mut player = DemoPlayer {
            hud: Default::default(),
            session, queued: [
                PlaybackEvent::Snapshot(first),
                PlaybackEvent::Snapshot(second),
                PlaybackEvent::Sound { name: "test.wav".into(), volume: 255 },
            ].into(),
            finished: true, clock: None, first_time: None, timedemo_base: None, fire: Default::default(),
            deaths: Default::default(),
            sounds: Default::default(), models: Default::default(), effects: Vec::new(),
        };
        let (events, done) = player.advance(0.0).unwrap();
        assert_eq!(events.len(), 1);
        assert!(!done);
        assert!(player.advance(0.25).unwrap().0.is_empty());
        let PlaybackEvent::Snapshot(current) = &events[0] else { panic!() };
        let frame = player.frame(current);
        assert_eq!(player.scene_time(current), 0.25);
        assert_eq!(player.material_time(current, None), 1.30);
        assert_eq!(player.material_time(current, Some(1)), 1.10);
        assert_eq!(player.material_time(current, Some(51)), 3.60);
        assert!(player.local_shot().is_none() && player.actor_shot(7).is_none());
        assert_eq!(frame.camera(), ([20.0, 0.0, 0.0], [0.0, 360.0, 0.0]));
        assert_eq!(frame.entity_pose(&current.objects[&7]), ([15.0, 0.0, 0.0], 0.0));

        let mut discontinuity = current.clone();
        discontinuity.player.fields[1] = 3;
        assert_eq!(player.frame(&discontinuity).camera(), frame.camera());
        discontinuity.flags ^= 4;
        assert_eq!(player.frame(&discontinuity).camera(), ([0.0; 3], [0.0, 350.0, 0.0]));
        discontinuity.flags ^= 4;
        discontinuity.player.fields[1] = 0;
        discontinuity.player.fields[6] = 296.0f32.to_bits();
        discontinuity.objects.get_mut(&7).unwrap().fields[40] = 2;
        let frame = player.frame(&discontinuity);
        assert_eq!(frame.camera().0, [168.0, 0.0, 0.0]);
        assert_eq!(frame.entity_pose(&discontinuity.objects[&7]), ([0.0; 3], 10.0));
        let (events, done) = player.advance(0.25).unwrap();
        assert_eq!(events.len(), 2);
        let PlaybackEvent::Snapshot(last) = &events[0] else { panic!() };
        assert_eq!(player.scene_time(last), 0.5);
        assert_eq!(player.local_shot().unwrap().time, 10.5);
        assert_eq!(player.actor_shot(7).unwrap().time, 10.5);
        player.advance(3.0).unwrap();
        assert_eq!(player.scene_time(last), 0.5);
        assert!(matches!(&events[1], PlaybackEvent::Sound { name, .. } if name == "test.wav"));
        assert!(done);
    }

    #[test]
    fn demo_death_survives_event_expiry_until_respawn() {
        let mut player = DemoPlayer::new(&[0xff; 4][..]).unwrap();
        let mut actor = object_state::ObjectState { number: 7, fields: [0; 54] };
        actor.fields[0] = 2;
        actor.fields[48] = 72;
        let mut snap = snapshot::Snapshot {
            sequence: 1, server_time: 1.0, delta_base: None, flags: 0,
            player: Default::default(), objects: [(7, actor)].into(), areas: vec![],
        };
        snap.player.fields[22] = 72;
        player.queued.push_back(PlaybackEvent::Snapshot(snap.clone()));
        for (time, event) in [(1.125, 323), (1.25, 323), (1.5, 544), (2.0, 320)] {
            snap.server_time = time;
            snap.player.fields[1] = if time < 2.0 { 3 } else { 0 };
            let obj = snap.objects.get_mut(&7).unwrap();
            obj.fields[28] = if time < 2.0 { 0x20000 } else { 0 };
            obj.fields[48] = event;
            obj.fields[49] = if event == 323 { 2 } else { 22 };
            obj.fields[51] = u32::from(time == 2.0);
            player.queued.push_back(PlaybackEvent::Snapshot(snap.clone()));
        }
        player.finished = true;
        player.advance(0.0).unwrap();
        assert!(player.local_shot().is_some() && player.actor_shot(7).is_some());
        assert!(player.actor_death(7, 1.0).is_none());
        player.advance(0.5).unwrap();
        assert_eq!(player.actor_death(7, 1.5), Some(death::DeathPose { variant: 2, elapsed: Some(0.375) }));
        assert!(player.local_shot().is_none() && player.actor_shot(7).is_none());
        player.advance(0.5).unwrap();
        assert!(player.actor_death(7, 2.0).is_none());
        assert!(player.local_shot().is_none());
    }

    #[test]
    fn sound_catalog_handles_context_and_incremental_registration() {
        let mut sounds = DemoSoundCatalog::default();
        sounds.add(b"late.wav");
        sounds.context(&[b"dummy.wav", b"first.wav"]);
        assert_eq!(sounds.get(0), None);
        assert_eq!(sounds.get(1), Some("first.wav"));
        assert_eq!(sounds.get(2), Some("late.wav"));
        sounds.add(b"later.wav");
        assert_eq!(sounds.get(3), Some("later.wav"));
        assert_eq!(sounds.get(-1), None);
        assert_eq!(sounds.get(42), None);
    }

    #[test]
    fn supplied_demo_emits_sound_events_when_available() {
        let Ok(file) = std::fs::File::open("demos/enter-sp-2bots.sdm") else { return };
        let mut player = DemoPlayer::new(std::io::BufReader::new(file)).unwrap();
        let mut count = 0;
        for _ in 0..300 {
            let (events, done) = player.advance(1.0).unwrap();
            for event in events {
                if let PlaybackEvent::Sound { name, .. } = event {
                    if count < 10 { eprintln!("demo sound: {name}"); }
                    count += 1;
                }
            }
            if done { break; }
        }
        assert!(count > 0, "demo should produce sound events");
    }

    #[test]
    fn session_preserves_poll_boundaries_and_stops_on_bad_input() {
        let mut bytes = vec![0xff; 4];
        bytes.extend_from_slice(&11u32.to_le_bytes());
        bytes.extend_from_slice(&[0; 10]);
        bytes.push(1);
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.push(2);
        let mut session = DemoSession::new(&bytes[..]).unwrap();
        assert_eq!(session.poll(|_| panic!("unexpected event")).unwrap(), DemoPoll::FrameBoundary);
        let mut stopped = false;
        assert_eq!(session.poll(|event| stopped = matches!(event, ServerEvent::Disconnect)).unwrap(), DemoPoll::Finished);
        assert!(stopped);
        assert_eq!(session.poll(|_| panic!("already finished")).unwrap(), DemoPoll::Finished);
        let mut invalid = DemoSession::new(&[0,0,0,0,2,0,0,0,1,2][..]).unwrap();
        assert!(invalid.poll(|_| {}).is_err());
        assert_eq!(invalid.poll(|_| {}).unwrap(), DemoPoll::Finished);
    }

    #[test]
    fn supplied_demo_initial_fragment_sequence_when_available() {
        let Ok(file) = std::fs::File::open("demos/enter-sp-2bots.sdm") else { return };
        let mut reader = DemoReader::new(std::io::BufReader::new(file)).unwrap();
        let mut assembler = FragmentAssembler::default();
        let mut first = true;
        let assembled = loop {
            let record = reader.next_record().unwrap().expect("missing final fragment");
            let DemoRecord::Message(message) = record else { continue };
            if message.len() <= 10 { continue }
            let payload = &message[10..];
            // The first packet has the observed named-sound command before
            // its fragment; later fragments begin at the message payload.
            let fragment = if first {
                first = false;
                let mut sound = BitReader::new(payload);
                assert_eq!(sound.read_bits(8).unwrap(), 0x0d);
                assert_eq!(sound.read_bits(8).unwrap(), 0x10);
                assert_eq!(sound.read_string().unwrap(), b"Music/MyMus.wav");
                &payload[18..]
            } else {
                payload
            };
            if !matches!(fragment.first(), Some(0x18 | 0x19)) { continue }
            let size = u16::from_le_bytes([fragment[1], fragment[2]]) as usize;
            if let Some(result) = assembler.push(fragment[0] == 0x19, &fragment[3..3 + size]).unwrap() {
                break result;
            }
        };
        assert!(assembled.starts_with(b"\x04\x00\x05\nVersion 7.00 Server\n\0\x06"));
        let mut message = BitReader::new(&assembled);
        assert_eq!(message.read_bits(8).unwrap(), 4);
        assert_eq!(message.read_bits(8).unwrap(), 0);
        assert_eq!(message.read_bits(8).unwrap(), 5);
        assert_eq!(message.read_string().unwrap(), b"\nVersion 7.00 Server\n");
        assert_eq!(message.read_bits(8).unwrap(), 6);
        let context = parse_game_context(&mut message).unwrap();
        assert_eq!(context.prefix.version, 7.0);
        assert_eq!(context.prefix.game_type, 0x84);
        assert_eq!(context.prefix.models[1], b"enter.slv");
        assert!(!context.sounds.is_empty());
    }

    #[test]
    fn demo_recorder_roundtrips_through_demo_player() {
        let dir = std::env::temp_dir().join(format!("shine_demo_rec_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("test.sdm");
        {
            let mut rec = DemoRecorder::create(&path, "enter").unwrap();
            rec.record_snapshot(0.1, [10.0, 20.0, 30.0], [5.0, 90.0, 0.0], 50).unwrap();
            rec.record_snapshot(0.2, [15.0, 25.0, 30.0], [5.0, 95.0, 0.0], 50).unwrap();
            rec.finish().unwrap();
        }
        let file = std::fs::File::open(&path).unwrap();
        let mut player = DemoPlayer::new(std::io::BufReader::new(file)).unwrap();
        let (events, finished) = player.advance(0.15).unwrap();
        assert!(!finished);
        assert!(events.iter().any(|e| matches!(e, PlaybackEvent::Map(m) if m == "enter.slv")));
        assert!(events.iter().any(|e| matches!(e, PlaybackEvent::Snapshot(s) if s.player.pose().origin == [10.0, 20.0, 30.0])));
        let mut timed = DemoPlayer::new(std::fs::File::open(&path).unwrap()).unwrap();
        let (start, done) = timed.advance_timedemo(0).unwrap();
        assert!(!done);
        let current = start.iter().find_map(|e| match e {
            PlaybackEvent::Snapshot(s) => Some(s),
            _ => None,
        }).unwrap();
        assert_eq!(timed.frame(current).camera().0[0], 12.5);
        let (end, done) = timed.advance_timedemo(1).unwrap();
        assert!(done);
        assert!(matches!(end.as_slice(), [PlaybackEvent::Snapshot(s)] if s.server_time == 0.2));
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir(&dir);
    }
