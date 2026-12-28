use super::*;

#[test]
fn direct_wall_material_rejects_scripts_and_special_flags() {
    assert_eq!(direct_wall_texture_name(b"T00\\wall.tga", 0, false), Some(b"T00/wall".to_vec()));
    assert_eq!(direct_wall_texture_name(b"T00/wall", 4, false), None);
    assert_eq!(direct_wall_texture_name(b"T00/wall", 0, true), None);
    assert_eq!(direct_wall_texture_name(b"../wall", 0, false), None);
}

#[test]
fn fallback_wall_skips_special_maps_and_preserves_coarse_blends() {
    let tokens = |blend: &str| ["map", "=", "$reflection", "map", "=", "T07\\glass.tga", "blend", blend]
        .into_iter().map(str::to_string).collect::<Vec<_>>();
    assert_eq!(fallback_wall_script_texture(&tokens("SRC_ALPHA ONE_MINUS_SRC_ALPHA")),
        Some((b"T07/glass".to_vec(), FallbackWallBlend::Alpha(0.75))));
    assert_eq!(fallback_wall_script_texture(&tokens("ONE ONE")).unwrap().1, FallbackWallBlend::Additive);
    assert_eq!(fallback_wall_script_texture(&tokens("SRC_ALPHA ONE")).unwrap().1, FallbackWallBlend::AdditiveAlpha);
    assert_eq!(fallback_wall_script_texture(&["map".into(), "=".into(), "$reflection".into()]), None);
    assert_eq!(fallback_wall_script_texture(&["map".into(), "=".into(), "../bad".into()]), None);
}

#[test]
fn sequence_frame_fallback_keeps_missing_slots_and_original_base() {
    let frames = [None, Some(11), None, Some(33)];
    assert_eq!(available_wall_sequence_frame(None, &frames, 0.0, 1.0), Some(11));
    assert_eq!(available_wall_sequence_frame(Some(7), &frames, 0.0, 1.0), Some(7));
    assert_eq!(available_wall_sequence_frame(Some(7), &frames, 1.0, 1.0), Some(11));
    assert_eq!(available_wall_sequence_frame(Some(7), &frames, 2.0, 1.0), Some(7));
    assert_eq!(available_wall_sequence_frame(None, &frames, 3.0, 1.0), Some(33));
    assert_eq!(available_wall_sequence_frame(None, &frames, 4.0, 1.0), Some(11));
    assert_eq!(available_wall_sequence_frame(None, &frames, f32::NAN, 1.0), Some(11));
    assert_eq!(available_wall_sequence_frame::<u32>(None, &[None], 0.0, 1.0), None);
}

#[test]
fn invisible_clip_requires_exact_zero_alpha_script() {
    let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
    let script = "ShineMap ( NoLightmap ) Params ( NoSpots ) Layer '0' ( Map = t00/clip Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA' NoPortalBlend 'DST_COLOR ZERO' AlphaGen 'Fixed' ( 0 ) )";
    assert!(invisible_clip_wall_script(&tokens(script)));
    assert!(!invisible_clip_wall_script(&tokens(&script.replace("( 0 )", "( 0.1 )"))));
    assert!(!invisible_clip_wall_script(&tokens(&script.replace("t00/clip", "t00/wall"))));
    assert!(!invisible_clip_wall_script(&tokens(&script.replace("NoSpots", "NoSpots Portal"))));
}

#[test]
fn translucent_glass_requires_unlit_fixed_alpha() {
    let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
    let script = "ShineMap ( NoLightmap LFType = alpha LFPerPixel LFScale = 1 ) Layer '0' ( Map = t07/glas01c0 Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA' AlphaGen 'Fixed' ( 0.3 ) )";
    assert_eq!(translucent_glass_wall_script(&tokens(script)), Some((b"t07/glas01c0".to_vec(), 0.3)));
    assert!(translucent_glass_wall_script(&tokens(&script.replace("0.3", "nan"))).is_none());
    assert!(translucent_glass_wall_script(&tokens(&script.replace("0.3", "1.1"))).is_none());
    assert!(translucent_glass_wall_script(&tokens(&script.replace("SRC_ALPHA ONE_MINUS_SRC_ALPHA", "ONE ONE"))).is_none());
    assert!(translucent_glass_wall_script(&tokens(&script.replace("LFPerPixel", "LFPerPixel extra"))).is_none());
}

#[test]
fn sequence_wall_preview_is_bounded_and_requires_lightmap() {
    let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
    let script = "Params ( Material = glass ) Layer '0' ( Map = $lightmap ) Layer '1' ( Blend 'DST_COLOR ZERO' Sequence ( Maps = t14/tlpr01b#0_5 Time = 0.05 Loop ) )";
    assert_eq!(first_frame_wall_sequence(&tokens(script)), Some(WallScriptTexture {
        name: b"t14/tlpr01b0".to_vec(), use_lightmap: true,
    }));
    let (frames, duration) = wall_texture_sequence(&tokens(script)).unwrap();
    assert_eq!(frames.len(), 6);
    assert_eq!(frames[5], b"t14/tlpr01b5");
    assert_eq!(duration, 0.05);
    for bad in [
        script.replace("0_5", "5_0"),
        script.replace("0_5", "0_999"),
        script.replace("0.05", "nan"),
        script.replace(" Loop", ""),
        script.replace("$lightmap", "t00/wall"),
        script.replace("DST_COLOR ZERO", "ONE ONE"),
    ] {
        assert!(first_frame_wall_sequence(&tokens(&bad)).is_none());
    }
}

#[test]
fn wall_sequence_clock_loops_and_rejects_bad_inputs() {
    assert_eq!(wall_sequence_frame(0.0, 0.25, 3), Some(0));
    assert_eq!(wall_sequence_frame(0.25, 0.25, 3), Some(1));
    assert_eq!(wall_sequence_frame(0.75, 0.25, 3), Some(0));
    // Animation02: f32 division would round the first quotient up to 39143.
    assert_eq!(wall_sequence_frame(1957.15, 0.05, 3), Some(1));
    assert_eq!(wall_sequence_frame(1957.30, 0.05, 3), Some(2));
    for (time, duration, count) in [(-1.0, 1.0, 3), (f32::NAN, 1.0, 3),
        (0.0, 0.0, 3), (0.0, f32::INFINITY, 3), (0.0, 1.0, 0)] {
        assert_eq!(wall_sequence_frame(time, duration, count), None);
    }
}

#[test]
fn numbered_wall_sequence_supports_padding_and_suffix() {
    let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
    let script = "Layer '0' ( Map = $lightmap ) Layer '1' ( Blend 'DST_COLOR ZERO' Sequence ( Maps = t14/frame##9_11_glow Time = 0.1 Loop ) )";
    let (frames, _) = wall_texture_sequence(&tokens(script)).unwrap();
    assert_eq!(frames, vec![b"t14/frame09_glow".to_vec(),
        b"t14/frame10_glow".to_vec(), b"t14/frame11_glow".to_vec()]);
    assert!(wall_texture_sequence(&tokens(&script.replace("##9_11", "##########9_11"))).is_none());
    assert!(wall_texture_sequence(&tokens(&script.replace("##9_11", "##9_11#"))).is_none());
}

#[test]
fn additive_wall_sequence_requires_exact_observed_effect() {
    let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
    let script = "ShineMap ( NoLightmap ) Params ( NoSpots ) Layer '0' ( Blend 'ONE ONE' Sequence ( Maps = t14/arow01a#0_3 Time = 0.1 Loop ) )";
    let (frames, seconds) = additive_wall_sequence(&tokens(script)).unwrap();
    assert_eq!(frames, (0..4).map(|i| format!("t14/arow01a{i}").into_bytes()).collect::<Vec<_>>());
    assert_eq!(seconds, 0.1);
    let fire_script = "ShineMap ( NoLightmap ) Params ( NoSpots Material = HotLava Cull = TwoSided ) Layer '0' ( Sequence ( Maps = FIRE/FIRE1_#1_5 Time = 0.1 Loop ) Blend 'ONE ONE' )";
    let (fire_frames, fire_secs) = additive_wall_sequence(&tokens(fire_script)).unwrap();
    assert_eq!(fire_frames.len(), 5);
    assert_eq!(fire_frames[0], b"fire/fire1_1");
    assert!((fire_secs - 0.1).abs() < 1e-6);
    for bad in [script.replace("ONE ONE", "SRC_ALPHA ONE"), script.replace("NoSpots", "NoSpots Cull = none"),
        script.replace(" Loop", ""), script.replace("NoLightmap", "")] {
        assert!(additive_wall_sequence(&tokens(&bad)).is_none());
    }
}

#[test]
fn shipped_jump_arrow_sequence_when_available() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
    if !data.is_dir() { return; }
    let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(&data).unwrap();
    let (frames, _) = additive_wall_sequence(scripts.get("JumpArowN01").unwrap()).unwrap();
    assert_eq!(frames.len(), 4);
    for frame in frames {
        let mut disk_name = b"T14/".to_vec();
        disk_name.extend_from_slice(&frame[4..]);
        let source = load_named_texture_source(&data.join("Textures"), &disk_name,
            32 * 1024 * 1024, 32 * 1024 * 1024).unwrap();
        assert!(source.width > 0 && source.height > 0);
    }
}

#[test]
fn additive_portal_sequence_is_bounded() {
    let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
    let script = "ShineMap ( NoLightmap LFType = color LFScale = 2 ) Params ( Sort = 9 NoSpots ) Layer '0' ( Sequence ( Maps = t98/lasr03g#0_6 Time = 0.05 Loop ) Blend 'ONE ONE' NoPortalBlend 'DST_COLOR ZERO' )";
    let (frames, seconds) = additive_wall_sequence(&tokens(script)).unwrap();
    assert_eq!(frames.len(), 7);
    assert_eq!(seconds, 0.05);
    for bad in [script.replace("DST_COLOR ZERO", "ONE ZERO"),
        script.replace("Sort = 9", "Sort = water"),
        script.replace("LFScale = 2", "LFScale = 3"),
        script.replace("NoSpots", "NoSpots Portal")] {
        assert!(additive_wall_sequence(&tokens(&bad)).is_none());
    }
}

#[test]
fn shipped_lighting_sequence_when_available() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
    if !data.is_dir() { return; }
    let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(&data).unwrap();
    let (frames, _) = additive_wall_sequence(scripts.get("LightingN17").unwrap()).unwrap();
    assert_eq!(frames.len(), 7);
    for frame in frames {
        let mut disk_name = b"T98/".to_vec();
        disk_name.extend_from_slice(&frame[4..]);
        let source = load_named_texture_source(&data.join("Textures"), &disk_name,
            32 * 1024 * 1024, 32 * 1024 * 1024).unwrap();
        assert!(source.width > 0 && source.height > 0);
    }
}

#[test]
fn additive_environment_preview_is_limited_to_observed_effect() {
    let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
    let script = "ShineMap ( NoLightmap ) Params ( NoSpots ) Layer '0' ( Map = t00/black ) Layer '1' ( Map = t98/lasr01gh Blend 'ONE ONE' TexGen = Environment TexCoordMod ( Turbulence ( Const = 0 Scale = 0.45 Start = 0 Freq = 0.1 ) ) )";
    let (base, overlay) = environment_wall_script(&tokens(script)).unwrap();
    assert_eq!(base.name, b"t00/black");
    assert!(!base.use_lightmap);
    assert_eq!(overlay.name, b"t98/lasr01gh");
    assert!(overlay.additive);
    assert!(overlay.lighting_n04_turbulence);
    for bad in [script.replace("ONE ONE", "SRC_ALPHA ONE"),
        script.replace("0.45", "0.5"), script.replace("NoSpots", "NoSpots Portal"),
        script.replace("lasr01gh", "other")] {
        assert!(environment_wall_script(&tokens(&bad)).is_none());
    }
}

#[test]
fn shipped_additive_environment_textures_when_available() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
    if !data.is_dir() { return; }
    let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(&data).unwrap();
    let (base, overlay) = environment_wall_script(scripts.get("LightingN04").unwrap()).unwrap();
    assert!(overlay.additive);
    assert!(overlay.lighting_n04_turbulence);
    for name in [&base.name, &overlay.name] {
        let mut disk_name = name.clone();
        disk_name[..3].make_ascii_uppercase();
        let source = load_named_texture_source(&data.join("Textures"), &disk_name,
            32 * 1024 * 1024, 32 * 1024 * 1024).unwrap();
        assert!(source.width > 0 && source.height > 0);
    }
}

#[test]
fn sequence_wall_environment_preserves_overlay_and_rejects_extra_effects() {
    let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
    let script = "Params ( Material = metal ) Layer '0' ( Map = $lightmap ) Layer '1' ( Sequence ( Maps = scifi/stab#1_6 Time = 0.3 Loop ) Blend 'DST_COLOR ZERO' ) Layer '2' ( Map = env/chrome TexGen = Environment Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA' AlphaGen 'Fixed' ( 0.1 ) TcMod ( Scale ( UScale = .7 VScale = 1.2 ) ) )";
    let (base, overlay) = first_frame_environment_wall_sequence(&tokens(script)).unwrap();
    assert_eq!(base.name, b"scifi/stab1");
    assert_eq!(overlay, EnvironmentWallOverlay { name: b"env/chrome".to_vec(), alpha: 0.1, scale: [0.7, 1.2], additive: false, lighting_n04_turbulence: false });
    assert!(first_frame_environment_wall_sequence(&tokens(&script.replace("0.3", "0"))).is_none());
    assert!(first_frame_environment_wall_sequence(&tokens(&script.replace("Environment", "SphereMap"))).is_none());
    assert!(first_frame_environment_wall_sequence(&tokens(&script.replace("Loop", "Loop Random = 1"))).is_none());
}

#[test]
fn shipped_monitor_sequence_overlay_when_available() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
    if !data.join("Effectors").is_dir() || !data.join("Textures/scifi.stx").is_file() { return; }
    let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(&data).unwrap();
    let (base, overlay) = first_frame_environment_wall_sequence(scripts.get("tablo1").unwrap()).unwrap();
    assert_eq!(base.name, b"scifi/stab1");
    assert_eq!(overlay.name, b"env/chrome");
    let source = load_named_texture_source(&data.join("Textures"), b"scifi/stab1",
        32 * 1024 * 1024, 32 * 1024 * 1024).unwrap();
    assert!(source.width > 0 && source.height > 0);
}

#[test]
fn simple_script_accepts_only_one_static_map() {
    let tokens = |s: &str| s.split_whitespace().map(str::to_string).collect::<Vec<_>>();
    assert_eq!(simple_wall_script_texture(&tokens("layer ( map = T00/wall )")), Some(b"T00/wall".to_vec()));
    assert_eq!(simple_wall_script_texture(&tokens("layer x ( map = T00/wall )")), Some(b"T00/wall".to_vec()));
    assert_eq!(simple_wall_script_texture(&tokens("layer ( map = T00/wall blend add )")), None);
    assert_eq!(simple_wall_script_texture(&tokens("layer ( map = T00/wall ) layer ( map = T00/x )")), None);
    assert_eq!(simple_wall_script_texture(&tokens("layer ( map = $whiteimage )")), None);
    assert_eq!(simple_wall_script_texture(&tokens("params ( cull = back sort = opaque nospots ) layer 0 ( map = T00/wall texgen = texture rgbgen = identity )")), Some(b"T00/wall".to_vec()));
    assert_eq!(simple_wall_script_texture(&tokens("params ( sort = water ) layer ( map = T00/wall )")), None);
    assert_eq!(simple_wall_script_texture(&tokens("params ( polygonoffset ) layer ( map = T00/wall )")), None);
    assert_eq!(simple_wall_script_texture(&tokens("layer ( map = T00/wall map = T00/x )")), None);
    assert_eq!(simple_wall_script_texture(&tokens("layer ( map = T00/wall texgen = environment )")), None);
}

#[test]
fn wall_script_lookup_parses_case_and_quoted_names() {
    let mut scripts = crate::renderer::formats::effector::EffectorScriptIndex::default();
    scripts.add_script_bytes(b".Effector 'WallName' ( Params ( Cull = Back Sort = Opaque ) Layer '0' ( Map = T00/Wall.TGA TexGen = Texture ) )").unwrap();
    let body = scripts.get("WALLNAME").unwrap();
    assert_eq!(simple_wall_script_texture(body), Some(b"t00/wall".to_vec()));
    assert!(scripts.get("missing").is_none());
}

#[test]
fn wall_script_handles_lightmap_multiply_and_unlit() {
    let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
    let lit = tokens("Params ( Material = metal ) Layer '0' ( Map = $lightmap ) Layer '1' ( Map = tech_2/t2_2f4z Blend 'DST_COLOR ZERO' )");
    assert_eq!(wall_script_texture(&lit), Some(WallScriptTexture { name: b"tech_2/t2_2f4z".to_vec(), use_lightmap: true }));
    let unlit = tokens("ShineMap ( NoLightmap ) Params ( Material = mud ) Layer '0' ( Map = t00/clgauge )");
    assert_eq!(wall_script_texture(&unlit), Some(WallScriptTexture { name: b"t00/clgauge".to_vec(), use_lightmap: false }));
    let wrong_blend = tokens("Layer ( Map = $lightmap ) Layer ( Map = t00/x Blend 'ONE ONE' )");
    assert_eq!(wall_script_texture(&wrong_blend), None);
    let conflict = tokens("Layer ( Map = $lightmap ) ShineMap ( NoLightmap ) Layer ( Map = t00/x Blend 'DST_COLOR ZERO' )");
    assert_eq!(wall_script_texture(&conflict), None);
    let combined = tokens("Params ( Material = metal NoSpots NoDetail Cull = Back Sort = Opaque ) Layer ( Map = $lightmap ) Layer ( Map = t09/lite09v3 Blend 'DST_COLOR ZERO' )");
    assert_eq!(wall_script_texture(&combined), Some(WallScriptTexture { name: b"t09/lite09v3".to_vec(), use_lightmap: true }));
    let unsupported = tokens("Params ( Material = metal Sort = water ) Layer ( Map = $lightmap ) Layer ( Map = t00/x Blend 'DST_COLOR ZERO' )");
    assert_eq!(wall_script_texture(&unsupported), None);
    let extra_layer = tokens("Params ( Material = metal NoDetail ) Layer ( Map = $lightmap ) Layer ( Map = t00/x Blend 'DST_COLOR ZERO' ) Layer ( Map = env/chrome TexGen = Environment )");
    assert_eq!(wall_script_texture(&extra_layer), None);
}

#[test]
fn environment_wall_script_accepts_bounded_overlay() {
    let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
    let script = "Params ( Material = metal NoDetail ) Layer '0' ( Map = $lightmap ) Layer '1' ( Map = t01/crat03c3 Blend 'DST_COLOR ZERO' ) Layer '2' ( Map = env/chrome TexGen = Environment Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA' AlphaGen 'Fixed' ( 0.1 ) TcMod ( Scale ( UScale = .5 VScale = .7 ) ) )";
    let (base, overlay) = environment_wall_script(&tokens(script)).unwrap();
    assert_eq!(base.name, b"t01/crat03c3");
    assert_eq!(overlay, EnvironmentWallOverlay { name: b"env/chrome".to_vec(), alpha: 0.1, scale: [0.5, 0.7], additive: false, lighting_n04_turbulence: false });
    assert!(environment_wall_script(&tokens(&script.replace("0.1", "nan"))).is_none());
    assert!(environment_wall_script(&tokens(&script.replace("SRC_ALPHA ONE_MINUS_SRC_ALPHA", "ONE ONE"))).is_none());
    assert!(environment_wall_script(&tokens(&script.replace("Environment", "SphereMap"))).is_none());
}

#[test]
fn cutout_wall_script_requires_mask_and_equal_depth_lightmap() {
    let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
    let script = "ShineMap ( TransHole LMRes = 16 LFType = alpha LFPerPixel ) Params ( Material = metal Cull = none NoSpots NoMipmaps ) Layer '0' ( Map = t12/hole02n5 Blend 'ONE ZERO' AlphaFunc = GE128 DepthMask RGBGen = Identity ) Layer '1' ( Map = $lightmap RGBGen = Identity Blend 'DST_COLOR ZERO' DepthFunc = Equal )";
    assert_eq!(cutout_wall_script(&tokens(script)), Some(WallScriptTexture { name: b"t12/hole02n5".to_vec(), use_lightmap: true }));
    assert!(cutout_wall_script(&tokens(&script.replace("GE128", "LT128"))).is_none());
    assert!(cutout_wall_script(&tokens(&script.replace("DepthFunc = Equal", "DepthFunc = LEqual"))).is_none());
    assert!(cutout_wall_script(&tokens(&script.replace("NoSpots", "Sort = Water"))).is_none());
    let portal = script.replace("LMRes = 16", "LMRes = 64").replace("t12/hole02n5", "t12/empty");
    assert_eq!(cutout_wall_script(&tokens(&portal)), Some(WallScriptTexture { name: b"t12/empty".to_vec(), use_lightmap: true }));
    assert!(cutout_wall_script(&tokens(&script.replace("LMRes = 16", "LMRes = 32"))).is_none());
    let waving = script.replace("NoSpots", "NoSpots TessSize = 32 DeformVertexes 'Wave' ( Div = 150 DeformGen ( Type = Sin Amp = 1 ) )");
    assert_eq!(cutout_wall_script(&tokens(&waving)), cutout_wall_script(&tokens(script)));
    assert!(wall_effect_spec(&tokens(&waving)).unwrap().wave_deform.is_some());
    assert!(cutout_wall_script(&tokens(&waving.replace("GE128", "LT128"))).is_none());
}

#[test]
fn shipped_portal_cutout_when_available() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
    if !data.join("Effectors").is_dir() || !data.join("Textures/T12.stx").is_file() { return; }
    let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(&data).unwrap();
    let material = cutout_wall_script(scripts.get("T00/PORTAL").unwrap()).unwrap();
    assert_eq!(material.name, b"t12/empty");
    let source = load_named_texture_source(&data.join("Textures"), b"T12/empty",
        32 * 1024 * 1024, 32 * 1024 * 1024).unwrap();
    assert!(source.width > 0 && source.height > 0);
    assert!(source.pixels.iter().all(|pixel| pixel[3] < 128));
}

#[test]
fn shipped_teleporter_sequence_first_frame_when_available() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
    if !data.join("Effectors").is_dir() || !data.join("Textures/T14.stx").is_file() { return; }
    let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(&data).unwrap();
    let material = first_frame_wall_sequence(scripts.get("TeleDownN02").unwrap()).unwrap();
    assert_eq!(material.name, b"t14/tlpr01b0");
    let (frames, _) = wall_texture_sequence(scripts.get("TeleDownN02").unwrap()).unwrap();
    for frame in frames {
        // Windows resolves archive names case-insensitively; use the actual
        // spelling of the extracted archive for this portable check.
        let mut disk_name = b"T14/".to_vec();
        disk_name.extend_from_slice(&frame[4..]);
        let source = load_named_texture_source(&data.join("Textures"), &disk_name,
            32 * 1024 * 1024, 32 * 1024 * 1024).unwrap();
        assert!(source.width > 0 && source.height > 0);
    }
}

#[test]
fn flare_wall_fallback_keeps_only_supported_wall_layers() {
    let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
    let script = "ShineMap ( SurfLight = 100 ) Params ( ) Flare ( Flare = lensflaren06 RgbStyle 'Fixed' ( .2 .2 1 1 ) ColorScale = 1 ) Layer '0' ( Map = $lightmap ) Layer '1' ( Map = probe/light_001 Blend 'DST_COLOR ZERO' )";
    assert_eq!(flare_wall_script_base(&tokens(script)), Some(WallScriptTexture {
        name: b"probe/light_001".to_vec(), use_lightmap: true,
    }));
    assert!(flare_wall_script_base(&tokens(&script.replace("ColorScale = 1", "ColorScale = 1 Offset = 4"))).is_none());
    assert!(flare_wall_script_base(&tokens(&script.replace("SurfLight = 100", "TransHole"))).is_none());
    assert!(flare_wall_script_base(&tokens(&script.replace("DST_COLOR ZERO", "ONE ONE"))).is_none());
    assert!(flare_wall_script_base(&tokens(&script.replace(".2 .2 1 1", "nan .2 1 1"))).is_none());
}

#[test]
fn lightmap_preview_is_default_on() {
    assert!(lightmap_preview_enabled(None));
    assert!(lightmap_preview_enabled(Some(std::ffi::OsStr::new("1"))));
    assert!(lightmap_preview_enabled(Some(std::ffi::OsStr::new("unexpected"))));
    assert!(!lightmap_preview_enabled(Some(std::ffi::OsStr::new("0"))));
}

#[test]
fn named_texture_loader_rejects_bad_names_and_missing_files() {
    let directory = std::env::temp_dir();
    for name in [&b"../iface"[..], b"Interface/iface..png", b"Interface/other/path",
        b"Interface/:bad", b"Interface/\xff"] {
        assert!(load_named_texture_source(&directory, name, 1024, 1024).is_err());
    }
    assert!(load_named_texture_source(&directory, b"unlikely_shine_archive/iface", 1024, 1024).is_err());
    assert!(load_named_texture_source(&directory, b"Interface/iface", u64::MAX, 1024).is_err());
}

#[test]
fn interface_texture_when_supplied() {
    let Some(directory) = std::env::var_os("SHINE_TEST_TEXTURE_DIRECTORY") else { return; };
    // Use the on-disk spelling so this optional test also runs on Unix,
    // whose filesystem is case-sensitive unlike the game's Windows path.
    let texture = load_named_texture_source(std::path::Path::new(&directory),
        b"interface/iface", 32 * 1024 * 1024, 4 * 1024 * 1024).unwrap();
    assert_eq!((texture.width, texture.height), (256, 256));
    assert_eq!(texture.pixels.len(), 256 * 256);
    assert!(texture.indexed.is_none());
    assert!(load_named_texture_source(std::path::Path::new(&directory),
        b"interface/iface", 32 * 1024 * 1024, 100).is_err());
    let crosshair = load_named_texture_source(std::path::Path::new(&directory),
        b"crosshairs/outer_ring32_1.tga", 32 * 1024 * 1024, 4 * 1024 * 1024).unwrap();
    assert_eq!((crosshair.width, crosshair.height, crosshair.payload_format), (32, 32, 2));
}

#[test]
fn normalizes_archive_texture_suffix_and_separators() {
    assert_eq!(normalize_archive_texture_name(b"crosshairs\\outer_ring32_1.tga"),
        Some(b"crosshairs/outer_ring32_1".to_vec()));
    assert_eq!(normalize_archive_texture_name(b"crosshairs/outer_ring32_1"),
        normalize_archive_texture_name(b"crosshairs/outer_ring32_1.TGA"));
    for bad in [&b"../x"[..], b"a/b.", b"a/b..tga", b"a.stx/b", b"a/b.tga/x", b"a/b/\0"] {
        assert_eq!(normalize_archive_texture_name(bad), None);
    }
}

#[test]
fn startup_names_split_without_guessing_complex_paths() {
    assert_eq!(split_startup_texture_name(b"T00/white"), Some((b"T00.stx".to_vec(), &b"white"[..])));
    assert_eq!(split_startup_texture_name(b"Lens\\dot_r"), Some((b"Lens.stx".to_vec(), &b"dot_r"[..])));
    for invalid in [&b""[..], b"T00", b"/white", b"T00/", b"a/b/c",
        b"a\\b/c", b"a.stx/b", b"a/b.png", b"a/\0b"] {
        assert_eq!(split_startup_texture_name(invalid), None);
    }
    assert!(split_startup_texture_name(&[vec![b'a'; 59], b"/".to_vec(), vec![b'b'; 63]].concat()).is_some());
    assert!(split_startup_texture_name(&[vec![b'a'; 60], b"/b".to_vec()].concat()).is_none());
    assert!(split_startup_texture_name(&[b"a/".to_vec(), vec![b'b'; 64]].concat()).is_none());
}

fn archive() -> Vec<u8> {
    let mut bytes = vec![0u8; 20 + 88 + 3];
    bytes[..4].copy_from_slice(b"SPCK");
    bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
    bytes[12..16].copy_from_slice(&1u32.to_le_bytes());
    bytes[16..20].copy_from_slice(&20i32.to_le_bytes());
    bytes[20..25].copy_from_slice(b"WHITE");
    bytes[84..88].copy_from_slice(&3u32.to_le_bytes());
    bytes[88..92].copy_from_slice(&108u32.to_le_bytes());
    bytes[92..96].copy_from_slice(&(-1i32).to_le_bytes());
    bytes[108..].copy_from_slice(b"abc");
    bytes
}

#[test]
fn reads_entries_and_rejects_malformed_archives() {
    let mut bytes = archive();
    let parsed = ResourceArchive::parse(&bytes).unwrap();
    assert_eq!(parsed.read_uncompressed(b"white"), Ok(Some(&b"abc"[..])));
    assert_eq!(parsed.read_uncompressed(b"missing"), Ok(None));
    bytes[104..108].copy_from_slice(&2u32.to_le_bytes());
    assert_eq!(ResourceArchive::parse(&bytes).unwrap().read_uncompressed(b"WHITE"),
        Err(ResourceError::UnsupportedCompression(2)));
    bytes[92..96].copy_from_slice(&20i32.to_le_bytes());
    assert!(matches!(ResourceArchive::parse(&bytes), Err(ResourceError::InvalidDirectory)));
    bytes[92..96].copy_from_slice(&(-1i32).to_le_bytes());
    bytes[88..92].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(ResourceArchive::parse(&bytes), Err(ResourceError::InvalidPayload)));
    assert!(matches!(ResourceArchive::parse(&bytes[..30]), Err(ResourceError::InvalidDirectory)));
}

#[test]
fn validates_linked_directory_and_returns_first_matching_name() {
    let mut bytes = vec![0u8; 20 + 88 * 2 + 2];
    bytes[..4].copy_from_slice(b"SPCK");
    bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
    bytes[12..16].copy_from_slice(&2i32.to_le_bytes());
    bytes[16..20].copy_from_slice(&20i32.to_le_bytes());
    for (start, name, payload, next) in [
        (20usize, &b"Name"[..], 196u32, 108i32),
        (108usize, &b"NAME"[..], 197u32, -1i32),
    ] {
        bytes[start..start + name.len()].copy_from_slice(name);
        bytes[start + 64..start + 68].copy_from_slice(&1u32.to_le_bytes());
        bytes[start + 68..start + 72].copy_from_slice(&payload.to_le_bytes());
        bytes[start + 72..start + 76].copy_from_slice(&next.to_le_bytes());
    }
    bytes[196..].copy_from_slice(b"ab");
    let parsed = ResourceArchive::parse(&bytes).unwrap();
    assert_eq!(parsed.read_uncompressed(b"name"), Ok(Some(&b"a"[..])));
    bytes[180..184].copy_from_slice(&20i32.to_le_bytes());
    assert!(matches!(ResourceArchive::parse(&bytes), Err(ResourceError::InvalidDirectory)));
    bytes[92..96].copy_from_slice(&(-1i32).to_le_bytes());
    assert!(matches!(ResourceArchive::parse(&bytes), Err(ResourceError::InvalidDirectory)));
}

#[test]
fn real_common_archive_when_supplied() {
    let Some(path) = std::env::var_os("SHINE_TEST_COMMON_STX") else { return; };
    let bytes = std::fs::read(path).unwrap();
    let archive = ResourceArchive::parse(&bytes).unwrap();
    assert_eq!(archive.entries().len(), 3);
    assert_eq!(archive.read_uncompressed(b"palette").unwrap().unwrap().len(), 1024);
    assert_eq!(archive.read_uncompressed(b"white").unwrap().unwrap().len(), 4204);
    assert_eq!(archive.read_uncompressed(b"notext").unwrap().unwrap().len(), 12396);
    let palette = archive.read_uncompressed(b"Palette").unwrap().unwrap();
    let white = decode_archived_texture(archive.read_uncompressed(b"WHITE").unwrap().unwrap(), Some(palette)).unwrap();
    assert_eq!((white.width, white.height), (64, 64));
    assert!(white.pixels.iter().all(|pixel| *pixel == [255, 255, 255, 255]));
    let notext = decode_archived_texture(archive.read_uncompressed(b"NOTEXT").unwrap().unwrap(), None).unwrap();
    assert_eq!((notext.width, notext.height), (64, 64));
    assert_eq!(notext.pixels[0], [255, 0, 0, 255]);
}

#[test]
fn decodes_indexed_rgb_and_rgba_payloads_with_checked_bounds() {
    let mut data = vec![0u8; 108 + 1024 + 2];
    data[0x20..0x24].copy_from_slice(&2u32.to_le_bytes());
    data[0x24..0x28].copy_from_slice(&1u32.to_le_bytes());
    data[0x28..0x2c].copy_from_slice(&108u32.to_le_bytes());
    data[0x54..0x58].copy_from_slice(&1u32.to_le_bytes());
    data[108 + 4..108 + 8].copy_from_slice(&[1, 2, 3, 4]);
    data[108 + 1024..].copy_from_slice(&[1, 0]);
    let decoded = decode_archived_texture(&data, None).unwrap();
    assert_eq!(decoded.pixels, [[1, 2, 3, 4], [0, 0, 0, 0]]);
    let indexed = decoded.indexed.unwrap();
    assert_eq!(indexed.indices, [1, 0]);
    assert_eq!(indexed.palette[1], [1, 2, 3, 4]);
    assert!(indexed.has_nonopaque_palette_entry);
    for alpha in data[108..108 + 1024].iter_mut().skip(3).step_by(4) { *alpha = 255; }
    assert!(!decode_archived_texture(&data, None).unwrap().indexed.unwrap().has_nonopaque_palette_entry);
    data[108 + 200 * 4 + 3] = 0;
    assert!(decode_archived_texture(&data, None).unwrap().indexed.unwrap().has_nonopaque_palette_entry);
    assert_eq!(decode_archived_texture(&data[..data.len() - 1], None), Err(ResourceError::InvalidPayload));
    data[0x54..0x58].copy_from_slice(&0u32.to_le_bytes());
    assert_eq!(decode_archived_texture(&data, None), Err(ResourceError::MissingPalette));
    data[0x4c..0x50].copy_from_slice(&2u32.to_le_bytes());
    assert_eq!(decode_archived_texture(&data, None).unwrap().pixels,
        [[0, 0, 0, 255], [255, 1, 2, 255]]);
    data[0x4c..0x50].copy_from_slice(&3u32.to_le_bytes());
    assert_eq!(decode_archived_texture(&data, None).unwrap().pixels,
        [[0, 0, 0, 255], [1, 2, 3, 255]]);
    assert_eq!(decode_archived_texture(&data[..115], None), Err(ResourceError::InvalidPayload));
    data[0x4c..0x50].copy_from_slice(&4u32.to_le_bytes());
    assert_eq!(decode_archived_texture(&data, None), Err(ResourceError::UnsupportedTextureFormat(4)));
}

#[test]
fn lzss_literals_overlap_and_invalid_streams() {
    assert_eq!(decode_lzss(&[0x01, b'A', 0xee, 0xf0], 4, 4), Ok(b"AAAA".to_vec()));
    assert_eq!(decode_lzss(&[0x00, 0, 0], 3, 3), Ok(b"   ".to_vec()));
    assert_eq!(decode_lzss(&[0xff, 0xff], 1, 1), Ok(vec![0xff]));
    assert_eq!(decode_lzss(&[0, 0xee, 0xf0], 3, 3), Err(ResourceError::UninitializedDictionary));
    assert_eq!(decode_lzss(&[0, 0], 3, 3), Err(ResourceError::InvalidCompressedData));
    assert_eq!(decode_lzss(&[1, 42], 0, 2), Err(ResourceError::InvalidCompressedData));
    assert_eq!(decode_lzss(&[1, 42], 1, 0), Err(ResourceError::OutputLimit));
}

#[test]
fn archive_reads_compressed_entries_with_size_limit() {
    let mut bytes = archive();
    bytes.truncate(108);
    bytes.extend_from_slice(&4u32.to_le_bytes());
    bytes.extend_from_slice(&[0x01, b'A', 0xee, 0xf0]);
    bytes[84..88].copy_from_slice(&8u32.to_le_bytes());
    bytes[104..108].copy_from_slice(&2u32.to_le_bytes());
    let archive = ResourceArchive::parse(&bytes).unwrap();
    assert_eq!(archive.read(b"white", 4), Ok(Some(b"AAAA".to_vec())));
    assert_eq!(archive.read(b"white", 3), Err(ResourceError::OutputLimit));
    assert_eq!(archive.read(b"missing", 4), Ok(None));
}

#[test]
fn shipped_default_texture_sources_when_supplied() {
    let Some(dir) = std::env::var_os("SHINE_TEST_TEXTURE_DIRECTORY") else { return; };
    let dir = std::path::Path::new(&dir);
    let startup = load_startup_texture_sources(dir).unwrap();
    assert_eq!((startup.notex.width, startup.white.width, startup.dot_r.width), (64, 64, 64));
    assert!(load_startup_texture_sources(&dir.join("__shine_missing_directory__")).is_err());
    let t00_bytes = std::fs::read(dir.join("T00.stx")).unwrap();
    let t00 = ResourceArchive::parse(&t00_bytes).unwrap();
    let (archive, entry) = split_startup_texture_name(b"T00/white").unwrap();
    assert_eq!(archive, b"T00.stx");
    let white = t00.load_texture_source(entry, 1024 * 1024).unwrap().unwrap();
    assert_eq!((white.width, white.height), (64, 64));
    assert!(white.pixels.iter().all(|pixel| *pixel == [255, 255, 255, 255]));
    assert!(white.indexed.as_ref().unwrap().indices.iter().all(|&index| index == 2));
    // A later duplicate WHITE exists in this archive; engine lookup and
    // this reader both select the first matching entry.
    assert_eq!(t00.entries().iter().filter(|e| e.name.eq_ignore_ascii_case(b"WHITE")).count(), 2);
    let (archive, entry) = split_startup_texture_name(b"T00/notex").unwrap();
    assert_eq!(archive, b"T00.stx");
    let notex = t00.load_texture_source(entry, 1024 * 1024).unwrap().unwrap();
    assert_eq!((notex.width, notex.height, notex.pixels[0]), (64, 64, [255, 0, 0, 255]));
    let lens_bytes = std::fs::read(dir.join("Lens.stx")).unwrap();
    let lens = ResourceArchive::parse(&lens_bytes).unwrap();
    let (archive, entry) = split_startup_texture_name(b"Lens/dot_r").unwrap();
    assert_eq!(archive, b"Lens.stx");
    let dot = lens.load_texture_source(entry, 1024 * 1024).unwrap().unwrap();
    assert_eq!((dot.width, dot.height), (64, 64));
    assert_eq!(dot.pixels.len(), 4096);
    assert_eq!(lens.load_texture_source(b"dot_r", 4096), Err(ResourceError::OutputLimit));
    assert_eq!(lens.load_texture_source(b"missing", 1024 * 1024), Ok(None));
    let t01_bytes = std::fs::read(dir.join("t01.stx")).unwrap();
    let t01 = ResourceArchive::parse(&t01_bytes).unwrap();
    let rgba = t01.load_texture_source(b"METL01N2", 1024 * 1024).unwrap().unwrap();
    assert_eq!((rgba.width, rgba.height, rgba.pixels.len()), (64, 64, 4096));
    assert!(rgba.indexed.is_none());
}

#[test]
fn acid_reflection_uses_destination_color() {
    let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return; };
    let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(std::path::Path::new(&dir)).unwrap();
    let acid = wall_effect_spec(scripts.get("Acid1").unwrap()).unwrap();
    assert_eq!(acid.blend, WallEffectBlend::Alpha(0.8));
    assert_eq!(acid.extra_layers.len(), 1);
    let layer = &acid.extra_layers[0];
    assert_eq!(layer.blend, WallEffectBlend::DstColorSrcAlpha);
    assert_eq!(layer.tint, [0.0, 1.0, 0.0, 0.5]);
    assert_eq!(layer.tex_gen, TexGenMode::Environment);
}

#[test]
fn wall_effect_spec_parses_fire_ses_and_texcoord_mods() {
    let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return; };
    let path = std::path::Path::new(&dir);
    let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(path).unwrap();
    for name in ["FireN01", "FireN02", "FireN03", "FireN08", "FireN09", "FireBlue", "HotMetalN01"] {
        let spec = wall_effect_spec(scripts.get(name).unwrap())
            .unwrap_or_else(|| panic!("expected {name} to parse"));
        assert!(!spec.base_name.is_empty(), "{name}");
    }
    let n03 = wall_effect_spec(scripts.get("FireN03").unwrap()).unwrap();
    assert!(matches!(n03.blend, WallEffectBlend::VertDecay(VertDecay { top: 255, bottom: 198, height: 10 })));
    assert_eq!(n03.tc_mods, vec![TexCoordMod::Scroll([0.0, 4.0])]);

    let hm = wall_effect_spec(scripts.get("HotMetalN01").unwrap()).unwrap();
    assert!(!hm.lightmap_first);
    let overlay = wall_effect_spec(scripts.get("FA01N01").unwrap()).unwrap();
    assert!(overlay.lightmap_first && overlay.use_lightmap);
    assert_eq!(hm.tc_mods.len(), 2);
    assert!(!hm.use_lightmap, "opaque HotMetal has no lightmap layer");

    let uv = apply_texcoord_mods([0.5, 0.25], [0.0; 3], 0.5, &[TexCoordMod::ConstScroll([0.1, -0.2])]);
    assert!((uv[0] - 0.6).abs() < 1e-5 && (uv[1] - 0.05).abs() < 1e-5);
}

#[test]
fn wall_effect_spec_parses_jump_arrow_n04_with_noportalblend() {
    let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return; };
    let path = std::path::Path::new(&dir);
    let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(path).unwrap();
    let spec = wall_effect_spec(scripts.get("JumpArowN04").unwrap())
        .expect("JumpArowN04 should parse with NoPortalBlend");
    assert_eq!(spec.base_name, b"t01/crat03cb");
    assert!(matches!(spec.blend, WallEffectBlend::Opaque));
    assert!(!spec.use_lightmap);
    assert_eq!(spec.extra_layers.len(), 1);
    let arrow = &spec.extra_layers[0];
    assert!(matches!(arrow.blend, WallEffectBlend::Additive));
    let (frames, sec) = arrow.sequence.as_ref().expect("arrow layer sequence");
    assert_eq!(frames.len(), 4);
    assert_eq!(frames[0], b"t14/arow01a0");
    assert!((sec - 0.1).abs() < 1e-5);
}

#[test]
fn wall_effect_spec_parses_over_flare_n01_with_depthmask() {
    let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return; };
    let path = std::path::Path::new(&dir);
    let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(path).unwrap();
    let spec = wall_effect_spec(scripts.get("OverFlareN01").unwrap())
        .expect("OverFlareN01 should parse with DepthMask and NoPortalBlend");
    assert_eq!(spec.base_name, b"lens/shine4");
    assert!(matches!(spec.blend, WallEffectBlend::Additive));
    assert!(!spec.use_lightmap);
    assert_eq!(spec.rgb_mode, ShaderColorMode::Fixed);
    assert!((spec.tint[0] - 0.1).abs() < 1e-5);
    assert!((spec.tint[1] - 0.2).abs() < 1e-5);
    assert!((spec.tint[2] - 1.0).abs() < 1e-5);
    let (frames, sec) = spec.sequence.as_ref().expect("OverFlareN01 sequence");
    assert_eq!(frames.len(), 6);
    assert_eq!(frames[0], b"lens/shine4");
    assert_eq!(frames[5], b"lens/shine9");
    assert!((sec - 0.05).abs() < 1e-5);
}

#[test]
fn parse_poly_blend_and_anim_poly_blend_from_shipped_ses() {
    let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return; };
    let path = std::path::Path::new(&dir);
    let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(path).unwrap();
    let orients = parse_orient_table(scripts.get("Orients").unwrap());
    assert!(orients.len() >= 10);
    assert!(orients[0].billboard);
    assert!(!orients[2].billboard);

    let burn = parse_poly_blend_spec(scripts.get("BurnSpriteN01").unwrap(), &orients).unwrap();
    assert!(burn.is_anim);
    assert_eq!((burn.width, burn.height), (8.0, 16.0));
    assert_eq!(burn.orients.len(), 2);
    assert_eq!(burn.frames.len(), 8);
    assert!(burn.loop_anim);

    let smoke = parse_poly_blend_spec(scripts.get("smokeRed0").unwrap(), &orients).unwrap();
    assert!(smoke.is_anim);
    assert!(!smoke.loop_anim);
    assert_eq!(smoke.frames.len(), 10);

    let flare = parse_poly_blend_spec(scripts.get("SkyDay/Flare10").unwrap(), &orients).unwrap();
    assert!(!flare.is_anim);
    assert_eq!(flare.width, -4.0);
    assert_eq!(flare.cur_flare.as_deref(), Some("sunflare01"));

    let sun_flares = parse_sun_flares(scripts.get("SunFlares").unwrap());
    let sf1 = sun_flares.iter().find(|s| s.name == "sunflare01").unwrap();
    assert_eq!(sf1.entries.len(), 11);
    assert_eq!(sf1.entries[0].texture, b"lens/sflare5");
    assert!((sf1.entries[0].location - 1.3).abs() < 1e-5);
    assert!((sf1.entries[0].color[0] - 0.1).abs() < 1e-5);

    let tree = parse_tree_spec(scripts.get("Tree").unwrap(), &scripts).unwrap();
    assert_eq!(tree.bark_texture.as_deref(), Some(b"tree/bark".as_slice()));
    assert_eq!(tree.leaf_texture.as_deref(), Some(b"tree/leaf_back".as_slice()));
}

#[test]
fn parse_shader_wave_and_texgen_modes() {
    let wave_toks: Vec<String> = ["sin", "0.5", "0.25", "0.0", "2.0"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let w = parse_shader_wave(&wave_toks).unwrap();
    assert_eq!(w.kind, ShaderWaveKind::Sin);
    assert!((w.eval(0.0) - 0.5).abs() < 1e-5);
    assert!((w.eval(0.125) - 0.75).abs() < 1e-5);
    let c = parse_named_or_numeric_color("Yellow*0.1").unwrap();
    assert!((c[0] - 0.1).abs() < 1e-5 && (c[1] - 0.1).abs() < 1e-5 && c[2] == 0.0);
}

#[test]
fn decode_dxt1_dxt3_dxt5_blocks_match_og_formats() {
    let dxt1 = [0x00, 0xf8, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]; // pure red, c0 > c1, all idx 0
    let px1 = decode_dxt_to_rgba(DxtFormat::Dxt1, 4, 4, &dxt1).unwrap();
    assert_eq!(px1.len(), 16);
    assert_eq!(px1[0], [255, 0, 0, 255]);

    let mut dxt3 = [0u8; 16];
    dxt3[0] = 0xf0; // pixel 0 alpha=0, pixel 1 alpha=15*17=255
    dxt3[8] = 0xe0;
    dxt3[9] = 0x07; // pure green
    let px3 = decode_dxt_to_rgba(DxtFormat::Dxt3, 4, 4, &dxt3).unwrap();
    assert_eq!(px3[0], [0, 255, 0, 0]);
    assert_eq!(px3[1], [0, 255, 0, 255]);

    let mut dxt5 = [0u8; 16];
    dxt5[0] = 200;
    dxt5[1] = 100;
    dxt5[2] = 0b001_000; // pixel 0 -> a0 (200), pixel 1 -> a1 (100)
    dxt5[8] = 0x1f;
    dxt5[9] = 0x00; // pure blue
    let px5 = decode_dxt_to_rgba(DxtFormat::Dxt5, 4, 4, &dxt5).unwrap();
    assert_eq!(px5[0], [0, 0, 255, 200]);
    assert_eq!(px5[1], [0, 0, 255, 100]);
}

#[test]
fn wall_effect_spec_parses_params_deform_vertexes_morph_n04() {
    let script = br#"
.StartScript
.Effector 'MorphN04'
(
  Params
  (
Material             = Soft
NoSpots
TessSize             = 64
NoDeformEdges
DeformVertexes       'Wave'
(
  Div                = 150
  DeformGen
  (
    Type             = Sin
    Level            = 0
    Amp              = 1.2
    Phase            = 0
    Freq             = 0.6
  )
)
  )
  Layer '0'
  (
Map                  = $lightmap
  )
  Layer '1'
  (
Map                  = T10/WATR02C8
Blend                'DST_COLOR ZERO'
  )
)
.EndScript
"#;
    let mut index = crate::renderer::formats::effector::EffectorScriptIndex::default();
    index.add_script_bytes(script).unwrap();
    let spec = wall_effect_spec(index.get("MorphN04").unwrap()).expect("MorphN04 spec");
    assert_eq!(spec.base_name, b"t10/watr02c8");
    assert!(spec.use_lightmap);
    let wave = spec.wave_deform.expect("MorphN04 wave_deform");
    assert_eq!(wave.kind, DeformKind::Wave);
    assert_eq!(wave.div, 150.0);
    assert_eq!(wave.level, 0.0);
    assert_eq!(wave.amp, 1.2);
    assert_eq!(wave.phase, 0.0);
    assert_eq!(wave.freq, 0.6);
}

#[test]
fn wall_effect_spec_parses_all_shipped_map_deform_vertexes_effectors() {
    let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return; };
    let path = std::path::Path::new(&dir);
    let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(path).unwrap();
    let expected = [
        "FlagBlueDirtHole",
        "FlagPinkDirtHole",
        "FlagPurpleDirtHole",
        "FlagYellowDirtHole",
        "LightingN06",
        "LightingN11",
        "LightingN25",
        "MorphN03",
        "MorphN04",
        "MorphN03_bump",
        "MorphN04_bump",
        "MorphN05_bump",
        "FlagBlue_bump",
        "FlagPinkDirtHole_bump",
    ];
    for name in expected {
        let tokens = scripts.get(name).unwrap_or_else(|| panic!("missing effector {name}"));
        let spec = wall_effect_spec(tokens)
            .unwrap_or_else(|| panic!("wall_effect_spec returned None for {name}"));
        assert!(
            spec.wave_deform.is_some(),
            "expected wave_deform for shipped effector {name}"
        );
    }

    let flag_bump = wall_effect_spec(scripts.get("FlagPinkDirtHole_bump").unwrap()).unwrap();
    assert_eq!(flag_bump.alpha_func, Some(WallAlphaFunc::Ge128));
    assert_eq!(flag_bump.depth_mask, Some(true));
    assert!(flag_bump.extra_layers.is_empty(), "TexType=Environment layer must be skipped");

    let overflare = wall_effect_spec(scripts.get("OverFlareN01").unwrap()).unwrap();
    assert_eq!(overflare.blend, WallEffectBlend::Additive);
    assert_eq!(overflare.depth_mask, Some(true));

    let wake = wall_effect_spec(scripts.get("WakeMark").unwrap()).unwrap();
    assert!(wake.clamp_tex_coords);
    assert!(!wake.tc_mods.is_empty());
    assert!(wake.rgb_wave.is_some());
    assert_eq!(wake.extra_layers.len(), 1);
    assert!(wake.extra_layers[0].clamp_tex_coords);
    assert!(!wake.extra_layers[0].tc_mods.is_empty());
    assert!(wake.extra_layers[0].rgb_wave.is_some());
}

#[test]
fn decode_png_archived_texture_preserves_indexed_palette_and_trns() {
    let mut png_bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png_bytes, 2, 2);
        encoder.set_color(png::ColorType::Indexed);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_palette(vec![
            10, 20, 30,
            250, 120, 5,
            0, 255, 128,
        ]);
        encoder.set_trns(vec![255, 128, 0]);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[0, 1, 2, 1]).unwrap();
    }
    let tex = decode_png_archived_texture(&png_bytes, 1024).unwrap();
    assert_eq!(tex.width, 2);
    assert_eq!(tex.height, 2);
    assert_eq!(tex.payload_format, 0);
    let indexed = tex.indexed.expect("indexed PNG must retain palette");
    assert!(indexed.has_nonopaque_palette_entry);
    assert_eq!(indexed.indices, vec![0, 1, 2, 1]);
    assert_eq!(indexed.palette[0], [10, 20, 30, 255]);
    assert_eq!(indexed.palette[1], [250, 120, 5, 128]);
    assert_eq!(indexed.palette[2], [0, 255, 128, 0]);
    assert_eq!(
        tex.pixels,
        vec![
            [10, 20, 30, 255],
            [250, 120, 5, 128],
            [0, 255, 128, 0],
            [250, 120, 5, 128],
        ]
    );
}

#[test]
fn shipped_enter_lobby_screen_gradients_keep_indexed_palettes() {
    let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return; };
    let textures = std::path::Path::new(&dir).join("Textures");
    for name in [
        b"test/firegradient05".as_slice(),
        b"test/firegradient11".as_slice(),
        b"test/firegradient13".as_slice(),
        b"test/graygradient".as_slice(),
    ] {
        let tex = load_named_texture_source(&textures, name, 64 * 1024 * 1024, 4 * 1024 * 1024)
            .unwrap_or_else(|err| panic!("failed to load {}: {err}", String::from_utf8_lossy(name)));
        let indexed = tex
            .indexed
            .as_ref()
            .unwrap_or_else(|| panic!("{} lost indexed palette (check .7z PNG encoding)", String::from_utf8_lossy(name)));
        assert!(
            indexed.palette.iter().any(|c| c[0] > 128 || c[1] > 128 || c[2] > 128),
            "{} palette unexpectedly all dark",
            String::from_utf8_lossy(name)
        );
    }
}
