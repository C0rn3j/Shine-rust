    use super::*;

    const CURSOR: &str = ".Effector 'Cursor' ( Params ( Cull = TwoSided NoMipmaps Sort = Opaque ) \
        Layer '0' ( Map = Interface/STiface // comment\n Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA' \
        AlphaGen = FromClient RGBGen = FromClient NoDepthTest ) )";

    #[test]
    fn accepts_only_known_cursor() {
        assert_eq!(parse_cursor_script(CURSOR.as_bytes()).unwrap().texture, b"Interface/STiface");
        assert!(parse_cursor_script(CURSOR.replace("NoDepthTest", "DepthTest").as_bytes()).is_err());
        assert!(parse_cursor_script(format!("{CURSOR}\n{CURSOR}").as_bytes()).is_err());
        assert!(parse_cursor_script(CURSOR.replace("NoMipmaps", "NoMipmaps Unknown").as_bytes()).is_err());
    }

    #[test]
    fn missing_cursor_script_is_rejected() {
        let absent = std::path::Path::new("/nonexistent-shine-cursor-test/Textures");
        assert!(load_cursor_source(absent).is_err());
    }

    #[test]
    fn shipped_cursor_when_supplied() {
        let Ok(path) = std::env::var("SHINE_TEST_EFFECTOR_SCRIPT") else { return };
        let data = std::fs::read(path).unwrap();
        let material = parse_cursor_script(&data).unwrap();
        assert_eq!(material.texture, b"Interface/STiface");
        if let Ok(directory) = std::env::var("SHINE_TEST_TEXTURE_DIRECTORY") {
            // The supplied Linux installation uses lowercase archive filenames;
            // Windows resolves the mixed-case script name case-insensitively.
            let host_name = material.texture.to_ascii_lowercase();
            let texture = super::super::resource::load_named_texture_source(
                std::path::Path::new(&directory), &host_name, 32 * 1024 * 1024, 4 * 1024 * 1024,
            ).unwrap();
            assert!(texture.width > 0 && texture.height > 0);
        }
    }

    #[test]
    fn cursor_state_matches_script() {
        #[derive(Default)]
        struct Mock(Vec<(u32, u32, u32)>);
        impl CursorGl for Mock {
            fn blend(&mut self, value: bool) { self.0.push((0, value as u32, 0)); }
            fn blend_func(&mut self, src: u32, dst: u32) { self.0.push((1, src, dst)); }
            fn depth_test(&mut self, value: bool) { self.0.push((2, value as u32, 0)); }
            fn cull_face(&mut self, value: bool) { self.0.push((3, value as u32, 0)); }
        }
        let mut gl = Mock::default();
        apply_cursor_state(&mut gl);
        assert_eq!(gl.0, [(0, 1, 0), (1, 0x302, 0x303), (2, 0, 0), (3, 0, 0)]);
    }

    #[test]
    fn draws_cursor_and_rejects_bad_inputs_before_state_changes() {
        #[derive(Default)]
        struct Mock(Vec<String>);
        impl CursorGl for Mock {
            fn blend(&mut self, value: bool) { self.0.push(format!("blend {value}")); }
            fn blend_func(&mut self, s: u32, d: u32) { self.0.push(format!("blendfunc {s} {d}")); }
            fn depth_test(&mut self, value: bool) { self.0.push(format!("depth {value}")); }
            fn cull_face(&mut self, value: bool) { self.0.push(format!("cull {value}")); }
        }
        impl crate::rendogl_abi::quad::QuadGl for Mock {
            fn begin(&mut self, mode: u32) { self.0.push(format!("begin {mode}")); }
            fn tex_coord(&mut self, s: i32, t: i32) { self.0.push(format!("uv {s} {t}")); }
            fn vertex(&mut self, x: i32, y: i32) { self.0.push(format!("vertex {x} {y}")); }
            fn end(&mut self) { self.0.push("end".into()); }
        }
        impl CursorDrawGl for Mock {
            fn texture_2d(&mut self, value: bool) { self.0.push(format!("texture {value}")); }
            fn bind_texture_2d(&mut self, texture: u32) { self.0.push(format!("bind {texture}")); }
            fn color_rgba(&mut self, rgba: [u8; 4]) { self.0.push(format!("color {rgba:?}")); }
        }
        let mut gl = Mock::default();
        assert!(draw_cursor(&mut gl, 0, [0; 4], [1.0; 4]).is_err());
        assert!(draw_cursor(&mut gl, 5, [0; 4], [f32::NAN; 4]).is_err());
        assert!(gl.0.is_empty());
        draw_cursor(&mut gl, 5, [10, 20, 30, 40], [1.0, 0.5, 0.0, 1.0]).unwrap();
        assert_eq!(gl.0, [
            "blend true", "blendfunc 770 771", "depth false", "cull false",
            "texture true", "bind 5", "color [255, 127, 0, 255]", "begin 7",
            "uv 0 0", "vertex 10 20", "uv 1 0", "vertex 40 20",
            "uv 1 1", "vertex 40 60", "uv 0 1", "vertex 10 60", "end",
        ]);
    }

    #[test]
    fn parses_general_ui_effectors_and_whiteimage() {
        let script = b"
            .Effector 'White' (
                Params ( Cull = TwoSided NoMipmaps Sort = Opaque )
                Layer '0' ( Map = $whiteimage Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA'
                    RgbGen = FromClient AlphaGen = FromClient NoDepthTest )
            )
            .Effector 'Target' (
                Params ( Cull = TwoSided NoMipmaps Sort = Opaque )
                Layer '0' ( Map = Interface/Target Blend 'ONE ONE' AlphaGen = FromClient NoDepthTest )
            )
        ";
        let mut index = EffectorScriptIndex::default();
        index.add_script_bytes(script).unwrap();
        let white = parse_ui_effector_body(index.get("white").unwrap()).unwrap();
        assert_eq!(white.cull_mode, 2);
        assert!(white.no_mipmaps);
        assert_eq!(white.sort_order, 3);
        assert_eq!(white.texture_name, None);
        assert!(white.blend_enabled);
        assert_eq!((white.blend_src, white.blend_dst), (0x0302, 0x0303));
        assert!(white.no_depth_test);

        let target = parse_ui_effector_body(index.get("TARGET").unwrap()).unwrap();
        assert_eq!(target.texture_name.as_deref(), Some(&b"interface/target"[..]));
        assert_eq!((target.blend_src, target.blend_dst), (1, 1));
    }

    #[test]
    fn parses_numeric_sort_with_banner_offset() {
        let mut index = EffectorScriptIndex::default();
        index.add_script_bytes(b"
            .Effector 'S6' ( Params ( Sort = 6 ) Layer '0' ( Map = $whiteimage ) )
            .Effector 'S7' ( Params ( Sort = 7 ) Layer '0' ( Map = $whiteimage ) )
            .Effector 'S9' ( Params ( Sort = 9 ) Layer '0' ( Map = $whiteimage ) )
            .Effector 'S10' ( Params ( Sort = 10 ) Layer '0' ( Map = $whiteimage ) )
        ").unwrap();
        assert_eq!(parse_ui_effector_body(index.get("s6").unwrap()).unwrap().sort_order, 12);
        assert_eq!(parse_ui_effector_body(index.get("s7").unwrap()).unwrap().sort_order, 13);
        assert_eq!(parse_ui_effector_body(index.get("s9").unwrap()).unwrap().sort_order, 15);
        assert!(parse_ui_effector_body(index.get("s10").unwrap()).is_err());
    }

    #[test]
    fn parses_fixed_gen_with_equals_and_parens() {
        let script = b".Effector 'CTF_redflag' (
            Params ( Cull = TwoSided NoSpots )
            Layer '0' ( Map = $whiteimage RGBGen 'Fixed' (1 0 0) AlphaGen 'Fixed' = 1 )
            Layer '1' ( Map = env/chrome TexGen = SphereMapEnvironment
                Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA' AlphaGen 'Fixed' (0.2) )
        )";
        let mut index = EffectorScriptIndex::default();
        index.add_script_bytes(script).unwrap();
        let effector = parse_ui_effector_body(index.get("ctf_redflag").unwrap()).unwrap();
        assert_eq!(effector.cull_mode, 2);
        assert_eq!(effector.texture_name, None);
        assert_eq!(effector.fixed_rgb, Some([255, 0, 0]));
        assert_eq!(effector.fixed_alpha, Some(255));
        assert_eq!(effector.extra_layers.len(), 1);
        assert_eq!(effector.extra_layers[0].fixed_alpha, Some(51));
    }

    #[test]
    fn parses_sun_effector_with_flare_reference() {
        let script = b".Effector 'SunN02' (
            Params ( Sort = 7 )
            CurFlare = SunFlare02
            ClientEffect 'PolyBlend' ( Scale = -4 Orients (0) )
            Layer '0' ( Map = PLANETS/SUN02 Blend 'ONE ONE'
                RgbGen 'Fixed' (0.8 0.5 0.5 1) )
        )";
        let mut index = EffectorScriptIndex::default();
        index.add_script_bytes(script).unwrap();
        let effector = parse_ui_effector_body(index.get("sunn02").unwrap()).unwrap();
        assert_eq!(effector.cur_flare.as_deref(), Some("sunflare02"));
        assert_eq!(effector.texture_name.as_deref(), Some(&b"planets/sun02"[..]));
        assert_eq!(effector.client_effects.len(), 1);
        assert_eq!((effector.blend_src, effector.blend_dst), (1, 1));
    }

    #[test]
    fn ui_quad_queue_mutates_negative_src_and_respects_sort_flag() {
        let mut queue = UiQuadQueue::default();
        let mut src = [32, 16, -1, -1];
        queue.push_effect_quad(1, 0x200, 128, 64, [10, 20, 32, 16], &mut src, [1.0; 4], 0.0, 0.0).unwrap();
        assert_eq!(src, [32, 16, 128, 64]);
        let mut fallback_src = [0, 0, -1, -1];
        queue.push_effect_quad(2, 0x100, 0, 0, [0, 0, 64, 64], &mut fallback_src, [1.0; 4], 0.0, 0.0).unwrap();
        assert_eq!(fallback_src, [0, 0, 64, 64]);

        let ordered = queue.drain(0);
        assert_eq!(ordered.len(), 2);
        assert_eq!(ordered[0].effector_index, 1);
        assert_eq!(ordered[0].uv_rect, [0.25, 0.25, 1.25, 1.25]);
        assert_eq!(ordered[1].effector_index, 2);
        assert!(queue.is_empty());

        let mut src_a = [0, 0, 10, 10];
        let mut src_b = [0, 0, 10, 10];
        queue.push_effect_quad(1, 0x300, 100, 100, [0; 4], &mut src_a, [1.0; 4], 0.0, 0.0).unwrap();
        queue.push_effect_quad(2, 0x100, 100, 100, [0; 4], &mut src_b, [1.0; 4], 0.0, 0.0).unwrap();
        let sorted = queue.drain(1);
        assert_eq!(sorted[0].effector_index, 2);
        assert_eq!(sorted[1].effector_index, 1);
    }

    #[test]
    fn shipped_effectors_directory_when_supplied() {
        let Ok(path) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        let index = EffectorScriptIndex::scan_directory(std::path::Path::new(&path)).unwrap();
        let cursor = parse_ui_effector_body(index.get("Cursor").unwrap()).unwrap();
        assert_eq!(cursor.texture_name.as_deref(), Some(&b"interface/stiface"[..]));
        let white = parse_ui_effector_body(index.get("White").unwrap()).unwrap();
        assert_eq!(white.texture_name, None);
        let font = parse_ui_effector_body(index.get("Font_medium").unwrap()).unwrap();
        assert_eq!(font.texture_name.as_deref(), Some(&b"interface/font_menu"[..]));
        let console_bg = parse_ui_effector_body(index.get("ConsoleBackground").unwrap()).unwrap();
        assert_eq!(console_bg.texture_name.as_deref(), Some(&b"t99/sky50_dn"[..]));
    }

    #[test]
    fn ui_effector_retains_and_applies_clamp_tex_coords() {
        let script = b".Effector 'WakeMark' ( Params ( ) Layer '0' ( map = S/splash ClampTexCoords blend 'ONE ONE' ) Layer '1' ( map = S/splash ClampTexCoords blend 'ONE ONE' ) )";
        let mut index = EffectorScriptIndex::default();
        index.add_script_bytes(script).unwrap();
        let parsed = parse_ui_effector_body(index.get("WakeMark").unwrap()).unwrap();
        assert!(parsed.clamp_tex_coords);
        assert_eq!(parsed.extra_layers.len(), 1);
        assert!(parsed.extra_layers[0].clamp_tex_coords);

        #[derive(Default)]
        struct ClampRecorder {
            clamped_calls: Vec<bool>,
        }
        impl UiQuadGl for ClampRecorder {
            fn blend(&mut self, _: bool) {}
            fn blend_func(&mut self, _: u32, _: u32) {}
            fn depth_test(&mut self, _: bool) {}
            fn cull_face(&mut self, _: bool) {}
            fn texture_2d(&mut self, _: bool) {}
            fn bind_texture_2d(&mut self, _: u32) {}
            fn clamp_tex_coords(&mut self, clamped: bool) {
                self.clamped_calls.push(clamped);
            }
            fn color_rgba(&mut self, _: [u8; 4]) {}
            fn begin(&mut self, _: u32) {}
            fn tex_coord_f32(&mut self, _: f32, _: f32) {}
            fn vertex_i32(&mut self, _: i32, _: i32) {}
            fn end(&mut self) {}
        }

        let mut gl = ClampRecorder::default();
        let quad = QueuedUiQuad {
            effector_index: 0,
            render_sort_key: 0,
            dst_rect: [0, 0, 16, 16],
            uv_rect: [0.0, 0.0, 1.0, 1.0],
            rgba: [255, 255, 255, 255],
        };
        draw_ui_quad(&mut gl, (1, 16, 16), &[(2, 16, 16)], (16, 16), true, &parsed, &quad, 0.0).unwrap();
        assert_eq!(gl.clamped_calls, vec![true, true]);
    }
    #[test]
    fn parses_flashgun_client_effect_without_claiming_execution() {
        let script = b".Effector 'FlashGun' ( Params ( Sort = Additive Nomipmaps Cull = TwoSided ) ClientEffect 'PolyBlend' ( Scale = 5 Orients ( 0 ) ) Layer '0' ( Map = equ/Pistol_shot2 Blend 'ONE ONE' ) )";
        let mut index = EffectorScriptIndex::default();
        index.add_script_bytes(script).unwrap();
        let effect = parse_ui_effector_body(index.get("FlashGun").unwrap()).unwrap();
        assert_eq!(effect.client_effects.len(), 1);
        assert_eq!(effect.client_effects[0].name, "polyblend");
        assert_eq!(effect.texture_name.as_deref(), Some(&b"equ/pistol_shot2"[..]));
        assert_eq!((effect.blend_src, effect.blend_dst), (1, 1));
        assert!(parse_ui_effector_body(&["clienteffect".into(), "polyblend".into(), "(".into()]).is_err());
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../NMG/HTT/Data/Effectors/EQU.ses");
        if path.is_file() {
            let mut shipped = EffectorScriptIndex::default();
            shipped.add_script_bytes(&std::fs::read(path).unwrap()).unwrap();
            let actual = parse_ui_effector_body(shipped.get("FlashGun").unwrap()).unwrap();
            assert_eq!(actual.client_effects[0].name, "polyblend");
            assert_eq!((actual.blend_src, actual.blend_dst), (1, 1));
        }
    }

    #[test]
    fn parses_rocket_material_without_executing_it() {
        let mut index = EffectorScriptIndex::default();
        index.add_script_bytes(b".Effector 'Rocket' ( Params ( Sort = Opaque Cull = Back Nomipmaps Material = RocketFly ) Layer '0' ( Map = equ/rocketlauncher_rocket RgbGen = Identity ) )").unwrap();
        let effect = parse_ui_effector_body(index.get("Rocket").unwrap()).unwrap();
        assert_eq!(effect.material.as_deref(), Some("rocketfly"));
        assert_eq!(effect.texture_name.as_deref(), Some(&b"equ/rocketlauncher_rocket"[..]));
        assert!(parse_ui_effector_body(&["params".into(), "(".into(), "material".into(), "=".into(), ")".into()]).is_err());
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Effectors/EQU.ses");
        if path.is_file() {
            let mut shipped = EffectorScriptIndex::default();
            shipped.add_script_bytes(&std::fs::read(path).unwrap()).unwrap();
            assert_eq!(parse_ui_effector_body(shipped.get("Rocket").unwrap()).unwrap().material.as_deref(), Some("rocketfly"));
        }
    }
