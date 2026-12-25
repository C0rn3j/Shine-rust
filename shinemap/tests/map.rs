use shinemap::map::{parse_map, write_map};

#[test]
fn rewrite_preserves_source_fields_and_geometry_order() {
    let src = b"{ name \"\xff\" name \"\" path \"models\\test\"
    { (0 0 0)(1 0 0)(0 1 0) \"#white wall\" -0 2 45 .5 1
    }
    {patchDef2 { \"test;\xff\" (1 2 16777217 33.9999999 77) (((1 2 3 4 5)(6 7 8 9 10))) }}
    { (0 0 0)(1 0 0)(0 1 0) two 0 0 0 1 1 0 0 0
    }}";
    let original = parse_map(src).unwrap();
    let text = write_map(&original).unwrap();
    let parsed = parse_map(&text).unwrap();
    let e = &parsed[0];
    assert_eq!(e.properties, original[0].properties);
    assert_eq!(e.patch_brush_counts, [1]);
    assert_eq!(e.patches[0].parameters, [16777217., 33.9999999, 77.]);
    assert_eq!(e.patches[0].material, b"test;\xff");
    assert_eq!(e.brushes[0][0].material, b"#white wall");
    assert!(e.brushes[0][0].texture[0].is_sign_negative());
    assert_eq!(e.brushes[0][0].overrides, None);
    assert_eq!(e.brushes[1][0].overrides, Some([0; 3]));
    assert_eq!(write_map(&parsed).unwrap(), text);
}

#[test]
fn writer_rejects_unrepresentable_edits() {
    let mut map = parse_map(b"{key value}").unwrap();
    for bad in [b"\"".as_slice(), b"\0", b"$include"] {
        map[0].properties[0].1 = bad;
        assert!(write_map(&map).is_err());
    }
    let mut map = parse_map(b"{{patchDef2 { x (1 1 0 0 0) (((0 0 0 0 0))) }}}").unwrap();
    map[0].patch_brush_counts[0] = 1;
    assert!(write_map(&map).is_err());
    map[0].patch_brush_counts.clear();
    let p = &mut map[0].patches[0];
    p.width = usize::MAX;
    p.height = 2;
    assert!(write_map(&map).is_err());
}

#[test]
fn brush_parameters_and_overrides() {
    let entities = parse_map(include_bytes!("fixtures/brush.map")).unwrap();
    let faces = &entities[0].brushes[0];
    assert_eq!(faces[0].overrides, Some([65536, 128, 0]));
    assert_eq!(faces[5].overrides, None);
    assert_eq!(faces[5].material, b"FlagPinkDirtHole");
    assert_eq!(faces[5].points[2], [64., 0., 64.]);
    assert_eq!(faces[5].texture, [-4., 8., 90., 0.5, 1.]);
    assert_eq!(entities[1].properties[1].1, b"32 32 96");
}

#[test]
fn preserves_legacy_bytes_comments_and_duplicate_keys() {
    let source =
        b"# comment\r\n{ /* multi\nline */ \"name\" \"\xff; // #\" ; rest\r\n name \"\" // end\n}";
    let map = parse_map(source).unwrap();
    assert_eq!(
        map[0].properties,
        [
            (b"name".as_slice(), b"\xff; // #".as_slice()),
            (b"name", b"")
        ]
    );
}

#[test]
fn patch_columns_become_rows() {
    let source = b"{{patchDef2 { Test (3 5 1 2 3) (
        ((0 0 0 0 0)(0 1 0 0 0)(0 2 0 0 0)(0 3 0 0 0)(0 4 0 0 0))
        ((1 0 0 0 0)(1 1 0 0 0)(1 2 0 0 0)(1 3 0 0 0)(1 4 7 .5 1))
        ((2 0 0 0 0)(2 1 0 0 0)(2 2 0 0 0)(2 3 0 0 0)(2 4 0 0 0))
    ) } }}";
    let entities = parse_map(source).unwrap();
    let patch = &entities[0].patches[0];
    assert_eq!((patch.width, patch.height), (3, 5));
    assert_eq!(patch.parameters, [1., 2., 3.]);
    assert_eq!(patch.points[13], [1., 4., 7., 0.5, 1.]);
    let text = write_map(&entities).unwrap();
    assert_eq!(parse_map(&text).unwrap()[0].patches[0].points, patch.points);
}

#[test]
fn rejects_truncated_or_invalid_input() {
    for text in [
        "",
        "{",
        "{key\nvalue}",
        "{key \"bad}",
        "/*",
        "{{}}",
        "$include other.map",
        "{{patchDef2 {tex (999999 999999 0 0 0)",
        "{{patchDef2 {tex (3 3 0 0 0) ()}}}",
        "{{(NaN 0 0)",
        "{{(0 0 0)(0 1 0)(0 0 1) tex 0 0 0 1 1 42\n}}",
    ] {
        assert!(parse_map(text.as_bytes()).is_err(), "{text}");
    }
    let err = parse_map(b"// header\n{\n key\n}").unwrap_err();
    assert!(err.contains("line 3:"), "{err}");
}
