use shinemap::bsp::visible::RebuiltWorld;
use shinemap::{
    bsp::{
        Node, World,
        portals::{Flood, line_file},
    },
    map::{Face, parse_map},
};

fn block(lo: [f32; 3], hi: [f32; 3]) -> Vec<Face<'static>> {
    let mut faces = parse_map(include_bytes!("fixtures/brush.map"))
        .unwrap()
        .remove(0)
        .brushes
        .remove(0);
    for face in &mut faces {
        face.overrides = None;
        for point in &mut face.points {
            for i in 0..3 {
                point[i] = if point[i] == 0. { lo[i] } else { hi[i] };
            }
        }
    }
    faces
}

#[test]
fn versioned_brush_flags_match_wine_leaf_links_and_fog() {
    use shinemap::{
        slv::{BspOptions, Format, compile_with_options},
        spck::ResourceArchive,
    };
    let room = include_str!("fixtures/room.map").replace("80 80 80", "32 80 80");
    for (format, contents, flags, stored, links) in [
        // Ladder contents survive solid inference, player clip, water
        // and detail classification in both versions.
        (Format::V50, 0x2000_0000, 0, 0x2000_0001, 20),
        (Format::V51, 0x2000_0000, 0, 0x2000_0001, 20),
        (Format::V50, 0x2001_0000, 0, 0x2801_0000, 6),
        (Format::V51, 0x2001_0000, 0, 0x2801_0000, 6),
        (Format::V50, 0x2000_0020, 0, 0x2000_0020, 20),
        (Format::V51, 0x2000_0020, 0, 0x2000_0020, 20),
        (Format::V50, 0x2800_0001, 0, 0x2800_0001, 10),
        (Format::V51, 0x2800_0001, 0, 0x2800_0001, 10),
        (Format::V50, 0x1000_0000, 0, 0x1000_0001, 20),
        (Format::V51, 0x1000_0000, 0, 0x1800_0001, 10),
        (Format::V50, i32::MIN, 0, i32::MIN | 1, 20),
        (Format::V51, i32::MIN, 0, i32::MIN, 20),
        (Format::V50, 1, 0x400, 0x0800_0081, 20),
        (Format::V51, 1, 0x400, 0x81, 26),
    ] {
        let mut entities = parse_map(room.as_bytes()).unwrap();
        let mut wall = block([64., 32., 16.], [80., 112., 144.]);
        for (i, face) in wall.iter_mut().enumerate() {
            face.material = b"a_city_1/Vil1";
            face.overrides = Some([contents, if i < 2 { flags } else { 0 }, 0]);
        }
        entities[0].brushes.push(wall);
        let output = compile_with_options(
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
        let archive = ResourceArchive::parse(&output).unwrap();
        let lump = |name: &[u8]| archive.read(name, 1 << 20).unwrap().unwrap();
        assert_eq!(&lump(b"SBrushes")[8..12], &stored.to_le_bytes());
        assert_eq!(lump(b"SLeafFaces").len(), links * 4);
        if flags == 0x400 {
            let fog = lump(b"SFog");
            assert_eq!(&fog[68..], &3i32.to_le_bytes());
            // Only the two flagged sides produce reversed surfaces.
            let surfaces = lump(b"SSurfaces");
            assert_eq!(surfaces.len(), 20 * 136);
            let fogged: Vec<_> = surfaces
                .as_chunks::<136>()
                .0
                .iter()
                .enumerate()
                .filter_map(|(i, s)| (s[4..8] == [0; 4]).then_some(i))
                .collect();
            assert_eq!(fogged, [1, 3, 6, 7]);
        }
    }
}

#[test]
fn shallow_slope_keeps_inverse_normal_and_stored_bevel_height() {
    use shinemap::{
        slv::{BspOptions, Format, Stages, compile_with_options},
        spck::ResourceArchive,
    };
    let mut entities = parse_map(include_bytes!("fixtures/room.map")).unwrap();
    let mut brush = block([32.; 3], [64.; 3]);
    brush[5].points = [[32., 32., 65.515], [32., 64., 65.51502], [64., 32., 57.781]];
    for face in &mut brush {
        face.material = b"a_city_1/Vil1";
    }
    entities[0].brushes.push(brush);
    for format in [Format::V50, Format::V51] {
        let output = compile_with_options(
            &entities,
            None,
            Stages::default(),
            BspOptions {
                format,
                ..Default::default()
            },
        )
        .unwrap();
        let archive = ResourceArchive::parse(&output).unwrap();
        let planes = archive.read(b"SPlanes", 1024).unwrap().unwrap();
        // Both Wine compilers clear only the rendered direction's Y.
        let value = |plane: usize, offset: usize| {
            let i = plane * 20 + offset;
            f32::from_le_bytes(planes[i..i + 4].try_into().unwrap())
        };
        assert_eq!(planes.len(), 38 * 20);
        assert_eq!(value(34, 4).to_bits(), 0);
        assert_eq!(value(35, 4), 6.952385e-7);
        assert_eq!(value(36, 12), 65.51503);
    }
}

#[test]
fn adjacent_walls_match_wine_surface_and_vertex_order() {
    use shinemap::{
        slv::{BspOptions, Format, Stages, compile_with_options},
        spck::ResourceArchive,
    };
    let room = include_str!("fixtures/room.map")
        .replace("stone", "a_city_1/Vil1")
        .replace("80 80 80", "32 80 80");
    let detail = 1 << 27;
    for (gap, offset, rise, contents, v50, v51) in [
        (0., 0., 0., 1, 0x693f9894c9934cfc, 0x693f9894c9934cfc),
        (0., 4., 0., 1, 0x2a9df06508e66807, 0x2a9df06508e66807),
        (0., 4., 0., detail, 0x9f58efb95fb1a620, 0xe4d838283ae43620),
        (0., 4., 11., detail, 0x1c0fb92a8a13f290, 0x978ea1f063470b60),
        (0.05, 0., 0., 1, 0x4e8dddf1ff4d109e, 0x4e8dddf1ff4d109e),
        (0.125, 0., 0., 1, 0x84b90488e0dee49e, 0x84b90488e0dee49e),
        (-0.125, 0., 0., 1, 0x0516efc530dcb55e, 0x0d4575e89027f87e),
        (-8., 0., 0., 1, 0x25f0e6b12cf76b5a, 0xdd3b6b0f29cec37a),
    ] {
        let mut entities = parse_map(room.as_bytes()).unwrap();
        for (x, lo, hi) in [(64., 32., 72.), (64. + offset, 72. + gap, 112.)] {
            let r = x + 16.;
            let mut wall = block([x, lo, 16.], [r, hi, 144.]);
            wall[0].points = [[x, 0., 0.], [x + rise, 128., 0.], [x, 0., 1.]];
            wall[1].points = [[r, 0., 0.], [r, 0., 1.], [r + rise, 128., 0.]];
            for f in &mut wall {
                f.material = b"a_city_1/Vil1";
                f.texture = [0., 0., 0., 1., 1.];
                f.overrides = Some([contents, 0, 0]);
            }
            entities[0].brushes.push(wall);
        }
        for (format, expected) in [(Format::V50, v50), (Format::V51, v51)] {
            let bsp = BspOptions {
                format,
                legacy_bugs: true,
                ..Default::default()
            };
            let bytes = compile_with_options(&entities, None, Stages::default(), bsp).unwrap();
            let archive = ResourceArchive::parse(&bytes).unwrap();
            // Include topology, draw ranges and XYZ without requiring the STX dimensions.
            let mut hash = 0xcbf29ce484222325u64;
            for (name, stride, count) in [
                ("SNodes", 1, 1),
                ("SLeafs", 1, 1),
                ("SSurfaces", 136, 28),
                ("SVertexes", 44, 12),
                ("SIndexes", 1, 1),
            ] {
                let data = archive.read(name.as_bytes(), 1 << 20).unwrap().unwrap();
                for record in data.chunks(stride) {
                    for &b in &record[..count] {
                        hash = (hash ^ u64::from(b)).wrapping_mul(0x100000001b3);
                    }
                }
            }
            assert_eq!(
                hash, expected,
                "{format:?} gap={gap} offset={offset} rise={rise}"
            );
        }
    }
}

fn root(world: &World) -> shinemap::brush::Plane {
    let Node::Split { plane, .. } = world.nodes[0] else {
        panic!("missing root split")
    };
    world.planes.planes()[plane as usize]
}

#[test]
fn cube_ties_and_priorities() {
    let mut cube = block([0.; 3], [64.; 3]);
    let world = World::build(std::slice::from_ref(&cube)).unwrap();
    assert_eq!(world.nodes.len(), 13);
    assert_eq!(root(&world).normal, [0., 0., 1.]);
    assert_eq!(root(&world).distance, 64.);
    assert!(world.leaf_at([32.; 3]).unwrap().opaque);
    assert!(!world.leaf_at([32., 32., 65.]).unwrap().opaque);
    cube[2].overrides = Some([1, 0x100, 0]);
    cube[0].overrides = Some([1, 0x20, 0]);
    assert_eq!(root(&World::build(&[cube]).unwrap()).normal, [1., 0., 0.]);
}

#[test]
fn grid_cuts_crossing_brush_in_both_axes() {
    let world = World::build(&[block([-64., 960., 0.], [64., 1088., 64.])]).unwrap();
    assert_eq!(root(&world).normal, [1., 0., 0.]);
    assert_eq!(root(&world).distance, 0.);
    for x in [-32., 32.] {
        for y in [1000., 1050.] {
            let leaf = world.leaf_at([x, y, 32.]).unwrap();
            assert!(leaf.opaque);
            assert_eq!(leaf.brushes, [0]);
            assert!(!world.leaf_at([x, y, 80.]).unwrap().opaque);
        }
    }
    assert_eq!(
        world
            .nodes
            .iter()
            .filter(|n| matches!(n,Node::Leaf(l) if l.opaque))
            .count(),
        4
    );
}

fn room() -> Vec<Vec<Face<'static>>> {
    let mut walls = Vec::new();
    for axis in 0..3 {
        for start in [0., 144.] {
            let mut lo = [0.; 3];
            let mut hi = [160.; 3];
            lo[axis] = start;
            hi[axis] = start + 16.;
            walls.push(block(lo, hi));
        }
    }
    walls
}

fn grid_hall(
    room: &str,
    x: f32,
    width: f32,
    slope: f32,
    contents: i32,
) -> Vec<shinemap::map::Entity<'_>> {
    let mut entities = parse_map(room.as_bytes()).unwrap();
    for (left, right, lo, hi, rise, hint, kind) in [
        (x, x + width, 16., 65., slope, 0x20, contents),
        (x, x + width, 95., 144., slope, 0x100, contents),
        (2044., 2052., 16., 89., 0., 0x100, 1),
    ] {
        let mut wall = block([left, lo, 16.], [right, hi, 144.]);
        wall[0].points = [[left, 0., 0.], [left + rise, 128., 0.], [left, 0., 1.]];
        wall[1].points = [[right, 0., 0.], [right, 0., 1.], [right + rise, 128., 0.]];
        for (i, face) in wall.iter_mut().enumerate() {
            face.material = b"a_city_1/Vil1";
            face.overrides = Some([kind, if i < 2 { hint } else { 0 }, 0]);
        }
        entities[0].brushes.push(wall);
    }
    entities
}

fn long_room() -> String {
    include_str!("fixtures/room.map")
        .replace("(144 ", "(2200 ")
        .replace("(160 ", "(2216 ")
}

#[test]
fn sealed_grid_halls_retain_wine_first_pass_without_a_seed() {
    use shinemap::{
        slv::{BspOptions, Format, compile_with_options},
        spck::ResourceArchive,
    };
    // The spawn is inside the west wall. Neither compiler fills outside
    // or rebuilds, so this exposes the tree used for the initial flood.
    let room = long_room()
        .replace("80 80 80", "8 80 80")
        .replace("stone", "a_city_1/Vil1");
    for (x, width, slope, contents, v50, v51) in [
        (1020., 8., 0., 1, 0x90e7827d1571b711, 0x371a3b0aea5e123b),
        (1012., 8., 23., 1, 0x5252bf4c16c86386, 0x670644331da5bf2b),
        (
            1023.875,
            0.25,
            0.,
            1,
            0xd8de273777041c39,
            0x35e4a0a71d43089e,
        ),
        (1020., 8., 0., 65536, 0x6d25bbd5000de070, 0x9247a013ed6b0bcc),
        (1020., 8., 0., 32, 0xe13a35b73b675991, 0xa67c617f60395d2b),
    ] {
        let entities = grid_hall(&room, x, width, slope, contents);
        for (format, expected) in [(Format::V50, v50), (Format::V51, v51)] {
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
            let archive = ResourceArchive::parse(&bytes).unwrap();
            let hash = ["SNodes", "SLeafs", "SLeafBrushes"]
                .into_iter()
                .flat_map(|key| archive.read(key.as_bytes(), 1 << 20).unwrap().unwrap())
                .fold(0xcbf29ce484222325u64, |h, b| {
                    (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
                });
            assert_eq!(hash, expected, "{format:?} x={x} contents={contents}");
        }
    }
}

#[test]
fn mixed_hints_at_grid_splits_match_wine_portals() {
    use shinemap::slv::{Format, build_portals};
    let room = long_room();
    for (x, width, slope, contents, v50, v51) in [
        (1020., 8., 0., 1, 0x2e7318412bc0814c, 0xf0e232c77a865ae0),
        (1024., 8., 0., 1, 0xfca8a22cf0e57a18, 0x49f3d69fd20665a0),
        (1016., 8., 0., 1, 0xf80a5a2ffe1b8ccc, 0xd37604ea2bd6cc0d),
        (1012., 8., 23., 1, 0x5e0270eb0169643b, 0x44a301f5d2548b06),
        (1008., 8., 32., 1, 0x02a431aaf5ac9e23, 0x7ae7691dec25a365),
        (1023., 0.5, 0., 1, 0xc0603f52a2001f1c, 0x66fdd62670f77904),
        (
            1023.875,
            0.25,
            0.,
            1,
            0x62ace3a2e8e62f6e,
            0x14a6925c0b6bc014,
        ),
        (
            1020.,
            8.,
            0.,
            0x08000001,
            0x34df50212990a662,
            0x3902fd1a59da3309,
        ),
        (1020., 8., 0., 65536, 0x34df50212990a662, 0x3902fd1a59da3309),
        (
            1020.,
            8.,
            0.,
            0x08000000,
            0x34df50212990a662,
            0x3902fd1a59da3309,
        ),
        (1020., 8., 0., 32, 0x2e7318412bc0814c, 0xf0e232c77a865ae0),
    ] {
        let entities = grid_hall(&room, x, width, slope, contents);
        for (format, expected) in [(Format::V50, v50), (Format::V51, v51)] {
            let world = build_portals(&entities, None, format).unwrap();
            let text = match format {
                Format::V50 => world.portal_file(),
                Format::V51 => world.sprt_file(),
            }
            .unwrap()
            .replace('\n', "\r\n");
            let hash = |bytes: &[u8]| {
                bytes.iter().fold(0xcbf29ce484222325u64, |h, &b| {
                    (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
                })
            };
            assert_eq!(
                hash(text.as_bytes()),
                expected,
                "{format:?} x={x} width={width} contents={contents}"
            );
            // Single-worker original +vis on the same sidecars. The v51
            // original crashes on the zero-portal quarter-unit case.
            let vis_hash = match (world.clusters, format) {
                (1, Format::V51) => continue,
                (5, _) => 0x6009c0cf910b3787,
                (6, _) => 0x1049a91a4a59d2e7,
                (7, _) => 0x5b449387b0292ed5,
                (8, Format::V51) => 0xac3f4185a81974fd,
                (9, Format::V51) => 0x0f9e23d590872670,
                (9, Format::V50) => 0x2d54dfe389218c60,
                _ => panic!("unexpected cluster count"),
            };
            let visibility = shinemap::vis::compile(&text, world.clusters, false, false).unwrap();
            assert_eq!(hash(&visibility), vis_hash);
        }
    }
}

#[test]
fn v51_split_hints_survive_portal_fragmentation() {
    for flags in [0, 0x20, 0x100] {
        let mut entities = parse_map(b"{classname worldspawn}{origin \"32 32 80\"}").unwrap();
        entities[0].brushes = room();
        entities[0]
            .brushes
            .push(block([64., 16., 16.], [96., 112., 144.]));
        for side in entities[0].brushes.iter_mut().flatten() {
            side.overrides = Some([1, flags, 0]);
        }
        let level = RebuiltWorld::build_v51(&entities).unwrap();
        let text = level.sprt_file().unwrap();
        assert!(!level.portals.is_empty());
        for line in text.lines().skip(4).take(level.portals.len()) {
            assert_eq!(
                line.split_whitespace().nth(3),
                Some(if flags == 0 { "0" } else { "1" })
            );
        }
        assert_eq!(
            shinemap::vis::compile(&text, level.clusters, false, false).unwrap(),
            shinemap::vis::compile(&level.portal_file().unwrap(), level.clusters, false, false)
                .unwrap()
        );
    }
}

#[test]
fn second_pass_keeps_only_inner_faces() {
    let mut entities = parse_map(b"{classname worldspawn}{origin \"80 80 80\"}").unwrap();
    entities[0].brushes = room();
    let result = RebuiltWorld::build(&entities).unwrap();
    assert_eq!(result.faces.len(), 6);
    for face in &result.faces {
        assert_eq!(face.points.len(), 4);
        assert!(face.points.iter().flatten().all(|&x| x == 16. || x == 144.));
    }
    assert_eq!(result.world.nodes.len(), 13);
    assert_eq!(result.areas, 1);
    assert_eq!(result.portal_file().unwrap(), "PRT1\n1\n0\n");
    entities[0].brushes.pop();
    assert!(
        RebuiltWorld::build(&entities)
            .err()
            .unwrap()
            .contains("leak")
    );
}

#[test]
fn split_room_merges_fragments_and_exports_one_portal() {
    let mut entities = parse_map(b"{classname worldspawn}{origin \"10 80 80\"}").unwrap();
    entities[0].brushes = room();
    for face in entities[0].brushes.iter_mut().flatten() {
        for point in &mut face.points {
            point[0] -= 80.;
        }
    }
    let result = RebuiltWorld::build(&entities).unwrap();
    assert_eq!(result.faces.len(), 6);
    assert!(result.faces.iter().all(|f| f.points.len() == 4));
    assert_eq!(result.areas, 1);
    assert_eq!(
        result.world.leaf_at([10., 80., 80.]).unwrap().cluster,
        Some(0)
    );
    assert_eq!(
        result.world.leaf_at([-10., 80., 80.]).unwrap().cluster,
        Some(1)
    );
    let text = result.portal_file().unwrap();
    assert!(text.starts_with("PRT1\n2\n1\n4 0 1 "), "{text}");
    for y in [16, 144] {
        for z in [16, 144] {
            assert!(text.contains(&format!("(0 {y} {z} )")));
        }
    }
}

#[test]
fn u_corridor_hides_the_other_arm() {
    let mut entities = parse_map(b"{classname worldspawn}{origin \"32 32 80\"}").unwrap();
    entities[0].brushes = room();
    entities[0]
        .brushes
        .push(block([64., 16., 16.], [96., 112., 144.]));
    let level = RebuiltWorld::build(&entities).unwrap();
    let cluster = |x, y| level.world.leaf_at([x, y, 80.]).unwrap().cluster.unwrap();
    let left = cluster(32., 32.);
    let right = cluster(128., 32.);
    let spt = level.portal_file().unwrap();
    assert!(level.clusters <= 8);
    for no_sort in [false, true] {
        let data = shinemap::vis::compile(&spt, level.clusters, false, no_sort).unwrap();
        let visible = |a: usize, b: usize| {
            let pos = 4 + 8 * a;
            let row = u32::from_le_bytes(data[pos..pos + 4].try_into().unwrap()) as usize;
            data[row] & (1 << b) != 0
        };
        assert!(!visible(left, right) && !visible(right, left), "{spt}");
        assert!(visible(left, cluster(32., 128.)) && visible(right, cluster(128., 128.)));
        assert!(visible(cluster(32., 128.), cluster(128., 128.)));
    }
}

#[test]
fn groups_seal_world_and_area_portals_get_styles_without_inline_models() {
    use shinemap::slv::{compile_bsp, object_text};
    let mut entities=parse_map(br#"{classname worldspawn}{origin "40 80 80"}{classname func_group}{classname func_areaportal style 99}"#).unwrap();
    entities[2].brushes = room();
    entities[3]
        .brushes
        .push(block([76., 16., 16.], [84., 144., 144.]));
    let bytes = compile_bsp(&entities, None).unwrap();
    let text = String::from_utf8(object_text(&bytes).unwrap()).unwrap();
    assert!(text.contains("\"style\" \"1\""));
    assert!(!text.contains("\"model\""));
    let mut extra = entities.clone();
    extra[3]
        .brushes
        .push(block([100., 16., 16.], [108., 144., 144.]));
    assert!(
        compile_bsp(&extra, None)
            .unwrap_err()
            .contains("exactly one brush")
    );
    shinemap::map::move_world_geometry(&mut entities).unwrap();
    let level = RebuiltWorld::build(&entities).unwrap();
    assert_eq!(level.areas, 2);
    assert_eq!(level.portal_areas[&6], [0, 1]);
}

#[test]
fn area_portal_separates_floods_but_retains_vis_links() {
    let mut entities = parse_map(b"{classname worldspawn}{origin \"40 80 80\"}").unwrap();
    entities[0].brushes = room();
    let mut divider = block([76., 16., 16.], [84., 144., 144.]);
    for face in &mut divider {
        face.overrides = Some([0x1000_8000, 0, 0]);
    }
    entities[0].brushes.push(divider);
    let result = RebuiltWorld::build(&entities).unwrap();
    assert_eq!(
        (result.areas, result.clusters, result.portals.len()),
        (2, 3, 2)
    );
    assert_eq!(result.portal_areas[&6], [0, 1]);
    assert_ne!(
        result.world.leaf_at([40., 80., 80.]).unwrap().area,
        result.world.leaf_at([120., 80., 80.]).unwrap().area
    );
    assert!(result.portal_file().unwrap().starts_with("PRT1\n3\n2\n"));
}

#[test]
fn detail_reaches_leaf_without_blocking_cluster() {
    let mut entities = parse_map(b"{classname worldspawn}{origin \"80 80 80\"}").unwrap();
    entities[0].brushes = room();
    let mut clip = block([32.; 3], [48.; 3]);
    clip[0].overrides = Some([0x10000, 0, 0]);
    entities[0].brushes.push(clip);
    let result = RebuiltWorld::build(&entities).unwrap();
    let leaf = result.world.leaf_at([40.; 3]).unwrap();
    assert_eq!(leaf.brushes, [6]);
    assert!(!leaf.opaque);
    assert_eq!(leaf.cluster, Some(0));
    assert_eq!(result.faces.len(), 6);
}

#[test]
fn room_walls_enclose_empty_space() {
    let world = World::build(&room()).unwrap();
    assert!(!world.leaf_at([80.; 3]).unwrap().opaque);
    for axis in 0..3 {
        for d in [8., 152.] {
            let mut p = [80.; 3];
            p[axis] = d;
            assert!(world.leaf_at(p).unwrap().opaque);
        }
    }
    assert_eq!(world.leaf_at([8.; 3]).unwrap().brushes, [0, 2, 4]);
}

#[test]
fn sealed_room_fills_only_outside() {
    let mut world = World::build(&room()).unwrap();
    let portals = world.portals().unwrap();
    let entities =
        parse_map(b"{classname worldspawn}{classname info_player_start origin \"80 80 80\"}")
            .unwrap();
    assert!(!world.leaf_at([-1.; 3]).unwrap().opaque);
    assert!(
        matches!(world.flood(&portals,&entities).unwrap(),Flood::Sealed{inside:1,filled} if filled>0)
    );
    assert!(world.leaf_at([-1.; 3]).unwrap().opaque);
    assert!(!world.leaf_at([80.; 3]).unwrap().opaque);
}

#[test]
fn missing_ceiling_leaks_to_seed() {
    let mut walls = room();
    walls.pop();
    let mut world = World::build(&walls).unwrap();
    let portals = world.portals().unwrap();
    let entities =
        parse_map(b"{classname worldspawn}{classname info_player_start origin \"80 80 80\"}")
            .unwrap();
    let Flood::Leak { entity, trail } = world.flood(&portals, &entities).unwrap() else {
        panic!("expected leak")
    };
    assert_eq!(entity, 1);
    // The path can leave through any exterior face above the walls.
    assert!(trail[0].iter().any(|&v| v == -8. || v == 168.));
    assert!(trail.iter().any(|p| p[2] == 160.
        && p[0] > 16.
        && p[0] < 144.
        && p[1] > 16.
        && p[1] < 144.));
    assert!(line_file(&trail).ends_with("80.000000 80.000000 80.000000\n"));
    assert!(!world.leaf_at([-1.; 3]).unwrap().opaque);
}

#[test]
fn original_leak_trails_follow_seed_and_portal_order() {
    use shinemap::slv::{Format, check_leaks};
    // Both Wine compilers: forkab, forkba and same. The two exits
    // straddle the central wall; reversing the seeds changes the route.
    for format in [Format::V50, Format::V51] {
        for (origins, expected) in [
            (
                ["-84 85 32", "88 -85 48"],
                vec![
                    [152., -76., 64.],
                    [144., -96., 64.],
                    [0., -96., 64.],
                    [-16., -88., 64.],
                    [-72., 0., 64.],
                    [-84., 85., 32.],
                ],
            ),
            (
                ["88 -85 48", "-84 85 32"],
                vec![
                    [152., 76., 64.],
                    [144., 96., 64.],
                    [0., 96., 64.],
                    [-16., 88., 64.],
                    [-72., 0., 64.],
                    [-16., -88., 64.],
                    [0., -96., 64.],
                    [88., -85., 48.],
                ],
            ),
        ] {
            let src = format!(
                "{{classname worldspawn}}{{classname info_player_deathmatch origin \"{}\"}}{{classname info_player_deathmatch origin \"{}\"}}",
                origins[0], origins[1]
            );
            let mut entities = parse_map(src.as_bytes()).unwrap();
            entities[0].brushes = vec![
                block([-144., -144., -16.], [144., 144., 0.]),
                block([-144., -144., 128.], [144., 144., 144.]),
                block([-144., -144., 0.], [-128., 144., 128.]),
                block([-128., -144., 0.], [144., -128., 128.]),
                block([-128., 128., 0.], [144., 144., 128.]),
                block([128., -64., 0.], [144., 64., 128.]),
                block([-16., -48., 0.], [16., 48., 128.]),
            ];
            for b in &mut entities[0].brushes {
                b.reverse();
                for face in b {
                    face.material = b"MaxRoom/wall1";
                }
            }
            let (_, Flood::Leak { entity, trail }) = check_leaks(&entities, None, format).unwrap()
            else {
                panic!("expected leak")
            };
            assert_eq!(entity, 1);
            assert_eq!(trail, expected);
            if origins[0] == "-84 85 32" {
                entities[0].brushes.truncate(5);
                entities[2].properties.last_mut().unwrap().1 = b"-81.25 89.5 35.75";
                let (_, Flood::Leak { entity, trail }) =
                    check_leaks(&entities, None, format).unwrap()
                else {
                    panic!("expected leak")
                };
                assert_eq!(entity, 2);
                assert_eq!(trail.last(), Some(&[-81.25, 89.5, 35.75]));
            }
        }
    }
}

#[test]
fn cli_reports_leak_and_protects_existing_trail() {
    use std::{fmt::Write, fs, process::Command};
    let dir = std::env::temp_dir().join(format!("shinemap-leaks-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let mut walls = room();
    let run = |walls: &[Vec<Face<'_>>]| {
        let mut source = String::from("{classname worldspawn\n");
        for wall in walls {
            source.push_str("{\n");
            for face in wall {
                for [x, y, z] in face.points {
                    write!(source, "( {x} {y} {z} ) ").unwrap();
                }
                source.push_str("stone 0 0 0 1 1\n");
            }
            source.push_str("}\n");
        }
        source.push_str("}\n{classname info_player_start origin \"80 80 80\"}\n");
        fs::write(dir.join("room.map"), source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_ShineMap"))
            .current_dir(&dir)
            .args(["--check-leaks", "room.map", "room.lin"])
            .output()
            .unwrap()
    };
    let trail = dir.join("room.lin");
    let export = |output: &str| {
        Command::new(env!("CARGO_BIN_EXE_ShineMap"))
            .current_dir(&dir)
            .args(["--export-portals", "room.map", output])
            .output()
            .unwrap()
    };
    assert!(run(&walls).status.success());
    assert!(!trail.exists());
    assert!(export("room.spt").status.success());
    assert!(!export("room.spt").status.success());
    assert_eq!(
        fs::read_to_string(dir.join("room.spt")).unwrap(),
        "PRT1\r\n1\r\n0\r\n"
    );
    walls.pop();
    let leak = run(&walls);
    assert_eq!(leak.status.code(), Some(1));
    assert!(!export("leak.spt").status.success());
    let legacy = Command::new(env!("CARGO_BIN_EXE_ShineMap"))
        .current_dir(&dir)
        .args(["--legacy-bugs", "--export-portals", "room.map", "leak.spt"])
        .output()
        .unwrap();
    assert_eq!(legacy.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&legacy.stderr).contains("leak from entity 1"));
    assert!(!dir.join("leak.spt").exists());
    assert!(String::from_utf8_lossy(&leak.stderr).contains("leak from entity 1"));
    let v51 = Command::new(env!("CARGO_BIN_EXE_ShineMap"))
        .current_dir(&dir)
        .args(["--format", "51", "--check-leaks", "room.map", "v51.lin"])
        .output()
        .unwrap();
    assert_eq!(v51.status.code(), Some(1));
    let legacy_flood = Command::new(env!("CARGO_BIN_EXE_ShineMap"))
        .current_dir(&dir)
        .args(["--legacy-bugs", "--check-leaks", "room.map", "legacy.lin"])
        .output()
        .unwrap();
    assert_eq!(legacy_flood.status.code(), Some(1));
    assert_eq!(
        fs::read(dir.join("legacy.lin")).unwrap(),
        fs::read(&trail).unwrap()
    );
    assert_eq!(
        fs::read(dir.join("v51.lin")).unwrap(),
        fs::read(&trail).unwrap()
    );
    assert!(
        fs::read_to_string(&trail)
            .unwrap()
            .ends_with("80.000000 80.000000 80.000000\r\n")
    );
    fs::write(&trail, "keep").unwrap();
    assert!(!run(&walls).status.success());
    assert_eq!(fs::read_to_string(&trail).unwrap(), "keep");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn clip_cannot_seal_a_narrow_gap_across_grid_cells() {
    let mut walls = room();
    walls.pop();
    walls.push(block([0., 0., 144.], [40., 160., 160.]));
    walls.push(block([42., 0., 144.], [160., 160., 160.]));
    walls.push(block([40., 0., 144.], [42., 160., 160.]));
    for wall in &mut walls {
        for face in wall {
            for p in &mut face.points {
                p[0] -= 80.;
            }
        }
    }
    let entities = parse_map(b"{classname worldspawn}{origin \"30 80 80\"}").unwrap();
    for clip in [true, false] {
        for face in walls.last_mut().unwrap() {
            face.overrides = Some([if clip { 0x10000 } else { 1 }, 0, 0]);
        }
        let mut world = World::build(&walls).unwrap();
        let portals = world.portals().unwrap();
        let result = world.flood(&portals, &entities).unwrap();
        if clip {
            let Flood::Leak { trail, .. } = result else {
                panic!("expected a leak")
            };
            assert!(trail.iter().any(|p| p[0] == -39. && p[2] == 144.));
        } else {
            assert!(matches!(result,Flood::Sealed{inside,..} if inside>=2));
        }
    }
}

#[test]
fn no_seed_does_not_fill_world() {
    let mut world = World::build(&room()).unwrap();
    let portals = world.portals().unwrap();
    let entities=parse_map(b"{classname worldspawn}{classname PlaNet origin \"80 80 80\"}{origin \"0 0 0\"}{origin \"8 8 8\"}").unwrap();
    assert!(matches!(
        world.flood(&portals, &entities).unwrap(),
        Flood::NoSeed
    ));
    assert!(!world.leaf_at([80.; 3]).unwrap().opaque);
}

#[test]
fn slope_separates_air_from_solid() {
    let mut faces = block([0.; 3], [64.; 3]);
    faces[5].points = [[64., 0., 0.], [0., 0., 64.], [0., 64., 0.]];
    faces.remove(3);
    faces.remove(1);
    let world = World::build(&[faces]).unwrap();
    assert_eq!(world.nodes.len(), 9);
    assert!(world.leaf_at([20.; 3]).unwrap().opaque);
    assert!(!world.leaf_at([22.; 3]).unwrap().opaque);
}

#[test]
fn solid_overrides_area_portal() {
    let mut portal = block([0.; 3], [64.; 3]);
    for side in &mut portal {
        side.overrides = Some([0x1000_8000, 0, 0]);
    }
    let world = World::build(&[portal, block([16.; 3], [48.; 3])]).unwrap();
    let outside = world.leaf_at([8.; 3]).unwrap();
    assert!(outside.area_portal && !outside.opaque);
    let inside = world.leaf_at([32.; 3]).unwrap();
    assert!(!inside.area_portal && inside.opaque);
}

#[test]
fn clip_and_detail_do_not_partition_world() {
    for contents in [0x10000, 0x08000000] {
        let mut cube = block([0.; 3], [64.; 3]);
        cube[0].overrides = Some([contents, 0, 0]);
        let world = World::build(&[cube]).unwrap();
        assert_eq!(world.nodes.len(), 1);
        assert!(!world.leaf_at([32.; 3]).unwrap().opaque);
    }
}
