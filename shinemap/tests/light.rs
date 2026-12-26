use shinemap::{
    map::{Entity, parse_map},
    slv::{Stages, compile_world},
    spck::ResourceArchive,
};
use std::collections::BTreeMap;

const ROOM: &[u8] = include_bytes!("fixtures/room.map");
type Lumps = BTreeMap<&'static str, Vec<u8>>;

fn room(extra: &'static [u8]) -> Vec<Entity<'static>> {
    let mut entities = parse_map(ROOM).unwrap();
    if !extra.is_empty() {
        entities.extend(parse_map(extra).unwrap());
    }
    entities
}

fn lit(e: &[Entity<'_>], wide: bool, no_trace: bool) -> Lumps {
    let bytes = compile_world(
        e,
        None,
        Stages {
            vis: None,
            light: Some((wide, no_trace).into()),
        },
    )
    .unwrap();
    let file = ResourceArchive::parse(&bytes).unwrap();
    [
        "SSurfaces",
        "SVertexes",
        "SLighting",
        "SGridPoints",
        "SLStyles",
        "SLStyleData",
    ]
    .into_iter()
    .filter_map(|name| {
        file.read(name.as_bytes(), 1 << 20)
            .unwrap()
            .map(|data| (name, data))
    })
    .collect()
}
fn word(s: &[u8], i: usize) -> usize {
    u32::from_le_bytes(s[i..i + 4].try_into().unwrap()) as usize
}
fn float(s: &[u8], i: usize) -> f32 {
    f32::from_bits(word(s, i) as u32)
}
fn floor(l: &Lumps) -> &[u8] {
    l["SSurfaces"]
        .as_chunks::<136>()
        .0
        .iter()
        .filter(|s| float(&s[..], 108) == 1.)
        .min_by(|a, b| float(&a[..], 72).total_cmp(&float(&b[..], 72)))
        .unwrap()
}
fn pixel(l: &Lumps, s: &[u8], x: usize, y: usize) -> [u8; 3] {
    let off = ((word(s, 44) * 128 + word(s, 52) + y) * 128 + word(s, 48) + x) * 3;
    l["SLighting"][off..off + 3].try_into().unwrap()
}

#[test]
fn room_projection_point_falloff_vertex_and_grid() {
    let entities = room(br#"{ classname light origin "80 80 80" light 40 _color "4 2 0" }"#);
    let l = lit(&entities, false, false);
    let s = floor(&l);
    assert_eq!(l["SLighting"].len(), 49152);
    assert_eq!([word(s, 56), word(s, 60)], [9, 9]);
    assert_eq!(
        [64, 68, 72, 76, 80, 84, 88, 92, 96].map(|i| float(s, i)),
        [16., 16., 16., 16., 0., 0., 0., 16., 0.]
    );
    // Sample one unit off the floor: 40*7500 / 63^2.
    assert_eq!(pixel(&l, s, 4, 4), [75, 37, 0]);
    let first = word(s, 12) * 44;
    for v in l["SVertexes"][first..first + 4 * 44].as_chunks::<44>().0 {
        assert_eq!(&v[40..], [14, 7, 0, 255]);
        for i in 0..2 {
            assert_eq!(
                float(v, 20 + i * 4) * 128.,
                word(s, 48 + i * 4) as f32 + 0.5 + (float(v, i * 4) - 16.) / 16.
            );
        }
    }
    let grid = &l["SGridPoints"];
    assert_eq!(grid.len(), 3 * 3 * 2 * 8);
    let i = (9 + 3 + 1) * 8;
    assert_eq!(&grid[i..i + 6], &[26, 13, 0, 106, 53, 0]);
    assert_eq!(grid[i + 7], 31);
    let wide = lit(&entities, true, false);
    assert!(pixel(&wide, floor(&wide), 4, 4)[0] < 75);
    assert_eq!(wide["SGridPoints"], *grid);
}

#[test]
fn grouped_style_crop_and_grid_exclusion() {
    let e = room(
        br#"{ classname light origin "80 80 80" light 1 targetname switch }
                      { classname Light_spot origin "80 80 80" light 1 targetname SWITCH }"#,
    );
    let l = lit(&e, false, false);
    assert!(l["SLighting"].iter().all(|&b| b == 0));
    assert_eq!(l["SLStyles"].len(), 6 * 24);
    for (s, r) in l["SSurfaces"]
        .as_chunks::<136>()
        .0
        .iter()
        .zip(l["SLStyles"].as_chunks::<24>().0)
    {
        assert_eq!(word(s, 112), 1);
        assert_eq!(word(r, 0), 32);
        assert!(word(r, 12) < word(s, 56));
        assert!(word(r, 16) < word(s, 60));
    }
    assert!(l["SLStyleData"].contains(&3));
    assert!(
        l["SGridPoints"]
            .as_chunks::<8>()
            .0
            .iter()
            .all(|p| p[..6] == [0; 6])
    );
}

#[test]
fn bsp_shadow_and_no_trace() {
    let shadow_map = |e: &[Entity<'_>], no_surface_trace| {
        let bytes = compile_world(
            e,
            None,
            Stages {
                vis: None,
                light: Some(shinemap::light::LightOptions {
                    no_surface_trace,
                    x87: true,
                    ..Default::default()
                }),
            },
        )
        .unwrap();
        ResourceArchive::parse(&bytes)
            .unwrap()
            .read(b"SLighting", 1 << 20)
            .unwrap()
            .unwrap()
    };
    let mut e = room(br#"{ classname light origin "112 80 80" light 100 }"#);
    let mut obstacle = parse_map(ROOM).unwrap()[0].brushes.remove(0);
    for face in &mut obstacle {
        for p in &mut face.points {
            p[0] += 64.;
            p[1] = p[1] * 0.5 + 40.;
            p[2] *= 0.6;
        }
    }
    e[0].brushes.push(obstacle);
    let dark = lit(&e, false, false);
    let bright = lit(&e, false, true);
    // Original v50 +light -threads 1: even this structural brush
    // occludes two additional RGB samples compared with -nosurf.
    for (no_surface_trace, expected) in [(false, 0x9d3c1ee062a2af59), (true, 0xfe813906ab6e6831)] {
        let hash = shadow_map(&e, no_surface_trace)
            .iter()
            .fold(0xcbf29ce484222325u64, |h, &b| {
                (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
            });
        assert_eq!(hash, expected);
    }
    assert_eq!(pixel(&dark, floor(&dark), 1, 4), [0; 3]);
    assert!(pixel(&bright, floor(&bright), 1, 4)[0] > 0);
    assert_eq!(dark["SGridPoints"], bright["SGridPoints"]);
    for face in e[0].brushes.last_mut().unwrap() {
        face.overrides = Some([0x0800_0001, 0, 0]);
    }
    let detail = lit(&e, false, false);
    assert_eq!(pixel(&detail, floor(&detail), 1, 4), [0; 3]);
    assert_ne!(shadow_map(&e, true), shadow_map(&e, false));
}

#[test]
fn portable_v50_style_threshold_keeps_the_default_and_legacy_rules() {
    use shinemap::{light::LightOptions, slv::relight_with_options};
    let e = room(
        br#"{ classname light origin "45 52 96" light 4 style 3 }
        { classname light origin "45 52 96" light 60 }"#,
    );
    let base = compile_world(
        &e,
        None,
        Stages {
            vis: None,
            light: None,
        },
    )
    .unwrap();
    let bake = |styles_min, legacy_bugs| {
        relight_with_options(
            &base,
            LightOptions {
                styles_min,
                legacy_bugs,
                ..Default::default()
            },
            None,
        )
    };
    let default = bake(None, false).unwrap();
    assert!(default == bake(Some(0), false).unwrap());
    let cropped = bake(Some(100), false).unwrap();
    let read = |data: &[u8], name: &[u8]| {
        ResourceArchive::parse(data)
            .unwrap()
            .read(name, 1 << 20)
            .unwrap()
    };
    assert!(read(&default, b"SLStyles").is_some());
    assert!(read(&cropped, b"SLStyles").is_none());
    assert!(read(&default, b"SLighting") == read(&cropped, b"SLighting"));
    assert!(bake(Some(5), true).unwrap_err().contains("-stylesmin"));
}

#[test]
fn v51_sample_size_sets_layout_and_styles_min_only_crops_styles() {
    use shinemap::light::LightOptions;
    use shinemap::slv::{BspOptions, Format, compile_with_options, relight_with_options};
    let e = room(
        br#"{ classname light origin "45 52 96" light 4 style 3 }
        { classname light origin "45 52 96" light 60 }"#,
    );
    let options = LightOptions {
        sample_size: Some(8),
        styles_min: Some(0),
        ..Default::default()
    };
    let bytes = compile_with_options(
        &e,
        None,
        Stages {
            vis: None,
            light: Some(options),
        },
        BspOptions {
            format: Format::V51,
            lm_resolution: Some(32),
            ..Default::default()
        },
    )
    .unwrap();
    let relit = relight_with_options(
        &bytes,
        LightOptions {
            sample_size: Some(32),
            styles_min: Some(100),
            ..options
        },
        None,
    )
    .unwrap();
    let read = |data: &[u8], name: &[u8]| {
        ResourceArchive::parse(data)
            .unwrap()
            .read(name, 1 << 20)
            .unwrap()
    };
    assert_eq!(word(&read(&bytes, b"SSurfaces").unwrap(), 56), 17);
    assert!(read(&bytes, b"SLStyles").is_some());
    assert!(read(&relit, b"SLStyles").is_none());
    assert!(read(&relit, b"SLStyleData").is_none());
    for name in ["SLighting", "SGridPoints", "SVertexes"] {
        assert!(
            read(&bytes, name.as_bytes()) == read(&relit, name.as_bytes()),
            "{name}"
        );
    }
}

#[test]
fn area_emitter_and_sunlight() {
    let mut e = room(b"");
    e[0].brushes[5][4].overrides = Some([1, 1, 200]);
    let l = lit(&e, false, false);
    assert!(pixel(&l, floor(&l), 4, 4)[0] > 0);
    e[0].brushes[5][4].overrides = Some([1, 4, 0]);
    e[0].properties.push((b"sunorg", b"0 0 1"));
    e[0].properties.push((b"suncolor", b"20 60 100"));
    let l = lit(&e, false, false);
    assert_eq!(pixel(&l, floor(&l), 4, 4), [20, 60, 100]);
}

#[test]
fn v51_skipped_passes_keep_bsp_or_previous_samples() {
    use shinemap::light::LightOptions;
    use shinemap::slv::{BspOptions, Format, compile_with_options, relight_with_options};
    let entities = room(br#"{ classname light origin "80 80 80" light 40 }"#);
    let build = |format, light| {
        compile_with_options(
            &entities,
            None,
            Stages { vis: None, light },
            BspOptions {
                format,
                ..Default::default()
            },
        )
    };
    let skip = LightOptions {
        no_grid: true,
        no_vertex: true,
        ..Default::default()
    };
    assert!(build(Format::V50, Some(skip)).unwrap_err().contains("v51"));
    let bsp = build(Format::V51, None).unwrap();
    let lit = build(Format::V51, Some(Default::default())).unwrap();
    let partial = build(Format::V51, Some(skip)).unwrap();
    let read = |bytes: &[u8], name: &[u8]| {
        ResourceArchive::parse(bytes)
            .unwrap()
            .read(name, 1 << 20)
            .unwrap()
            .unwrap()
    };
    assert_eq!(read(&partial, b"SVertexes"), read(&bsp, b"SVertexes"));
    assert_eq!(
        read(&partial, b"SGridPoints"),
        vec![0; read(&lit, b"SGridPoints").len()]
    );
    assert!(read(&lit, b"SGridPoints").iter().any(|&v| v != 0));
    assert_eq!(read(&partial, b"SLighting"), read(&lit, b"SLighting"));
    assert!(relight_with_options(&lit, skip, None).unwrap() == lit);
}

#[test]
fn standalone_light_updates_sky_power_without_touching_other_texture_fields() {
    use shinemap::slv::{BspOptions, Format, compile_with_options, relight, update_objects};
    let mut entities = room(b"");
    entities[0].brushes[5][4].overrides = Some([1, 4, 0]);
    entities[0].properties.push((b"skycolor", b"30 40 0"));
    let textures = |bytes: &[u8]| {
        ResourceArchive::parse(bytes)
            .unwrap()
            .read(b"STexInfo", 1 << 20)
            .unwrap()
            .unwrap()
    };
    for (format, stride) in [(Format::V50, 76), (Format::V51, 104)] {
        let options = BspOptions {
            format,
            ..Default::default()
        };
        let bsp = compile_with_options(&entities, None, Stages::default(), options).unwrap();
        let relit = relight(&bsp, false, false).unwrap();
        let mut expected = textures(&bsp);
        let sky = expected
            .chunks_exact_mut(stride)
            .find(|t| word(t, 32) & 4 != 0)
            .unwrap();
        assert_eq!(word(sky, 36), 0);
        sky[36..40].copy_from_slice(&50i32.to_le_bytes());
        assert_eq!(textures(&relit), expected);
        assert!(relight(&relit, false, false).unwrap() == relit);
        assert!(update_objects(&relit, &entities).unwrap() == relit);
    }
}

#[test]
fn sky_effector_defaults_and_world_overrides_survive_relighting() {
    use std::fs;
    let root = std::env::temp_dir().join(format!("shinemap-sky-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let textures = root.join("Textures");
    fs::create_dir(&textures).unwrap();
    fs::create_dir(root.join("Effectors")).unwrap();
    let script = root.join("Effectors/sky.ses");
    let mut e = room(b"");
    for face in e[0].brushes.iter_mut().flatten() {
        face.material = b"stone";
    }
    let ceiling = &mut e[0].brushes[5][4];
    ceiling.material = b"Day";
    ceiling.overrides = Some([1, 4, 0]);
    let bake = |entities: &[Entity<'_>], settings: &str| {
        fs::write(
            &script,
            format!(".Effector 'day' ( ShineMap ( {settings} ) )"),
        )
        .unwrap();
        let bytes = compile_world(
            entities,
            Some(&textures),
            Stages {
                vis: None,
                light: Some(Default::default()),
            },
        )
        .unwrap();
        let relit =
            shinemap::slv::relight_with_textures(&bytes, false, false, Some(&textures)).unwrap();
        assert!(bytes == relit);
        let file = ResourceArchive::parse(&bytes).unwrap();
        let lumps = ["SSurfaces", "SLighting"]
            .into_iter()
            .map(|name| (name, file.read(name.as_bytes(), 1 << 20).unwrap().unwrap()))
            .collect();
        pixel(&lumps, floor(&lumps), 4, 4)
    };
    let sun = "SunParms = '1 3 5 100 0 90'";
    assert_eq!(bake(&e, sun), [20, 60, 100]);
    assert_eq!(bake(&e, "NoSkyLight SunParms (1 3 5 100 0 90)"), [0; 3]);
    e[0].properties.push((b"suncolor", b"32 64 96"));
    assert_eq!(bake(&e, sun), [32, 64, 96]);
    e[0].properties.pop();
    let diffuse = "SurfLight = 80 SurfColor (0 1 0)";
    let green = bake(&e, diffuse);
    assert!(green[1] > 0 && green[0] == 0 && green[2] == 0);
    e[0].properties.push((b"skycolor", b"80 0 0"));
    assert_eq!(bake(&e, diffuse), [green[1], 0, 0]);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn spot_cone_is_surface_only_and_linear_light_uses_distance() {
    let e = room(
        br#"{ classname light origin "80 80 80" light 40 target aim radius 16 }
                      { classname info_null origin "80 80 17" targetname aim }"#,
    );
    let l = lit(&e, false, false);
    assert_eq!(pixel(&l, floor(&l), 4, 4), [75; 3]);
    assert_eq!(pixel(&l, floor(&l), 6, 4), [0; 3]);
    let p = room(br#"{ classname light origin "80 80 80" light 40 }"#);
    assert_eq!(l["SGridPoints"], lit(&p, false, false)["SGridPoints"]);
    let linear = room(br#"{ classname light origin "80 80 80" light 100 spawnflags 8 }"#);
    let l = lit(&linear, false, false);
    assert_eq!(pixel(&l, floor(&l), 4, 4), [30; 3]);
}

#[test]
fn atlas_rollover_and_unmapped_faces() {
    let mut e = room(b"");
    // At 8x scale, each interior rectangle is 65x65, so two cannot
    // share a 128x128 page.
    for face in e[0].brushes.iter_mut().flatten() {
        for p in &mut face.points {
            *p = p.map(|x| x * 8.);
        }
    }
    e[1].properties.push((b"origin", b"640 640 640"));
    e[0].brushes[0][1].overrides = Some([1, 0x200000, 0]);
    e[0].properties.push((b"ambient", b"30"));
    e[0].properties.push((b"_color", b"0.5 0 1"));
    let l = lit(&e, false, false);
    let mut pages: Vec<_> = l["SSurfaces"]
        .as_chunks::<136>()
        .0
        .iter()
        .map(|s| word(s, 44))
        .collect();
    pages.sort_unstable();
    assert_eq!(pages, [0, 1, 2, 3, 4, u32::MAX as usize]);
    assert_eq!(l["SLighting"].len(), 5 * 49152);
    assert_eq!(pixel(&l, floor(&l), 32, 32), [15, 0, 30]);
}

fn canopy() -> shinemap::map::Patch<'static> {
    let mut points = Vec::new();
    for y in [48., 80., 112.] {
        for x in [32., 80., 128.] {
            let z = if x == 80. && y == 80. { 96. } else { 64. };
            points.push([x, y, z, x / 32., y / 32.]);
        }
    }
    shinemap::map::Patch {
        projection: None,
        width: 3,
        height: 3,
        material: b"canopy",
        parameters: [0.; 3],
        points,
    }
}

#[test]
fn parallel_grid_and_patch_styles_match_serial_archive() {
    let mut e = room(
        br#"{ classname light origin "80 80 120" light 40 }
        { classname light origin "48 48 120" light 80 style 3 }
        { classname light origin "96 96 100" light 10 style 4 }"#,
    );
    e[0].patches.push(canopy());
    // More than one grid batch, plus independently baked style rectangles.
    for face in e[0].brushes.iter_mut().flatten() {
        for p in &mut face.points {
            *p = p.map(|x| 80. + (x - 80.) * 4.);
        }
    }
    let build = |n| {
        let workers = shinemap::Workers::new(n).unwrap();
        let options = shinemap::light::LightOptions {
            workers,
            sampling: shinemap::light::Sampling::ExtraWide,
            ..Default::default()
        };
        compile_world(
            &e,
            None,
            Stages {
                vis: Some(shinemap::vis::VisOptions {
                    workers,
                    ..Default::default()
                }),
                light: Some(options),
            },
        )
        .unwrap()
    };
    let serial = build(1);
    let archive = ResourceArchive::parse(&serial).unwrap();
    assert!(
        archive
            .read(b"SGridPoints", 1 << 20)
            .unwrap()
            .unwrap()
            .len()
            > 128 * 8
    );
    assert!(archive.find(b"SLStyles").is_some());
    for n in [2, 4, 16] {
        assert!(serial == build(n), "archive changed with {n} workers");
    }
}

fn patch_surface(l: &Lumps) -> &[u8] {
    l["SSurfaces"]
        .as_chunks::<136>()
        .0
        .iter()
        .find(|s| word(&s[..], 8) == 2)
        .unwrap()
}

#[test]
fn curved_lightmap_preserves_lod_bounds_and_maps_control_ordinals() {
    let mut e = room(
        br#"{ classname light origin "80 80 120" light 10 _color "1 0 0" }
                         { classname light origin "80 80 120" light 5 style 3 _color "0 1 0" }"#,
    );
    e[0].patches.push(canopy());
    let l = lit(&e, false, false);
    let s = patch_surface(&l);
    assert_eq!([56, 60, 112, 128, 132].map(|i| word(s, i)), [9, 5, 1, 3, 3]);
    assert_eq!(
        [76, 80, 84, 88, 92, 96].map(|i| float(s, i)),
        [32., 48., 64., 128., 112., 96.]
    );
    // Smoothed center is at z=72, then offset one unit along the normal.
    assert_eq!(pixel(&l, s, 4, 2), [33, 0, 0]);
    let start = word(s, 12) * 44;
    for (i, v) in l["SVertexes"][start..start + 9 * 44]
        .as_chunks::<44>()
        .0
        .iter()
        .enumerate()
    {
        assert_eq!(
            [0, 4, 8, 12, 16].map(|k| float(v, k)),
            e[0].patches[0].points[i]
        );
        assert_eq!(
            float(v, 20) * 128.,
            (word(s, 48) + 4 * (i % 3)) as f32 + 0.5
        );
        assert_eq!(
            float(v, 24) * 128.,
            (word(s, 52) + 2 * (i / 3)) as f32 + 0.5
        );
        assert_eq!(&v[41..], [0, 0, 255]);
    }
    assert_eq!(pixel(&l, floor(&l), 4, 4), [0; 3]);
    let untraced = lit(&e, false, true);
    assert!(pixel(&untraced, floor(&untraced), 4, 4)[0] > 0);
    let wide = lit(&e, true, false);
    let center = pixel(&wide, patch_surface(&wide), 4, 2)[0];
    assert!((1..33).contains(&center));
    assert_eq!(wide["SGridPoints"], l["SGridPoints"]);
}

#[test]
fn unmapped_emissive_patch_lights_ceiling_and_grid() {
    let mut e = room(b"");
    let mut patch = canopy();
    patch.parameters = [0x200001 as f64, 200., 0.];
    e[0].patches.push(patch);
    let l = lit(&e, false, false);
    let s = patch_surface(&l);
    assert_eq!(word(s, 44), u32::MAX as usize);
    assert_eq!(float(s, 96), 96.);
    let ceiling = l["SSurfaces"]
        .as_chunks::<136>()
        .0
        .iter()
        .find(|s| float(&s[..], 108) == -1.)
        .unwrap();
    assert!(pixel(&l, ceiling, 4, 4)[0] > 0);
    assert!(l["SGridPoints"].as_chunks::<8>().0.iter().any(|g| g[3] > 0));
}

#[test]
fn unequal_patch_spans_and_translucent_shadow_bypass() {
    let mut e = room(br#"{ classname light origin "80 80 120" light 10 }"#);
    let mut patch = canopy();
    patch.width = 5;
    patch.points.clear();
    for y in [64., 80., 96.] {
        for x in [24., 32., 40., 88., 136.] {
            patch.points.push([x, y, 64., 0., 0.]);
        }
    }
    patch.parameters[0] = 0x10 as f64;
    e[0].patches.push(patch);
    let l = lit(&e, false, false);
    let s = patch_surface(&l);
    assert_eq!([word(s, 56), word(s, 60)], [11, 3]);
    let first = word(s, 12) * 44;
    for (i, column) in [0, 1, 2, 6, 10].into_iter().enumerate() {
        assert_eq!(
            float(&l["SVertexes"], first + i * 44 + 20) * 128.,
            (word(s, 48) + column) as f32 + 0.5
        );
    }
    assert!(pixel(&l, floor(&l), 4, 4)[0] > 0);
}
