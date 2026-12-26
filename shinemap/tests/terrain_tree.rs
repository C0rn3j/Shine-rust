use shinemap::{
    map::parse_map,
    slv::{BspOptions, Format, Stages, compile_with_options},
    spck::ResourceArchive,
};
use std::fs;

#[test]
fn v51_notracetrees_keeps_bsp_links_and_leaves_light_unblocked() {
    // 004433f0 sets the flag checked by 00448500. The BSP callback
    // (00448cc0) still visits the branch positions independently.
    let root = std::env::temp_dir().join(format!("shinemap-tree-light-{}", std::process::id()));
    fs::create_dir_all(root.join("Textures")).unwrap();
    fs::create_dir(root.join("Effectors")).unwrap();
    fs::write(
        root.join("Effectors/tree.ses"),
        ".Effector 'oak' ( ClientEffect 'Tree' ( Scale (16) TreeDepth (10) Spread (0) Fullness (0) ) )",
    ).unwrap();
    let mut source = include_str!("fixtures/room.map").replace("a_city_1/", "");
    source += "\n{ classname light origin \"48 80 80\" light 40 }\n";
    let bake = |source: &str, output: &str| {
        fs::write(root.join("room.map"), source).unwrap();
        let run = std::process::Command::new(env!("CARGO_BIN_EXE_ShineMap"))
            .current_dir(&root)
            .args([
                "--format",
                "51",
                "--textures",
                "Textures",
                "--output",
                output,
                "+bsp",
                "+light",
                "-notracetrees",
                "room.map",
            ])
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        let bytes = fs::read(root.join(output)).unwrap();
        let archive = ResourceArchive::parse(&bytes).unwrap();
        [b"SLighting".as_slice(), b"SLeafFaces"]
            .map(|key| archive.read(key, 1 << 20).unwrap().unwrap())
    };
    let [clear, links] = bake(&source, "clear.slv");
    assert!(clear.iter().any(|&v| v != 0));
    // The trunk crosses the ray to the opposite wall; its origin is
    // below the floor, so only branch geometry can add a leaf reference.
    source += "{ classname map_effect clefname oak origin \"80 80 8\" }\n";
    let [lit, tree_links] = bake(&source, "tree.slv");
    assert_eq!(tree_links.len(), links.len() + 4);
    assert_eq!(lit, clear);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn v51_tree_leaf_references_match_wine() {
    // ShineMap v51 3d07660b... +bsp -threads 1. Deliberately place
    // instances both inside and outside the room to exercise the initial
    // BSP's splits and branch extent in all three dimensions.
    let root = std::env::temp_dir().join(format!("shinemap-grove-{}", std::process::id()));
    let textures = root.join("Textures");
    fs::create_dir_all(&textures).unwrap();
    fs::create_dir_all(root.join("Effectors")).unwrap();
    let fixed = "Scale (20) TreeDepth (10) Spread (.6) Balance (.4) Fullness (.5) Twist (32.25) BranchSize (.12) Character (3) Depth (.2)";
    let ranged = "Scale (18 24) TreeDepth (10) Spread (.45 .75) Balance (.35 .6) Fullness (.5) Twist (-75 95) BranchSize (.12) Character (1 5) Depth (.2)";
    let mut script = String::from(".StartScript\nVersion (1.00)\n");
    for (name, settings) in [("elm", fixed), ("ash", ranged), ("fir", fixed)] {
        script += &format!(
            ".Effector '{name}' ( ClientEffect 'Tree' ( EfBark = a_city_1/Vil1\n EfLeaves = a_city_1/Vil1\n LeafSize (2)\n {settings} ) )\n"
        );
    }
    script += ".EndScript\n";
    fs::write(root.join("Effectors/tree.ses"), script).unwrap();
    // Same script, different first-use order. Elm and fir have identical
    // numeric directives, isolating the shared branch RNG from range draws.
    for (order, brush_tree, expected) in [
        ("elm", false, 0x75298c5706080b3f),
        ("ash", false, 0xbd17f066bbf16cee),
        ("elm ash", false, 0x08de1ae8a28ee266),
        ("ash elm", false, 0xd102bfbe667ab92c),
        ("elm fir", false, 0x61a15dcadff31a97),
        ("ash ash fir elm", false, 0x6f61f2b54c309d0f),
        // A brush resolves elm before any map_effect is processed.
        ("ash", true, 0xaba641f6845a1fcb),
    ] {
        let mut names = order.split_ascii_whitespace().cycle();
        let mut source = include_str!("fixtures/room.map").to_owned();
        for x in (-32..=192).step_by(16) {
            for y in [16, 80, 144] {
                for z in [-96, -64, -48, -32, 8, 80, 160] {
                    let name = names.next().unwrap();
                    source += &format!(
                        "\n{{ classname map_effect clefname {name} origin \"{x} {y} {z}\" }}\n"
                    );
                }
            }
        }
        let mut entities = parse_map(source.as_bytes()).unwrap();
        for f in entities[0].brushes.iter_mut().flatten() {
            f.material = b"stone";
        }
        if brush_tree {
            entities[0].brushes[0][0].material = b"elm";
        }
        let output = compile_with_options(
            &entities,
            Some(&textures),
            Stages::default(),
            BspOptions {
                format: Format::V51,
                legacy_bugs: true,
                ..Default::default()
            },
        )
        .unwrap();
        let links = ResourceArchive::parse(&output)
            .unwrap()
            .read(b"SLeafFaces", 1 << 20)
            .unwrap()
            .unwrap();
        let hash = links.iter().fold(0xcbf29ce484222325u64, |h, x| {
            (h ^ u64::from(*x)).wrapping_mul(0x100000001b3)
        });
        assert_eq!(hash, expected, "{order}, brush_tree={brush_tree}");
    }
    fs::remove_dir_all(root).unwrap();
}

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
