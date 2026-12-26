//! SHINEMAP_BIN=target/debug/ShineMap cargo test --test shinemap_movement -- --ignored
use shine_launcher::frontend::map_view::{PLAYER_HEIGHT, PLAYER_RADIUS, load_slv_map};
use std::{fs, process::Command};

#[test]
#[ignore = "requires SHINEMAP_BIN pointing at the built ShineMap executable"]
fn move_player_in_compiled_room() {
    let compiler = std::env::var_os("SHINEMAP_BIN").expect("set SHINEMAP_BIN");
    let dir = std::env::temp_dir().join(format!("shine-movement-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    // The full 64-unit swept hull touches the ceiling at the shared
    // fixture's original spawn. Start in free space for the gravity check.
    let source =
        include_str!("../shinemap/tests/fixtures/room.map").replace("\"80 80 80\"", "\"80 80 64\"");
    fs::write(dir.join("room.map"), source).unwrap();
    let status = Command::new(compiler)
        .arg("--output")
        .arg(dir.join("room.slv"))
        .args(["+bsp", "+vis"])
        .arg(dir.join("room.map"))
        .status()
        .unwrap();
    assert!(status.success());
    let bytes = fs::read(dir.join("room.slv")).unwrap();
    let visibility = shine_launcher::renderer::formats::slv::BspVisibility::parse_from_slv(&bytes)
        .unwrap()
        .unwrap();
    assert_eq!(visibility.pvs_rows, [vec![1]]);
    let map = load_slv_map("room", &dir, None, |_| None);
    fs::remove_dir_all(dir).unwrap();
    let map = map.unwrap();
    assert_eq!(map.spawn_pos, [80., 80., 64.]);

    // trace_player_box sweeps from the feet to the full player height.
    let floor = 16.;
    let ceiling = 144. - PLAYER_HEIGHT;
    let wall = 144. - PLAYER_RADIUS;
    let mut feet = map.spawn_pos;
    let mut velocity = [0.; 3];
    let mut grounded = false;
    let mut step = |wish, jump| {
        map.step_player(
            &mut feet,
            &mut velocity,
            &mut grounded,
            wish,
            jump,
            false,
            0.,
            0.01,
        );
        assert!((floor..=ceiling).contains(&feet[2]), "{feet:?}");
        for coordinate in &feet[..2] {
            assert!(
                (16. + PLAYER_RADIUS..=wall).contains(coordinate),
                "{feet:?}"
            );
        }
        assert!(
            !map.box_solid(feet, PLAYER_RADIUS, PLAYER_HEIGHT),
            "{feet:?}"
        );
        (feet, velocity, grounded)
    };

    let idle = [0.; 2];
    let (falling, speed, ground) = step(idle, false);
    assert!(
        !ground && falling[2] < map.spawn_pos[2] && speed[2] < 0.,
        "first step: feet={falling:?} speed={speed:?} grounded={ground}"
    );
    for _ in 0..100 {
        step(idle, false);
    }
    let (landed, _, ground) = step(idle, false);
    assert!(ground && (landed[2] - floor).abs() < 0.25, "{landed:?}");

    let (rising, speed, ground) = step(idle, true);
    assert!(!ground && rising[2] > landed[2] && speed[2] > 0.);
    let mut peak = rising[2];
    for _ in 0..150 {
        peak = peak.max(step(idle, false).0[2]);
    }
    assert!(peak > floor + 32., "jump peak: {peak}");
    let (landed, _, ground) = step(idle, false);
    assert!(ground && (landed[2] - floor).abs() < 0.25, "{landed:?}");

    for _ in 0..100 {
        step([1., 0.], false);
    }
    let (blocked, _, ground) = step([1., 0.], false);
    assert!(ground && (blocked[0] - wall).abs() < 0.1, "{blocked:?}");
    assert_eq!(blocked[1], map.spawn_pos[1]);

    // Keep pushing into the wall while moving tangentially to the corner.
    for _ in 0..100 {
        let (pos, _, ground) = step([std::f32::consts::FRAC_1_SQRT_2; 2], false);
        assert!(ground && (pos[0] - wall).abs() < 0.1, "{pos:?}");
    }
    let (corner, _, _) = step(idle, false);
    assert!((corner[1] - wall).abs() < 0.1, "{corner:?}");
}
