//! Validate the combined compiler path with the actual renderer readers.
use shine_launcher::renderer::formats::{
    slv::BspVisibility, slv_geometry::LitGeometry, slv_runtime::PreparedLevel,
};
use std::{fs, process::Command};

#[test]
#[ignore = "requires SHINEMAP_RELIT_DIRECTORY containing only newly relit v50 SLVs"]
fn load_rebaked_levels() {
    let dir = std::env::var_os("SHINEMAP_RELIT_DIRECTORY").unwrap();
    let mut count = 0;
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("slv"))
        {
            continue;
        }
        let data = fs::read(&path).unwrap();
        let level =
            PreparedLevel::parse(&data).unwrap_or_else(|e| panic!("{}: {e:?}", path.display()));
        let lit = LitGeometry::parse(&data, 0, false)
            .unwrap_or_else(|e| panic!("{}: {e:?}", path.display()));
        let pages = lit.static_lightmaps.as_ref().unwrap().len();
        for i in 0..level.geometry.surfaces.len() {
            if let Some(mesh) = lit.geometry.surface_mesh(i, 2).unwrap() {
                assert!(
                    mesh.lightmap == -1 || (mesh.lightmap as usize) < pages,
                    "{}: {i}",
                    path.display()
                );
            }
        }
        count += 1;
    }
    assert!(count > 0);
    println!("{count} relit levels loaded");
}

#[test]
#[ignore = "requires SHINEMAP_BIN pointing at the built ShineMap executable"]
fn load_lit_room() {
    let dir = std::env::temp_dir().join(format!("shine-lit-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let mut source = include_bytes!("../shinemap/tests/fixtures/room.map").to_vec();
    source.extend_from_slice(
        br#"
        {classname light origin "45 52 96" light 60 _color "1 .3 .12"}
        {classname light origin "118 110 64" light 55 _color ".15 .4 1"}
        {classname light origin "80 80 80" light 25 targetname lamp}
    "#,
    );
    fs::write(dir.join("lit.map"), source).unwrap();
    let status = Command::new(std::env::var_os("SHINEMAP_BIN").unwrap())
        .arg("--output")
        .arg(dir.join("lit.slv"))
        .args(["+bsp", "+vis", "+light", "-extrawide"])
        .arg(dir.join("lit.map"))
        .status()
        .unwrap();
    assert!(status.success());
    let data = fs::read(dir.join("lit.slv")).unwrap();
    fs::remove_dir_all(dir).unwrap();
    PreparedLevel::parse(&data).unwrap();
    assert_eq!(
        BspVisibility::parse_from_slv(&data)
            .unwrap()
            .unwrap()
            .num_clusters,
        1
    );
    let lit = LitGeometry::parse(&data, 0, false).unwrap();
    let maps = lit.static_lightmaps.unwrap();
    assert_eq!(maps.len(), 1);
    assert!(maps[0].as_chunks::<4>().0.iter().any(|p| p[0] > p[2]));
    assert!(maps[0].as_chunks::<4>().0.iter().any(|p| p[2] > p[0]));
    assert!(lit.style_atlases.is_some());
    for i in 0..6 {
        let mesh = lit.geometry.surface_mesh(i, 1).unwrap().unwrap();
        assert_eq!(mesh.lightmap, 0);
        assert!(
            mesh.vertices
                .iter()
                .all(|v| v.lightmap_uv.iter().all(|&x| (0.0..1.0).contains(&x)))
        );
    }
}
