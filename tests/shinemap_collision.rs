//! Run against a separately built compiler to keep launcher CI independent.
use shine_launcher::renderer::formats::slv_runtime::PreparedLevel;
use std::{fs, process::Command};

#[test]
#[ignore = "requires SHINEMAP_BIN pointing at the built ShineMap executable"]
fn trace_compiled_room() {
    let dir = std::env::temp_dir().join(format!("shine-room-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("room.slv");
    let status = Command::new(std::env::var_os("SHINEMAP_BIN").unwrap())
        .args(["--export-collision", "shinemap/tests/fixtures/room.map"])
        .arg(&path)
        .status()
        .unwrap();
    assert!(status.success());
    let bytes = fs::read(&path).unwrap();
    fs::remove_dir_all(dir).unwrap();
    let level = PreparedLevel::parse(&bytes).unwrap();
    let collision = level.collision;
    let start = [80.; 3];
    let center = collision.find_point_leaf(start, 0).unwrap();
    assert_eq!(collision.leaves[center].cluster, 0);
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
