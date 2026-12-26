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
    check_exact(
        "SHINEMAP_TERZON01_V51",
        "terzon01",
        1651,
        515550,
        0x38a452a28d4e865d,
        1,
    );
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore = "requires SHINEMAP_TERZON01_V50 with the 1665-cluster PRT1 and Wine +vis -threads 1 output"]
fn terzon01_v50_exact_visibility() {
    check_exact(
        "SHINEMAP_TERZON01_V50",
        "terzon01",
        1665,
        524562,
        0x691670f0ba9a91a9,
        4,
    );
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore = "requires SHINEMAP_CUSTOMS_V51 with the 2610-cluster SPRT1 and Wine +vis -threads 1 output"]
fn customs_v51_exact_visibility() {
    check_exact(
        "SHINEMAP_CUSTOMS_V51",
        "customs",
        2610,
        1330312,
        0x92126146171eacfd,
        6,
    );
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore = "requires SHINEMAP_CUSTOMS_V50 with the 2620-cluster PRT1 and Wine +vis -threads 1 output"]
fn customs_v50_exact_visibility() {
    check_exact(
        "SHINEMAP_CUSTOMS_V50",
        "customs",
        2620,
        1329778,
        0x0b7f5b1440def15c,
        6,
    );
}

fn check_exact(
    variable: &str,
    name: &str,
    clusters: usize,
    bytes: usize,
    reference_hash: u64,
    workers: usize,
) {
    use shinemap::spck::ResourceArchive;
    use shinemap::vis::{VisOptions, compile_with_options};
    use std::{env, fs, path::PathBuf};

    let root = PathBuf::from(
        env::var_os(variable)
            .unwrap_or_else(|| panic!("set {variable} to the single-worker Wine build root")),
    );
    let portals = root.join(format!("Bin/TempShineMap/{name}.spt"));
    let level = root.join(format!("Data/Maps/{name}.slv"));
    let text =
        fs::read_to_string(&portals).unwrap_or_else(|e| panic!("{}: {e}", portals.display()));
    let slv = fs::read(&level).unwrap_or_else(|e| panic!("{}: {e}", level.display()));
    let expected = ResourceArchive::parse(&slv)
        .unwrap()
        .read(b"SVisibility", 4 << 20)
        .unwrap()
        .unwrap();
    // Multi-worker Wine can emit different rows with the same decoded length.
    // Validate the reference before spending minutes computing exact flow.
    assert_eq!(expected.len(), bytes, "{variable}: wrong SVisibility size");
    let hash = expected.iter().fold(0xcbf29ce484222325u64, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    assert_eq!(
        hash, reference_hash,
        "{variable}: expected single-worker Wine SVisibility"
    );
    let actual = compile_with_options(
        &text,
        clusters,
        VisOptions {
            workers: shinemap::Workers::new(workers).unwrap(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(actual.len(), expected.len());
    assert_eq!(actual.iter().zip(&expected).position(|(a, b)| a != b), None);
}
