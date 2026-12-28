use shinemap::{map::parse_map, slv::compile_bsp, spck::ResourceArchive};
use std::{fs, path::Path, process::Command};

const ROOM: &[u8] = include_bytes!("fixtures/room.map");

#[test]
fn curved_brush_becomes_a_patch_without_collision() {
    let mut room = parse_map(ROOM).unwrap();
    let mut door = parse_map(include_bytes!("fixtures/door.inc")).unwrap();
    let mut brush = door[0].brushes.pop().unwrap();
    for (i, f) in brush.iter_mut().enumerate() {
        f.overrides = Some([256, if i < 4 { 0x4000 } else { 0 }, 0]);
    }
    room[0].brushes.push(brush);
    let bytes = compile_bsp(&room, None).unwrap();
    let surfaces = read(&bytes, "SSurfaces");
    assert_eq!(int(&surfaces, 8), 2);
    assert_eq!((int(&surfaces, 128), int(&surfaces, 132)), (9, 3));
    assert_eq!(read(&bytes, "SBrushes").len(), 6 * 12);
    room[0].brushes.last_mut().unwrap()[0].overrides = Some([256, 0, 0]);
    assert!(
        compile_bsp(&room, None)
            .unwrap_err()
            .contains("curved brush")
    );
}

#[test]
fn tess_size_preserves_primary_face_and_writes_local_indices() {
    use shinemap::slv::{BspOptions, Format, compile_with_options, convert};
    let root = std::env::temp_dir().join(format!("shinemap-tess-{}", std::process::id()));
    let dir = root.join("Textures");
    fs::create_dir_all(&dir).unwrap();
    fs::create_dir_all(root.join("Effectors")).unwrap();
    let script = root.join("Effectors/grid.ses");
    let mut room = parse_map(ROOM).unwrap();
    for face in room[0].brushes.iter_mut().flatten() {
        face.material = if face.material == b"a_city_1/SR1" {
            b"Grid"
        } else {
            b"stone"
        };
    }
    let compile = |format| {
        compile_with_options(
            &room,
            Some(&dir),
            Default::default(),
            BspOptions {
                format,
                ..Default::default()
            },
        )
    };
    fs::write(&script, b".Effector 'grid' ( Params ( TessSize = 64 ) )").unwrap();
    let output = compile(Format::V50).unwrap();
    let converted = convert(&output, Format::V51).unwrap();
    let built = compile(Format::V51).unwrap();
    for key in ["SSurfaces", "SIndexes", "SVertexes"] {
        assert_eq!(read(&converted, key), read(&built, key));
    }
    assert!(
        read(&converted, "STexInfo")
            .windows(5)
            .any(|s| s == b"Grid\0")
    );
    assert!(read(&built, "STexInfo").windows(5).any(|s| s == b"grid\0"));
    let s = read(&output, "SSurfaces");
    assert_eq!(
        [12, 16, 20, 24, 28, 32, 36, 40].map(|i| int(&s, i)),
        [0, 4, 0, 6, 4, 16, 6, 54]
    );
    let indices = read(&output, "SIndexes");
    assert!((6..60).all(|i| (0..16).contains(&int(&indices, i * 4))));
    let v = read(&output, "SVertexes");
    for p in v[4 * 44..20 * 44].as_chunks::<44>().0 {
        assert!(int(p, 20) != 0 && int(p, 24) != 0);
        assert_eq!(&p[28..], &[0; 16]);
    }
    fs::write(&script, b".Effector 'grid' ( Params ( TessSize = 1 ) )").unwrap();
    assert!(
        compile(Format::V50)
            .unwrap_err()
            .contains("TessSize exceeds")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn missing_bare_texture_keeps_finite_legacy_projection() {
    use shinemap::slv::{BspOptions, Format, Stages, compile_with_options};
    let root = std::env::temp_dir().join(format!("shinemap-missing-{}", std::process::id()));
    let dir = root.join("Textures");
    fs::create_dir_all(&dir).unwrap();
    let mut room = parse_map(ROOM).unwrap();
    for face in room[0].brushes.iter_mut().flatten() {
        face.material = b"absent/stone";
    }
    for format in [Format::V50, Format::V51] {
        let build = |assets, legacy_bugs| {
            compile_with_options(
                &room,
                assets,
                Stages::default(),
                BspOptions {
                    format,
                    legacy_bugs,
                    ..Default::default()
                },
            )
        };
        assert!(build(Some(&dir), false).unwrap_err().contains("absent.stx"));
        let bytes = build(Some(&dir), true).unwrap();
        assert_eq!(bytes, build(None, true).unwrap());
        let vertices = read(&bytes, "SVertexes");
        assert_eq!(vertices.len(), 6 * 4 * 44);
        for face in vertices.as_chunks::<176>().0 {
            for offset in [12, 16] {
                let uv = face
                    .as_chunks::<44>()
                    .0
                    .iter()
                    .map(|v| f32::from_bits(int(v, offset) as u32));
                assert!(uv.clone().all(f32::is_finite));
                // 128 units across a wall at scale 0.5 and 64 texels per tile.
                assert_eq!(
                    uv.clone().reduce(f32::max).unwrap() - uv.reduce(f32::min).unwrap(),
                    4.
                );
            }
        }
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn black_flare_keeps_zero_rgb_without_switched_lighting() {
    use shinemap::{
        light::LightOptions,
        slv::{BspOptions, Format, Stages, compile_with_options, relight_with_options},
    };
    let root = std::env::temp_dir().join(format!("shinemap-black-flare-{}", std::process::id()));
    let dir = root.join("Textures");
    fs::create_dir_all(&dir).unwrap();
    fs::create_dir(root.join("Effectors")).unwrap();
    let mut room = parse_map(ROOM).unwrap();
    for face in room[0].brushes.iter_mut().flatten() {
        face.material = if face.material == b"a_city_1/SR1" {
            b"lamp"
        } else {
            b"stone"
        };
    }
    // Wine leaves RGB unwritten at zero peak. The v50 probe lit all six
    // walls from stale RGB. Keep black deterministic even in legacy mode.
    for red in [1, 0] {
        fs::write(
            root.join("Effectors/lamp.ses"),
            format!(
                ".Effector 'glow' ( )\n.Effector 'lamp' (
                ShineMap ( SurfLight = 80 )
                Flare ( Flare = glow Offset = 4 ColorScale = 1 RgbStyle 'Fixed' ({red} 0 0 1) )
            )"
            ),
        )
        .unwrap();
        for format in [Format::V50, Format::V51] {
            for legacy_bugs in [false, true] {
                let light = LightOptions {
                    legacy_bugs,
                    x87: true,
                    ..Default::default()
                };
                let lit = compile_with_options(
                    &room,
                    Some(&dir),
                    Stages {
                        vis: None,
                        light: Some(light),
                    },
                    BspOptions {
                        format,
                        legacy_bugs,
                        ..Default::default()
                    },
                )
                .unwrap();
                let relit = relight_with_options(&lit, light, Some(&dir)).unwrap();
                for bytes in [&lit, &relit] {
                    let surfaces = read(bytes, "SSurfaces");
                    let mut flares = surfaces
                        .as_chunks::<136>()
                        .0
                        .iter()
                        .filter(|s| int(&s[..], 8) == 4);
                    let flare = flares.next().unwrap();
                    assert!(flares.next().is_none());
                    let rgb = [76, 80, 84].map(|i| f32::from_bits(int(flare, i) as u32));
                    assert_eq!(rgb, [red as f32, 0., 0.]);
                    let archive = ResourceArchive::parse(bytes).unwrap();
                    for name in [b"SLStyles".as_slice(), b"SLStyleData"] {
                        let data = archive.read(name, 1 << 20).unwrap();
                        if red == 0 {
                            assert!(data.is_none(), "{format:?} legacy={legacy_bugs}");
                        } else {
                            assert!(!data.unwrap().is_empty(), "{format:?} legacy={legacy_bugs}");
                        }
                    }
                }
            }
        }
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn linked_and_standalone_flares() {
    use shinemap::slv::{Stages, compile_world, relight_with_textures};
    let root = std::env::temp_dir().join(format!("shinemap-flare-{}", std::process::id()));
    let dir = root.join("Textures");
    fs::create_dir_all(&dir).unwrap();
    fs::create_dir_all(root.join("Effectors")).unwrap();
    fs::write(
        root.join("Effectors/lamp.ses"),
        b".Effector 'lamp' (Flare ( Flare = halo RgbStyle 'Fixed' (.9 .5 0 .5) Offset = 4 ))",
    )
    .unwrap();
    // The target may be declared later in a separate SES file.
    fs::write(root.join("Effectors/z.ses"), b".Effector 'halo' ( )").unwrap();
    let mut room = parse_map(ROOM).unwrap();
    for face in room[0].brushes.iter_mut().flatten() {
        face.material = if face.material == b"a_city_1/SR1" {
            b"Lamp"
        } else {
            b"stone"
        };
    }
    room.extend(
        parse_map(br#"{classname map_effect clefname Lamp origin "80 80 80" angle 30}"#).unwrap(),
    );
    let output = compile_world(
        &room,
        Some(&dir),
        Stages {
            vis: Some(Default::default()),
            light: Some(Default::default()),
        },
    )
    .unwrap();
    let surfaces = read(&output, "SSurfaces");
    let records = surfaces.as_chunks::<136>().0;
    let face = records
        .iter()
        .find(|r| int(&r[..], 8) == 1 && int(&r[..], 128) != 0)
        .unwrap();
    let linked = &records[int(face, 128) as usize];
    assert_eq!(int(linked, 0), int(face, 0));
    let effects: Vec<_> = records.iter().filter(|r| int(&r[..], 8) == 4).collect();
    assert_eq!(effects.len(), 2);
    let xyz = |r: &[u8], i: usize| [0, 4, 8].map(|k| f32::from_bits(int(r, i + k) as u32));
    assert_eq!(xyz(effects[0], 64), [80.; 3]);
    assert_eq!(xyz(effects[0], 100), [0., 30., 0.]);
    assert_eq!(xyz(linked, 64), [80., 80., 140.]);
    assert_eq!(xyz(linked, 100), [0., 0., -1.]);
    assert_eq!(int(linked, 132), 129);
    assert_eq!(int(effects[0], 132), 128);
    for r in effects {
        assert_eq!(int(r, 44), -1);
        assert_eq!(xyz(r, 76), [1., 5. / 9., 0.]);
    }
    assert!(!read(&output, "SLStyles").is_empty());
    let relit = relight_with_textures(&output, false, false, Some(&dir)).unwrap();
    assert_eq!(read(&relit, "SLStyles"), read(&output, "SLStyles"));
    assert_eq!(read(&relit, "SSurfaces"), surfaces);
    let unlit = compile_bsp(&room, Some(&dir)).unwrap();
    let standalone = relight_with_textures(&unlit, false, false, Some(&dir)).unwrap();
    assert_eq!(read(&standalone, "SSurfaces"), surfaces);
    for name in ["STexInfo", "SLStyles", "SLStyleData", "SLighting"] {
        assert_eq!(read(&standalone, name), read(&output, name), "{name}");
    }
    let mut with_door = room.clone();
    let mut door = parse_map(include_bytes!("fixtures/door.inc"))
        .unwrap()
        .remove(0);
    for (i, face) in door.brushes[0].iter_mut().enumerate() {
        face.material = if i == 5 { b"Lamp" } else { b"stone" };
    }
    with_door.push(door);
    let bytes = compile_world(
        &with_door,
        Some(&dir),
        Stages {
            vis: None,
            light: Some(Default::default()),
        },
    )
    .unwrap();
    let models = read(&bytes, "SModels");
    let start = int(&models, 56 + 40) as usize;
    assert_eq!(int(&models, 56 + 44), 7);
    let data = read(&bytes, "SSurfaces");
    let records = data.as_chunks::<136>().0;
    assert_eq!(int(&records[start + 5], 128) as usize, start + 6);
    let effect = &records[start + 6];
    assert_eq!(int(effect, 8), 4);
    assert_eq!(int(effect, 132), 130);
    assert_eq!(xyz(effect, 64), [0., 0., 36.]);
    let refs = read(&bytes, "SLeafFaces");
    assert_eq!(int(&refs, refs.len() - 7 * 4) as usize, start + 6);
    let relit = relight_with_textures(&bytes, false, false, Some(&dir)).unwrap();
    assert_eq!(read(&relit, "SSurfaces"), data);
    room.last_mut().unwrap().properties.push((b"angle", b"90"));
    assert!(
        shinemap::slv::update_objects(&output, &room)
            .unwrap_err()
            .contains("rebuild geometry")
    );
    fs::remove_dir_all(root).unwrap();
}
fn read(bytes: &[u8], name: &str) -> Vec<u8> {
    ResourceArchive::parse(bytes)
        .unwrap()
        .read(name.as_bytes(), 1 << 20)
        .unwrap()
        .unwrap()
}
fn int(data: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes(data[offset..offset + 4].try_into().unwrap())
}

#[test]
fn object_edits_recognize_fog_mutating_a_shared_solid_texture() {
    use shinemap::slv::{BspOptions, Format, compile_with_options, update_objects_with_options};
    let dir = std::env::temp_dir().join(format!("shinemap-fog-edit-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let mut room = parse_map(ROOM).unwrap();
    for face in room[0].brushes.iter_mut().flatten() {
        face.material = b"mist";
        face.overrides = Some([1, 0, 0]);
    }
    let mut fog = room[0].brushes[0].clone();
    for (i, face) in fog.iter_mut().enumerate() {
        face.overrides = Some([0x80, 0, 0]);
        if i == 1 {
            for p in &mut face.points {
                p[0] = 80.;
            }
        }
    }
    room[0].brushes.push(fog);
    // A separate NoLightmap record must still require the original flag.
    room[0].brushes[2][0].material = b"other";
    room[0].brushes[2][0].overrides = Some([1, 0x200000, 0]);
    for format in [Format::V50, Format::V51] {
        let options = BspOptions {
            format,
            ..Default::default()
        };
        let base = compile_with_options(&room, Some(&dir), Default::default(), options).unwrap();
        let update = |src: &[_]| update_objects_with_options(&base, src, Some(&dir), options);
        assert!(update(&room).unwrap().bytes == base);
        let mut changed = room.clone();
        changed[0].brushes[0][0].overrides = Some([1, 2, 0]);
        assert!(update(&changed).is_err_and(|e| e.contains("rebuild geometry")));
        let mut changed = room.clone();
        changed[0].brushes[2][0].overrides = Some([1, 0, 0]);
        assert!(update(&changed).is_err_and(|e| e.contains("rebuild geometry")));
        let mut filtered = room.clone();
        for face in filtered[0].brushes.last_mut().unwrap() {
            face.overrides = Some([0x0800_0080, 0, 0]);
        }
        let options = BspOptions {
            no_detail: true,
            ..options
        };
        let base =
            compile_with_options(&filtered, Some(&dir), Default::default(), options).unwrap();
        assert_eq!(read(&base, "SBrushes").len(), 6 * 12);
        assert!(
            update_objects_with_options(&base, &filtered, Some(&dir), options)
                .unwrap()
                .bytes
                == base
        );
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn half_room_fog_splits_walls_and_reverses_the_volume_boundary() {
    let mut entities = parse_map(ROOM).unwrap();
    let mut volume = entities[0].brushes[0].clone();
    for (i, f) in volume.iter_mut().enumerate() {
        f.material = b"mist";
        f.overrides = Some([0xc0, 0x200410, 0]);
        if i == 1 {
            for p in &mut f.points {
                p[0] = 80.;
            }
        }
    }
    entities[0].brushes.push(volume);
    let bytes = compile_bsp(&entities, None).unwrap();
    let fog = read(&bytes, "SFog");
    assert_eq!(fog.len(), 72);
    assert!(fog.starts_with(b"mist\0"));
    assert_eq!(int(&fog, 64), 0);
    assert_eq!(int(&read(&bytes, "SBrushes"), 8), 0x180000c0);
    let surfaces = read(&bytes, "SSurfaces");
    let vertices = read(&bytes, "SVertexes");
    let mut counts = [0; 2];
    for s in surfaces.as_chunks::<136>().0 {
        let inside = int(s, 4) == 0;
        counts[usize::from(inside)] += 1;
        for i in int(s, 12)..int(s, 12) + int(s, 16) {
            let x = f32::from_bits(int(&vertices, i as usize * 44) as u32);
            assert!(if inside { x <= 80. } else { x >= 80. });
        }
    }
    assert_eq!(counts, [6, 6]);
}

#[test]
fn overlapping_fog_creates_unassigned_outside_fragments() {
    use shinemap::slv::{BspOptions, Format, compile_with_options};
    let left = include_str!("fixtures/fog.inc");
    let right = left.replace("( 80 ", "( 160 ").replace(
        "( 0 0 0 ) ( 0 1 0 ) ( 0 0 1 )",
        "( 64 0 0 ) ( 64 1 0 ) ( 64 0 1 )",
    );
    for (first, second, expected) in [
        (
            left,
            right.as_str(),
            [1, 1, 0, 1, 1, 1, 1, 1, 0, 1, 1, 1, 1, 1, -1, -1, -1, -1],
        ),
        (
            right.as_str(),
            left,
            [1, 1, 0, 1, 1, 1, 1, 1, 1, 0, 1, 1, 1, 1, -1, -1, -1, -1],
        ),
    ] {
        let src = include_str!("fixtures/room.map").replacen(
            "}\n}\n{",
            &format!("}}\n{first}{second}\n}}\n{{"),
            1,
        );
        let entities = parse_map(src.as_bytes()).unwrap();
        for format in [Format::V50, Format::V51] {
            let bytes = compile_with_options(
                &entities,
                None,
                Default::default(),
                BspOptions {
                    format,
                    legacy_bugs: true,
                    ..Default::default()
                },
            )
            .unwrap();
            let tags = read(&bytes, "SSurfaces")
                .as_chunks::<136>()
                .0
                .iter()
                .map(|s| int(s, 4))
                .collect::<Vec<_>>();
            assert_eq!(tags, expected);
        }
    }
}

#[test]
fn fogged_effects_precede_split_fragments_and_use_versioned_bounds() {
    use shinemap::slv::{AssetPaths, BspOptions, Format, compile_with_assets};
    let root = std::env::temp_dir().join(format!("shine-fog-effect-{}", std::process::id()));
    let effects = root.join("Effectors");
    fs::create_dir_all(&effects).unwrap();
    fs::write(
        root.join("Effectors/probe.ses"),
        b"
        .Effector 'Probe' ( ClientEffect 'PolyBlend' ()
            ShineMap ( Mins ( -24 -8 -8 ) Maxs ( 24 8 8 ) ) )
        .Effector 'NoStage' ( ShineMap ( NoLightmap ) )
        .Effector 'Glow' ( Flare ( Flare = Probe ) )
    ",
    )
    .unwrap();
    let mut room = include_str!("fixtures/room.map").replacen(
        "}\n}\n{",
        &format!("}}\n{}\n}}\n{{", include_str!("fixtures/fog.inc")),
        1,
    );
    for (name, x) in [
        ("Probe", 48),
        ("Probe", 96),
        ("Probe", 112),
        ("NoStage", 48),
        ("Glow", 112),
    ] {
        room += &format!("\n{{ classname map_effect clefname {name} origin \"{x} 80 64\" }}\n");
    }
    let entities = parse_map(room.as_bytes()).unwrap();
    for (format, expected) in [(Format::V50, [0, -1, -1]), (Format::V51, [0, 0, -1])] {
        let bytes = compile_with_assets(
            &entities,
            AssetPaths {
                effectors: Some(&effects),
                ..Default::default()
            },
            Default::default(),
            BspOptions {
                format,
                legacy_bugs: true,
                ..Default::default()
            },
            None,
            None,
        )
        .unwrap();
        let surfaces = read(&bytes, "SSurfaces");
        let records = surfaces.as_chunks::<136>().0;
        assert_eq!(records.len(), 16);
        assert_eq!(int(&records[11], 8), 4);
        assert!(read(&bytes, "STexInfo").windows(5).any(|s| s == b"Glow\0"));
        for (r, fog) in records[8..11].iter().zip(expected) {
            assert_eq!((int(r, 8), int(r, 4)), (4, fog));
        }
        assert!(read(&bytes, "STexInfo").windows(6).any(|s| s == b"Probe\0"));
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn planar_room_links_geometry_and_collision() {
    let entities = parse_map(ROOM).unwrap();
    let bytes = compile_bsp(&entities, None).unwrap();
    assert_eq!(bytes, compile_bsp(&entities, None).unwrap());
    assert_eq!(int(&read(&bytes, "SModels"), 44), 6);
    assert_eq!(read(&bytes, "SVertexes").len(), 24 * 44);
    assert_eq!(read(&bytes, "SIndexes").len(), 36 * 4);
    let textures = read(&bytes, "STexInfo");
    assert_eq!(textures.len(), 7 * 76);
    assert_eq!(read(&bytes, "SLeafFaces").len(), 6 * 4);
    let sides = read(&bytes, "SBrushSides");
    for (i, s) in read(&bytes, "SSurfaces")
        .as_chunks::<136>()
        .0
        .iter()
        .enumerate()
    {
        let tex = int(s, 0);
        assert_eq!(int(s, 12), i as i32 * 4);
        assert_eq!(int(s, 20), i as i32 * 6);
        assert_eq!(int(s, 44), 0);
        assert_eq!([int(s, 56), int(s, 60)], [9, 9]);
        assert_eq!(int(s, 120), 1);
        assert!(textures[tex as usize * 76 + 40..].starts_with(b"a_city_1/"));
        assert!(
            sides
                .as_chunks::<8>()
                .0
                .iter()
                .any(|side| int(side, 0) == int(s, 124) && int(side, 4) == tex)
        );
    }
}

#[test]
fn split_room_shares_four_faces_between_clusters() {
    let mut entities = parse_map(ROOM).unwrap();
    entities[1]
        .properties
        .iter_mut()
        .find(|(k, _)| *k == b"origin")
        .unwrap()
        .1 = b"10 80 80";
    for face in entities[0].brushes.iter_mut().flatten() {
        for point in &mut face.points {
            point[0] -= 80.;
        }
    }
    let bytes = compile_bsp(&entities, None).unwrap();
    let refs = read(&bytes, "SLeafFaces");
    let mut counts = [0; 6];
    let mut clusters = Vec::new();
    for leaf in &read(&bytes, "SLeafs").as_chunks::<48>().0[1..] {
        if int(leaf, 0) < 0 {
            assert_eq!(int(leaf, 36), 0);
            continue;
        }
        clusters.push(int(leaf, 0));
        let start = int(leaf, 32) as usize;
        assert_eq!(int(leaf, 36), 5);
        for i in start..start + 5 {
            counts[int(&refs, i * 4) as usize] += 1;
        }
    }
    assert_eq!(clusters, [0, 1]);
    counts.sort();
    assert_eq!(counts, [1, 1, 2, 2, 2, 2]);
}

#[test]
fn nodraw_remains_solid_and_material_names_are_bounded() {
    let mut entities = parse_map(ROOM).unwrap();
    entities[0].brushes[0][1].overrides = Some([1, 0x80, 0]);
    let bytes = compile_bsp(&entities, None).unwrap();
    assert_eq!(read(&bytes, "SSurfaces").len(), 5 * 136);
    assert_eq!(read(&bytes, "SBrushes").len(), 6 * 12);
    entities[0].brushes[0][1].material = b"01234567890123456789012345678901";
    assert!(
        compile_bsp(&entities, None)
            .unwrap_err()
            .contains("material name")
    );
}

#[test]
fn bsp_cli_writes_once() {
    let dir = std::env::temp_dir().join(format!("shinemap-draw-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("room.slv");
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_ShineMap"))
            .arg("--output")
            .arg(&path)
            .args(["+bsp", "tests/fixtures/room.map"])
            .output()
            .unwrap()
    };
    assert!(run().status.success());
    assert!(!run().status.success());
    assert_eq!(read(&fs::read(path).unwrap(), "SSurfaces").len(), 6 * 136);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn fractional_ses_light_retains_grid_direction_after_bsp_truncation() {
    use shinemap::slv::{
        AssetPaths, BspOptions, Format, Stages, compile_with_assets, update_objects_with_assets,
    };
    let root = std::env::temp_dir().join(format!("shinemap-fraction-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let assets = AssetPaths {
        effectors: Some(&root),
        ..Default::default()
    };
    let mut entities = parse_map(ROOM).unwrap();
    for face in entities[0].brushes.iter_mut().flatten() {
        face.material = b"lamp";
    }
    let mut group = parse_map(b"{ classname func_group }").unwrap().remove(0);
    group.brushes = entities[0].brushes.split_off(4);
    entities.push(group);
    for (syntax, flag, power) in [
        ("= 0", 0, 0),
        ("= .75", 1, 0),
        ("= -.5", 1, 0),
        ("= '55'", 1, 0),
        ("'55'", 1, 55),
        ("( 55 )", 1, 55),
        ("= 5.5e1lux", 1, 55),
    ] {
        fs::write(
            root.join("lamp.ses"),
            format!(".Effector 'lamp' ( ShineMap ( SurfLight {syntax} ) )"),
        )
        .unwrap();
        for format in [Format::V50, Format::V51] {
            let bsp = BspOptions {
                format,
                legacy_bugs: true,
                ..Default::default()
            };
            let bytes = compile_with_assets(
                &entities,
                assets,
                Stages {
                    light: Some(Default::default()),
                    ..Default::default()
                },
                bsp,
                None,
                None,
            )
            .unwrap();
            let texture = read(&bytes, "STexInfo");
            assert_eq!(
                (int(&texture, 32), int(&texture, 36)),
                (flag, power),
                "{syntax}"
            );
            assert_eq!(
                read(&bytes, "SLighting").iter().any(|&v| v != 0),
                power != 0,
                "{syntax}"
            );
            let grid = read(&bytes, "SGridPoints");
            assert_eq!(
                grid.as_chunks::<8>().0.iter().any(|p| p[7] != 0),
                flag != 0,
                "{format:?} {syntax}"
            );
            let updated = update_objects_with_assets(&bytes, &entities, assets, bsp).unwrap();
            assert!(updated.bytes == bytes);
        }
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn ses_image_selection_and_surface_defaults() {
    let root = std::env::temp_dir().join(format!("shinemap-ses-{}", std::process::id()));
    let textures = root.join("Textures");
    let effects = root.join("Effectors/nested");
    fs::create_dir_all(&textures).unwrap();
    fs::create_dir_all(&effects).unwrap();
    // Wine v50 and v51 resolve duplicate definitions in case-insensitive
    // directory order. Both of these would win under bytewise sorting.
    for path in [root.join("Effectors/Z.ses"), effects.join("Z.ses")] {
        fs::write(
            path,
            b".Effector 'lamp' ( Layer '0' ( Map = missing/wall ) )",
        )
        .unwrap();
    }
    fs::write(
        effects.join("surface.SES"),
        br#"
        // .Effector 'lamp' (ShineMap (SurfLight = 1))
        .Effector 'Lamp' {
            Layer '0' (Map = $lightmap)
            Layer '1' (Map = missing/ignored)
            ShineMap ( NoLightmap /* TransHole */ SurfLight = 55 MapTexture = Test/wall SurfColor (0 0 1) )
        }
    "#,
    )
    .unwrap();
    let mut data = b"SPCK".to_vec();
    for field in [1u32, 0, 1, 20] {
        data.extend(field.to_le_bytes());
    }
    data.extend(b"wall");
    data.resize(84, 0);
    for field in [108i32, 108, -1, -1, 0, 0] {
        data.extend(field.to_le_bytes());
    }
    data.resize(216, 0);
    for (i, v) in [
        (32, 128i32),
        (36, 64),
        (0x50, 1),
        (0x58, 1),
        (0x5c, 123),
        (0x60, 180),
    ] {
        data[108 + i..112 + i].copy_from_slice(&v.to_le_bytes());
    }
    fs::write(textures.join("test.stx"), data).unwrap();
    let mut entities = parse_map(ROOM).unwrap();
    // Missing archive and absent entry both give nonfinite UVs under
    // Wine. Use the same finite projection as an asset-free build.
    for (i, face) in entities[0].brushes.iter_mut().flatten().enumerate() {
        face.material = if i % 2 == 0 {
            b"Test/gone"
        } else {
            b"Absent/wall"
        };
    }
    assert!(compile_bsp(&entities, Some(&textures)).is_err());
    let legacy = |dir| {
        shinemap::slv::compile_with_options(
            &entities,
            dir,
            Default::default(),
            shinemap::slv::BspOptions {
                legacy_bugs: true,
                ..Default::default()
            },
        )
        .unwrap()
    };
    assert_eq!(
        read(&legacy(Some(&textures)), "SVertexes"),
        read(&legacy(None), "SVertexes")
    );
    for f in entities[0].brushes.iter_mut().flatten() {
        f.material = b"Test/wall";
    }
    entities[0].brushes[0][1].material = b"LAMP";
    entities[0].brushes[1][0].overrides = Some([1, 0, 0]);
    let bytes = compile_bsp(&entities, Some(&textures)).unwrap();
    use shinemap::slv::{Stages, compile_world, relight_with_textures};
    let lit = compile_world(
        &entities,
        Some(&textures),
        Stages {
            vis: None,
            light: Some(Default::default()),
        },
    )
    .unwrap();
    let relit = relight_with_textures(&bytes, false, false, Some(&textures)).unwrap();
    let pages = read(&lit, "SLighting");
    assert_eq!(pages, read(&relit, "SLighting"));
    let pixels = pages.as_chunks::<3>().0;
    assert!(pixels.iter().any(|p| p[0] > 0));
    assert!(pixels.iter().any(|p| p[2] > 0));
    assert!(pixels.iter().all(|p| p[1] == 0));
    let check = || {
        shinemap::slv::update_objects_with_options(
            &lit,
            &entities,
            Some(&textures),
            Default::default(),
        )
    };
    check().unwrap();
    fs::write(
        effects.join("surface.SES"),
        b".Effector 'Lamp' { ShineMap ( NoLightmap SurfLight = 56 MapTexture = Test/wall ) }",
    )
    .unwrap();
    assert!(check().is_err());
    fs::remove_dir_all(root).unwrap();
    let tex = read(&bytes, "STexInfo");
    let has = |name: &[u8], flags, value| {
        tex.as_chunks::<76>()
            .0
            .iter()
            .any(|t| t[40..].starts_with(name) && int(t, 32) == flags && int(t, 36) == value)
    };
    assert!(has(b"LAMP", 0x200001, 55));
    assert!(has(b"Test/wall", 1, 123));
    assert!(has(b"Test/wall", 0, 0));
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with a_city_1.stx"]
fn loose_stx_sizes_control_uv_repeats() {
    let root = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap();
    let dir = Path::new(&root).join("Textures");
    let mut entities = parse_map(ROOM).unwrap();
    for f in entities[0].brushes.iter_mut().flatten() {
        f.material = b"A_CITY_1/La1";
    }
    let bytes = compile_bsp(&entities, Some(&dir)).unwrap();
    let vertices = read(&bytes, "SVertexes");
    for face in vertices.as_chunks::<176>().0 {
        for (axis, expected) in [2., 8.].into_iter().enumerate() {
            let values = face
                .as_chunks::<44>()
                .0
                .iter()
                .map(|v| f32::from_bits(int(v, 12 + axis * 4) as u32));
            let span = values.clone().reduce(f32::max).unwrap() - values.reduce(f32::min).unwrap();
            assert_eq!(span, expected);
        }
    }
}
