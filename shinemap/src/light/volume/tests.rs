use super::*;
use crate::{
    Workers,
    map::parse_map,
    slv::{BspOptions, Stages, compile_with_options, relight_with_options},
    spck::ResourceArchive,
};

fn room(format: Format, light: &str, options: Option<LightOptions>) -> Vec<u8> {
    let input = format!(
        "{}\n{light}",
        include_str!("../../../tests/fixtures/room.map")
    );
    compile_with_options(
        &parse_map(input.as_bytes()).unwrap(),
        None,
        Stages {
            light: options,
            ..Default::default()
        },
        BspOptions {
            format,
            ..Default::default()
        },
    )
    .unwrap()
}

fn lighting(bytes: &[u8]) -> Vec<u8> {
    ResourceArchive::parse(bytes)
        .unwrap()
        .read(b"SLighting", 1 << 24)
        .unwrap()
        .unwrap()
}

fn volume(radiosity: i32) -> LightOptions {
    LightOptions {
        volume: Some(VolumeOptions {
            radiosity,
            ..Default::default()
        }),
        ..Default::default()
    }
}

const RED: &str = r#"{ classname light origin "46 46 30" light 120 _color "1 0 0" }"#;

#[test]
fn point_scale_changes_bounces_even_with_equal_direct_power() {
    let bake = |light: &str, point_scale, n| {
        let opts = LightOptions {
            point_scale,
            ..volume(n)
        };
        lighting(&room(Format::V51, light, Some(opts)))
    };
    let half = RED.replace("light 120", "light 60");
    assert_eq!(bake(RED, 1., 0), bake(&half, 2., 0));
    let first = bake(&half, 2., 1);
    assert_ne!(first, bake(RED, 1., 1));
    assert_ne!(first, bake(&half, 2., 2));
}

#[test]
fn bounce_power_uses_point_scale_and_stops_at_unit_strength() {
    let options = LightOptions {
        point_scale: 2.,
        ..volume(3)
    };
    let gain = f64::from(options.point_power_scale());
    let source = Texel {
        area: 375.,
        color: [192., 256., 0.],
        ..Default::default()
    };
    let receiver = Texel {
        position: [0., 0., -5.],
        normal: [0., 0., f64::from(1_f32.next_up())],
        ..Default::default()
    };
    let first = Bounce::new(&source, gain).unwrap();
    assert_eq!(first.color, [0.75, 1., 0.]);
    assert_eq!(first.power, 640.);
    assert_eq!(first.strength(&receiver), 2.5);
    assert_eq!(Bounce::new(&source, gain / 2.).unwrap().power, 320.);
    assert!(Bounce::new(&source, gain / 4.).is_none());
    assert!(
        Bounce::new(
            &Texel {
                color: [256., 0., 0.],
                ..source
            },
            gain / 2.
        )
        .is_none()
    );
}

#[test]
fn bounce_bounds_allow_distance_to_round_down_at_cutoff() {
    let light = Bounce {
        origin: [17., 0., 0.],
        power: f64::from(289_f32.next_up()),
        color: [1.; 3],
        order: 1,
    };
    let receiver = Texel {
        position: [-2_f64.powi(-20), 0., 0.],
        normal: [1., 0., 0.],
        ..Default::default()
    };
    let tree = LightTree::build(std::slice::from_ref(&light));
    assert!(tree.lo[0] <= receiver.position[0]);
    assert_eq!(light.strength(&receiver), f64::from(1_f32.next_up()));
}

fn lighting_hash(result: &[u8]) -> u64 {
    hash(&lighting(result))
}

fn hash(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .copied()
        .fold(0xcbf29ce484222325u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        })
}

#[test]
fn volume_object_color_uses_a_stored_reciprocal() {
    let light = r#"{ classname light origin "80 80 20" light 121.88888 _color "41 21 5" }"#;
    let options = LightOptions {
        x87: true,
        legacy_bugs: true,
        ..volume(0)
    };
    let base = room(Format::V51, light, None);
    for level in [
        room(Format::V51, light, Some(options)),
        relight_with_options(&base, options, None).unwrap(),
    ] {
        assert_eq!(lighting_hash(&level), 0x28df248d26d8f619);
    }
}

#[test]
fn fractional_point_power_reaches_volume_beams_before_integer_truncation() {
    let light = r#"{ classname light origin "80 80 20" light 121.88888 }"#;
    let options = LightOptions {
        x87: true,
        legacy_bugs: true,
        ..volume(0)
    };
    let base = room(Format::V51, light, None);
    for level in [
        room(Format::V51, light, Some(options)),
        relight_with_options(&base, options, None).unwrap(),
    ] {
        assert_eq!(lighting_hash(&level), 0x282cb7c5573e1f2c);
    }
}

#[test]
fn parallel_bounces_preserve_serial_color_updates() {
    let bsp = room(Format::V51, RED, None);
    let opts = LightOptions {
        x87: true,
        legacy_bugs: true,
        ..volume(2)
    };
    let serial = relight_with_options(&bsp, opts, None).unwrap();
    assert_eq!(lighting_hash(&serial), 0x58ac857bfde18e28);
    for count in [2, 4, 8] {
        let parallel = LightOptions {
            workers: Workers::new(count).unwrap(),
            ..opts
        };
        assert!(relight_with_options(&bsp, parallel, None).unwrap() == serial);
    }
}

#[test]
fn sealed_room_matches_wine_volume_samples() {
    // v51 3d07660b, +light -vol -threads 1 -radiosity N on the same
    // unlit room BSP. Include every decoded byte, including saturated red.
    for (light, expected) in [
        (
            r#"{ classname light origin "80 80 80" light 70 _color "1 .5 .25" }"#,
            [0x33e68409ed71ff11; 3],
        ),
        (
            r#"{ classname light origin "80 80 38" light 65 _color "1 0 0" }"#,
            [0xb7fe6d5509f19812; 3],
        ),
        (
            RED,
            [0x452257497df3e397, 0xc4b803d38afe5848, 0x58ac857bfde18e28],
        ),
        (
            r#"{ classname light origin "46 67 120" light 180 _color "1 .57 .3" }"#,
            [0x9a0d39691a20f82b, 0xb52ad99b30f2cbf5, 0x2d1d408aef0d4429],
        ),
    ] {
        let bsp = room(Format::V51, light, None);
        for (n, hash) in expected.into_iter().enumerate() {
            let opts = LightOptions {
                x87: true,
                legacy_bugs: true,
                ..volume(n as i32)
            };
            let actual = lighting_hash(&relight_with_options(&bsp, opts, None).unwrap());
            assert_eq!(actual, hash, "{light}, radiosity {n}");
        }
    }
}

#[test]
fn wide_room_matches_all_wine_volume_bytes() {
    // Same Wine command as above, 192x128x128 interior, green peak.
    let input = include_str!("../../../tests/fixtures/room.map")
        .replace("(144 ", "(208 ")
        .replace("(160 ", "(224 ")
        + r#"{ classname light origin "180 40 33" light 220 _color ".33 1 .75" }"#;
    let bsp = compile_with_options(
        &parse_map(input.as_bytes()).unwrap(),
        None,
        Stages::default(),
        BspOptions {
            format: Format::V51,
            legacy_bugs: true,
            ..Default::default()
        },
    )
    .unwrap();
    for (n, expected) in [0x903607c37a690a94, 0x932727f704591a19, 0x1b3e4b2161058987]
        .into_iter()
        .enumerate()
    {
        let opts = LightOptions {
            x87: true,
            legacy_bugs: true,
            ..volume(n as i32)
        };
        let actual = lighting_hash(&relight_with_options(&bsp, opts, None).unwrap());
        assert_eq!(actual, expected, "radiosity {n}");
    }
}

fn divider(lo: i32, hi: i32, material: &str) -> String {
    block(72, 88, lo, hi, 144, material)
}

fn block(left: i32, right: i32, lo: i32, hi: i32, top: i32, material: &str) -> String {
    format!(
        "
{{
({left} 0 0)({left} 1 0)({left} 0 1) {material}
({right} 0 0)({right} 0 1)({right} 1 0) {material}
(0 {lo} 0)(0 {lo} 1)(1 {lo} 0) {material}
(0 {hi} 0)(1 {hi} 0)(0 {hi} 1) {material}
(0 0 16)(1 0 16)(0 1 16) {material}
(0 0 {top})(0 1 {top})(1 0 {top}) {material}
}}"
    )
}

fn divided_room(brushes: &str) -> Vec<u8> {
    divided_hall(brushes, 144)
}

fn divided_hall(brushes: &str, end: i32) -> Vec<u8> {
    hall_with_light(brushes, end, "")
}

fn hall_with_light(brushes: &str, end: i32, properties: &str) -> Vec<u8> {
    hall_at(brushes, end, properties, "40 80 80")
}

fn hall_at(brushes: &str, end: i32, properties: &str, origin: &str) -> Vec<u8> {
    hall_with_entities(
        brushes,
        end,
        &format!(r#"{{ classname light origin "{origin}" light 80 _color "1 1 1" {properties} }}"#),
    )
}

fn hall_with_entities(brushes: &str, end: i32, entities: &str) -> Vec<u8> {
    let input = include_str!("../../../tests/fixtures/room.map")
        .replace("(144 ", &format!("({end} "))
        .replace("(160 ", &format!("({} ", end + 16))
        .replace("a_city_1/", "")
        .replace("80 80 80", "32 80 80")
        .replace("\n}\n}\n{", &format!("\n}}{brushes}\n}}\n{{"))
        + entities;
    compile_with_options(
        &parse_map(input.as_bytes()).unwrap(),
        None,
        Stages::default(),
        BspOptions {
            format: Format::V51,
            legacy_bugs: true,
            ..Default::default()
        },
    )
    .unwrap()
}

fn wall(x: i32, lo: i32, hi: i32) -> String {
    block(x, x + 8, lo, hi, 144, "Vil1 0 0 0 1 1")
}

#[test]
fn spot_volumes_match_wine_through_doorways_and_at_oblique_angles() {
    let door = wall(72, 16, 64) + &wall(72, 96, 144);
    for (brushes, target, power, radius, hashes) in [
        ("", "120 80 80", 80, 8, [0x16b2484056952c77; 2]),
        ("", "120 80 80", 80, 64, [0xc44d9b3aa4840efa; 2]),
        (&door, "120 80 80", 80, 32, [0x31480c1f895f33dc; 2]),
        (
            "",
            "121 54 35",
            400,
            48,
            [0x5895eb9c90782337, 0x4e41aa508b53e6ae],
        ),
        (
            "",
            "40 80 20",
            400,
            48,
            [0x8d31d67d24080c34, 0x55cf735d0e71683d],
        ),
        (
            &door,
            "109 96 87",
            400,
            48,
            [0xb4ed747fa479de80, 0xe1f370dd58da4328],
        ),
    ] {
        let entities = format!(
            r#"{{ classname light origin "40 80 80" light {power} _color "1 1 1" target spot radius {radius} }}
            {{ classname info_null targetname spot origin "{target}" }}"#
        );
        let bsp = hall_with_entities(brushes, 144, &entities);
        for (n, expected) in hashes.into_iter().enumerate() {
            let opts = LightOptions {
                x87: true,
                legacy_bugs: true,
                ..volume(n as i32)
            };
            let result = relight_with_options(&bsp, opts, None).unwrap();
            assert_eq!(
                lighting_hash(&result),
                expected,
                "{target}, radius {radius}, bounce {n}"
            );
        }
    }
}

#[test]
fn shared_volume_edges_blend_in_surface_order_up_to_the_normal_cutoff() {
    let left = block(32, 80, 32, 128, 64, "Vil1 0 0 0 1 1");
    for (z, hashes) in [
        (64, [0x61ddc9f7b6223f1b, 0xaae388e29a748ecb]),
        (72, [0xbee29bba9f0c0ba6, 0xdc3f9bdf03344839]),
        (80, [0x745f36422148ebb1, 0x415785b832def3c3]),
        (88, [0x9dd098cab67f8805, 0x56d497682b216a19]),
    ] {
        let right = block(80, 128, 32, 128, 64, "SR1 0 0 0 1 1").replace(
            "(0 0 64)(0 1 64)(1 0 64)",
            &format!("(80 32 64)(80 128 64)(128 32 {z})"),
        );
        let bsp = hall_at(&format!("{left}{right}"), 144, "", "60 80 120");
        for (n, expected) in hashes.into_iter().enumerate() {
            let options = LightOptions {
                x87: true,
                legacy_bugs: true,
                ..volume(n as i32)
            };
            let level = relight_with_options(&bsp, options, None).unwrap();
            assert_eq!(lighting_hash(&level), expected, "z {z}, radiosity {n}");
        }
    }
}

#[test]
fn tilted_volume_receivers_match_wine_on_both_projection_axes() {
    for (z, hashes) in [
        ("76", [0x8454310746bffa20, 0x85c7839a820bc788]),
        ("96", [0x5eb1e7efa0aeabda, 0x6093cb199e4841db]),
        ("56", [0x610121c68923519e, 0x67be08f9c1e6b034]),
        ("56.055", [0xde9c26583621696a, 0xfc66256768c29668]),
        ("96.03", [0xde053e78fff63260, 0xefe319be3adf5439]),
        ("61.94", [0x87ab3bba8d0ddba0, 0xc544195c7235cc9b]),
        ("86.32", [0x4aa5f949f59ddb1c, 0x9e82c2c6146b308e]),
        ("76.04", [0x344042a0cac26cd0, 0x4520d7872f2fcd14]),
        ("97.75", [0x4877d01634c0e8c5, 0x63bbcfed356ca011]),
    ] {
        let slope = block(72, 128, 40, 120, 144, "Vil1 0 0 0 1 1").replace(
            "(0 0 144)(0 1 144)(1 0 144)",
            &format!("(72 40 56)(72 120 {z})(128 40 84)"),
        );
        let bsp = hall_at(&slope, 144, "", "60 80 120");
        for (n, expected) in hashes.into_iter().enumerate() {
            let opts = LightOptions {
                x87: true,
                legacy_bugs: true,
                ..volume(n as i32)
            };
            let result = relight_with_options(&bsp, opts, None).unwrap();
            assert_eq!(lighting_hash(&result), expected, "z {z}, radiosity {n}");
        }
    }
}

#[test]
fn diagonal_cut_keeps_axial_planes_and_fills_polygon_margins() {
    // The diagonal leaves the two minimum axial sides with no area.
    // The low wedge also has a triangular top and pentagonal walls.
    for (top, hashes) in [
        (144, [0x2f66ec9a708d1703, 0x889cad4f4d6f5e04]),
        (80, [0x587c52ba6bb74d92, 0x3be2d6c5c0b5aaa9]),
    ] {
        let mut brush = block(80, 144, 80, 144, top, "Vil1 0 0 0 1 1");
        brush.pop();
        brush += "(144 80 0)(80 144 0)(144 80 1) Vil1 0 0 0 1 1\n}";
        let bsp = divided_room(&brush);
        for (n, expected) in hashes.into_iter().enumerate() {
            let opts = LightOptions {
                x87: true,
                legacy_bugs: true,
                ..volume(n as i32)
            };
            let result = relight_with_options(&bsp, opts, None).unwrap();
            assert_eq!(lighting_hash(&result), expected, "top {top}, radiosity {n}");
        }
    }
}

#[test]
fn portal_flood_matches_wine_beyond_128_surfaces() {
    // 138 quads, 47 clusters, 46 portals. Wine v51 -vol -radiosity 0.
    let mut brushes = String::new();
    for x in (56..760).step_by(32) {
        brushes += &wall(x, 16, 64);
        brushes += &wall(x, 96, 144);
    }
    let bsp = divided_hall(&brushes, 848);
    let opts = LightOptions {
        x87: true,
        legacy_bugs: true,
        ..volume(0)
    };
    let result = relight_with_options(&bsp, opts, None).unwrap();
    assert_eq!(lighting_hash(&result), 0xc29018397e19eca8);
}

#[test]
fn portal_flood_matches_wine_through_two_dividers() {
    for (brushes, hashes) in [
        (
            wall(56, 16, 64) + &wall(56, 96, 144) + &wall(96, 16, 64) + &wall(96, 96, 144),
            [0x2a4a6c45c87e3cbc, 0x1f4c00030ca1122b],
        ),
        (
            wall(56, 16, 72) + &wall(96, 80, 144),
            [0x83b1d0e0f8b4e549, 0x2558797e01599221],
        ),
        (
            wall(56, 16, 100) + &wall(96, 60, 144),
            [0x089326db0cd857d1, 0x442b313a66d25fc1],
        ),
    ] {
        let bsp = divided_room(&brushes);
        for (n, expected) in hashes.into_iter().enumerate() {
            let opts = LightOptions {
                x87: true,
                legacy_bugs: true,
                ..volume(n as i32)
            };
            let result = relight_with_options(&bsp, opts, None).unwrap();
            assert_eq!(lighting_hash(&result), expected, "{brushes}, radiosity {n}");
        }
    }
}

#[test]
fn attenuated_volume_beams_match_wine_through_doorway() {
    let walls = wall(56, 16, 64) + &wall(56, 96, 144);
    for (properties, hashes) in [
        (
            "atten_anglescale 0.6",
            [0x245f145bc7720dd8, 0xe9e579b6a26c0bb3],
        ),
        (
            "atten_distscale 3",
            [0x9d6c18a97f9386c3, 0x7553a57df4a4bea1],
        ),
        (
            "atten_distscale 0.5",
            [0x799c3ca48e87743b, 0x744a46fc527266a7],
        ),
        ("spawnflags 4", [0xcfb7d9f63836db2f, 0xbb03a3e6a0fda263]),
        ("spawnflags 8", [0x34bceda40eb90c86, 0xaa17a69065dc2d77]),
        ("spawnflags 1", [0x649e0aece778ac92; 2]),
        ("spawnflags 2", [0x68c00ea49d512325; 2]),
    ] {
        let bsp = hall_with_light(&walls, 144, properties);
        for (n, expected) in hashes.into_iter().enumerate() {
            let opts = LightOptions {
                x87: true,
                legacy_bugs: true,
                ..volume(n as i32)
            };
            let result = relight_with_options(&bsp, opts, None).unwrap();
            assert_eq!(
                lighting_hash(&result),
                expected,
                "{properties}, radiosity {n}"
            );
        }
    }
}

#[test]
fn doorway_matches_wine_with_radiosity_and_forced_trace() {
    let mat = "Vil1 0 0 0 1 1";
    let bsp = divided_room(&(divider(16, 64, mat) + &divider(96, 144, mat)));
    for (n, trace, expected) in [
        (0, false, 0xa85b6e94f4d8657c),
        (1, false, 0x58dd36a8e7b898ad),
        (0, true, 0x3e3ff1fd01937866),
    ] {
        let mut opts = LightOptions {
            x87: true,
            legacy_bugs: true,
            ..volume(n)
        };
        opts.volume.as_mut().unwrap().trace_light = trace;
        let result = relight_with_options(&bsp, opts, None).unwrap();
        assert_eq!(
            lighting_hash(&result),
            expected,
            "radiosity {n}, trace {trace}"
        );
        if !trace {
            for (no_trace, no_surface_trace) in [(true, false), (false, true)] {
                let switches = LightOptions {
                    no_trace,
                    no_surface_trace,
                    ..opts
                };
                let level = relight_with_options(&bsp, switches, None).unwrap();
                assert_eq!(
                    lighting_hash(&level),
                    expected,
                    "radiosity {n}, {switches:?}"
                );
            }
        }
    }
}

#[test]
fn color_filter_matches_wine_at_volume_boundaries() {
    use std::fs;
    let root = std::env::temp_dir().join(format!("shinemap-vl-pane-{}", std::process::id()));
    let effects = root.join("Effectors");
    fs::create_dir_all(&effects).unwrap();
    // A constant SurfColor needs only the header of a single STX image.
    let mut stx = [0u8; 216];
    stx[..4].copy_from_slice(b"SPCK");
    stx[20..24].copy_from_slice(b"Vil1");
    for (offset, value) in [
        (4, 1u32),
        (12, 1),
        (16, 20),
        (84, 108),
        (88, 108),
        (92, u32::MAX),
        (140, 64),
        (144, 64),
    ] {
        stx[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    fs::write(root.join("probe.stx"), stx).unwrap();
    fs::write(
        effects.join("probe.ses"),
        ".StartScript
.Effector 'Probered'
(
 ShineMap
 (
 LFType = Color
 SurfColor ( 1 0.5 0.25 )
 )
 Layer '0'
 (
 Map = probe/Vil1
 AlphaGen 'Fixed' ( 0.5 )
 )
)
.EndScript
",
    )
    .unwrap();
    let pane = divider(16, 144, "Probered 0 0 0 1 1 134217729 16 0");
    // The second light also filters the first light's contribution.
    // A style change must not reorder the two objects.
    for style in [0, 3] {
        let left = format!(r#"{{ classname light origin "40 80 80" light 80 style {style} }}"#);
        let right = r#"{ classname light origin "120 80 80" light 60 }"#;
        for (objects, expected) in [
            (format!("{left}\n{right}"), 0x8682db543ae70e48),
            (format!("{right}\n{left}"), 0xe1909083ec4e933e),
        ] {
            let bsp = hall_with_entities(&pane, 144, &objects);
            let result = crate::slv::relight_with_assets(
                &bsp,
                LightOptions {
                    x87: true,
                    legacy_bugs: true,
                    ..volume(0)
                },
                crate::slv::AssetPaths {
                    textures: Some(&root),
                    effectors: Some(&effects),
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(lighting_hash(&result), expected, "{objects}");
        }
    }
    let bsp = divided_room(&pane);
    for (flag, expected) in [
        ("default", 0xda60a9c69258c312),
        ("notrace", 0xda60a9c69258c312),
        ("nosurf", 0xda60a9c69258c312),
        ("accurate", 0xda60a9c69258c312),
        ("nofilter", 0x6950a8fdbc2cbfb9),
        ("trace", 0x672cb4b7c613ecac),
    ] {
        let mut opts = LightOptions {
            x87: true,
            legacy_bugs: true,
            ..volume(0)
        };
        opts.no_trace = flag == "notrace";
        opts.no_surface_trace = flag == "nosurf";
        let v = opts.volume.as_mut().unwrap();
        v.no_filter = flag == "nofilter";
        v.accurate_filter = flag == "accurate";
        v.trace_light = flag == "trace";
        let result = crate::slv::relight_with_assets(
            &bsp,
            opts,
            crate::slv::AssetPaths {
                textures: Some(&root),
                effectors: Some(&effects),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(lighting_hash(&result), expected, "{flag}");
    }
    let arch =
        include_str!("../../../tests/fixtures/arch.inc").replace("a_city_1/Vil1", "Probered");
    for (height, hashes) in [
        ("48", [0xac41d462c40956aa, 0x94a699b62a14eaee]),
        ("80", [0x1e8b8cb8d3f72e2e, 0x90c78a9384ef2997]),
        ("112", [0x5d54300de02fde20, 0xe2523a72095c1062]),
    ] {
        let input = include_str!("../../../tests/fixtures/room.map")
            .replace("a_city_1/", "")
            .replace("80 80 80", "32 80 80")
            .replace(
                "\n}\n}\n{",
                &format!("\n}}\n{}\n}}\n{{", arch.replace("112", height)),
            )
            + r#"{ classname light origin "60 80 120" light 80 _color "1 1 1" }"#;
        let bsp = compile_with_options(
            &parse_map(input.as_bytes()).unwrap(),
            None,
            Stages::default(),
            BspOptions {
                format: Format::V51,
                legacy_bugs: true,
                ..Default::default()
            },
        )
        .unwrap();
        for (n, expected) in hashes.into_iter().enumerate() {
            let opts = LightOptions {
                x87: true,
                legacy_bugs: true,
                ..volume(n as i32)
            };
            let result = crate::slv::relight_with_assets(
                &bsp,
                opts,
                crate::slv::AssetPaths {
                    textures: Some(&root),
                    effectors: Some(&effects),
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(
                lighting_hash(&result),
                expected,
                "filtered height {height}, radiosity {n}"
            );
        }
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "requires installed a_city_1.stx"]
fn per_pixel_volume_filters_match_wine() {
    use std::fs;
    let data = std::path::PathBuf::from(std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let effects = std::env::temp_dir().join(format!("shinemap-vl-pixel-{}", std::process::id()));
    fs::create_dir(&effects).unwrap();
    fs::write(
        effects.join("probe.ses"),
        ".StartScript
.Effector 'Probered'
(
 ShineMap
 (
 LFType = Color
 LFPerPixel
 SurfColor ( 1 0.5 0.25 )
 )
 Layer '0'
 (
 Map = a_city_1/Vil1
 AlphaGen 'Fixed' ( 0.5 )
 )
)
.EndScript
",
    )
    .unwrap();
    let arch =
        include_str!("../../../tests/fixtures/arch.inc").replace("a_city_1/Vil1", "Probered");
    let flat = arch.replace("112", "48");
    let offset = flat
        .replace("48 -1 ", "48 -0.75 ")
        .replace("48 0 ", "48 0.25 ")
        .replace("48 1 ", "48 1.25 ");
    let assets = crate::slv::AssetPaths {
        textures: Some(&data.join("Textures")),
        effectors: Some(&effects),
        ..Default::default()
    };
    let pane = |uv: &str| {
        block(
            72,
            80,
            16,
            144,
            144,
            &format!("Probered {uv} 134217729 16 0"),
        )
    };
    let script = fs::read_to_string(effects.join("probe.ses")).unwrap();
    for (index, (brush, origin, hashes)) in [
        (flat, "60 80 120", [0xb366a41ec509b002, 0x305983aea016be12]),
        (arch, "60 80 120", [0xfee496fadb41c105, 0x4676c609885d72a7]),
        (
            offset,
            "60 80 120",
            [0xaf581fdfc7635031, 0xcb167aa07058a8c5],
        ),
        (
            pane("0 0 0 1 1"),
            "40 80 80",
            [0x203cc8a54a332fce, 0x853739ceed44e49e],
        ),
        (
            pane("-20 -25 0 0.5 0.5"),
            "40 80 80",
            [0xf931f1464afc2daf, 0xce79a53a01616a0f],
        ),
        (
            pane("10 8 45 1 1"),
            "40 80 80",
            [0x381ff757f8799207, 0x406e56e4536f3ac7],
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let accurate = [
            [0x0ad0e6b256f97b23, 0x7850a08f649a90f3],
            [0x91c7ae0af2484e95, 0x2081a3ffea7449a7],
            [0xa61be0673fab9a5a, 0xec1165903dfc759a],
            [0x50d2f3878dcdbded, 0x16bb9b6e07692c0d],
            [0xeebd49057944ba8b, 0x0fb8264c0ce0d6fb],
            [0x1b01a1e35df77171, 0x7412489a4338926d],
        ][index];
        let normalized = [
            [0xf4caabad982b4f17, 0x1f3a7dc9fd8c70bf],
            [0xd828c5eef08b44e2, 0x2cc0201d3b1c0728],
            [0xab73a424d6326807, 0x70830906f47f8d73],
            [0x3e5889e74b702931, 0xf5e23f32b8287dd5],
            [0x60a6c26651c88e07, 0x4559efed9254adeb],
            [0xd88ad83134c1795b, 0x490702610054f69f],
        ][index];
        fs::write(effects.join("probe.ses"), &script).unwrap();
        let input = include_str!("../../../tests/fixtures/room.map")
            .replace("80 80 80", "32 80 80")
            .replace("\n}\n}\n{", &format!("\n}}\n{brush}\n}}\n{{"))
            + &format!(r#"{{ classname light origin "{origin}" light 80 _color "1 1 1" }}"#);
        let bsp = crate::slv::compile_with_assets(
            &parse_map(input.as_bytes()).unwrap(),
            assets,
            Stages::default(),
            BspOptions {
                format: Format::V51,
                legacy_bugs: true,
                ..Default::default()
            },
            None,
            None,
        )
        .unwrap();
        for (mode, expected_pair) in [hashes, accurate, normalized].into_iter().enumerate() {
            if mode == 2 {
                fs::write(
                    effects.join("probe.ses"),
                    script.replace(
                        "LFType = Color",
                        "LFType = AlphaColor\n LFNormalizedColor\n LFScale = 1.25",
                    ),
                )
                .unwrap();
            }
            for (n, expected) in expected_pair.into_iter().enumerate() {
                let mut opts = LightOptions {
                    x87: true,
                    legacy_bugs: true,
                    ..volume(n as i32)
                };
                opts.volume.as_mut().unwrap().accurate_filter = mode != 0;
                let result = crate::slv::relight_with_assets(&bsp, opts, assets).unwrap();
                assert_eq!(
                    lighting_hash(&result),
                    expected,
                    "{brush}, mode {mode}, radiosity {n}"
                );
            }
        }
        if let Some(hashes) = [
            [0xa0293ce242765354, 0xbfef537aed886e04],
            [0x7669fa1c13ab7e02, 0x1bd1a4364439ae66],
            [0x0d61d5dee14603d7, 0x43087d6e006bab63],
        ]
        .get(index)
        {
            fs::write(
                effects.join("probe.ses"),
                script.replace("LFType = Color", "NoLightMap\n LFType = Color"),
            )
            .unwrap();
            for (n, &expected) in hashes.iter().enumerate() {
                let result = crate::slv::compile_with_assets(
                    &parse_map(input.as_bytes()).unwrap(),
                    assets,
                    Stages {
                        light: Some(LightOptions {
                            x87: true,
                            legacy_bugs: true,
                            ..volume(n as i32)
                        }),
                        ..Default::default()
                    },
                    BspOptions {
                        format: Format::V51,
                        legacy_bugs: true,
                        ..Default::default()
                    },
                    None,
                    None,
                )
                .unwrap();
                assert_eq!(
                    lighting_hash(&result),
                    expected,
                    "NoLightMap {index} bounce {n}"
                );
            }
        }
    }
    fs::remove_dir_all(effects).unwrap();
}

#[test]
#[ignore = "requires installed a_city_1.stx"]
fn volume_surface_emitters_match_wine() {
    use std::fs;
    let data = std::path::PathBuf::from(std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let effects = std::env::temp_dir().join(format!("shinemap-vl-emit-{}", std::process::id()));
    fs::create_dir(&effects).unwrap();
    fs::write(
        effects.join("probe.ses"),
        ".StartScript
.Effector 'Probered'
(
 ShineMap
 (
 LFType = Color
 SurfColor ( 1 0.5 0.25 )
 )
 Layer '0'
 (
 Map = a_city_1/Vil1
 AlphaGen 'Fixed' ( 0.5 )
 )
)
.EndScript
",
    )
    .unwrap();
    let assets = crate::slv::AssetPaths {
        textures: Some(&data.join("Textures")),
        effectors: Some(&effects),
        ..Default::default()
    };
    let patch = |height: &str| {
        include_str!("../../../tests/fixtures/arch.inc")
            .replace("a_city_1/Vil1", "Probered")
            .replace("3 3 0 0 0", "3 3 134217729 16 0")
            .replace("112", height)
    };
    let wall = |power| {
        block(
            72,
            80,
            16,
            144,
            144,
            &format!("a_city_1/Vil1 0 0 0 1 1 1 1 {power}"),
        )
    };
    for (brush, origin, hashes, vertex, grid) in [
        (
            patch("48"),
            "60 80 120",
            [0xd03e8408ad05e363, 0x6ae460a914c54943],
            0x982ec1488c5f0bf5,
            0x99d13e96341b9eeb,
        ),
        (
            patch("80"),
            "60 80 120",
            [0xd73c8b2c136b15b1, 0xaf8d614ecbaf72f4],
            0x7124196b4b39f6f4,
            0x99d13e96341b9eeb,
        ),
        (
            patch("112"),
            "60 80 120",
            [0xc8f5ef0cf49b9909, 0x2625d36a6fc7173f],
            0x4632806fd54d666d,
            0xa64720d12f015448,
        ),
        (
            wall(16),
            "40 80 80",
            [0x2ef2d8d8c4a0c95b, 0xa03ecf2221d67008],
            0xa86fc254577d5699,
            0xf7acbc66b05b4005,
        ),
        (
            wall(150),
            "40 80 80",
            [0xf864657d99fb645d, 0x6332ce5b7166b67],
            0xe03788717ea05a79,
            0xde5e4feb86791fd1,
        ),
        (
            wall(1000),
            "40 80 80",
            [0x57b60e4b00b9f71e, 0x52f455a218b32978],
            0x5e244992f1d53c49,
            0x80362afdfad82410,
        ),
    ] {
        let input = include_str!("../../../tests/fixtures/room.map")
            .replace("80 80 80", "32 80 80")
            .replace("\n}\n}\n{", &format!("\n}}\n{brush}\n}}\n{{"))
            + &format!(r#"{{ classname light origin "{origin}" light 80 _color "1 1 1" }}"#);
        let bsp = crate::slv::compile_with_assets(
            &parse_map(input.as_bytes()).unwrap(),
            assets,
            Stages::default(),
            BspOptions {
                format: Format::V51,
                legacy_bugs: true,
                ..Default::default()
            },
            None,
            None,
        )
        .unwrap();
        for (n, expected) in hashes.into_iter().enumerate() {
            let opts = LightOptions {
                x87: true,
                legacy_bugs: true,
                ..volume(n as i32)
            };
            let result = crate::slv::relight_with_assets(&bsp, opts, assets).unwrap();
            let archive = ResourceArchive::parse(&result).unwrap();
            for (name, expected) in [
                ("SLighting", expected),
                ("SVertexes", vertex),
                ("SGridPoints", grid),
            ] {
                assert_eq!(
                    hash(&archive.read(name.as_bytes(), 1 << 24).unwrap().unwrap()),
                    expected,
                    "{name} {brush} bounce {n}"
                );
            }
        }
    }
    fs::remove_dir_all(effects).unwrap();
}

#[test]
#[ignore = "requires installed a_city_1.stx for the secondary light color"]
fn sky_volume_emission_matches_wine() {
    let data = std::path::PathBuf::from(std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let textures = data.join("Textures");
    let sky = r#""skycolor" "30 40 0""#;
    let sun = r#""sunorg" "0 0 1"
"suncolor" "100 50 0""#;
    let divider = || block(72, 80, 16, 96, 144, "a_city_1/Vil1 0 0 0 1 1");
    for (keys, wall, hashes) in [
        (
            sky.to_string(),
            String::new(),
            [0x92654bfbcff523ed, 0x68e3cec8eceb1402],
        ),
        (
            sun.to_string(),
            String::new(),
            [0x27cc69a96bbda676, 0xf26ca8fdb67f05e6],
        ),
        (
            sun.replace("0 0 1", "0 0 -1"),
            String::new(),
            [0x7854edeeaf2ddeb8, 0x30eb0a8a47901e8c],
        ),
        (
            sun.replace("0 0 1", "1 0 -2"),
            String::new(),
            [0xa38a22e5f71566fd, 0xb3dfc101e5bac925],
        ),
        (
            sun.replace("0 0 1", "1 2 -4"),
            String::new(),
            [0xdab6169efd6e906b, 0x84666a8a9a833cd0],
        ),
        (
            sun.replace("0 0 1", "0 0 -1"),
            divider(),
            [0x1107862dd4d02e6e, 0x23cd1aef3e9bd687],
        ),
        (
            sun.replace("0 0 1", "-1 1 -2"),
            divider(),
            [0x484c40dfe5463588, 0xa1038df4def2ec29],
        ),
        (
            sun.replace("0 0 1", "1 1 -1")
                .replace("100 50 0", "250 90 40"),
            divider(),
            [0x5272537f969a6feb, 0xb29569e15c808feb],
        ),
        (
            format!("{sky}\n{sun}"),
            block(72, 80, 16, 64, 144, "a_city_1/Vil1 0 0 0 1 1"),
            [0xab863f10cdd1aebf, 0x842af17fff2ee937],
        ),
    ] {
        let input = include_str!("../../../tests/fixtures/room.map")
            .replace("\"worldspawn\"", &format!("\"worldspawn\"\n{keys}"))
            .replace("SR1 0 0 0 0.5 0.5", "SR1 0 0 0 0.5 0.5 1 4 0")
            .replace("80 80 80", "32 80 80")
            .replace("\n}\n}\n{", &format!("\n}}{wall}\n}}\n{{"))
            + r#"{ classname light origin "40 80 80" light 80 _color "1 1 1" }"#;
        let bsp = compile_with_options(
            &parse_map(input.as_bytes()).unwrap(),
            Some(&textures),
            Stages::default(),
            BspOptions {
                format: Format::V51,
                legacy_bugs: true,
                ..Default::default()
            },
        )
        .unwrap();
        for (n, expected) in hashes.into_iter().enumerate() {
            let opts = LightOptions {
                x87: true,
                legacy_bugs: true,
                ..volume(n as i32)
            };
            let result = relight_with_options(&bsp, opts, Some(&textures)).unwrap();
            assert_eq!(lighting_hash(&result), expected, "{keys}, bounce {n}");
        }
    }
}

#[test]
fn direct_and_bounced_light_survive_relighting() {
    let bsp = room(Format::V51, RED, None);
    let bake = |o| lighting(&relight_with_options(&bsp, o, None).unwrap());
    let direct = bake(volume(0));
    let first = bake(volume(1));
    let second = bake(volume(2));
    assert!(direct.contains(&255));
    assert_eq!(direct.iter().filter(|&&c| c != 0).count(), 6 * 9 * 9);
    assert!(second.as_chunks::<3>().0.iter().all(|p| p[1..] == [0, 0]));
    for (a, b) in [(&direct, &first), (&first, &second)] {
        // Saturated red can pack to either 254 or 255.
        assert!(a.iter().zip(b).all(|(&x, &y)| x <= y || y >= 254));
        assert!(a.iter().zip(b).any(|(&x, &y)| x < 254 && x < y));
    }
    assert_eq!(direct, bake(volume(-1)));
    assert_eq!(
        second,
        bake(LightOptions {
            workers: Workers::new(3).unwrap(),
            ..volume(2)
        })
    );
    assert_eq!(second, lighting(&room(Format::V51, RED, Some(volume(2)))));
}

#[test]
fn volume_attenuation_changes_only_surface_lighting() {
    let dim = RED.replace("light 120", "light 120 atten_distscale 3");
    let light = |text, opts| lighting(&room(Format::V51, text, Some(opts)));
    let standard = LightOptions::default();
    assert_eq!(light(RED, standard), light(&dim, standard));
    let direct = light(RED, volume(0));
    let scaled = light(&dim, volume(0));
    assert!(direct.iter().zip(scaled).any(|(&a, b)| a < 254 && a > b));
}

#[test]
#[ignore = "requires installed models and a_city_1.stx"]
fn volume_mesh_shadows_and_self_shadowed_vertices_match_wine() {
    use crate::slv::{AssetPaths, compile_with_assets};
    let data = std::path::PathBuf::from(std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let assets = AssetPaths {
        textures: Some(&data.join("Textures")),
        models: Some(&data.join("models")),
        effectors: Some(std::path::Path::new("tests/fixtures")),
    };
    for (model, vertices, hashes) in [
        ("dish", 0x36807328b8c2e5a8, [0x45503a9893de8930; 2]),
        (
            "players/baster",
            0x570e024a0258179b,
            [0xeadf91458c03dd74, 0xc9392be52bda62b8],
        ),
    ] {
        let input = include_str!("../../../tests/fixtures/room.map")
            .replace("80 80 80", "32 80 80")
            + &format!(
                r#"
                {{ classname light origin "60 80 120" light 80 _color "1 1 1" }}
                {{ classname map_model origin "80 80 64" model "{model}.smd" angle 90 }}
            "#
            );
        for (n, expected) in hashes.into_iter().enumerate() {
            let opts = LightOptions {
                x87: true,
                legacy_bugs: true,
                ..volume(n as i32)
            };
            let result = compile_with_assets(
                &parse_map(input.as_bytes()).unwrap(),
                assets,
                Stages {
                    light: Some(opts),
                    ..Default::default()
                },
                BspOptions {
                    format: Format::V51,
                    legacy_bugs: true,
                    ..Default::default()
                },
                None,
                None,
            )
            .unwrap();
            assert_eq!(lighting_hash(&result), expected, "{model}, radiosity {n}");
            let lump = ResourceArchive::parse(&result)
                .unwrap()
                .read(b"SVertexes", 1 << 24)
                .unwrap()
                .unwrap();
            assert_eq!(hash(&lump), vertices, "{model}");
        }
    }
}

#[test]
#[ignore = "requires installed dish.smd and a_city_1.stx"]
fn filtered_mesh_skins_match_wine_in_combined_and_standalone_light() {
    use crate::slv::{AssetPaths, compile_with_assets, relight_with_assets};
    use std::fs;
    let data = std::path::PathBuf::from(std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let effects = std::env::temp_dir().join(format!("shinemap-vl-skin-{}", std::process::id()));
    fs::create_dir(&effects).unwrap();
    let assets = AssetPaths {
        textures: Some(&data.join("Textures")),
        models: Some(&data.join("models")),
        effectors: Some(&effects),
    };
    let input = include_str!("../../../tests/fixtures/room.map").replace("80 80 80", "32 80 80")
        + r#"
        { classname light origin "60 80 120" light 80 _color "1 1 1" }
        { classname map_model origin "80 80 64" model "dish.smd" angle 90 }
        "#;
    for (pixel, params, sun, hashes) in [
        ("", "", "", [0x6f82c83b2c0040fc, 0xb387d242e344cc91]),
        ("LFPerPixel", "", "", [0xacae5f659710d8c5; 2]),
        (
            "LFPerPixel",
            "Params ( Cull = None )",
            "",
            [0xd429c5154f025fbd; 2],
        ),
        ("LFPerPixel", "", "1 0 -2", [0x1a4e6fa3e0301647; 2]),
        ("LFPerPixel", "", "-1 0 -2", [0x1ddb2cb9907601b7; 2]),
        ("LFPerPixel", "", "0 0 -1", [0xe96f9779a4c308da; 2]),
        ("", "", "1 0 -2", [0xee0c56d453bccd14, 0x7c56b20b66254d73]),
    ] {
        let source = if sun.is_empty() {
            input.clone()
        } else {
            input
                .replace(
                    "\"worldspawn\"",
                    &format!("\"worldspawn\"\n\"sunorg\" \"{sun}\"\n\"suncolor\" \"100 50 0\""),
                )
                .replace("SR1 0 0 0 0.5 0.5", "SR1 0 0 0 0.5 0.5 1 4 0")
        };
        let entities = parse_map(source.as_bytes()).unwrap();
        fs::write(
            effects.join("probe.ses"),
            format!(
                ".Effector 'dish' ( {params}
             ShineMap ( LFType = Color {pixel} SurfColor ( 1 0.5 0.25 ) )
             Layer '0' ( Map = a_city_1/Vil1 AlphaGen 'Fixed' ( 0.5 ) ) )"
            ),
        )
        .unwrap();
        let compile = |light| {
            compile_with_assets(
                &entities,
                assets,
                Stages {
                    light,
                    ..Default::default()
                },
                BspOptions {
                    format: Format::V51,
                    legacy_bugs: true,
                    ..Default::default()
                },
                None,
                None,
            )
            .unwrap()
        };
        let bsp = compile(None);
        for (n, expected) in hashes.into_iter().enumerate() {
            let opts = LightOptions {
                x87: true,
                legacy_bugs: true,
                ..volume(n as i32)
            };
            let combined = compile(Some(opts));
            let standalone = relight_with_assets(&bsp, opts, assets).unwrap();
            assert_eq!(
                lighting_hash(&combined),
                expected,
                "{pixel} {params} {sun} {n}"
            );
            assert_eq!(
                lighting_hash(&standalone),
                expected,
                "{pixel} {params} {sun} {n}"
            );
        }
    }
    fs::remove_dir_all(effects).unwrap();
}

#[test]
fn vertical_span_scratch_matches_wine_on_narrow_patches() {
    // v51 +bsp +light -vol -threads 1, with zero through two bounces.
    // Moving the last row one unit changes the retained horizontal Y.
    for (ys, height, hashes) in [
        (
            &[48, 52, 56][..],
            3,
            [0x65875f38c60cbbb6, 0x05d89c4d64cdbf96, 0x5d256c3afe33fbb9],
        ),
        (
            &[48, 52, 57],
            5,
            [0x1bc9287f36eed1c9, 0xf2c3487e24f5179d, 0xd72b3f122cd65f1e],
        ),
        (
            &[32, 52, 56],
            4,
            [0x018a10d0af3d1665, 0x8c13c2edc0fb3e25, 0xc6fbc3fdb5cc6db2],
        ),
        (
            &[32, 52, 56, 60, 61],
            6,
            [0xe0231b903c59728e, 0x31b9bb799c2e0eae, 0xfccf5e8e6390e42b],
        ),
        (
            &[32, 52, 56, 60, 62],
            6,
            [0x6c72ab0f6b792bab, 0x7e22715d0d88cd01, 0xbc0fb2324a4e3cc2],
        ),
        (
            &[32, 52, 56, 60, 63],
            6,
            [0xb30d6d7d990215b8, 0xf17ba7313d0cc476, 0x92d7e5b25b1d1499],
        ),
        (
            &[32, 52, 56, 60, 61, 62, 63],
            6,
            [0xb30d6d7d990215b8, 0xf17ba7313d0cc476, 0x92d7e5b25b1d1499],
        ),
        (
            &[32, 52, 56, 60, 61, 62, 67],
            6,
            [0xbf2da6239ccb927b, 0x500c2e08a837e627, 0x89b283d5dedb4090],
        ),
        (
            &[32, 52, 56, 60, 61, 62, 71],
            6,
            [0xd9eff80c483db8b1, 0x837632c9dcb4c601, 0x3eda334ce4e2c148],
        ),
        (
            &[49, 50, 51, 52, 53, 54, 55, 56, 57],
            6,
            [0x5d64426658f61143, 0x4f283454051c1d6b, 0xee6b6c0e172fc802],
        ),
        (
            &[49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59],
            6,
            [0x3c920075eb530624, 0x11f35fcc0b5914d2, 0x948dd430726ecd43],
        ),
        (
            &[49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61],
            6,
            [0x72047b20f5f1cf43, 0x1ccdc08e27a8bfa7, 0x9e8c67ff7c12206a],
        ),
    ] {
        let mut patch = format!("\n{{\npatchDef2\n{{\nVil1\n( 3 {} 0 0 0 )\n(\n", ys.len());
        for (k, x) in [60, 64, 68].into_iter().enumerate() {
            patch.push_str("( ");
            for (j, y) in ys.iter().enumerate() {
                let z = if j == 1 { 67 } else { 64 };
                patch.push_str(&format!("( {x} {y} {z} {k} {j} ) "));
            }
            patch.push_str(")\n");
        }
        patch.push_str(")\n}\n}");
        let bsp = hall_at(&patch, 144, "", "60 80 120");
        let file = ResourceArchive::parse(&bsp).unwrap();
        let surfaces = file.read(b"SSurfaces", 1 << 20).unwrap().unwrap();
        let s = surfaces
            .as_chunks::<136>()
            .0
            .iter()
            .find(|s| word(*s, 8) == 2)
            .unwrap();
        assert_eq!((word(s, 56), word(s, 60)), (2, height));
        for (n, expected) in hashes.into_iter().enumerate() {
            let opts = LightOptions {
                legacy_bugs: true,
                x87: true,
                ..volume(n as i32)
            };
            let result = relight_with_options(&bsp, opts, None).unwrap();
            assert_eq!(lighting_hash(&result), expected, "{ys:?} bounce {n}");
        }
    }
}

#[test]
fn legacy_volume_reprojects_beams_at_explicit_relight_spacing() {
    let (walls, rest) = include_str!("../../../trenchbroom/room.map")
        .split_once("// brush 6")
        .unwrap();
    let (_, objects) = rest.split_once("// entity 1").unwrap();
    let source = format!("{walls}}}\n{objects}")
        .replace("info_player_start", "info_player_deathmatch")
        .replace("80 80 80", "48 80 80")
        .replace("80 80 120", "66 74 105")
        .replace("\"300\"", "\"600\"");
    let base = compile_with_options(
        &parse_map(source.as_bytes()).unwrap(),
        None,
        Stages::default(),
        BspOptions {
            format: Format::V51,
            legacy_bugs: true,
            ..Default::default()
        },
    )
    .unwrap();
    // Same 16-unit BSP in all eight Wine runs. Only the standalone
    // LIGHT INI and -radiosity change.
    for (spacing, expected) in [
        (16, [0xcf23b29854447da2, 0xe1fb244e4428a3a0]),
        (24, [0x1352ed65071466c6, 0xa42935a845bcb371]),
        (32, [0xc8140c85c0785128, 0x735b0119ae2f2539]),
        (64, [0x35bedf7444f9b35c, 0x185f38a25202cb9c]),
    ] {
        for (bounce, hash) in expected.into_iter().enumerate() {
            let options = LightOptions {
                lm_resolution: Some(spacing),
                legacy_bugs: true,
                x87: true,
                ..volume(bounce as i32)
            };
            let result = relight_with_options(&base, options, None).unwrap();
            assert_eq!(lighting_hash(&result), hash, "{spacing} / {bounce}");
        }
    }
}

#[test]
fn standalone_light_recovers_missing_wine_sample_size() {
    let arch = include_str!("../../../tests/fixtures/arch.inc");
    let wide = r#"{
patchDef2
{
a_city_1/Vil1
( 3 3 0 0 0 )
(
( ( 24 48 64 0 0 ) ( 24 52 67 0 1 ) ( 24 56 64 0 2 ) )
( ( 80 48 64 1 0 ) ( 80 52 67 1 1 ) ( 80 56 64 1 2 ) )
( ( 136 48 64 2 0 ) ( 136 52 67 2 1 ) ( 136 56 64 2 2 ) )
)
}
}"#;
    // Wine +bsp +light -threads 1 -samplesize N, then the same command
    // with -vol -radiosity 0 and 1. Omit N from all standalone relights.
    for (patch, step, classic, hashes) in [
        (
            arch,
            8,
            0xffd6a27bf7f8288e,
            [0x20fc36106f6d1c08, 0xf8c55ea5cb90ef49],
        ),
        (
            arch,
            12,
            0x5afef6bfb1ae62e1,
            [0xce79969766f131df, 0x80c47132d3c45561],
        ),
        (
            arch,
            24,
            0x7becb68131b974ce,
            [0x145ee901ff42afc5, 0xdaad1721aa4e5417],
        ),
        (
            wide,
            72,
            0x2c153186ed9080b1,
            [0xfbf79963be9af44b, 0xb10144c37e0a6158],
        ),
        (
            wide,
            112,
            0x29520da1ab88a1a1,
            [0x3139dcb8eb1c2ce6, 0x8387491138f49489],
        ),
        (wide, 128, 0xdc6449eae2ea9943, [0x7a1602108d23bcb0; 2]),
    ] {
        let input = include_str!("../../../tests/fixtures/room.map")
            .replace("80 80 80", "32 80 80")
            .replace("\n}\n}\n{", &format!("\n}}\n{patch}\n}}\n{{"))
            + r#"{ classname light origin "60 80 120" light 80 }"#;
        let entities = parse_map(input.as_bytes()).unwrap();
        let bsp = compile_with_options(
            &entities,
            None,
            Stages::default(),
            BspOptions {
                format: Format::V51,
                legacy_bugs: true,
                lm_resolution: Some(step),
                ..Default::default()
            },
        )
        .unwrap();
        for (mode, expected) in [
            (LightOptions::default(), classic),
            (volume(0), hashes[0]),
            (volume(1), hashes[1]),
        ] {
            let opts = LightOptions {
                legacy_bugs: true,
                x87: true,
                ..mode
            };
            let result = relight_with_options(&bsp, opts, None).unwrap();
            assert_eq!(
                lighting_hash(&result),
                expected,
                "step {step}, bounces {:?}",
                mode.volume.map(|o| o.radiosity)
            );
        }
    }
}

#[test]
fn archived_patch_grid_requires_every_control_uv_in_both_directions() {
    let entities = parse_map(include_bytes!("../../../trenchbroom/room.map")).unwrap();
    for legacy_bugs in [false, true] {
        let bsp = compile_with_options(
            &entities,
            None,
            Stages::default(),
            BspOptions {
                format: Format::V51,
                legacy_bugs,
                ..Default::default()
            },
        )
        .unwrap();
        let file = ResourceArchive::parse(&bsp).unwrap();
        let surfaces = file.read(b"SSurfaces", 1 << 20).unwrap().unwrap();
        let vertices = file.read(b"SVertexes", 1 << 20).unwrap().unwrap();
        let s = surfaces
            .as_chunks::<136>()
            .0
            .iter()
            .find(|s| word(*s, 8) == 2)
            .unwrap();
        let mut controls = vertices[atlas::span(s, &vertices).unwrap()].to_vec();
        let matches = |v: &[u8]| atlas::alternate_patch_grid(s, v, !legacy_bugs, 16.).is_some();
        assert!(matches(&controls));
        for offset in (0..controls.len()).step_by(44) {
            for component in [20, 24] {
                controls[offset + component] ^= 1;
                assert!(!matches(&controls));
                controls[offset + component] ^= 1;
            }
        }
        let bake = |legacy_bugs| {
            relight_with_options(
                &bsp,
                LightOptions {
                    legacy_bugs,
                    ..volume(1)
                },
                None,
            )
            .unwrap()
        };
        assert!(bake(false) == bake(true));
    }
}

#[test]
fn patch_facets_match_wine_with_and_without_bounces() {
    let arch = include_str!("../../../tests/fixtures/arch.inc");
    for (height, origin, no_cull, hashes) in [
        (
            "48",
            "60 80 120",
            false,
            [0x4ac9c6e57955a532, 0x0e6a6077593ce91e],
        ),
        (
            "80",
            "60 80 120",
            false,
            [0xd0ad233cd84addf3, 0xcb8bf5bf115c24f8],
        ),
        (
            "112",
            "60 80 120",
            false,
            [0xb082afa788cef267, 0x9804bb0c244cd02b],
        ),
        (
            "48",
            "65 72 26",
            false,
            [0x60b937ae43b98713, 0x4e2e37ebbeafebbb],
        ),
        (
            "112",
            "65 72 26",
            false,
            [0x202c7968b15bffc3, 0x186b48ba24f3e8e7],
        ),
        (
            "48",
            "65 72 26",
            true,
            [0xf67bd6d5557fc74d, 0xd34c0c0eff2a6511],
        ),
        (
            "112",
            "65 72 26",
            true,
            [0x7c1b2b0d800699b4, 0xb2330bb53aeb2558],
        ),
    ] {
        let input = include_str!("../../../tests/fixtures/room.map")
            .replace("80 80 80", "32 80 80")
            .replace(
                "\n}\n}\n{",
                &format!("\n}}\n{}\n}}\n{{", arch.replace("112", height)),
            )
            + &format!(r#"{{ classname light origin "{origin}" light 80 _color "1 1 1" }}"#);
        let bsp = compile_with_options(
            &parse_map(input.as_bytes()).unwrap(),
            None,
            Stages::default(),
            BspOptions {
                format: Format::V51,
                legacy_bugs: true,
                ..Default::default()
            },
        )
        .unwrap();
        for (n, expected) in hashes.into_iter().enumerate() {
            let mut opts = LightOptions {
                x87: true,
                legacy_bugs: true,
                ..volume(n as i32)
            };
            opts.volume.as_mut().unwrap().no_backface_culling = no_cull;
            let result = relight_with_options(&bsp, opts, None).unwrap();
            assert_eq!(
                lighting_hash(&result),
                expected,
                "height {height}, origin {origin}, no_cull {no_cull}, radiosity {n}"
            );
            if height == "112" {
                opts.legacy_bugs = false;
                let relit = relight_with_options(&bsp, opts, None).unwrap();
                assert_eq!(
                    lighting_hash(&relit),
                    expected,
                    "archived legacy patch, bounce {n}"
                );
            }
        }
    }
}

#[test]
fn patch_and_planar_margins_receive_ambient_after_radiosity() {
    let input = include_str!("../../../tests/fixtures/room.map").replace(
        "\"worldspawn\"",
        &format!(
            "\"worldspawn\"\nambient 48 _color \"1 0.5 0.25\"\n{}",
            include_str!("../../../tests/fixtures/arch.inc")
        ),
    );
    let bsp = compile_with_options(
        &parse_map(input.as_bytes()).unwrap(),
        None,
        Stages::default(),
        BspOptions {
            format: Format::V51,
            ..Default::default()
        },
    )
    .unwrap();
    let result = relight_with_options(&bsp, volume(2), None).unwrap();
    let rgb = lighting(&result);
    let surfaces = ResourceArchive::parse(&result)
        .unwrap()
        .read(b"SSurfaces", 1 << 24)
        .unwrap()
        .unwrap();
    let mut patch = false;
    for s in surfaces.as_chunks::<136>().0 {
        let [page, x, y, w, h] = [44, 48, 52, 56, 60].map(|i| word(s, i) as usize);
        if page == u32::MAX as usize {
            continue;
        }
        patch |= word(s, 8) == 2;
        for row in y..y + h {
            for col in x..x + w {
                let i = ((page * 128 + row) * 128 + col) * 3;
                assert_eq!(rgb[i..i + 3], [48, 24, 12]);
            }
        }
    }
    assert!(patch);
}

#[test]
fn trace_override_uses_standard_lightmaps_and_v50_rejects_volume() {
    let mut trace = volume(1);
    trace.volume.as_mut().unwrap().trace_light = true;
    let bsp = room(Format::V51, RED, None);
    assert_eq!(
        relight_with_options(&bsp, trace, None).unwrap(),
        relight_with_options(&bsp, LightOptions::default(), None).unwrap()
    );
    assert!(
        relight_with_options(&room(Format::V50, RED, None), volume(0), None)
            .unwrap_err()
            .contains("requires v51")
    );
}

#[test]
fn nested_back_fragments_round_before_rejoining_front() {
    let mut world = World::default();
    // Visit x<0 first, then split 0..2 at 1 before reaching x>2.
    for (distance, children) in [(0., [1, 3]), (2., [4, 2]), (1., [5, 6])] {
        let (plane, _) = world
            .planes
            .intern(Plane {
                normal: [1., 0., 0.],
                distance,
            })
            .unwrap();
        world.nodes.push(Node::Split { plane, children });
    }
    for cluster in 0..4 {
        world.nodes.push(Node::Leaf(crate::bsp::Leaf {
            cluster: Some(cluster),
            ..Default::default()
        }));
    }
    let polygon = vec![[-1., 0., 0.], [3., 0., 0.], [3., 1., 0.], [-1., 1., 0.]];
    let area = cast::volume_area(&world, polygon, Some([0., 0., 1.]), |id, _| {
        Ok(match id {
            3 => 1.,
            5 | 6 => f32::EPSILON / 2.,
            _ => 0.,
        })
    })
    .unwrap();
    assert_eq!(area, 1. + f32::EPSILON);
}

#[test]
fn coplanar_volume_links_both_leaves_but_measures_only_the_facing_side() {
    let mut world = World::default();
    let (plane, _) = world
        .planes
        .intern(Plane {
            normal: [1., 0., 0.],
            distance: 0.,
        })
        .unwrap();
    let leaf = |cluster| {
        Node::Leaf(crate::bsp::Leaf {
            cluster: Some(cluster),
            ..Default::default()
        })
    };
    world.nodes = vec![
        Node::Split {
            plane,
            children: [1, 2],
        },
        leaf(0),
        leaf(1),
    ];
    let polygon = vec![[0., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
    for (normal, expected) in [
        (None, vec![2, 1]),
        (Some([1., 0., 0.]), vec![1]),
        (Some([-1., 0., 0.]), vec![2]),
    ] {
        let mut leaves = Vec::new();
        cast::visit_volume(&world, polygon.clone(), normal, |id, part| {
            assert_eq!(part, polygon);
            leaves.push(id);
            Ok(())
        })
        .unwrap();
        assert_eq!(leaves, expected);
    }
}

#[test]
fn crossing_fast_paths_match_full_chop_with_reused_buffers() {
    let plane = Plane {
        normal: [1., 0., 0.],
        distance: 0.,
    };
    let mut scratch = vec![[42.; 3]; 8];
    let mut poly = Vec::new();
    for mut pattern in 0..5usize.pow(4) {
        poly.clear();
        for [y, z] in [[0., 0.], [1., 0.], [1., 1.], [0., 1.]] {
            let x = [-1., -0.009, 0., 0.009, 1.][pattern % 5];
            pattern /= 5;
            poly.push([x, y, z]);
        }
        let mut expected = poly.clone();
        if expected.iter().any(|p| p[0] > 0.01) {
            cast::chop(&mut expected, &mut Vec::new(), plane, 0.01);
        } else {
            expected.clear();
        }
        assert_eq!(
            cast::clip_crossing(&mut poly, &mut scratch, plane),
            expected.len() >= 3
        );
        assert_eq!(poly, expected);
    }
}

#[test]
fn clipping_rejects_a_back_winding_with_three_on_plane_vertices() {
    let plane = Plane {
        normal: [1., 0., 0.],
        distance: 0.,
    };
    let mut points = vec![[0., 0., 0.], [0.005, 1., 0.], [0., 2., 0.]];
    let mut scratch = Vec::new();
    cast::chop(&mut points, &mut scratch, plane, 0.01);
    assert_eq!(points.len(), 3);
    // At a portal this same ON result must not spawn a new beam.
    assert!(!cast::clip_crossing(
        &mut points.clone(),
        &mut scratch,
        plane
    ));
    points.push([-1., 1., 0.]);
    cast::chop(&mut points, &mut scratch, plane, 0.01);
    assert!(points.is_empty());
}

#[test]
fn split_distance_rounds_the_dot_product_before_the_coplanar_test() {
    let plane = Plane {
        normal: stored([0.6, 0.8, 0.]),
        distance: 1024.,
    };
    let p = stored([1024.0001, 512.12488, 0.]);
    assert!(plane.signed(p) > 0.1);
    assert_eq!(cast::winding_distance(plane, p), 0.0999755859375);
}

// Capture the original float precision before ambient, saturation and
// quantization hide errors. Only the fixture's calling thread opts in.
#[cfg(not(debug_assertions))]
thread_local! {
    static ATLAS: std::cell::Cell<Option<(usize,u64,u64)>> = const { std::cell::Cell::new(None) };
}

#[cfg(not(debug_assertions))]
pub(super) fn capture_atlas(maps: &[Vec<Texel>]) {
    if ATLAS.get().is_none() {
        return;
    }
    let mut areas = Vec::new();
    let mut colors = Vec::new();
    for t in maps.iter().flatten() {
        areas.extend((t.area as f32).to_le_bytes());
        colors.extend(t.color.into_iter().flat_map(|x| (x as f32).to_le_bytes()));
    }
    ATLAS.set(Some((areas.len() / 4, hash(&areas), hash(&colors))));
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore = "requires SHINEMAP_RUSCUS58_MAP and SHINEMAP_RUSCUS58_TEXTURES; exact VIS and volume LIGHT"]
fn ruscus58_two_bounces_match_wine_before_quantization() {
    let src = std::fs::read(std::env::var_os("SHINEMAP_RUSCUS58_MAP").unwrap()).unwrap();
    let textures =
        std::path::PathBuf::from(std::env::var_os("SHINEMAP_RUSCUS58_TEXTURES").unwrap());
    let workers = Workers::new(4).unwrap();
    ATLAS.set(Some((0, 0, 0)));
    let combined = compile_with_options(
        &parse_map(&src).unwrap(),
        Some(&textures),
        Stages {
            vis: Some(crate::vis::VisOptions {
                workers,
                ..Default::default()
            }),
            light: Some(LightOptions {
                legacy_bugs: true,
                x87: true,
                workers,
                ..volume(2)
            }),
        },
        BspOptions {
            format: Format::V51,
            legacy_bugs: true,
            ..Default::default()
        },
    )
    .unwrap();
    // Serial Wine 0045ea94, 2,373 world surfaces. The portal sphere
    // affects 23 samples after filling; only surface 1745 changes bytes.
    assert_eq!(
        ATLAS.take(),
        Some((368578, 0x3c124870b0b1a821, 0xbcdc6a0d7d44d96c))
    );
    assert_eq!(lighting_hash(&combined), 0x55d6ced0f174e6c7);
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with halls.slv, textures and models"]
fn recovered_halls_combined_beams_match_wine_before_quantization() {
    use std::{fs, path::PathBuf};
    let data = PathBuf::from(std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let level = fs::read(data.join("Maps/halls.slv")).unwrap();
    let map = crate::slv::decompile_map(&level).unwrap();
    ATLAS.set(Some((0, 0, 0)));
    compile_with_options(
        &parse_map(&map.source).unwrap(),
        Some(&data.join("Textures")),
        Stages {
            vis: None,
            light: Some(LightOptions {
                legacy_bugs: true,
                x87: true,
                workers: Workers::new(4).unwrap(),
                ..volume(0)
            }),
        },
        BspOptions {
            format: Format::V51,
            legacy_bugs: true,
            ..Default::default()
        },
    )
    .unwrap();
    // Wine 0045ea94, 3,393 world surfaces in disk order.
    assert_eq!(
        ATLAS.take(),
        Some((280531, 0xabd67c589f2023d9, 0x6ea31d1310e01363))
    );
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with PONR.slv and textures"]
fn recovered_ponr_relight_preserves_combined_portal_precision() {
    use crate::slv::{AssetPaths, compile_with_assets, decompile_map, recover_model};
    use std::{fs, path::PathBuf};
    let data = PathBuf::from(std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let level = fs::read(data.join("Maps/PONR.slv")).unwrap();
    let map = decompile_map(&level).unwrap();
    let models = std::env::temp_dir().join(format!("shinemap-ponr-atlas-{}", std::process::id()));
    fs::create_dir(&models).unwrap();
    fs::write(
        models.join("tank.smd"),
        recover_model(&level, b"tank.smd").unwrap(),
    )
    .unwrap();
    let textures = data.join("Textures");
    let opts = LightOptions {
        legacy_bugs: true,
        x87: true,
        workers: Workers::new(4).unwrap(),
        ..volume(0)
    };
    ATLAS.set(Some((0, 0, 0)));
    let combined = compile_with_assets(
        &parse_map(&map.source).unwrap(),
        AssetPaths {
            textures: Some(&textures),
            models: Some(&models),
            ..Default::default()
        },
        Stages {
            vis: None,
            light: Some(opts),
        },
        BspOptions {
            format: Format::V51,
            legacy_bugs: true,
            ..Default::default()
        },
        None,
        None,
    );
    fs::remove_dir_all(models).unwrap();
    let combined = combined.unwrap();
    let expected = ATLAS.take().unwrap();
    // Wine 0045ea94: world footprint count, coverage and RGB before
    // quantization hides differences in portals and beam clipping.
    assert_eq!(expected, (548104, 0x607fc6228f5a9fde, 0xfee2ee7c3755410b));
    ATLAS.set(Some((0, 0, 0)));
    let standalone = relight_with_options(&combined, opts, Some(&textures)).unwrap();
    assert_eq!(ATLAS.take(), Some(expected));
    assert!(lighting(&standalone) == lighting(&combined));
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore = "requires SHINEMAP_HT_DM2 with overlaid assets"]
fn ht_dm2_coarse_radiosity_floats_match_wine() {
    // At LMResolution=64 several footprints cross nested back branches.
    // A flat leaf sum changes seven areas even though one-bounce bytes match.
    let root = std::path::PathBuf::from(std::env::var_os("SHINEMAP_HT_DM2").unwrap());
    let src = std::fs::read(root.join("source.map")).unwrap();
    let opts = LightOptions {
        legacy_bugs: true,
        x87: true,
        lm_resolution: Some(64),
        ..volume(1)
    };
    ATLAS.set(Some((0, 0, 0)));
    let combined = compile_with_options(
        &parse_map(&src).unwrap(),
        Some(&root.join("Data/Textures")),
        Stages {
            vis: None,
            light: Some(opts),
        },
        BspOptions {
            format: Format::V51,
            legacy_bugs: true,
            lm_resolution: Some(64),
            ..Default::default()
        },
    )
    .unwrap();
    // Original buffers at 0045ea94, after seam blending and before ambient.
    assert_eq!(
        ATLAS.take(),
        Some((41398, 0xefa068bb9bbd52fe, 0xfbed9c3e5663f544))
    );
    assert_eq!(lighting_hash(&combined), 0x096cc4ea78e5bf42);
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore = "requires SHINEMAP_HT_DM2 with overlaid assets"]
fn ht_dm2_volume_floats_match_wine() {
    // v51 +bsp +light -vol -threads 1. Read the Wine area and RGB buffers
    // after 0045d750, in world surface order, row-major per rectangle.
    let expected = Some((220560, 0x558594140b1866b6, 0x92b16be8d8274cbd));
    let root = std::path::PathBuf::from(std::env::var_os("SHINEMAP_HT_DM2").unwrap());
    let src = std::fs::read(root.join("source.map")).unwrap();
    let textures = root.join("Data/Textures");
    let opts = LightOptions {
        legacy_bugs: true,
        x87: true,
        ..volume(0)
    };
    ATLAS.set(Some((0, 0, 0)));
    let combined = compile_with_options(
        &parse_map(&src).unwrap(),
        Some(&textures),
        Stages {
            vis: None,
            light: Some(opts),
        },
        BspOptions {
            format: Format::V51,
            legacy_bugs: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(ATLAS.take(), expected);
    ATLAS.set(Some((0, 0, 0)));
    let standalone = relight_with_options(&combined, opts, Some(&textures)).unwrap();
    assert_eq!(ATLAS.take(), expected);
    assert_eq!(lighting_hash(&standalone), 0x5a00a63c49e79b45);
}

#[test]
fn emitter_area_preserves_wine_secondary_power() {
    // ht_dm2 surface 4053, Wine 00460fd3 at atlas sample 242708.
    let polygon = [
        [138.6666717529297, 401.5238037109375, 448.],
        [-640., 640., 448.],
        [-640., -256., 448.],
    ];
    let area = winding_area(&polygon);
    assert_eq!(area, 348842.65625);
    let flux = (area * 86.2478256225586) as f32;
    assert_eq!(flux * 0.05, 1504346.);
}

#[test]
fn fan_center_edges_preserve_volume_coverage() {
    // PONR surface 3715, column 11, row 3 at 0045ea94. The texel
    // straddles the diagonal from the fan center to the bottom corner.
    let base = stored([-1455.9998, 1696., -512.]);
    let steps = [stored([-2.6664932, 16., 0.]), [0., 0., 16.]];
    let center = stored([-1462.4, 1734.4, -148.8]);
    let corner = [-1488., 1888., -512.];
    let mut area = 0f32;
    for [a, b, c] in [
        [center, corner, [-1488., 1888., 416.]],
        [center, [-1456., 1696., -512.], corner],
    ] {
        let plane = cast::facet_plane(a, b, c).unwrap();
        let facet = Facet::with_edges::<true>(plane, &[a, b, c], 0);
        let mut cell = [(10.5, 2.5), (11.5, 2.5), (11.5, 3.5), (10.5, 3.5)]
            .map(|(x, y)| atlas_point(base, steps, x, y))
            .to_vec();
        for edge in facet.edges {
            cast::chop(&mut cell, &mut Vec::new(), cast::reverse(edge), 0.);
        }
        area += winding_area(&cell) as f32;
    }
    assert_eq!(area, 259.534);
}

#[test]
fn stitching_chops_solid_interiors_but_keeps_coplanar_faces() {
    let entities = parse_map(include_bytes!("../../../tests/fixtures/room.map")).unwrap();
    let level = RebuiltWorld::build_v51(&entities).unwrap();
    let wall = level
        .world
        .brushes
        .iter()
        .find(|b| b.maxs[0] == 16.)
        .unwrap();
    let visible_area = |z| {
        let mut pieces = Vec::new();
        let square = vec![[8., 64., z], [24., 64., z], [24., 80., z], [8., 80., z]];
        chop_brush(square, wall, &level.world.planes, &mut pieces).unwrap();
        let mut t = Texel::default();
        for piece in pieces {
            t.include(&piece);
        }
        t.area
    };
    assert_eq!(visible_area(80.), 128.);
    assert_eq!(visible_area(wall.maxs[2]), 256.);
}
