use shinemap::{
    bsp::{Node, World},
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

#[test]
fn room_walls_enclose_empty_space() {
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
    let world = World::build(&walls).unwrap();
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
