//! Run against a separately built compiler to keep launcher CI independent.
use shine_launcher::renderer::formats::slv_runtime::PreparedLevel;
use std::{fs, process::Command};

#[test]
#[ignore = "requires SHINEMAP_BIN pointing at the built ShineMap executable"]
fn trace_compiled_room() {
    let dir = std::env::temp_dir().join(format!("shine-room-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("room.slv");
    for render in [false, true] {
        let mut cmd = Command::new(std::env::var_os("SHINEMAP_BIN").unwrap());
        if render {
            cmd.arg("--output")
                .arg(&path)
                .args(["+bsp", "shinemap/tests/fixtures/room.map"]);
        } else {
            cmd.args(["--export-collision", "shinemap/tests/fixtures/room.map"])
                .arg(&path);
        }
        assert!(cmd.status().unwrap().success());
        let bytes = fs::read(&path).unwrap();
        fs::remove_file(&path).unwrap();
        check_room(&bytes, render);
    }
    fs::remove_dir_all(dir).unwrap();
}

fn check_room(bytes: &[u8], render: bool) {
    let level = PreparedLevel::parse(bytes).unwrap();
    let collision = level.collision;
    let start = [80.; 3];
    let center = collision.find_point_leaf(start, 0).unwrap();
    assert_eq!(collision.leaves[center].cluster, 0);
    if render {
        let lit =
            shine_launcher::renderer::formats::slv_geometry::LitGeometry::parse(bytes, 0, false)
                .unwrap();
        assert!(lit.static_lightmaps.is_none());
        assert_eq!(collision.leaves[center].leaf_face_count, 6);
        assert_eq!(lit.geometry.surfaces.len(), 6);
        for i in 0..6 {
            let mesh = lit.geometry.surface_mesh(i, 1).unwrap().unwrap();
            assert_eq!(mesh.vertices.len(), 4);
            assert_eq!(mesh.indices.len(), 6);
            assert!(mesh.uv_normalized);
            // BSP assigns page coordinates before LIGHT writes any pixels.
            assert_eq!(mesh.lightmap, 0);
            for v in mesh.vertices {
                let facing: f32 = (0..3)
                    .map(|k| (start[k] - v.position[k]) * v.normal[k])
                    .sum();
                assert_eq!(facing, 64.);
                assert_eq!(v.color, [255; 4]);
            }
        }
    } else {
        assert!(level.geometry.surfaces.is_empty());
    }
    assert_eq!(collision.point_contents_in_leaf(center, start).unwrap(), 0);
    for axis in 0..3 {
        for dir in [-1., 1.] {
            let mut end = start;
            end[axis] += dir * 72.;
            let wall = collision.find_point_leaf(end, 0).unwrap();
            assert_eq!(collision.point_contents_in_leaf(wall, end).unwrap(), 1);
            for radius in [0., 8.] {
                let hit = collision
                    .trace_world_brushes(start, end, [-radius; 3], [radius; 3], 0, 1)
                    .unwrap();
                assert!(!hit.start_solid && !hit.all_solid);
                assert_eq!(hit.normal[axis], -dir);
                assert!((hit.fraction * 72. - (64. - radius)).abs() < 0.1);
            }
        }
    }
}
