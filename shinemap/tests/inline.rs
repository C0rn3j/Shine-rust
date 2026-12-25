use shinemap::{
    map::{Entity, Face, parse_map},
    slv::{compile_bsp, compile_collision, object_text, update_objects},
    spck::ResourceArchive,
};

fn cube(offset: f32, mask: i32, flags: i32) -> Vec<Face<'static>> {
    let mut faces = parse_map(include_bytes!("fixtures/brush.map"))
        .unwrap()
        .remove(0)
        .brushes
        .remove(0);
    for face in &mut faces {
        face.overrides = Some([mask, flags, 0]);
        face.material = b"brick";
        face.texture = [1., 2., 0., 1., 1.];
        for value in face.points.iter_mut().flatten() {
            *value += offset;
        }
    }
    faces
}

fn room() -> Vec<Entity<'static>> {
    let mut entities = parse_map(include_bytes!("fixtures/room.map")).unwrap();
    entities.push(Entity {
        properties: vec![(b"classname", b"func_door"), (b"origin", b"1 2 3")],
        brushes: vec![
            cube(32., 1, 0),
            cube(32., 0x01000000, 0),
            cube(48., 65536, 0),
        ],
        ..Entity::default()
    });
    entities.push(Entity {
        properties: vec![(b"classname", b"func_button"), (b"origin", b"40 50 60")],
        brushes: vec![cube(40., 1, 128)],
        ..Entity::default()
    });
    entities
}

fn int(data: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes(data[offset..offset + 4].try_into().unwrap())
}

fn float(data: &[u8], offset: usize) -> f32 {
    f32::from_bits(int(data, offset) as u32)
}

#[test]
fn synthetic_leaves_have_local_bounds_and_reversed_references() {
    let entities = room();
    let bytes = compile_bsp(&entities, None).unwrap();
    let archive = ResourceArchive::parse(&bytes).unwrap();
    let read = |name: &str| archive.read(name.as_bytes(), 1 << 20).unwrap().unwrap();
    let models = read("SModels");
    assert_eq!(models.len(), 3 * 56);
    let door = &models[56..112];
    let button = &models[112..];
    assert_eq!((float(door, 0), float(door, 12)), (-32., 48.));
    assert_eq!(&door[24..36], &[0; 12]);
    assert_eq!([36, 40, 44, 48, 52].map(|i| int(door, i)), [-9, 6, 6, 6, 2]);
    assert_eq!([0, 4, 8].map(|i| float(button, i)), [0., -10., -20.]);
    assert_eq!(
        [36, 40, 44, 48, 52].map(|i| int(button, i)),
        [-10, 12, 0, 8, 1]
    );
    assert_eq!(read("SNodes").len(), 6 * 36);
    let leaves = read("SLeafs");
    assert_eq!(leaves.len(), 10 * 48);
    let leaf = &leaves[8 * 48..9 * 48];
    assert_eq!(&leaf[..32], &[0; 32]);
    assert_eq!([32, 36, 44].map(|i| int(leaf, i)), [6, 6, 0x08010001]);
    let first = (int(leaf, 40) & 65535) as usize * 4;
    assert_eq!(int(leaf, 40) >> 16, 2);
    let refs = read("SLeafBrushes");
    assert_eq!([0, 4, 8].map(|i| int(&refs, first + i)), [7, 6, 8]);
    let links = read("SLeafFaces");
    assert_eq!(
        [6, 7, 8, 9, 10, 11].map(|i| int(&links, i * 4)),
        [11, 10, 9, 8, 7, 6]
    );
    let surfaces = read("SSurfaces");
    let sides = read("SBrushSides");
    let planes = read("SPlanes");
    let textures = read("STexInfo");
    let vertices = read("SVertexes");
    for i in 0..6 {
        let surface = &surfaces[(6 + i) * 136..];
        let side = &sides[(42 + i) * 8..];
        assert_eq!(int(surface, 124), int(side, 0));
        assert_eq!(int(surface, 0), int(side, 4));
        assert_eq!(float(&planes, int(side, 0) as usize * 20 + 12), 32.);
        let tex = &textures[int(side, 4) as usize * 76..];
        assert_eq!((float(tex, 12), float(tex, 28)), (65., -62.));
        assert_eq!(int(surface, 12), (24 + 4 * i) as i32);
        assert_eq!(int(surface, 20), (36 + 6 * i) as i32);
        let vertex = &vertices[int(surface, 12) as usize * 44..];
        assert_eq!(
            float(vertex, 4 * (i / 2)),
            if i % 2 == 0 { -32. } else { 32. }
        );
    }
    let text = String::from_utf8(read("SObjects")).unwrap();
    assert!(text.contains("\"origin\" \"64 64 64\""));
    assert!(text.contains("\"model\" \"*2\""));
    assert_eq!(
        object_text(&update_objects(&bytes, &entities).unwrap()).unwrap(),
        text.as_bytes()
    );
}

#[test]
fn collision_has_no_draw_records_and_marker_alone_consumes_no_index() {
    let mut entities = room();
    entities.insert(
        2,
        Entity {
            properties: vec![(b"classname", b"info_null")],
            brushes: vec![cube(32., 0x01000000, 0)],
            ..Entity::default()
        },
    );
    let bytes = compile_collision(&entities).unwrap();
    let archive = ResourceArchive::parse(&bytes).unwrap();
    let read = |name: &str| archive.read(name.as_bytes(), 1 << 20).unwrap().unwrap();
    assert_eq!(read("SModels").len(), 3 * 56);
    assert_eq!(int(&read("SModels"), 56 + 44), 0);
    assert_eq!(read("SBrushes").len(), 9 * 12);
    assert!(
        read("SBrushSides")
            .as_chunks::<8>()
            .0
            .iter()
            .all(|s| int(s, 4) == -1)
    );
    for name in [
        "STexInfo",
        "SSurfaces",
        "SVertexes",
        "SIndexes",
        "SLeafFaces",
    ] {
        assert!(read(name).is_empty());
    }
}
