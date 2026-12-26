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
fn sealed_room_matches_wine_volume_samples() {
    // v51 3d07660b, +light -vol -threads 1 -radiosity N on the same
    // unlit room BSP. Hash all decoded SLighting bytes except for the
    // 254/255 distinction in saturated red (x87 precision).
    for (light, expected) in [
        (
            r#"{ classname light origin "80 80 80" light 70 _color "1 .5 .25" }"#,
            [0x33e68409ed71ff11; 3],
        ),
        (
            r#"{ classname light origin "80 80 38" light 65 _color "1 0 0" }"#,
            [0xe81c68fa52ebe8a4; 3],
        ),
        (
            RED,
            [0xf6e23a84d4e8365a, 0x3906ad879bb2815e, 0xa21cef975c1428ed],
        ),
        (
            r#"{ classname light origin "46 67 120" light 180 _color "1 .57 .3" }"#,
            [0xf17137f86d469932, 0x82d9a84058710e5b, 0xad680e1b2599e028],
        ),
    ] {
        let bsp = room(Format::V51, light, None);
        for (n, hash) in expected.into_iter().enumerate() {
            let opts = LightOptions {
                x87: true,
                legacy_bugs: true,
                ..volume(n as i32)
            };
            let rgb = lighting(&relight_with_options(&bsp, opts, None).unwrap());
            let mut actual = 0xcbf29ce484222325u64;
            for (i, byte) in rgb.into_iter().enumerate() {
                let channel = if i % 3 == 0 { byte.min(254) } else { byte };
                actual = (actual ^ u64::from(channel)).wrapping_mul(0x100000001b3);
            }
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
        let rgb = lighting(&relight_with_options(&bsp, opts, None).unwrap());
        let actual = rgb.into_iter().fold(0xcbf29ce484222325u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        });
        assert_eq!(actual, expected, "radiosity {n}");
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
        chop_brush(square, wall, &mut pieces).unwrap();
        let mut t = Texel::default();
        for piece in pieces {
            t.include(&piece);
        }
        t.area
    };
    assert_eq!(visible_area(80.), 128.);
    assert_eq!(visible_area(wall.maxs[2]), 256.);
}

#[test]
fn accurate_filter_truncates_five_by_five_window_at_edges() {
    let sample = |[x, y]: [f64; 2]| [x as f32, y as f32, (x * y) as f32];
    assert_eq!(
        accurate_filter([1.25, 3.5], [8.; 2], sample),
        [1.5, 3., 4.5]
    );
    assert_eq!(accurate_filter([7., 7.], [8.; 2], sample), [6., 6., 36.]);
}
