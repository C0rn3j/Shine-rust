use shinemap::vis::compile;

#[test]
fn narrow_leading_edge_retains_both_flow_planes() {
    // The first three points give x = z. The rest of the opening lies
    // near x = 0, so its largest triangle would expose the second portal.
    let first = "(0 0 0)(0 1 0)(0.001 1 0.001)(0 8 8)(0 0 8)";
    let second = "(2 0 4)(2 8 4)(2 8 8)(2 0 8)";
    let sprt = format!("SPRT1 3 2 0 5 0 1 0 {first} 4 1 2 0 {second}");
    let prt = format!("PRT1 3 2 5 0 1 {first} 4 1 2 {second}");
    for fast in [false, true] {
        assert_eq!(compile(&sprt, 3, fast, false).unwrap()[28], 3);
        assert_eq!(compile(&prt, 3, fast, false).unwrap()[28], 3);
    }
    let warped = sprt.replace("0.001 1 0.001", "1 1 0.001");
    assert!(compile(&warped, 3, false, false).is_err());
}

#[test]
#[ignore = "requires SHINEMAP_TERZON01_V51 with the 1651-cluster SPRT1 and Wine +vis -threads 1 output"]
fn terzon01_exact_visibility() {
    use shinemap::spck::ResourceArchive;
    use std::{env, fs, path::PathBuf};

    let root = PathBuf::from(env::var_os("SHINEMAP_TERZON01_V51").unwrap());
    let text = fs::read_to_string(root.join("Bin/TempShineMap/terzon01.spt")).unwrap();
    let slv = fs::read(root.join("Data/Maps/terzon01.slv")).unwrap();
    let expected = ResourceArchive::parse(&slv)
        .unwrap()
        .read(b"SVisibility", 4 << 20)
        .unwrap()
        .unwrap();
    assert_eq!(expected.len(), 515550);
    let actual = compile(&text, 1651, false, false).unwrap();
    assert_eq!(actual.len(), expected.len());
    assert_eq!(actual.iter().zip(&expected).position(|(a, b)| a != b), None);
}
