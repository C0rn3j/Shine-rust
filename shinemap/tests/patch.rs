use shinemap::{
    map::{Patch, parse_map},
    slv::{compile_bsp, update_objects},
    spck::ResourceArchive,
};

const ROOM: &[u8] = include_bytes!("fixtures/room.map");

fn lump(bytes: &[u8], name: &str) -> Vec<u8> {
    ResourceArchive::parse(bytes)
        .unwrap()
        .read(name.as_bytes(), 1 << 20)
        .unwrap()
        .unwrap()
}

fn int(record: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes(record[offset..offset + 4].try_into().unwrap())
}

fn float(record: &[u8], offset: usize) -> f32 {
    f32::from_bits(int(record, offset) as u32)
}

fn patch() -> Patch<'static> {
    parse_map(
        b"{{patchDef2 { arch (3 3 1 77 0) (
        ((32 32 48 -1 0)(32 80 48 -1 1)(32 128 48 -1 2))
        ((80 32 48 0 0)(80 80 112 0 1)(80 128 48 0 2))
        ((128 32 48 1 0)(128 80 48 1 1)(128 128 48 1 2))
    ) }}}",
    )
    .unwrap()
    .remove(0)
    .patches
    .remove(0)
}

#[test]
fn filtered_group_keeps_explicit_patch_between_converted_brushes() {
    use shinemap::slv::{BspOptions, Format, compile_with_options, update_objects_with_options};
    let mut entities = parse_map(ROOM).unwrap();
    let mut group = parse_map(include_bytes!("fixtures/door.inc"))
        .unwrap()
        .remove(0);
    group.properties = vec![(b"classname", b"func_group")];
    let marked = |contents, flags: [i32; 6]| {
        let mut brush = group.brushes[0].clone();
        for (face, flag) in brush.iter_mut().zip(flags) {
            face.overrides = Some([contents, flag, 0]);
        }
        brush
    };
    group.brushes = vec![
        marked(0x08000001, [0; 6]),
        marked(256, [8192, 0, 8192, 0, 32768, 32768]),
        marked(256, [16384, 16384, 16384, 16384, 32768, 32768]),
    ];
    group.patches.push(patch());
    group.patch_brush_counts.push(2);
    entities.push(group);
    for format in [Format::V50, Format::V51] {
        let options = BspOptions {
            format,
            no_detail: true,
            ..Default::default()
        };
        let bytes = compile_with_options(&entities, None, Default::default(), options).unwrap();
        let surfaces = lump(&bytes, "SSurfaces");
        let grids: Vec<_> = surfaces
            .as_chunks::<136>()
            .0
            .iter()
            .filter(|&s| int(s, 8) == 2)
            .collect();
        assert_eq!(grids.len(), 7);
        let vertices = lump(&bytes, "SVertexes");
        let center = int(grids[3], 12) as usize + 4;
        assert_eq!(float(&vertices, center * 44 + 8), 112.);
        let update = update_objects_with_options(&bytes, &entities, None, options).unwrap();
        assert_eq!(update.bytes, bytes);
    }
}

#[test]
fn source_patch_mask_and_value_keep_precision_until_texture_emission() {
    let mut entities = parse_map(ROOM).unwrap();
    let mut grid = patch();
    grid.material = b"ArCh";
    grid.parameters = [16777217., 33.9999999, 77.];
    entities[0].patches.push(grid);
    let text = shinemap::map::write_map(&entities).unwrap();
    let compiled = compile_bsp(&parse_map(&text).unwrap(), None).unwrap();
    let texture = int(&lump(&compiled, "SSurfaces"), 0) as usize;
    let record = &lump(&compiled, "STexInfo")[texture * 76..];
    assert_eq!([int(record, 32), int(record, 36)], [16777217, 33]);
    use shinemap::slv::{BspOptions, Format, compile_with_options};
    let mut reopened = parse_map(&text).unwrap();
    let mut second = reopened[0].patches[0].clone();
    second.material = b"arch";
    reopened[0].patches.push(second);
    let bytes = compile_with_options(
        &reopened,
        None,
        Default::default(),
        BspOptions {
            format: Format::V51,
            ..Default::default()
        },
    )
    .unwrap();
    let surfaces = lump(&bytes, "SSurfaces");
    let index = int(&surfaces, 0);
    assert_eq!(int(&surfaces, 136), index);
    let texture = &lump(&bytes, "STexInfo")[index as usize * 104..];
    assert_eq!([int(texture, 32), int(texture, 36)], [16777217, 33]);
    assert!(texture[40..].starts_with(b"ArCh\0"));
}

#[test]
fn fog_split_preserves_endpoints_and_lighting_on_both_axes() {
    use shinemap::slv::{Stages, compile_world, relight};
    for axis in [0, 1] {
        let mut entities = parse_map(ROOM).unwrap();
        let mut grid = patch();
        for p in &mut grid.points {
            p[2] = p[axis];
        }
        entities[0].patches.push(grid);
        let text = format!(
            "{{{}}}",
            include_str!("fixtures/fog.inc").replace(" 160 )", " 72 )")
        );
        let mut fog = parse_map(text.as_bytes()).unwrap();
        entities[0].brushes.append(&mut fog[0].brushes);
        let bytes = compile_world(
            &entities,
            None,
            Stages {
                vis: None,
                light: Some(Default::default()),
            },
        )
        .unwrap();
        let surfaces = lump(&bytes, "SSurfaces");
        let vertices = lump(&bytes, "SVertexes");
        let mut pieces = Vec::new();
        for s in surfaces
            .as_chunks::<136>()
            .0
            .iter()
            .filter(|s| int(&s[..], 8) == 2)
        {
            assert_eq!([int(s, 128), int(s, 132), int(s, 16)], [3, 3, 9]);
            let first = int(s, 12) as usize;
            let mut heights = Vec::new();
            for v in &vertices.as_chunks::<44>().0[first..first + 9] {
                let z = float(v, 8);
                assert_eq!(z, float(v, axis * 4));
                heights.push(z as i32);
                if z == 72. {
                    let expected = if axis == 0 { -1. / 6. } else { 5. / 6. };
                    assert_eq!(float(v, 12 + axis * 4), expected);
                }
            }
            heights.sort_unstable();
            pieces.push((int(s, 4), heights[0], heights[8]));
        }
        assert_eq!(pieces, [(0, 32, 72), (-1, 72, 128)]);
        update_objects(&bytes, &entities).unwrap();
        entities[0].patches[0].points[4][3] += 0.5;
        assert!(
            update_objects(&bytes, &entities)
                .unwrap_err()
                .contains("patch controls")
        );
        let rebaked = relight(&bytes, false, false).unwrap();
        assert_eq!(lump(&rebaked, "SLighting"), lump(&bytes, "SLighting"));
    }
}

#[test]
fn v51_object_edits_reject_a_second_pivot_subtraction() {
    use shinemap::slv::{BspOptions, Format, compile_with_options, update_objects_with_options};
    let mut entities = parse_map(ROOM).unwrap();
    entities.extend(
        parse_map(
            br#"
            { classname func_group _tb_type _tb_layer _tb_id 1 }
            { classname func_group _tb_type _tb_group _tb_id 2 _tb_layer 1 }
            { classname func_group _tb_type _tb_group _tb_id 3 _tb_group 2 }
            "#,
        )
        .unwrap(),
    );
    entities.extend(parse_map(include_bytes!("fixtures/door.inc")).unwrap());
    let door = entities.last_mut().unwrap();
    door.properties.push((b"_tb_group", b"3"));
    let mut detail = door.brushes[0].clone();
    for face in &mut detail {
        face.overrides = Some([0x08000001, 0, 0]);
    }
    door.brushes.insert(0, detail);
    door.patches.push(patch());
    door.patch_brush_counts.push(1);
    shinemap::map::prepare_build(&mut entities).unwrap();
    for (legacy_bugs, marker) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut entities = entities.clone();
        if marker {
            let door = entities.last_mut().unwrap();
            door.properties.retain(|(k, _)| *k != b"origin");
            let mut pivot = door.brushes[1].clone();
            for face in &mut pivot {
                face.overrides = Some([0x01000000, 0, 0]);
            }
            door.brushes.push(pivot);
        }
        let options = BspOptions {
            format: Format::V51,
            no_detail: true,
            legacy_bugs,
            ..Default::default()
        };
        let base = compile_with_options(&entities, None, Default::default(), options).unwrap();
        let models = lump(&base, "SModels");
        assert_eq!(int(&models, 56 + 52), 1);
        let mut edited = entities.clone();
        edited
            .last_mut()
            .unwrap()
            .properties
            .push((b"targetname", b"outer"));
        let updated = update_objects_with_options(&base, &edited, None, options).unwrap();
        assert_ne!(lump(&base, "SObjects"), lump(&updated.bytes, "SObjects"));
        for key in [
            "SModels",
            "SBrushes",
            "SSurfaces",
            "SVertexes",
            "SLeafFaces",
        ] {
            assert_eq!(lump(&base, key), lump(&updated.bytes, key));
        }
        for p in &mut edited.last_mut().unwrap().patches[0].points {
            for x in &mut p[..3] {
                *x -= 80.;
            }
        }
        assert!(
            update_objects_with_options(&base, &edited, None, options)
                .is_err_and(|e| e.contains("model *1: patch controls"))
        );
    }
}

#[test]
fn patch_only_inline_model_has_local_controls_and_a_synthetic_leaf() {
    use shinemap::slv::{Stages, compile_world, relight};
    let mut entities = parse_map(ROOM).unwrap();
    let mut model = parse_map(br#"{classname func_wall origin "80 80 48"}"#)
        .unwrap()
        .remove(0);
    model.patches.push(patch());
    entities.push(model);
    let bytes = compile_world(
        &entities,
        None,
        Stages {
            vis: None,
            light: Some(Default::default()),
        },
    )
    .unwrap();
    let models = lump(&bytes, "SModels");
    update_objects(&bytes, &entities).unwrap();
    entities.last_mut().unwrap().patches[0].points[4][2] += 8.;
    assert!(
        update_objects(&bytes, &entities)
            .unwrap_err()
            .contains("model *1")
    );
    entities.last_mut().unwrap().patches[0].points[4][2] -= 8.;
    let m = &models[56..];
    assert_eq!(m.len(), 56);
    assert_eq!([float(m, 0), float(m, 4), float(m, 8)], [-48., -48., 0.]);
    assert_eq!([int(m, 40), int(m, 44), int(m, 52)], [6, 1, 0]);
    let leaves = lump(&bytes, "SLeafs");
    let leaf = &leaves[(!int(m, 36)) as usize * 48..];
    assert_eq!(int(leaf, 36), 1);
    assert_eq!(
        int(&lump(&bytes, "SLeafFaces"), int(leaf, 32) as usize * 4),
        6
    );
    let surfaces = lump(&bytes, "SSurfaces");
    let s = &surfaces[6 * 136..];
    assert_eq!(int(s, 8), 2);
    assert_eq!(int(s, 44), 0);
    assert_eq!(
        float(&lump(&bytes, "SVertexes"), int(s, 12) as usize * 44),
        -48.
    );
    assert_eq!(
        lump(&relight(&bytes, false, false).unwrap(), "SLighting"),
        lump(&bytes, "SLighting")
    );
}

#[test]
fn object_edits_check_patch_count_material_and_controls_in_both_versions() {
    use shinemap::slv::{BspOptions, Format, Stages, compile_with_options};
    for format in [Format::V50, Format::V51] {
        let mut entities = parse_map(ROOM).unwrap();
        entities[0].patches.push(patch());
        let options = BspOptions {
            format,
            ..Default::default()
        };
        let base = compile_with_options(&entities, None, Stages::default(), options).unwrap();
        update_objects(&base, &entities).unwrap();
        entities[0].patches[0].material = b"ARCH";
        assert_eq!(
            update_objects(&base, &entities).is_ok(),
            format == Format::V51
        );
        entities[0].patches[0].material = b"other";
        assert!(update_objects(&base, &entities).is_err());
        entities[0].patches[0] = patch();
        entities[0].patches[0].points[4][2] -= 1.;
        assert!(update_objects(&base, &entities).is_err());
        entities[0].patches.clear();
        assert!(update_objects(&base, &entities).is_err());
    }
}

#[test]
fn curved_controls_keep_normalized_uvs_and_white_vertices() {
    let mut entities = parse_map(ROOM).unwrap();
    entities[0].patches.push(patch());
    let bytes = compile_bsp(&entities, None).unwrap();
    assert_eq!(int(&lump(&bytes, "SModels"), 44), 7);
    let surfaces = lump(&bytes, "SSurfaces");
    assert_eq!(surfaces.len(), 7 * 136);
    let s = &surfaces[..136];
    assert_eq!(
        [4, 8, 12, 16, 20, 24, 44, 120, 128, 132].map(|i| int(s, i)),
        [-1, 2, 0, 9, 0, 0, 0, 1, 3, 3]
    );
    assert_eq!(
        [76, 80, 84, 88, 92, 96].map(|i| float(s, i)),
        [32., 32., 48., 128., 128., 112.]
    );
    let textures = lump(&bytes, "STexInfo");
    let tex = &textures[int(s, 0) as usize * 76..];
    assert!(tex[40..].starts_with(b"arch\0"));
    assert_eq!([int(tex, 32), int(tex, 36)], [1, 77]);
    let vertices = lump(&bytes, "SVertexes");
    let grid = &vertices[..9 * 44];
    assert_eq!(grid.len(), 9 * 44);
    for (i, v) in grid.as_chunks::<44>().0.iter().enumerate() {
        assert_eq!(
            [0, 4, 8, 12, 16].map(|k| float(v, k)),
            entities[0].patches[0].points[i]
        );
        assert_eq!(int(v, 40), -1);
        assert!(float(v, 36) > 0.9);
    }
    assert!(float(grid, 28) < 0.);
    assert_eq!(lump(&bytes, "SIndexes").len(), 36 * 4);
    assert_eq!(lump(&bytes, "SLeafFaces").len(), 7 * 4);
}

fn split_room() -> Vec<shinemap::map::Entity<'static>> {
    let mut entities = parse_map(ROOM).unwrap();
    entities[1]
        .properties
        .iter_mut()
        .find(|p| p.0 == b"origin")
        .unwrap()
        .1 = b"10 80 80";
    for p in entities[0]
        .brushes
        .iter_mut()
        .flatten()
        .flat_map(|f| &mut f.points)
    {
        p[0] -= 80.;
    }
    entities
}

#[test]
fn leaf_filter_subdivides_before_visiting_controls() {
    let mut entities = split_room();
    let mut grid = patch();
    // The middle control crosses x=0, but after subdivision every sample
    // lies at x <= -5. A control-hull test would mark both clusters.
    for (i, p) in grid.points.iter_mut().enumerate() {
        p[0] = [-20., 10., -20.][i % 3];
    }
    entities[0].patches.push(grid);
    let bytes = compile_bsp(&entities, None).unwrap();
    let refs = lump(&bytes, "SLeafFaces");
    assert_eq!(
        refs.as_chunks::<4>()
            .0
            .iter()
            .filter(|v| int(*v, 0) == 0)
            .count(),
        1
    );
}

#[test]
fn connected_grids_share_lod_bounds_but_only_link_their_own_clusters() {
    let mut entities = split_room();
    for (start, step) in [(-40., 40.), (40., 10.)] {
        let mut grid = patch();
        for (i, p) in grid.points.iter_mut().enumerate() {
            p[0] = start + step * (i % 3) as f32;
        }
        entities[0].patches.push(grid);
    }
    let bytes = compile_bsp(&entities, None).unwrap();
    let surfaces = lump(&bytes, "SSurfaces");
    assert_eq!(lump(&bytes, "STexInfo").len(), 8 * 76);
    for s in surfaces[..2 * 136].as_chunks::<136>().0 {
        assert_eq!([float(s, 76), float(s, 88)], [-40., 60.]);
    }
    let refs = lump(&bytes, "SLeafFaces");
    let mut counts = [0; 8];
    for leaf in lump(&bytes, "SLeafs").as_chunks::<48>().0.iter().skip(1) {
        let start = int(leaf, 32) as usize;
        let count = int(leaf, 36) as usize;
        if int(leaf, 0) < 0 {
            assert_eq!(count, 0);
            continue;
        }
        let ids: Vec<_> = (start..start + count)
            .map(|k| int(&refs, k * 4) as usize)
            .collect();
        assert!(ids.windows(2).all(|pair| pair[0] > pair[1]));
        for id in ids {
            counts[id] += 1;
        }
    }
    assert_eq!(counts[..2], [1, 2]);
    counts[2..].sort();
    assert_eq!(counts[2..], [1, 1, 2, 2, 2, 2]);
}

#[test]
fn repeated_patches_keep_separate_pre_override_texture_indices() {
    use shinemap::slv::{BspOptions, Format, compile_with_options, update_objects_with_options};
    use std::fs;
    let root = std::env::temp_dir().join(format!("shinemap-patch-ids-{}", std::process::id()));
    let dir = root.join("Textures");
    fs::create_dir_all(&dir).unwrap();
    fs::create_dir(root.join("Effectors")).unwrap();
    write_stone(&dir, 128, 0);
    fs::write(
        root.join("Effectors/demo.ses"),
        b".Effector 'stone/arch' ( ShineMap ( NoLightmap ) )\n",
    )
    .unwrap();
    let mut entities = parse_map(ROOM).unwrap();
    let world = &mut entities[0];
    for face in world.brushes.iter_mut().flatten() {
        face.material = b"stone";
    }
    let mut grid = patch();
    grid.material = b"stone/arch";
    grid.parameters = [0., 33., 0.];
    world.patches = vec![grid; 3];
    world.patch_brush_counts = vec![world.brushes.len(); 3];
    for format in [Format::V50, Format::V51] {
        let bsp = BspOptions {
            format,
            ..Default::default()
        };
        let bytes = compile_with_options(&entities, Some(&dir), Default::default(), bsp).unwrap();
        let surfaces = lump(&bytes, "SSurfaces");
        let ids: Vec<_> = surfaces
            .as_chunks::<136>()
            .0
            .iter()
            .filter(|&s| int(s, 8) == 2)
            .map(|s| int(s, 0))
            .collect();
        assert_eq!(ids.len(), 3);
        assert_eq!(ids, [ids[2] + 2, ids[2] + 1, ids[2]]);
        let updated = update_objects_with_options(&bytes, &entities, Some(&dir), bsp).unwrap();
        assert_eq!(updated.bytes, bytes);
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn patch_light_power_is_resolved_after_texture_lookup() {
    use shinemap::slv::{BspOptions, Format, compile_with_options, update_objects_with_options};
    use std::fs;
    let root = std::env::temp_dir().join(format!("shinemap-patch-power-{}", std::process::id()));
    let dir = root.join("Textures");
    fs::create_dir_all(&dir).unwrap();
    fs::create_dir(root.join("Effectors")).unwrap();
    write_stone(&dir, 128, 0);
    let mut entities = parse_map(ROOM).unwrap();
    for face in entities[0].brushes.iter_mut().flatten() {
        face.material = b"stone";
    }
    let mut grid = patch();
    grid.material = b"stone/arch";
    entities[0].patches = vec![grid; 2];
    entities[0].patch_brush_counts = vec![entities[0].brushes.len(); 2];
    // Serial Wine v50/v51. A fractional emission sets SURF_LIGHT but
    // truncates to zero; only an explicit source light defaults to 200.
    for (power, mask, value, expected, shared) in [
        ("55", 0, 33, [1, 55], false),
        ("0.5", 0, 0, [1, 0], false),
        ("55", 1, 0, [1, 200], false),
        ("55", 1, 33, [1, 33], true),
        ("0", 0, 33, [0, 0], false),
    ] {
        fs::write(
            root.join("Effectors/demo.ses"),
            format!(".Effector 'stone/arch' ( ShineMap ( SurfLight = {power} ) )\n"),
        )
        .unwrap();
        for p in &mut entities[0].patches {
            p.parameters = [mask as f64, value as f64, 0.];
        }
        for format in [Format::V50, Format::V51] {
            let bsp = BspOptions {
                format,
                legacy_bugs: true,
                ..Default::default()
            };
            let bytes =
                compile_with_options(&entities, Some(&dir), Default::default(), bsp).unwrap();
            let surfaces = lump(&bytes, "SSurfaces");
            let textures = lump(&bytes, "STexInfo");
            let stride = if format == Format::V50 { 76 } else { 104 };
            let ids = [int(&surfaces, 0), int(&surfaces, 136)];
            assert_eq!(ids[0] == ids[1], shared);
            for id in ids {
                let record = &textures[id as usize * stride..];
                assert_eq!([int(record, 32), int(record, 36)], expected);
            }
            assert_eq!(
                update_objects_with_options(&bytes, &entities, Some(&dir), bsp)
                    .unwrap()
                    .bytes,
                bytes
            );
        }
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn patch_defaults_use_stx_flags_without_rescaling_uvs() {
    let mut entities = parse_map(ROOM).unwrap();
    for face in entities[0].brushes.iter_mut().flatten() {
        face.material = b"stone";
    }
    let mut grid = patch();
    grid.material = b"STONE/arch";
    grid.parameters = [0., 33., 0.];
    entities[0].patches.push(grid);

    let dir = std::env::temp_dir().join(format!("shinemap-patch-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    write_stone(&dir, 128, 0x400);
    let compiled = compile_bsp(&entities, Some(&dir)).unwrap();
    let check = || {
        shinemap::slv::update_objects_with_options(
            &compiled,
            &entities,
            Some(&dir),
            Default::default(),
        )
    };
    check().unwrap();
    write_stone(&dir, 128, 0x200000);
    assert!(check().is_err());
    std::fs::remove_dir_all(dir).unwrap();
    let texture = int(&lump(&compiled, "SSurfaces"), 0) as usize;
    let record = &lump(&compiled, "STexInfo")[texture * 76..];
    assert_eq!([int(record, 32), int(record, 36)], [0x400, 33]);
    assert_eq!(float(&lump(&compiled, "SVertexes"), 12), -1.);
}

fn write_stone(dir: &std::path::Path, width: i32, flags: i32) {
    // One uncompressed, 108-byte STX header in an SPCK v1 archive.
    let mut bytes = b"SPCK".to_vec();
    for field in [1u32, 0, 1, 20] {
        bytes.extend(field.to_le_bytes());
    }
    bytes.extend(b"Arch");
    bytes.resize(84, 0);
    for field in [108i32, 108, -1, -1, 0, 0] {
        bytes.extend(field.to_le_bytes());
    }
    bytes.resize(216, 0);
    for (offset, value) in [(32, width), (36, 64), (0x50, flags), (0x5c, 99)] {
        bytes[108 + offset..112 + offset].copy_from_slice(&value.to_le_bytes());
    }
    std::fs::write(dir.join("Stone.StX"), bytes).unwrap();
}

#[test]
fn animated_layer_uses_first_frame_and_nodraw_allows_an_absent_marker() {
    use std::fs;
    let root = std::env::temp_dir().join(format!("shinemap-sequence-{}", std::process::id()));
    let dir = root.join("Textures");
    fs::create_dir_all(&dir).unwrap();
    fs::create_dir(root.join("Effectors")).unwrap();
    write_stone(&dir, 128, 0);
    let path = dir.join("Stone.StX");
    let mut stx = fs::read(&path).unwrap();
    stx[20..27].copy_from_slice(b"site01w");
    fs::write(path, stx).unwrap();
    fs::write(
        root.join("Effectors/demo.ses"),
        br#"
        .Effector 'stone/site' (
            Layer '0' ( Map = $lightmap )
            Layer '1' ( Sequence ( Maps = stone/site##01_10w Time = 0.5 Loop ) )
            Layer '2' ( Map = env/Chrome TexGen = Environment )
        )
        .Effector 'stone/caulk' ( ShineMap ( NoDraw NoLightmap ) )
    "#,
    )
    .unwrap();
    let mut entities = parse_map(ROOM).unwrap();
    for face in entities[0].brushes.iter_mut().flatten() {
        face.material = b"stone/site";
    }
    let animated = compile_bsp(&entities, Some(&dir)).unwrap();
    for face in entities[0].brushes.iter_mut().flatten() {
        face.material = b"stone/site01w";
        face.overrides = Some([1, 0, 0]);
    }
    let direct = compile_bsp(&entities, Some(&dir)).unwrap();
    assert_eq!(lump(&animated, "SVertexes"), lump(&direct, "SVertexes"));
    entities[0].brushes[0][0].material = b"stone/caulk";
    compile_bsp(&entities, Some(&dir)).unwrap();
    entities[0].brushes[0][0].material = b"stone/missing";
    assert!(
        compile_bsp(&entities, Some(&dir))
            .unwrap_err()
            .contains("stone/missing")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn generated_curve_uvs_follow_the_supplied_texture_dimensions() {
    let mut entities = parse_map(ROOM).unwrap();
    for f in entities[0].brushes.iter_mut().flatten() {
        f.material = b"stone";
    }
    let mut cylinder = parse_map(include_bytes!("fixtures/door.inc")).unwrap()[0]
        .brushes
        .remove(0);
    for (i, f) in cylinder.iter_mut().enumerate() {
        f.material = b"stone/arch";
        f.overrides = Some([256, if i < 4 { 0x4000 } else { 0 }, 0]);
    }
    entities[0].brushes.push(cylinder);
    let dir = std::env::temp_dir().join(format!("shinemap-curve-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    write_stone(&dir, 128, 0);
    let bytes = compile_bsp(&entities, Some(&dir)).unwrap();
    let check = || {
        shinemap::slv::update_objects_with_options(
            &bytes,
            &entities,
            Some(&dir),
            Default::default(),
        )
    };
    check().unwrap();
    write_stone(&dir, 256, 0);
    assert!(check().is_err());
    // No directory means there is no evidence for the original UV scale.
    update_objects(&bytes, &entities).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_invalid_control_grids() {
    for width in [1, 2, 4, 67] {
        let mut entities = parse_map(ROOM).unwrap();
        let mut grid = patch();
        grid.width = width;
        grid.points.resize(width * 3, [0.; 5]);
        entities[0].patches.push(grid);
        assert!(
            compile_bsp(&entities, None)
                .unwrap_err()
                .contains("patch dimensions")
        );
    }
}
