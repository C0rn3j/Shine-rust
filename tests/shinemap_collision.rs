//! Run against a separately built compiler to keep launcher CI independent.
use shine_launcher::renderer::formats::slv_runtime::PreparedLevel;
use std::{fs, process::Command};

#[test]
#[ignore = "requires SHINEMAP_BIN and SHINE_TEST_DATA_DIRECTORY with shipped maps"]
fn trace_recovered_deathmatch_spawns() {
    let exe = std::env::var_os("SHINEMAP_BIN").unwrap();
    let data = std::path::PathBuf::from(std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let dir = std::env::temp_dir().join(format!("shine-spawns-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    for name in ["esut", "ruiner", "Site667", "halls"] {
        let stock = data.join(format!("Maps/{name}.slv"));
        let source = dir.join(format!("{name}.map"));
        let archive = dir.join(format!("{name}.slv"));
        let old = PreparedLevel::parse(&fs::read(&stock).unwrap()).unwrap();
        assert!(
            Command::new(&exe)
                .arg("--decompile-map")
                .arg(stock)
                .arg(&source)
                .status()
                .unwrap()
                .success()
        );
        assert!(
            Command::new(&exe)
                .arg("--format")
                .arg(old.metadata.version.to_string())
                .args((old.metadata.version == 50).then_some("--keep-v50-contents"))
                .args(["--legacy-bugs", "--textures"])
                .arg(data.join("Textures"))
                .arg("--output")
                .arg(&archive)
                .arg("+bsp")
                .arg(source)
                .status()
                .unwrap()
                .success()
        );
        let new = PreparedLevel::parse(&fs::read(archive).unwrap()).unwrap();
        let traces = compare_spawn_traces(name, &old, &new, false);
        assert_eq!(traces, if name == "halls" { 264 } else { 144 });
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "requires SHINEMAP_REBUILT_DIRECTORY with matching <name>-stock.slv and <name>.slv files"]
fn trace_rebuilt_multiplayer_spawns() {
    let dir = std::path::PathBuf::from(std::env::var_os("SHINEMAP_REBUILT_DIRECTORY").unwrap());
    let mut total = 0;
    for entry in fs::read_dir(&dir).unwrap() {
        let entry = entry.unwrap();
        let file = entry.file_name();
        let Some(name) = file.to_str().and_then(|s| s.strip_suffix("-stock.slv")) else {
            continue;
        };
        let stock = PreparedLevel::parse(&fs::read(entry.path()).unwrap()).unwrap();
        let rebuilt =
            PreparedLevel::parse(&fs::read(dir.join(format!("{name}.slv"))).unwrap()).unwrap();
        assert!(
            stock.metadata.objects == rebuilt.metadata.objects,
            "{name}: objects changed"
        );
        let count = compare_spawn_traces(name, &stock, &rebuilt, true);
        assert!(count > 0, "{name}: no multiplayer spawns");
        total += count;
    }
    assert!(total > 0);
    eprintln!("{total} world brush traces across all pairs");
}

fn compare_spawn_traces(
    name: &str,
    old: &PreparedLevel,
    new: &PreparedLevel,
    teams: bool,
) -> usize {
    let objects = String::from_utf8_lossy(&old.metadata.objects);
    let mut traces = 0;
    for block in objects.split('}').filter(|s| {
        s.contains("\"info_player_deathmatch\"")
            || teams && (s.contains("\"info_player_team1\"") || s.contains("\"info_player_team2\""))
    }) {
        let origin = block
            .split_once("\"origin\"")
            .unwrap()
            .1
            .split('"')
            .nth(1)
            .unwrap();
        let mut xyz = origin.split_whitespace();
        let start: [f32; 3] = std::array::from_fn(|_| xyz.next().unwrap().parse().unwrap());
        for axis in 0..3 {
            for distance in [-1024., 1024.] {
                let mut end = start;
                end[axis] += distance;
                for radius in [0., 8.] {
                    for mask in [1, 3] {
                        let trace = |dz: f32| {
                            let mut from = start;
                            let mut to = end;
                            from[2] += dz;
                            to[2] += dz;
                            let hits = [old, new].map(|level| {
                                level
                                    .collision
                                    .trace_world_brushes(
                                        from,
                                        to,
                                        [-radius; 3],
                                        [radius; 3],
                                        0,
                                        mask,
                                    )
                                    .unwrap()
                            });
                            let [a, b] = &hits;
                            assert_eq!(
                                (a.start_solid, a.all_solid),
                                (b.start_solid, b.all_solid),
                                "{name} {from:?} to {to:?}, radius {radius} mask {mask}"
                            );
                            hits
                        };
                        let [a, b] = trace(0.);
                        // The original BSP excludes the brush in the back
                        // child at Z=432. Another split in the reconstruction
                        // also links it through a leaf without that Z cut.
                        let grazing = match (name, start, axis, distance, radius) {
                            ("konst", [208., 1024., 432.], 1, 1024., 0.) => {
                                Some([0.09885302, 0.082016684])
                            }
                            ("konst", [-1248., 48., 432.], 0, -1024., 0.) => {
                                Some([1., 0.066391684])
                            }
                            _ => None,
                        };
                        if let Some(expected) = grazing {
                            for dz in [-0.125, 0.125] {
                                let [above, rebuilt] = trace(dz);
                                assert!(
                                    (above.fraction - rebuilt.fraction).abs() * 1024. < 0.01,
                                    "{name} {start:?} dz={dz}: {above:?} vs {rebuilt:?}"
                                );
                            }
                            if a.fraction != b.fraction {
                                assert_eq!([a.fraction, b.fraction], expected);
                                eprintln!(
                                    "{name}: grazing ray {start:?} mask {mask}: {expected:?}"
                                );
                                traces += 1;
                                continue;
                            }
                        }
                        assert!(
                            (a.fraction - b.fraction).abs() * 1024. < 0.01,
                            "{name} {start:?} to {end:?}, radius {radius} mask {mask}: {a:?} vs {b:?}"
                        );
                        traces += 1;
                    }
                }
            }
        }
    }
    eprintln!("{name}: {traces} world brush traces");
    traces
}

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
