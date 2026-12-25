use shinemap::{
    map::{parse_map, write_map},
    slv::{BspOptions, Format, Stages, compile_with_options, decompile_map, update_objects},
    vis::VisOptions,
};

#[test]
fn editor_room_retains_projection_flags_and_patch_in_both_formats() {
    let source = include_bytes!("../trenchbroom/room.map");
    let header = b"// Game: Shine\n// Format: Quake3 (legacy)\n";
    assert!(source.starts_with(header));
    let entities = parse_map(source).unwrap();
    assert!(write_map(&entities).unwrap().starts_with(header));
    let world = &entities[0];
    assert_eq!(world.brushes.len(), 6);
    let face = world.brushes[0]
        .iter()
        .find(|f| f.overrides.is_some())
        .unwrap();
    assert_eq!(face.material, b"a_city_1/Vil1");
    assert_eq!(face.texture, [7., -3., 30., 0.5, 0.5]);
    assert_eq!(face.overrides, Some([1, 2, 77]));
    assert_eq!(world.patches[0].points[4], [80., 80., 112., 0., 1.]);
    for format in [Format::V50, Format::V51] {
        let stages = Stages {
            vis: Some(VisOptions {
                fast: true,
                ..Default::default()
            }),
            light: Some(Default::default()),
        };
        let slv = compile_with_options(
            &entities,
            None,
            stages,
            BspOptions {
                format,
                ..Default::default()
            },
        )
        .unwrap();
        let exported = decompile_map(&slv).unwrap();
        assert_eq!(exported.nonzero_patch_headers, 0);
        assert!(exported.source.starts_with(header));
        let recovered = parse_map(&exported.source).unwrap();
        assert!(update_objects(&slv, &recovered).unwrap() == slv);
    }
}

#[test]
fn warn_about_patch_flags_lost_on_editor_save() {
    let source = include_str!("../trenchbroom/room.map").replace("3 3 0 0 0", "3 3 32 77 0");
    let entities = parse_map(source.as_bytes()).unwrap();
    let slv = shinemap::slv::compile_bsp(&entities, None).unwrap();
    let exported = decompile_map(&slv).unwrap();
    assert_eq!(exported.nonzero_patch_headers, 1);
    let recovered = parse_map(&exported.source).unwrap();
    assert_eq!(recovered[0].patches[0].parameters, [32., 77., 0.]);
}
