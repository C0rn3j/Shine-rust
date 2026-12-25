//! Validate the combined compiler path with the actual renderer readers.
use shine_launcher::renderer::formats::{
    slv::BspVisibility, slv_geometry::LitGeometry, slv_runtime::PreparedLevel,
};
use std::{fs, process::Command};

#[test]
#[ignore = "requires SHINEMAP_BIN and SHINE_TEST_DATA_DIRECTORY with retail assets"]
fn load_embedded_mesh_and_flares() {
    let dir = std::env::temp_dir().join(format!("shine-effects-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let root = std::path::PathBuf::from(std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let mut source =
        include_str!("../shinemap/tests/fixtures/room.map").replace("a_city_1/SR1", "LampFlareN04");
    source.push_str(
        r#"
        {classname map_effect clefname LampFlareN90 origin "80 80 80"}
        {classname map_model model players/baster.smd origin "64 64 60" angle 270}
        "#,
    );
    fs::write(dir.join("room.map"), source).unwrap();
    let status = Command::new(std::env::var_os("SHINEMAP_BIN").unwrap())
        .arg("--textures")
        .arg(root.join("Textures"))
        .arg("--output")
        .arg(dir.join("room.slv"))
        .args(["+bsp", "+vis", "+light"])
        .arg(dir.join("room.map"))
        .status()
        .unwrap();
    assert!(status.success());
    let data = fs::read(dir.join("room.slv")).unwrap();
    fs::remove_dir_all(dir).unwrap();
    PreparedLevel::parse(&data).unwrap();
    let lit = LitGeometry::parse(&data, 0, false).unwrap();
    let surfaces = &lit.geometry.surfaces;
    let mut meshes = 0;
    for (i, surface) in surfaces.iter().enumerate() {
        if surface.kind == 3 {
            let mesh = lit.geometry.surface_mesh(i, 1).unwrap().unwrap();
            assert!(mesh.uv_normalized && mesh.lightmap == -1);
            assert!(
                mesh.indices
                    .iter()
                    .all(|&j| (j as usize) < mesh.vertices.len())
            );
            meshes += 1;
        }
    }
    assert_eq!(meshes, 23);
    let linked = surfaces
        .iter()
        .find_map(|s| s.flare_index(surfaces))
        .unwrap();
    let lamp = surfaces[linked].compiled_flare().unwrap();
    assert_eq!(lamp.origin, [80., 80., 143.]);
    assert_eq!(lamp.color, [1., 0., 0.]);
    assert_eq!(lamp.style, 129);
    let point = surfaces.iter().find_map(|s| s.compiled_flare()).unwrap();
    assert_eq!(point.style, 128);
    assert_eq!(point.color, [1., 5. / 9., 0.]);
    assert!(lit.style_atlases.is_some());
}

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
