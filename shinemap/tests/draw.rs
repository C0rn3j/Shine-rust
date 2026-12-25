use shinemap::{map::parse_map, slv::compile_bsp, spck::ResourceArchive};
use std::{fs, path::Path, process::Command};

const ROOM: &[u8] = include_bytes!("fixtures/room.map");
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
        assert_eq!(int(s, 44), -1);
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
