use shinemap::map::parse_map;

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
