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
