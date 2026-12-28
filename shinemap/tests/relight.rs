use shinemap::{
    map::{Entity, parse_map},
    slv::{Stages, compile_world, relight, update_objects},
    spck::ResourceArchive,
};

fn room() -> Vec<Entity<'static>> {
    let mut entities = parse_map(include_bytes!("fixtures/room.map")).unwrap();
    entities.extend(
        parse_map(
            br#"{ classname light origin "112 80 80" light 1 light 40 }
        { classname light origin "48 80 80" light 10 targetname switch }"#,
        )
        .unwrap(),
    );
    entities
}

fn compile(entities: &[Entity<'_>], light: Option<(bool, bool)>) -> Vec<u8> {
    compile_world(
        entities,
        None,
        Stages {
            vis: Some(shinemap::vis::VisOptions {
                fast: true,
                ..Default::default()
            }),
            light: light.map(Into::into),
        },
    )
    .unwrap()
}

#[test]
fn legacy_vis_deletes_portals_before_volume_light() {
    use std::{fs, process::Command};
    let dir = std::env::temp_dir().join(format!("shinemap-delprt-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    fs::write(
        dir.join("room.map"),
        include_bytes!("../trenchbroom/room.map"),
    )
    .unwrap();
    let exe = env!("CARGO_BIN_EXE_ShineMap");
    for args in [
        &["--output", "base.slv", "+bsp", "room.map"][..],
        &["--export-portals", "room.map", "room.spt"],
    ] {
        let run = Command::new(exe)
            .current_dir(&dir)
            .args(["--format", "51", "--legacy-bugs"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
    }
    let base = fs::read(dir.join("base.slv")).unwrap();
    let portal = dir.join("room.spt");
    let text = fs::read(&portal).unwrap();
    for (legacy, delete, light, fails) in [
        (true, true, &[][..], false),
        (false, true, &["-vol"][..], false),
        (true, false, &["-vol"][..], false),
        (true, true, &["-vol"][..], true),
        (true, true, &["-vol", "-tracelight"][..], true),
        (true, true, &["-vol", "-radiosity", "1"][..], true),
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_ShineMap"))
            .current_dir(&dir)
            .args(legacy.then_some("--legacy-bugs"))
            .args([
                "--format", "51", "--output", "out.slv", "+bsp", "+vis", "-fast",
            ])
            .args(delete.then_some("-delprt"))
            .args(["+light", "-samplesize", "8"])
            .args(light)
            .arg("room.map")
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&result.stderr);
        assert_eq!(result.status.code(), Some(i32::from(fails)), "{error}");
        let path = dir.join("out.slv");
        if fails {
            assert!(error.contains("LoadPortals: couldn't read"), "{error}");
            assert!(!path.exists());
        } else {
            fs::remove_file(path).unwrap();
        }
        fs::write(&portal, &text).unwrap();
        let result = Command::new(exe)
            .current_dir(&dir)
            .args(legacy.then_some("--legacy-bugs"))
            .args(["--from", "base.slv", "--output", "out.slv", "+vis", "-fast"])
            .args(delete.then_some("-delprt"))
            .arg("+light")
            .args(light)
            .arg("room.spt")
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&result.stderr);
        assert_eq!(result.status.code(), Some(i32::from(fails)), "{error}");
        assert_eq!(fs::read(dir.join("base.slv")).unwrap(), base);
        if fails || !delete {
            assert_eq!(fs::read(&portal).unwrap(), text);
        } else {
            assert!(!portal.exists());
        }
        let path = dir.join("out.slv");
        if fails {
            assert!(error.contains("LoadPortals: couldn't read"), "{error}");
            assert!(!path.exists());
        } else {
            fs::remove_file(path).unwrap();
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn v51_grid_failure_preserves_input_and_output() {
    use shinemap::slv::{BspOptions, Format, compile_with_options};
    use std::{fs, process::Command};
    let dir = std::env::temp_dir().join(format!("shinemap-grid-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let input = compile_with_options(
        &parse_map(include_bytes!("../trenchbroom/room.map")).unwrap(),
        None,
        Stages::default(),
        BspOptions {
            format: Format::V51,
            legacy_bugs: true,
            lm_resolution: Some(8),
            ..Default::default()
        },
    )
    .unwrap();
    fs::write(dir.join("base.slv"), &input).unwrap();
    fs::write(dir.join("keep.slv"), b"keep").unwrap();
    fs::write(dir.join("room.ini"), "[LIGHT]\nLMResolution=16\n").unwrap();
    fs::write(dir.join("missing.ini"), "[LIGHT]\n").unwrap();
    fs::write(dir.join("zero.ini"), "[LIGHT]\nLMResolution=0\n").unwrap();
    for (mode, expected) in [
        (&[][..], "Patch lightmap miscount"),
        (&["-vol"][..], "Mesh lightmap miscount"),
        (&["-vol", "-tracelight"][..], "Mesh lightmap miscount"),
    ] {
        let run = |global: &[&str], options: &[&str], output: &str| {
            Command::new(env!("CARGO_BIN_EXE_ShineMap"))
                .current_dir(&dir)
                .args(global)
                .args(["--output", output, "+light"])
                .args(mode)
                .args(options)
                .arg("base.slv")
                .output()
                .unwrap()
        };
        let legacy = &["--legacy-bugs"][..];
        let ini = &["--legacy-bugs", "--ini", "room.ini"][..];
        let wrong = &["-samplesize", "16"][..];
        // Portable edits recover spacing. Legacy CLI settings override the INI.
        for (global, options) in [
            (&[][..], &[][..]),
            (&[][..], wrong),
            (ini, &["-samplesize", "8"][..]),
            (
                legacy,
                &["-samplesize", "16", "+light", "-samplesize", "8"][..],
            ),
        ] {
            let valid = run(global, options, "valid.slv");
            assert!(
                valid.status.success(),
                "{}",
                String::from_utf8_lossy(&valid.stderr)
            );
            fs::remove_file(dir.join("valid.slv")).unwrap();
        }
        for (global, options, output) in [
            (legacy, wrong, "new.slv"),
            (legacy, &[][..], "new.slv"),
            (ini, &[][..], "keep.slv"),
            (
                &["--legacy-bugs", "--ini", "missing.ini"][..],
                &[][..],
                "new.slv",
            ),
            (
                &["--legacy-bugs", "--ini", "zero.ini"][..],
                &[][..],
                "new.slv",
            ),
        ] {
            let result = run(global, options, output);
            let error = String::from_utf8_lossy(&result.stderr);
            assert_eq!(result.status.code(), Some(1), "{error}");
            assert!(error.contains(expected), "{error}");
            assert!(!dir.join("new.slv").exists());
            assert_eq!(fs::read(dir.join("keep.slv")).unwrap(), b"keep");
            assert!(fs::read(dir.join("base.slv")).unwrap() == input);
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn standalone_light_keeps_bsp_spacing_in_both_formats() {
    use shinemap::slv::{BspOptions, Format, compile_with_options};
    for format in [Format::V50, Format::V51] {
        let bytes = compile_with_options(
            &room(),
            None,
            Stages::default(),
            BspOptions {
                format,
                lm_resolution: Some(8),
                ..Default::default()
            },
        )
        .unwrap();
        let lit = relight(&bytes, false, false).unwrap();
        let surfaces = |data: &[u8]| {
            ResourceArchive::parse(data)
                .unwrap()
                .read(b"SSurfaces", 1 << 20)
                .unwrap()
                .unwrap()
        };
        let before = surfaces(&bytes);
        let after = surfaces(&lit);
        for (a, b) in before
            .as_chunks::<136>()
            .0
            .iter()
            .zip(after.as_chunks::<136>().0)
        {
            assert_eq!(u32::from_le_bytes(a[56..60].try_into().unwrap()), 17);
            assert_eq!(&a[44..100], &b[44..100]);
        }
    }
}

#[test]
fn object_edits_report_stale_lighting_including_spotlight_targets() {
    use shinemap::slv::update_objects_with_status;
    let mut entities = room();
    entities[2].properties.push((b"target", b"aim"));
    entities
        .extend(parse_map(br#"{ classname info_null targetname aim origin "80 80 80" }"#).unwrap());
    let lit = compile(&entities, Some((false, false)));
    let unlit = compile(&entities, None);
    entities[0].properties.push((b"message", b"new name"));
    let stale = |source: &[Entity<'_>]| {
        update_objects_with_status(&lit, source)
            .unwrap()
            .needs_relight
    };
    assert!(!stale(&entities));
    for (index, k, v) in [
        (0, b"ambient".as_slice(), b"15".as_slice()),
        (2, b"light", b"60"),
        (3, b"targetname", b"other"),
        (4, b"origin", b"96 80 80"),
    ] {
        entities[index].properties.push((k, v));
        assert!(stale(&entities));
        assert!(
            !update_objects_with_status(&unlit, &entities)
                .unwrap()
                .needs_relight
        );
        entities[index].properties.pop();
    }
    entities.pop();
    assert!(stale(&entities));
}

#[test]
fn moving_first_matching_spotlight_target_uses_archive_version() {
    use shinemap::slv::{BspOptions, Format, compile_with_options, update_objects_with_status};
    for format in [Format::V50, Format::V51] {
        let mut entities = room();
        entities[2].properties.push((b"target", b"AIM"));
        entities.extend(
            parse_map(
                br#"{ classname info_null targetname aim origin "80 80 80" }
                    { classname info_null targetname AIM origin "64 64 64" }"#,
            )
            .unwrap(),
        );
        let lit = compile_with_options(
            &entities,
            None,
            Stages {
                vis: None,
                light: Some(Default::default()),
            },
            BspOptions {
                format,
                ..Default::default()
            },
        )
        .unwrap();
        for i in [4, 5] {
            entities[i].properties.push((b"origin", b"96 80 80"));
            let update = update_objects_with_status(&lit, &entities).unwrap();
            assert_eq!(update.needs_relight, (i == 4) == (format == Format::V51));
            entities[i].properties.pop();
        }
    }
}

#[test]
fn onlyobjs_replays_raw_texture_lookups_only_on_request() {
    use shinemap::slv::{BspOptions, Format, compile_with_options};
    use std::{fs, process::Command};
    let dir = std::env::temp_dir().join(format!("shinemap-replay-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    // The light's zero input power becomes 200 after lookup. Loading the
    // same MAP again therefore misses this one existing record.
    let source = include_str!("fixtures/room.map")
        .replace("a_city_1/SR1 0 0 0 0.5 0.5", "lamp 0 0 0 0.5 0.5 1 1 0");
    fs::write(dir.join("room.map"), &source).unwrap();
    let entities = parse_map(source.as_bytes()).unwrap();
    let read = |bytes: &[u8]| {
        ResourceArchive::parse(bytes)
            .unwrap()
            .read(b"STexInfo", 1 << 20)
            .unwrap()
            .unwrap()
    };
    for (format, stride) in [(Format::V50, 76), (Format::V51, 104)] {
        let base = compile_with_options(
            &entities,
            None,
            Stages::default(),
            BspOptions {
                format,
                legacy_bugs: true,
                ..Default::default()
            },
        )
        .unwrap();
        let mut table = read(&base);
        let lamp = table
            .chunks_exact(stride)
            .find(|r| r[40..].starts_with(b"lamp\0"))
            .unwrap()
            .to_vec();
        let mut input = base.clone();
        for flags in [
            &["--replay-textures"][..],
            &["--legacy-bugs"],
            &["--legacy-bugs", "--replay-textures"],
            &["--legacy-bugs", "--replay-textures"],
        ] {
            fs::write(dir.join("base.slv"), &input).unwrap();
            let result = Command::new(env!("CARGO_BIN_EXE_ShineMap"))
                .current_dir(&dir)
                .args(flags)
                .args([
                    "--from",
                    "base.slv",
                    "--output",
                    "new.slv",
                    "+bsp",
                    "-onlyobjs",
                    "room.map",
                ])
                .output()
                .unwrap();
            if !flags.contains(&"--legacy-bugs") {
                assert!(!result.status.success());
                assert!(!dir.join("new.slv").exists());
                continue;
            }
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            input = fs::read(dir.join("new.slv")).unwrap();
            fs::remove_file(dir.join("new.slv")).unwrap();
            if flags.contains(&"--replay-textures") {
                table.extend_from_slice(&lamp);
            } else {
                assert_eq!(input, base);
            }
            assert_eq!(read(&input), table);
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn cli_edits_and_relights_in_one_output_for_both_formats() {
    use shinemap::slv::{BspOptions, Format, compile_with_options};
    use std::{fs, process::Command};
    let dir = std::env::temp_dir().join(format!("shinemap-edit-light-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    for format in [Format::V50, Format::V51] {
        let stages = Stages {
            vis: Some(Default::default()),
            light: Some(Default::default()),
        };
        let original = compile_with_options(
            &room(),
            None,
            stages,
            BspOptions {
                format,
                ..Default::default()
            },
        )
        .unwrap();
        fs::write(dir.join("base.slv"), &original).unwrap();
        let source =
            shinemap::objects::export_source(&shinemap::slv::object_text(&original).unwrap())
                .unwrap();
        let mut edited = source.clone();
        edited.extend_from_slice(
            br#"{ classname light origin "48 48 48" light 65 targetname second }"#,
        );
        fs::write(dir.join("edit.map"), &edited).unwrap();
        let run = |out: &str, passes: &[&str]| {
            Command::new(env!("CARGO_BIN_EXE_ShineMap"))
                .current_dir(&dir)
                .args(["--from", "base.slv", "--output", out, "+bsp", "-onlyobjs"])
                .args(passes)
                .arg("edit.map")
                .output()
                .unwrap()
        };
        let only = run("only.slv", &[]);
        assert!(only.status.success());
        assert!(String::from_utf8_lossy(&only.stderr).contains("lighting inputs changed"));
        let expected = relight(&fs::read(dir.join("only.slv")).unwrap(), true, true).unwrap();
        let result = run(
            "combined.slv",
            &["+light", "-extrawide", "-notrace", "-threads", "2"],
        );
        assert!(result.status.success(), "{:?}", result.stderr);
        assert!(!String::from_utf8_lossy(&result.stderr).contains("lighting inputs changed"));
        assert!(fs::read(dir.join("combined.slv")).unwrap() == expected);
        let vis = |data: &[u8]| {
            ResourceArchive::parse(data)
                .unwrap()
                .read(b"SVisibility", 1 << 20)
                .unwrap()
                .unwrap()
        };
        assert_eq!(vis(&original), vis(&expected));
        if format == Format::V51 {
            // Portable VolumeRelight reconstructs portals from the BSP.
            let volume = run("volume.slv", &["+light", "-vol", "-radiosity", "1"]);
            assert!(volume.status.success(), "{:?}", volume.stderr);
            assert_eq!(
                vis(&original),
                vis(&fs::read(dir.join("volume.slv")).unwrap())
            );
            fs::write(dir.join("edit.spt"), b"existing portals").unwrap();
            for mode in [&[][..], &["-tracelight"][..], &["-radiosity", "1"][..]] {
                let result = Command::new(env!("CARGO_BIN_EXE_ShineMap"))
                    .current_dir(&dir)
                    .args([
                        "--legacy-bugs",
                        "--from",
                        "base.slv",
                        "--output",
                        "failed.slv",
                        "+bsp",
                        "-onlyobjs",
                        "+light",
                        "-vol",
                    ])
                    .args(mode)
                    .arg("edit.map")
                    .output()
                    .unwrap();
                let error = String::from_utf8_lossy(&result.stderr);
                assert_eq!(result.status.code(), Some(1), "{error}");
                assert!(error.contains("LoadPortals: couldn't read"), "{error}");
                assert!(!dir.join("failed.slv").exists());
                assert_eq!(fs::read(dir.join("edit.spt")).unwrap(), b"existing portals");
            }
        }
        let mut invalid = source;
        invalid.extend_from_slice(b"{classname light style 256}");
        fs::write(dir.join("edit.map"), invalid).unwrap();
        let failed = run("failed.slv", &["+light"]);
        assert!(!failed.status.success());
        assert!(String::from_utf8_lossy(&failed.stderr).contains("style exceeds"));
        assert!(!dir.join("failed.slv").exists());
        assert!(fs::read(dir.join("base.slv")).unwrap() == original);
        for name in ["only.slv", "combined.slv"] {
            fs::remove_file(dir.join(name)).unwrap();
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn relight_matches_full_build_and_removes_obsolete_styles() {
    let mut entities = room();
    let unlit = compile(&entities, None);
    let lit = relight(&unlit, false, false).unwrap();
    assert_eq!(lit, compile(&entities, Some((false, false))));
    assert_eq!(lit, relight(&lit, false, false).unwrap());
    assert!(
        ResourceArchive::parse(&lit)
            .unwrap()
            .find(b"SLStyles")
            .is_some()
    );
    entities.pop();
    let edited = update_objects(&lit, &entities).unwrap();
    let updated = relight(&edited, true, true).unwrap();
    assert_eq!(updated, compile(&entities, Some((true, true))));
    let archive = ResourceArchive::parse(&updated).unwrap();
    assert!(archive.find(b"SLStyles").is_none());
    assert!(archive.find(b"SLStyleData").is_none());
}

#[test]
fn quadratic_patch_uses_archived_control_grid() {
    let mut entities = room();
    entities[0].patches = parse_map(
        b"{{patchDef2 { arch (3 3 0 0 0) (
        ((32 32 48 -1 0)(32 80 48 -1 1)(32 128 48 -1 2))
        ((80 32 48 0 0)(80 80 112 0 1)(80 128 48 0 2))
        ((128 32 48 1 0)(128 80 48 1 1)(128 128 48 1 2))
    ) }}}",
    )
    .unwrap()
    .remove(0)
    .patches;
    let input = compile(&entities, None);
    let output = relight(&input, true, false).unwrap();
    assert_eq!(output, compile(&entities, Some((true, false))));
    let bad = change(&input, b"SSurfaces", 128, u32::MAX);
    assert!(relight(&bad, true, false).is_err());
}

#[test]
fn v50_patch_shadow_follows_archived_leaf_faces() {
    let mut entities = room();
    let source = format!(
        "{{{}}}",
        include_str!("fixtures/arch.inc").replace("112", "48")
    );
    entities[0].patches = parse_map(source.as_bytes()).unwrap().remove(0).patches;
    let input = compile(&entities, None);
    let lump = |bytes: &[u8], name: &[u8]| {
        ResourceArchive::parse(bytes)
            .unwrap()
            .read(name, 1 << 20)
            .unwrap()
            .unwrap()
    };
    let surfaces = lump(&input, b"SSurfaces");
    let surfaces = surfaces.as_chunks::<136>().0;
    let patch = surfaces.iter().position(|s| s[8] == 2).unwrap() as u32;
    let wall = surfaces.iter().position(|s| s[8] == 1).unwrap() as u32;
    let links = lump(&input, b"SLeafFaces");
    let refs: Vec<_> = links
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .filter(|(_, r)| **r == patch.to_le_bytes())
        .collect();
    assert_eq!(refs.len(), 1);
    // Replace just the reference, leaving the patch and all receivers intact.
    let unlinked = change(&input, b"SLeafFaces", refs[0].0 * 4, wall);
    let bake = |bytes: &[u8]| lump(&relight(bytes, false, false).unwrap(), b"SLighting");
    let shadowed = bake(&input);
    let open = bake(&unlinked);
    assert!(shadowed.iter().zip(open).any(|(&a, b)| a < b));
}

#[test]
fn sky_detail_shadow_and_inline_origin_use_disk_geometry() {
    let mut entities = room();
    entities[0].properties.extend([
        (b"sunorg".as_slice(), b"0 0 1".as_slice()),
        (b"suncolor", b"30 50 80"),
    ]);
    entities[0].brushes[5][4].overrides = Some([1, 4, 0]);
    let mut obstacle = parse_map(include_bytes!("fixtures/room.map")).unwrap()[0]
        .brushes
        .remove(0);
    for face in &mut obstacle {
        face.overrides = Some([0x0800_0001, 0, 0]);
        for p in &mut face.points {
            p[0] += 64.;
            p[1] = p[1] * 0.5 + 40.;
            p[2] *= 0.6;
        }
    }
    entities[0].brushes.push(obstacle);
    let mut door = parse_map(include_bytes!("fixtures/brush.map"))
        .unwrap()
        .remove(0);
    door.properties = vec![(b"classname", b"func_door"), (b"origin", b"40 50 60")];
    for face in &mut door.brushes[0] {
        face.overrides = Some([1, 0, 0]);
        face.material = b"brick";
    }
    entities.push(door);
    let input = compile(&entities, None);
    for flags in [(false, false), (true, true)] {
        let output = relight(&input, flags.0, flags.1).unwrap();
        assert_eq!(output, compile(&entities, Some(flags)));
    }
}

// Keep the directory in place and redirect one entry to an uncompressed
// copy, so malformed fields exercise record validation after SPCK decoding.
fn change(input: &[u8], name: &[u8], offset: usize, value: u32) -> Vec<u8> {
    let archive = ResourceArchive::parse(input).unwrap();
    let mut data = archive.read(name, 1 << 20).unwrap().unwrap();
    data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    let entry = archive.find(name).unwrap();
    let record = entry.file_offset as usize - 88;
    let mut out = input.to_vec();
    out[record + 64..record + 68].copy_from_slice(&(data.len() as u32).to_le_bytes());
    out[record + 68..record + 72].copy_from_slice(&(input.len() as u32).to_le_bytes());
    out[record + 84..record + 88].fill(0);
    out.extend(data);
    out
}

#[test]
fn restore_inline_collision_checks_leaf_links_and_preserves_lighting() {
    use shinemap::slv::{decompile_map, restore_inline_collision};
    let mut entities = room();
    entities.extend(parse_map(include_bytes!("fixtures/door.inc")).unwrap());
    let rebuilt = compile(&entities, Some((false, false)));
    let door = entities.last_mut().unwrap();
    door.brushes.push(door.brushes[0].clone());
    let base = compile(&entities, None);
    let read = |bytes: &[u8], name: &[u8]| {
        ResourceArchive::parse(bytes)
            .unwrap()
            .read(name, 1 << 20)
            .unwrap()
            .unwrap()
    };
    // Collapse the duplicate's X span onto its negative face.
    let sides = read(&base, b"SBrushSides");
    let first = sides.len() - 6 * 8;
    let opposite = u32::from_le_bytes(sides[first..first + 4].try_into().unwrap()) ^ 1;
    let original = change(&base, b"SBrushSides", first + 8, opposite);
    let (fixed, count) = restore_inline_collision(&original, &rebuilt).unwrap();
    assert_eq!(count, 1);
    assert_eq!(decompile_map(&fixed).unwrap().collapsed.len(), 1);
    for name in ["SBrushes", "SLeafBrushes"] {
        assert_eq!(
            read(&fixed, name.as_bytes()),
            read(&original, name.as_bytes())
        );
    }
    for name in [
        "SLighting",
        "SVisibility",
        "SSurfaces",
        "SVertexes",
        "SObjects",
    ] {
        assert_eq!(
            read(&fixed, name.as_bytes()),
            read(&rebuilt, name.as_bytes())
        );
    }
    let refs = read(&rebuilt, b"SLeafBrushes");
    let bad = change(&rebuilt, b"SLeafBrushes", refs.len() - 4, 0);
    assert!(restore_inline_collision(&original, &bad).is_err_and(|e| e.contains("leaf layout")));
    // change() already redirected SBrushSides to an uncompressed copy.
    let mut bad = original;
    let offset = ResourceArchive::parse(&bad)
        .unwrap()
        .find(b"SBrushSides")
        .unwrap()
        .file_offset as usize;
    bad[offset + first + 4..offset + first + 8].fill(0xff);
    assert!(
        restore_inline_collision(&bad, &rebuilt).is_err_and(|e| e.contains("collision texture"))
    );
}

#[test]
fn legacy_volume_validates_retained_style_records() {
    use shinemap::{
        light::{LightOptions, VolumeOptions},
        slv::{BspOptions, Format, compile_with_options, relight_with_options},
    };
    let input = compile_with_options(
        &room(),
        None,
        Stages {
            light: Some(LightOptions::default()),
            ..Default::default()
        },
        BspOptions {
            format: Format::V51,
            ..Default::default()
        },
    )
    .unwrap();
    let mut options = LightOptions {
        volume: Some(VolumeOptions::default()),
        legacy_bugs: true,
        ..Default::default()
    };
    let styles = |bytes: &[u8]| {
        ResourceArchive::parse(bytes)
            .unwrap()
            .read(b"SLStyles", 1 << 20)
            .unwrap()
    };
    let retained = relight_with_options(&input, options, None).unwrap();
    assert!(styles(&input).is_some());
    assert_eq!(styles(&retained), styles(&input));
    for (name, offset) in [
        (b"SLStyles".as_slice(), 4),
        (b"SLStyles", 12),
        (b"SLStyles", 20),
        (b"SSurfaces", 112),
    ] {
        let bad = change(&input, name, offset, u32::MAX);
        assert!(relight_with_options(&bad, options, None).is_err());
    }
    options.legacy_bugs = false;
    let portable = relight_with_options(&input, options, None).unwrap();
    assert!(styles(&portable).is_none());
}

#[test]
fn reject_bad_disk_links_and_unsupported_geometry() {
    let input = compile(&room(), None);
    for (name, offset, value) in [
        ("SHeader", 4, 51),
        ("SNodes", 4, 0),
        ("SNodes", 8, i32::MIN as u32),
        ("SLeafs", 32, u32::MAX),
        ("SLeafFaces", 0, u32::MAX),
        ("SLeafBrushes", 0, u32::MAX),
        ("SBrushSides", 0, u32::MAX),
        ("SBrushes", 4, u32::MAX),
        ("SModels", 44, u32::MAX),
        ("SSurfaces", 8, 2),
        ("SSurfaces", 8, 5),
        ("SSurfaces", 8, 4),
        ("SSurfaces", 44, 1000),
        ("SSurfaces", 48, u32::MAX),
        ("SSurfaces", 52, 128),
        ("SSurfaces", 56, 0),
        ("SSurfaces", 60, u32::MAX),
        ("SSurfaces", 76, f32::NAN.to_bits()),
        ("SSurfaces", 124, u32::MAX),
        ("SPlanes", 0, f32::NAN.to_bits()),
        ("SVertexes", 0, f32::INFINITY.to_bits()),
        ("SIndexes", 0, u32::MAX),
    ] {
        assert!(
            relight(
                &change(&input, name.as_bytes(), offset, value),
                false,
                false
            )
            .is_err(),
            "{name}+{offset}"
        );
    }
}

#[test]
fn unrelated_entries_retain_stored_payload_and_metadata() {
    let mut input = compile(&room(), None);
    let vis = ResourceArchive::parse(&input)
        .unwrap()
        .find(b"SVisibility")
        .unwrap()
        .file_offset as usize;
    input[vis - 88..vis - 88 + 11].copy_from_slice(b"OtherStuff!");
    input[vis - 8..vis].copy_from_slice(&[42, 0, 0, 0, 99, 0, 0, 0]);
    let output = relight(&input, false, false).unwrap();
    let archive = ResourceArchive::parse(&output).unwrap();
    for before in ResourceArchive::parse(&input).unwrap().entries() {
        if matches!(before.name, b"SSurfaces" | b"SVertexes") {
            continue;
        }
        let after = archive.find(before.name).unwrap();
        assert_eq!(
            (after.metadata, after.compression),
            (before.metadata, before.compression)
        );
        let i = before.file_offset as usize;
        let j = after.file_offset as usize;
        assert_eq!(
            &input[i..i + before.stored_size as usize],
            &output[j..j + after.stored_size as usize]
        );
    }
}
