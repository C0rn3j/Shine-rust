use shinemap::{
    map::parse_map,
    slv::{BspOptions, Format, Stages, compile_with_options},
    spck::ResourceArchive,
};
use std::fs;

#[test]
fn v51_tree_branches_link_an_effect_rooted_below_the_floor() {
    let root = std::env::temp_dir().join(format!("shinemap-tree-{}", std::process::id()));
    let textures = root.join("Textures");
    fs::create_dir_all(&textures).unwrap();
    fs::create_dir_all(root.join("Effectors")).unwrap();
    let mut room = parse_map(include_bytes!("fixtures/room.map")).unwrap();
    for face in room[0].brushes.iter_mut().flatten() {
        face.material = b"stone";
    }
    room.extend(
        parse_map(br#"{classname map_effect clefname Forest/Oak origin "80 80 8"}"#).unwrap(),
    );
    let compile = |scale: usize| {
        fs::write(root.join("Effectors/tree.ses"),format!(".Effector 'Forest/Oak' ( ClientEffect 'Tree' ( Scale ({scale}) TreeDepth (10) Spread (0) Fullness (0) ) )")).unwrap();
        let output = compile_with_options(
            &room,
            Some(&textures),
            Stages::default(),
            BspOptions {
                format: Format::V51,
                ..Default::default()
            },
        )
        .unwrap();
        let archive = ResourceArchive::parse(&output).unwrap();
        let read = |key| archive.read(key, 1 << 20).unwrap().unwrap();
        let surfaces = read(b"SSurfaces");
        let id = surfaces
            .as_chunks::<136>()
            .0
            .iter()
            .position(|s| s[8] == 4)
            .unwrap() as i32;
        let links = read(b"SLeafFaces")
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|s| i32::from_le_bytes(**s) == id)
            .count();
        (surfaces, links)
    };
    let (short, below) = compile(0);
    let (tall, inside) = compile(16);
    assert_eq!(short, tall);
    assert_eq!((below, inside), (0, 1));
    fs::remove_dir_all(root).unwrap();
}
