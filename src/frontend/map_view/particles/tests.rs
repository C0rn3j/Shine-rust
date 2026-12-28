    use super::*;
    use crate::engine::runtime::MsvcrtRandom;
    use crate::renderer::formats::effector::tokenize_effector_script;
    use crate::renderer::formats::resource::{ShaderWave, ShaderWaveKind};

    #[test]
    fn zero_roll_keeps_extended_precision_until_lifetime_truncation() {
        assert_eq!(MsvcrtRandom::seeded(20057).next_value(), 0);
        assert_eq!(signed_count(&mut MsvcrtRandom::seeded(20057), 5), -4);
    }

    #[test]
    fn effectlab_lines_hit_the_pedestal_and_emit_three_points_each() {
        let script = include_str!("../../../../effectlab/LabSprays.ses");
        let mut effects = script.split(".Effector").skip(1);
        let parse = |body: &str| {
            let body = body.split_once('(').unwrap().1.rsplit_once(')').unwrap().0;
            let tokens = tokenize_effector_script(body.as_bytes()).unwrap();
            parse_particle_spray_config(&tokens).unwrap()
        };
        let mut cfg = parse(effects.next().unwrap());
        assert_eq!(cfg.mode, ParticleSprayMode::Lines);
        assert_eq!((cfg.var_yaw, cfg.var_pitch, cfg.var_speed), (360., 40., 0.01));
        // Isolate plane clipping with a pair of straight, constant-speed lines.
        cfg.var_pitch = 0.;
        cfg.var_speed = 0.;
        cfg.var_life = 0;
        cfg.force = [0.; 3];
        assert_eq!(cfg.collide_plane.as_ref().unwrap().sparks.mode, ParticleSprayMode::Points);
        let mut spray = ParticleSprayInstance::new([0., 0., 120.], 270., cfg);
        let mut rng = MsvcrtRandom::seeded(1);
        for frame in 0..24 {
            spray.step_with_time(0.05, frame as f32 * 0.05, &mut rng);
            let sparks: Vec<_> = spray.particles.iter().filter(|p| p.is_spark).collect();
            if !sparks.is_empty() {
                assert_eq!(sparks.len(), 6);
                // The collision routine places sparks 0.1 below the previous
                // sample (z=60) on this four-unit step ending at z=56.
                assert!(sparks.iter().all(|p|
                    (p.position[2] + spray.emitter_origin[2] - 59.9).abs() < 0.001));
                assert_eq!(parse(effects.next().unwrap()).mode, ParticleSprayMode::Beam);
                return;
            }
        }
        panic!("no impacts in the first 24 frames");
    }

    #[test]
    fn client_sprays_interpolate_signed_billboard_sizes() {
        let tokens = tokenize_effector_script(br#"
          ClientEffect 'ParticleSpray' ( TotalParticles = 1 Emits = 1
            Particle ( Polygons Life = 4 StartSize = 1 EndSize = 1 ) )
          Layer '0' ( Map = Lens/31 )
        "#).unwrap();
        let mut cfg = parse_particle_spray_config(&tokens).unwrap();
        cfg.start_size = -3.;
        cfg.var_start_size = 0.;
        cfg.var_end_size = 0.;
        cfg.var_life = 0;
        for player_spawn in [false, true] {
            let mut spray = ParticleSprayInstance::new([0.; 3], 0., cfg.clone());
            spray.player_spawn = player_spawn;
            if player_spawn {
                spray.config.start_size = 1.;
                spray.config.end_size = -3.;
            } else {
                spray.client_effect = Some(b"SonicCloud".to_vec());
            }
            spray.spawn_one(&mut MsvcrtRandom::seeded(1));
            let p = &mut spray.particles[0];
            let sizes = if player_spawn { [0., -1., -2., -3.] } else { [-2., -1., 0., 1.] };
            for expected in sizes {
                p.advance([0.; 3]);
                assert_eq!(p.size, expected);
            }
        }
    }

    #[test]
    fn spray_culling_keeps_billboard_edges_and_old_trail_endpoints() {
        let tokens = tokenize_effector_script(br#"
          ClientEffect 'ParticleSpray' ( TotalParticles = 2 Emits = 2
            Particle ( PolySegs StackSize = 3 Life = 10 StartSize = 4 ) )
          Layer '0' ( Map = Lens/31 )
        "#).unwrap();
        let cfg = parse_particle_spray_config(&tokens).unwrap();
        let mut spray = ParticleSprayInstance::new([-20., 0., 0.], 0., cfg);
        let planes = |lo, hi| super::super::render::aabb_outside_frustum(&[[1., 0., 0., 0.]; 4], lo, hi);
        let mut rng = MsvcrtRandom::seeded(1);
        spray.step_with_time(0.05, 0.05, &mut rng);
        assert!(spray.outside_view(&planes));
        spray.particles[1].history[2][0] = 25.;
        assert!(!spray.outside_view(&planes));
        spray.config.mode = ParticleSprayMode::Lines;
        assert!(spray.outside_view(&planes));
        spray.particles[1].history[0][0] = 25.;
        assert!(!spray.outside_view(&planes));
        spray.config.mode = ParticleSprayMode::Polygons;
        assert!(spray.outside_view(&planes));
        spray.particles[1].position[0] = 19.;
        assert!(!spray.outside_view(&planes));
        spray.emitter_origin[0] = 10.;
        assert!(!spray.outside_view(&planes));
    }

    #[test]
    fn simple_spray_matches_general_update_through_expiry_and_refill() {
        let tokens = tokenize_effector_script(br#"
          ClientEffect 'ParticleSpray' ( TotalParticles = 50 Emits = 9 VarEmits = 7
            Particle ( Lines Pitch = -90 Speed = 4 Life = 8 VarLife = 5
                       StartSize = 2 EndSize = 1 Force (0 0 -2) ) )
          Layer '0' ( Map = $whiteimage )
        "#).unwrap();
        let cfg = parse_particle_spray_config(&tokens).unwrap();
        let mut simple = ParticleSprayInstance::new([0.; 3], 0., cfg);
        let mut general = simple.clone();
        general.config.stack_size = 2;
        let mut a = MsvcrtRandom::seeded(1);
        let mut b = MsvcrtRandom::seeded(1);
        for frame in 0..50 {
            simple.step_with_time(0.05, frame as f32 * 0.05, &mut a);
            general.step_with_time(0.05, frame as f32 * 0.05, &mut b);
            assert_eq!(a, b);
            assert_eq!(simple.particles.len(), general.particles.len());
            for (p, q) in simple.particles.iter().zip(&general.particles) {
                assert_eq!(p.position, q.position);
                assert_eq!(p.history[0], q.history[0]);
                assert_eq!(p.color, q.color);
                assert_eq!(p.size, q.size);
                assert_eq!(p.life_remaining, q.life_remaining);
            }
        }
    }

    #[test]
    fn spray_expiry_keeps_survivors_in_spawn_order() {
        let tokens = tokenize_effector_script(br#"
          ClientEffect 'ParticleSpray' ( TotalParticles = 4 Emits = 4
            Particle ( Lines Life = 10 Speed = 0 ) )
          Layer '0' ( Map = $whiteimage )
        "#).unwrap();
        let cfg = parse_particle_spray_config(&tokens).unwrap();
        let mut spray = ParticleSprayInstance::new([0.; 3], 0., cfg);
        let mut rng = MsvcrtRandom::seeded(1);
        spray.step_with_time(0.05, 0.05, &mut rng);
        for (i, p) in spray.particles.iter_mut().enumerate() {
            p.position[0] = i as f32 + 1.;
        }
        spray.particles[0].life_remaining = 0;
        spray.step_with_time(0.05, 0.1, &mut rng);
        let draw_order: Vec<_> = spray.particles.iter().rev().map(|p| p.history[0][0]).collect();
        assert_eq!(draw_order, [0., 4., 3., 2.]);
    }

    #[test]
    fn spray_capacity_counts_live_sparks_separately_and_preserves_rng() {
        let tokens = tokenize_effector_script(br#"
          ClientEffect 'ParticleSpray' (
            TotalParticles = 2 Emits = 5 VarEmits = 0 StartPos (0 0 1)
            Particle ( Lines Pitch = -90 Speed = 2 Life = 10 )
            Collide Plane ( PlaneAxis (0 0 1) PlaneOffs (0 0 0) NumSparks = 2
                            Sparks ( Points Life = 20 ) )
          )
          Layer '0' ( Map = $whiteimage )
        "#).unwrap();
        let cfg = parse_particle_spray_config(&tokens).unwrap();
        let mut spray = ParticleSprayInstance::new([0.0; 3], 0.0, cfg);
        let mut rng = MsvcrtRandom::seeded(1);
        for (frame, sparks) in [0, 4, 4, 4].into_iter().enumerate() {
            spray.step_with_time(0.05, frame as f32 * 0.05, &mut rng);
            assert_eq!(spray.particles.iter().filter(|p| p.is_spark).count(), sparks);
            assert_eq!(spray.particles.len(), 2 + sparks);
        }
        // One VarEmits draw per frame, 20 per primary and 17 per spark.
        // Rejected bursts must not advance the random stream.
        let mut expected = MsvcrtRandom::seeded(1);
        for _ in 0..4 + 4 * 20 + 4 * 17 {
            expected.next_value();
        }
        assert_eq!(rng, expected);
    }

    #[test]
    fn traced_spray_uses_fixed_layer_bytes_and_consumes_seed_once() {
        let tokens = tokenize_effector_script(br#"
          ClientEffect 'ParticleSpray' (
            TotalParticles = 4 Emits = 1 VarStartPos (256 256 0)
            Particle ( PolySegs Life = 30 StartSize = 2 EndSize = 2 )
          )
          Layer '0' ( Map = basic/particle04 RgbGen 'Fixed' (0 0.7 0.2 0.5) )
        "#).unwrap();
        let cfg = parse_particle_spray_config(&tokens).unwrap();
        assert_eq!(cfg.fixed_rgba, Some([0., 178./255., 51./255., 127./255.]));
        let mut spray = ParticleSprayInstance::new([0.; 3], 270., cfg);
        let mut fallback = MsvcrtRandom::seeded(1);
        spray.replay_seed = Some(42);
        spray.step_with_time(0.05, 0.05, &mut fallback);
        assert_eq!(fallback, MsvcrtRandom::seeded(1));
        assert!(spray.replay_seed.is_none());
        spray.step_with_time(0.05, 0.1, &mut fallback);
        assert_ne!(fallback, MsvcrtRandom::seeded(1));
    }

    #[test]
    fn polysegs_use_render_frames_and_oldest_stack_position() {
        let tokens = tokenize_effector_script(br#"
          ClientEffect 'ParticleSpray' (
            TotalParticles = 1 Emits = 1 VarStartPos (2 2 1)
            Particle ( PolySegs Speed = 2 Life = 12 VarLife = 3
                       StartSize = 10 EndSize = 10 StackSize = 2 SegmOffs = 0.125 SegmsMax = 20 )
          )
          Layer '0' ( Map = Lens/31 Blend 'ONE ONE' )
        "#).unwrap();
        let cfg = parse_particle_spray_config(&tokens).unwrap();
        let mut spray = ParticleSprayInstance::new([0.0; 3], 0.0, cfg);
        let mut rng = MsvcrtRandom::seeded(1);
        spray.step_with_time(0.05, 0.05, &mut rng);
        let p = &spray.particles[0];
        let start = p.position;
        // Draw 1 is VarEmits, 2..4 are Z/Y/X, 19 is lifetime.
        let scale = f32::from_bits(0x3880_0200);
        assert_eq!(start, [10117.0 * scale * 2.0, -10049.0 * scale * 2.0, 2084.0 * scale]);
        assert_eq!(p.life_remaining, 10);
        assert_eq!(rng.next_value(), 14604);
        spray.step_with_time(0.001, 0.051, &mut rng);
        spray.step_with_time(0.1, 0.151, &mut rng);
        let p = &spray.particles[0];
        assert_eq!(p.life_remaining, 8);
        let (origin, _, count) = p.segments(2, 0.125, 20);
        assert_eq!(origin, start);
        assert_eq!(count, 3);
        assert_eq!(p.segments(1, 0.125, 20).2, 2);
    }

    #[test]
    fn spawn_spray_is_seeded_and_expires() {
        let tokens = tokenize_effector_script(br#"
          ClientEffect 'ParticleSpray' (
            TotalParticles = 8 Emits = 8 Life = -1 VarStartPos (8 8 8)
            Particle ( Polygons Life = 18 VarLife = 0 StartColor (0 1 0 1) VarStartColor (0 0 0 0) EndColor (0 1 0.5 1) )
          )
          Layer '0' ( Map = Lens/a03 Blend 'ONE ONE' RgbGen = FromClient )
        "#).unwrap();
        let cfg = parse_particle_spray_config(&tokens).unwrap();
        let mut a = ParticleSprayInstance::new([0.0; 3], 0.0, cfg);
        let mut b = a.clone();
        let mut rng = MsvcrtRandom::seeded(7);
        a.step_with_time(0.05, 0.0, &mut rng);
        b.step_with_time(0.05, 0.0, &mut MsvcrtRandom::seeded(7));
        assert_eq!(a.particles.len(), 8);
        assert_ne!(a.particles[0].position, a.particles[1].position);
        assert_eq!(a.particles[0].position, b.particles[0].position);
        assert_eq!(a.particles[0].color[1], 1.0);
        for _ in 0..19 { a.step_with_time(0.05, 0.0, &mut rng); }
        assert!(a.finished());
    }

    #[test]
    fn parses_energy_cloud_yellow_whirl_move_stage() {
        let script = br#"
          Params ( Sort = Additive Nomipmaps Cull = TwoSided )
          ClientEffect 'ParticleSpray' (
            TotalParticles = 12
            Emits = 1
            VarEmits = 1
            StartPos (0 0 0)
            VarStartPos (30 30 30)
            Particle (
              Polygons
              Yaw = 0 VarYaw = 360 Pitch = 0 VarPitch = 360
              Speed = 0 VarSpeed = 0 Life = 500 VarLife = 200
              StartColor (1 1 1 1) EndColor (0.5 0.5 0.5 0)
              Force (0 0 0)
              StartSize = 3.5 VarStartSize = 3 EndSize = 3.5 VarEndSize = 3
              Move (
                Dir (0 0 0)
                varDir (1 1 1)
                Type 'Whirl' (
                  WaveForm (
                    Type = Sin Level = 0 Amp = 1000 Phase = 0 Freq = 0.1
                  )
                )
              )
            )
          )
          Layer '0' ( Map = Lens/flare5 Blend 'ONE ONE' RgbGen = FromClient )
        "#;
        let tokens = tokenize_effector_script(script).unwrap();
        let cfg = parse_particle_spray_config(&tokens).expect("Energy_Cloud_Yellow config");
        assert_eq!(cfg.mode, ParticleSprayMode::Polygons);
        assert_eq!(cfg.movement_axis_base, [0.0, 0.0, 0.0]);
        assert_eq!(cfg.movement_axis_variation, [1.0, 1.0, 1.0]);
        assert_eq!(cfg.movement_stages.len(), 1);
        let stage = cfg.movement_stages[0];
        assert_eq!(stage.kind, ParticleMovementKind::Whirl);
        assert_eq!(stage.waveform.kind, ShaderWaveKind::Sin);
        assert_eq!(stage.waveform.base, 0.0);
        assert_eq!(stage.waveform.amp, 1000.0);
        assert_eq!(stage.waveform.phase, 0.0);
        assert_eq!(stage.waveform.freq, 0.1);

        let mut inst = ParticleSprayInstance::new([0.0, -3032.0, -372.0], 0.0, cfg);
        let mut rng = MsvcrtRandom::seeded(42);
        inst.spawn_one(&mut rng);
        assert_eq!(inst.particles.len(), 1);
        let origin_before = inst.particles[0].origin;
        inst.step_with_time(1.0 / 60.0, 0.0, &mut rng);
        let pos_t0 = inst.particles[0].position;
        inst.step_with_time(1.0 / 60.0, 0.25, &mut rng);
        let pos_t1 = inst.particles[0].position;
        assert_eq!(inst.particles[0].origin, origin_before);
        let delta = ((pos_t1[0] - pos_t0[0]).powi(2)
            + (pos_t1[1] - pos_t0[1]).powi(2)
            + (pos_t1[2] - pos_t0[2]).powi(2))
        .sqrt();
        assert!(delta > 1e-2, "Whirl particle should animate position over time, got delta={delta}");
        assert_ne!(pos_t0, origin_before, "random axes stretch even at zero phase");
    }

    #[test]
    fn whirl_preserves_scripted_axis_length_in_both_basis_transforms() {
        let p = rotate_vector_around_axis([0., 0., 2.], [1., 2., 3.], 0.);
        assert_eq!(p, [1., 8., 12.]);
    }

    #[test]
    fn rotate_vector_around_z_and_zero_axis() {
        let r = rotate_vector_around_axis([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], 90.0);
        assert!(r[0].abs() < 1e-5 && (r[1] - 1.0).abs() < 1e-5 && r[2].abs() < 1e-5);
        let z = rotate_vector_around_axis([0.0, 0.0, 0.0], [3.0, 4.0, 5.0], 90.0);
        assert_eq!(z, [3.0, 4.0, 5.0]);
    }

    #[test]
    fn wave_squeeze_stage_and_life_squeeze_match_og() {
        let wave_stage = ParticleMovementStage {
            kind: ParticleMovementKind::Wave,
            waveform: ShaderWave {
                kind: ShaderWaveKind::Square,
                base: 2.0,
                amp: 0.0,
                phase: 0.0,
                freq: 1.0,
            },
        };
        let mut pos = [1.0, 2.0, 3.0];
        apply_movement_stages(&mut pos, [0.0, 0.0, 1.0], 50, 100, &[wave_stage], 0.0, 0.0);
        assert_eq!(pos, [1.0, 2.0, 5.0]);

        let squeeze_stage = ParticleMovementStage {
            kind: ParticleMovementKind::Squeeze,
            waveform: ShaderWave {
                kind: ShaderWaveKind::SawTooth,
                base: 0.0,
                amp: 2.0,
                phase: 0.0,
                freq: 1.0,
            },
        };
        let mut pos2 = [4.0, 6.0, 10.0];
        apply_movement_stages(&mut pos2, [0.0, 0.0, 1.0], 25, 100, &[squeeze_stage], 0.0, 0.0);
        assert!((pos2[0] - 2.0).abs() < 1e-5);
        assert!((pos2[1] - 3.0).abs() < 1e-5);
        assert_eq!(pos2[2], 10.0, "OG Squeeze movement stage leaves z unchanged");

        let mut pos3 = [4.0, 6.0, 10.0];
        apply_movement_stages(&mut pos3, [0.0, 0.0, 1.0], 50, 100, &[], 0.5, 0.0);
        assert!((pos3[0] - 1.0).abs() < 1e-5);
        assert!((pos3[1] - 1.5).abs() < 1e-5);
        assert_eq!(pos3[2], 10.0, "OG stage Squeeze scales x/y only");
    }
