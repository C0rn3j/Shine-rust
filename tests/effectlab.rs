use shine_launcher::renderer::formats::slv::CollisionData;

fn lab_dir() -> std::path::PathBuf {
    std::env::var_os("EFFECTLAB_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "target/effectlab".into())
}

#[test]
#[ignore = "generate target/effectlab/EffectLab.slv first"]
fn effectlab_fog_bindings() {
    use shine_launcher::renderer::formats::resource::ResourceArchive;
    let bytes = std::fs::read(lab_dir().join("EffectLab.slv")).unwrap();
    let raw = ResourceArchive::parse(&bytes)
        .unwrap()
        .read(b"SFog", 72 * 256)
        .unwrap()
        .unwrap();
    assert_eq!(raw.len(), 27 * 72);
    let names: std::collections::BTreeSet<_> = raw
        .chunks_exact(72)
        .map(|r| std::str::from_utf8(r[..64].split(|&b| b == 0).next().unwrap()).unwrap())
        .collect();
    println!("SFog materials: {names:?}");
    for name in ["foglavared01", "foglavared02", "foglavagreen01", "foglavagreen02",
                 "fogwater01blue01", "fogwater02green01", "fogbloodred01", "fogwater03yellow01"] {
        assert!(names.contains(name), "missing {name}");
    }
    for n in (1..=13).chain(50..=52) {
        assert!(names.contains(format!("fogn{n:02}").as_str()));
    }
}

#[test]
#[ignore = "generate target/effectlab/EffectLab.slv first"]
fn effectlab_gameplay() {
    let mut map = shine_launcher::frontend::map_view::load_slv_map(
        "EffectLab",
        &lab_dir(),
        Some(std::path::Path::new("../NMG/HTT/Data")),
        |_| Some(1),
    )
    .unwrap();
    let dm = map.select_player_respawn(false);
    let team = map.select_player_respawn(true);
    let ladder = map.player_on_ladder([13552., 180., 1.]);
    let water = map.player_water_level([13904., 180., 1.]);
    for x in [23408., 23584., 23760.] {
        assert!(map.player_eyes_in_water([x, 146., 1.]));
        assert!(!map.player_eyes_in_water([x, 40., 1.]));
    }
    let jump = map.check_jumppad([14080., 180., 1.]).map(|t| t.velocity);
    let arrival = map
        .check_teleport([14608., 180., 1.])
        .map(|t| t.dest_origin);
    let hp = map.step_pickups([14256., 180., 1.], 50, 0, 0.05);
    let weapon = map.step_pickups([14432., 180., 1.], 50, 0, 0.05);
    let start = [13200., 64., 48.];
    let dir = [0., 1., 0.];
    let hit = map.damage_breakable_ray(start, dir, 160., 100);
    let gone = map.trace_breakable_ray(start, dir, 160.).is_none();
    for _ in 0..120 {
        map.step_breakables(0.05);
    }
    let rebuilt = map.trace_breakable_ray(start, dir, 160.).is_some();
    let mut feet = [13024., 180., 12.];
    let mut peak = feet[2];
    for _ in 0..60 {
        map.step_lifts(&mut feet, &mut [0.; 3], 0.05);
        peak = f32::max(peak, feet[2]);
    }
    println!(
        "dm={dm:?} team={team:?} ladder={ladder} water={water} jump={jump:?} arrival={arrival:?}"
    );
    println!(
        "health={hp:?} weapon={weapon:?} hit={hit:?} gone={gone} rebuilt={rebuilt} lift_peak={peak}"
    );
    assert_eq!(dm.0[0], -3344.);
    assert_eq!(team.0[0], 14960.);
    assert!(ladder && water == 3);
    assert!(jump.is_some_and(|v| v[2] > 0.));
    assert_eq!(arrival.unwrap()[0], 14784.);
    assert!(!hp.is_empty() && !weapon.is_empty());
    assert!(hit.is_some() && gone && rebuilt);
    assert!(peak > 12.);
    let door = |map: &shine_launcher::frontend::map_view::LoadedMap| {
        map.trace_world_box([12848., 64., 48.], [12848., 224., 48.], [0.; 3], [0.; 3])
            .unwrap()
            .fraction
    };
    let closed = door(&map);
    for _ in 0..20 {
        let mut button = [12672., 180., 12.];
        map.step_rotators(&mut button, 0.05);
        map.step_lifts(&mut button, &mut [0.; 3], 0.05);
    }
    let pressed = door(&map);
    for _ in 0..160 {
        let mut away = [12672., 40., 1.];
        map.step_rotators(&mut away, 0.05);
        map.step_lifts(&mut away, &mut [0.; 3], 0.05);
    }
    let reset = door(&map);
    for _ in 0..20 {
        map.step_lifts(&mut [13376., 180., 1.], &mut [0.; 3], 0.05);
    }
    let open = door(&map);
    println!("door fractions: closed={closed} button={pressed} reset={reset} trigger={open}");
    assert!(closed < 1. && pressed == 1. && reset == closed && open == 1.);
}

#[test]
#[ignore = "generate target/effectlab/EffectLab.slv first"]
fn effectlab_collision() {
    let path = lab_dir().join("EffectLab.slv");
    let world = CollisionData::parse(&std::fs::read(path).unwrap()).unwrap();
    let contents = |p| {
        let leaf = world.find_point_leaf(p, 0).unwrap();
        world.point_contents_in_leaf(leaf, p).unwrap()
    };
    let ladder = contents([13552., 198., 48.]);
    let water = contents([13904., 180., 48.]);
    let across_clip = |mask| {
        world
            .trace_world_brushes(
                [13728., 64., 48.],
                [13728., 230., 48.],
                [0.; 3],
                [0.; 3],
                0,
                mask,
            )
            .unwrap()
            .fraction
    };
    let player = across_clip(0x10003);
    let shot = across_clip(1);
    let aisle = world
        .trace_world_brushes(
            [-14960., 64., 32.],
            [14960., 64., 32.],
            [-16., -16., -24.],
            [16., 16., 32.],
            0,
            0x10003,
        )
        .unwrap();
    println!(
        "ladder={ladder:#x} water={water:#x} player={player} solid_only={shot} aisle={aisle:?}"
    );
    assert_ne!(ladder & 0x20000000, 0);
    assert_ne!(water & 32, 0);
    assert!(player > 0. && player < 1.);
    assert_eq!(shot, 1.);
    assert!(!aisle.start_solid && aisle.fraction == 1.);
}
