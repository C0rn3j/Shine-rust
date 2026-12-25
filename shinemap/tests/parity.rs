//! Decoded references from ShineMap.exe de64f7d6 under Wine.
use shinemap::{
    light::{LightOptions, Sampling},
    map::parse_map,
    slv::{BspOptions, Stages, compile_with_options, relight_with_options},
    spck::ResourceArchive,
};
use std::{collections::BTreeMap, env, fs, path::PathBuf};

fn decoded(bytes: &[u8]) -> BTreeMap<Vec<u8>, Vec<u8>> {
    let file = ResourceArchive::parse(bytes).unwrap();
    let mut result = BTreeMap::new();
    for entry in file.entries() {
        let data = file.read(entry.name, 1 << 26).unwrap().unwrap();
        assert!(result.insert(entry.name.to_vec(), data).is_none());
    }
    result
}

fn compare(name: &str, bytes: &[u8], expected: u64) {
    let lumps = decoded(bytes);
    if let Some(dir) = env::var_os("SHINEMAP_REFERENCE_DIR") {
        let original = decoded(&fs::read(PathBuf::from(dir).join(format!("{name}.slv"))).unwrap());
        assert!(
            original.keys().eq(lumps.keys()),
            "{name}: entry set differs"
        );
        for (key, a) in original {
            let b = &lumps[&key];
            let label = String::from_utf8_lossy(&key);
            assert_eq!(a.len(), b.len(), "{name} {label}");
            if let Some(i) = a.iter().zip(b).position(|(x, y)| x != y) {
                panic!("{name} {label} +{i}: original {}, Rust {}", a[i], b[i]);
            }
        }
    }
    // FNV-1a over sorted, length-delimited decoded entries, ignoring packing.
    let mut hash = 0xcbf29ce484222325u64;
    for (key, data) in lumps {
        for byte in key
            .into_iter()
            .chain([0])
            .chain((data.len() as u64).to_le_bytes())
            .chain(data)
        {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }
    }
    assert_eq!(hash, expected, "{name}");
}

fn check(name: &str, expected: u64) {
    let mut src = include_str!("fixtures/room.map")
        .replace("stone", "a_city_1/Vil1")
        .replace(")(", ") (")
        .replace('(', "( ")
        .replace(')', " )");
    let mut stages = Stages::default();
    let bsp = BspOptions {
        legacy_bugs: name == "mistx",
        no_fog: name == "skipfog",
        no_tjunctions: matches!(name, "skipjoin" | "skippatch"),
        ..Default::default()
    };
    match name {
        "room" => (),
        "fogbox" | "fogarch" | "fogpeak" | "fogabove" | "misty" | "skipfog" | "mistylitmany"
        | "fogboxlitmany" | "mistx" => {
            let base = name.trim_end_matches("litmany");
            let height = match base {
                "fogpeak" | "misty" | "mistx" => 72,
                "fogabove" => 32,
                _ => 160,
            };
            let fog = include_str!("fixtures/fog.inc").replace(" 160 )", &format!(" {height} )"));
            let patch = match base {
                "fogbox" => String::new(),
                "mistx" => {
                    let mut patch = include_str!("fixtures/arch.inc").to_owned();
                    for x in [32, 80, 128] {
                        for y in [32, 80, 128] {
                            let z = if x == 80 && y == 80 { 112 } else { 48 };
                            patch = patch
                                .replace(&format!("( {x} {y} {z} "), &format!("( {x} {y} {x} "));
                        }
                    }
                    patch
                }
                "misty" => include_str!("fixtures/arch.inc")
                    .replace(" 32 48 ", " 32 32 ")
                    .replace(" 80 48 ", " 80 80 ")
                    .replace(" 80 112 ", " 80 80 ")
                    .replace(" 128 48 ", " 128 128 "),
                _ => include_str!("fixtures/arch.inc").to_owned(),
            };
            src = src.replacen("}\n}\n{", &format!("}}\n{patch}{fog}}}\n{{"), 1);
            if base != name {
                src += "{\n\"classname\" \"light\"\n\"origin\" \"45 52 96\"\n\"light\" \"60\"\n\"_color\" \"1 .3 .12\"\n}\n";
                stages.light = Some(Default::default());
            }
        }
        "walllamp1" => {
            src = src.replace("a_city_1/SR1", "Flare11");
            stages.light = Some(Default::default());
        }
        "door" | "pivot" | "hinge" | "lampdoor" | "lampbake1" | "doorlight1" | "joinedge"
        | "joinpivot" | "skipjoin" => {
            let mut door = include_str!("fixtures/door.inc").to_owned();
            if matches!(name, "joinedge" | "joinpivot" | "skipjoin") {
                door.insert_str(door.rfind('}').unwrap(), include_str!("fixtures/join.inc"));
            }
            if matches!(name, "door" | "doorlight1" | "joinedge" | "skipjoin") {
                door = door.replace("\"origin\" \"80 80 80\"\n", "");
            }
            if matches!(name, "lampdoor" | "lampbake1" | "doorlight1") {
                door = door.replace("( 49 48 112 ) a_city_1/Vil1", "( 49 48 112 ) Flare11");
            }
            if matches!(name, "lampbake1" | "doorlight1") {
                stages.light = Some(Default::default());
            }
            src += &door;
            if name == "hinge" {
                src = src
                    .replace("func_door", "func_rotating")
                    .replace("0 0 0 1 1\n", "1 2 33 0.5 0.5\n");
            }
        }
        "arch" | "patchjoin" | "patchbow" | "flatjoin" | "skippatch" => {
            let mut patch = include_str!("fixtures/arch.inc").to_owned();
            if name != "arch" {
                patch = patch.replace(" 32 48 ", " 16 16 ");
            }
            if name == "patchbow" {
                patch = patch.replace("80 16 16 0 0", "80 16 17 0 0");
            }
            if name == "flatjoin" {
                patch = patch
                    .replace(" 80 48 ", " 80 16 ")
                    .replace(" 128 48 ", " 128 16 ")
                    .replace(" 80 112 ", " 80 16 ");
            }
            src = src.replacen("}\n}\n{", &format!("}}\n{patch}\n}}\n{{"), 1);
        }
        "split" => {
            src = src
                .split("( ")
                .enumerate()
                .map(|(i, s)| {
                    if i == 0 {
                        return s.to_owned();
                    }
                    let (x, rest) = s.split_once(' ').unwrap();
                    format!("( {} {rest}", x.parse::<i32>().unwrap() - 80)
                })
                .collect::<String>()
                .replace("80 80 80", "10 80 80");
            stages.vis = Some(Default::default());
        }
        "rotate" => src = src.replace("0 0 0 0.5 0.5", "13 -7 33 0.5 0.5"),
        "lit" | "wide" | "point" | "extra" | "border" => {
            let intensity = if name == "point" { 240 } else { 60 };
            src += &format!(
                "{{\n\"classname\" \"light\"\n\"origin\" \"45 52 96\"\n\"light\" \"{intensity}\"\n\"_color\" \"1 .3 .12\"\n}}\n"
            );
            stages.vis = (name != "point").then(Default::default);
            stages.light = Some(LightOptions {
                workers: Default::default(),
                sampling: match name {
                    "wide" => Sampling::ExtraWide,
                    "extra" => Sampling::Extra,
                    _ => Sampling::Normal,
                },
                border: name == "border",
                no_trace: false,
            });
        }
        "mesh" | "angles" | "player" => {
            let model = if name == "player" {
                "players/baster.smd"
            } else {
                "dish.smd"
            };
            let angle = if name == "angles" {
                "\"angles\" \"22 43 -75\""
            } else {
                "\"angle\" \"90\""
            };
            src += &format!(
                "{{\n\"classname\" \"map_model\"\n\"origin\" \"80 80 80\"\n\"model\" \"{model}\"\n{angle}\n}}\n"
            );
        }
        _ => unreachable!(),
    }
    if let Some(dir) = env::var_os("SHINEMAP_FIXTURE_DIR") {
        use std::io::Write;
        fs::File::create_new(PathBuf::from(dir).join(format!("{name}.map")))
            .unwrap()
            .write_all(src.as_bytes())
            .unwrap();
    }
    let textures =
        PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap()).join("Textures");
    let output = compile_with_options(
        &parse_map(src.as_bytes()).unwrap(),
        Some(&textures),
        stages,
        bsp,
    )
    .unwrap();
    compare(name, &output, expected);
    if let Some(dir) = env::var_os("SHINEMAP_REFERENCE_DIR") {
        let reference = fs::read(PathBuf::from(dir).join(format!("{name}.slv"))).unwrap();
        let mut restored = compile_with_options(
            &parse_map(src.as_bytes()).unwrap(),
            Some(&textures),
            stages,
            BspOptions {
                legacy_bugs: true,
                ..bsp
            },
        )
        .unwrap();
        shinemap::slv::restore_padding(&mut restored, &reference).unwrap();
        assert!(
            restored == reference,
            "legacy {name} archive differs after restoring padding"
        );
    }
    if stages.light.is_some() || stages.vis.is_some() {
        let workers = shinemap::Workers::new(4).unwrap();
        if let Some(o) = &mut stages.light {
            o.workers = workers;
        }
        if let Some(o) = &mut stages.vis {
            o.workers = workers;
        }
        let parallel = compile_with_options(
            &parse_map(src.as_bytes()).unwrap(),
            Some(&textures),
            stages,
            bsp,
        )
        .unwrap();
        assert!(
            output == parallel,
            "{name}: output changed with four workers"
        );
    }
    if let Some(options) = stages.light {
        compare(
            name,
            &relight_with_options(&output, options, Some(&textures)).unwrap(),
            expected,
        );
    }
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY"]
fn original_compiler() {
    for (name, expected) in [
        ("room", 0x897d2938ae49b14e),
        ("arch", 0x218e37be79f5700e),
        ("fogbox", 0x82f0583357761428),
        ("fogarch", 0xd28019e512077552),
        ("skipfog", 0xbb610266e895697e),
        ("skipjoin", 0x71e9bc118f45bd74),
        ("skippatch", 0x6d43a54bc786ff44),
        ("misty", 0x3d44c786daaf0025),
        ("mistx", 0x6e7475f257a4fca6),
        ("mistylitmany", 0x5472d441f4d00f20),
        ("fogboxlitmany", 0x9b64090d8864cf6e),
        ("fogpeak", 0x294d576b6bfa5e33),
        ("fogabove", 0x77aa628da8313d90),
        ("split", 0x2db3f846bb6a1980),
        ("rotate", 0xea528929fc07a346),
        ("lit", 0x139fe5a98815fa64),
        ("point", 0xc48763288123ede2),
        ("wide", 0x6099311348bdb719),
        ("mesh", 0xd80a361495377c12),
        ("angles", 0xb76605fb7da870d0),
        ("player", 0x5d2e2f4dc4bf23c1),
        ("extra", 0xf5ed462282e45766),
        ("border", 0xe845590a49d241c7),
        ("door", 0xb20bff1c02b8ea4a),
        ("joinedge", 0x0c37730e9f8f6095),
        ("joinpivot", 0x6df8da384964bf90),
        ("patchjoin", 0x4f532363582d2865),
        ("patchbow", 0x40b61e78ca80cd59),
        ("flatjoin", 0xb97c6d5696f83cbc),
        ("pivot", 0x18372518ed2988f1),
        ("hinge", 0x6b2396754e9a9406),
        ("lampdoor", 0x689622c06f92cdf8),
        ("lampbake1", 0xb7723a97abb80c09),
        ("walllamp1", 0x96266641084ac2e5),
        ("doorlight1", 0xf13c2f1d1a9ef556),
    ] {
        check(name, expected);
    }
}
