//! Decoded Wine references from v50 de64f7d6 and v51 3d07660b.
use shinemap::{
    light::{LightOptions, Sampling},
    map::parse_map,
    slv::{BspOptions, Stages, compile_with_options, relight_with_options},
    spck::ResourceArchive,
};
use std::{collections::BTreeMap, env, fs, path::PathBuf};

fn decoded(bytes: &[u8]) -> BTreeMap<Vec<u8>, Vec<u8>> {
    let file = ResourceArchive::parse(bytes).unwrap();
    let mut result = BTreeMap::new();
    for entry in file.entries() {
        let data = file.read(entry.name, 1 << 26).unwrap().unwrap();
        assert!(result.insert(entry.name.to_vec(), data).is_none());
    }
    result
}

#[test]
#[ignore = "requires shipped konst, textures and effectors"]
fn recovered_konst_serial_vis_inputs_and_fast_control() {
    use shinemap::slv::{BspSidecar, compile_with_assets, decompile_map, update_visibility};
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let original = fs::read(data.join("Maps/konst.slv")).unwrap();
    let map = decompile_map(&original).unwrap();
    assert_eq!(lump_hash(&map.source), 0x7f948cdf0fa23c72);
    let mut sidecar = BspSidecar::None;
    let bsp = compile_with_assets(
        &parse_map(&map.source).unwrap(),
        Some(data.join("Textures").as_path()).into(),
        Stages::default(),
        BspOptions {
            legacy_bugs: true,
            ..Default::default()
        },
        None,
        Some(&mut sidecar),
    )
    .unwrap();
    assert_eq!(decoded_hash(decoded(&bsp)), 0xcfde02c94df034d1);
    let BspSidecar::Portals(text) = sidecar else {
        panic!("missing konst portals");
    };
    // The preserved-axis export has the same fast PVS but two different
    // portal coordinates. Pin the exact input used by standalone Wine VIS.
    let prt = text.replace('\n', "\r\n");
    assert_eq!(prt.len(), 501_528);
    assert_eq!(lump_hash(prt.as_bytes()), 0x2517295f2f406915);
    let fast = decoded(&update_visibility(&bsp, &prt, true, false).unwrap());
    assert_eq!(fast.len(), 15);
    assert_eq!(decoded_hash(fast), 0x610bfd061d38b6bc);
}

#[test]
#[ignore = "requires shipped konst, textures and effectors"]
fn konst_diagonal_texture_axes() {
    use shinemap::slv::{BspSidecar, Format, compile_with_assets, decompile_map_with_axes};
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let original = fs::read(data.join("Maps/konst.slv")).unwrap();
    let map = decompile_map_with_axes(&original, true).unwrap();
    assert_eq!(map.preserved_axes, 61);
    assert_eq!(lump_hash(&map.source), 0xfbf6c8b621ed19c6);
    let entities = parse_map(&map.source).unwrap();
    let stock = decoded(&original);
    let projection = |entries: &BTreeMap<Vec<u8>, Vec<u8>>, i: usize, stride: usize| {
        let surface = &entries[b"SSurfaces".as_slice()][i * 136..];
        let start = u32::from_le_bytes(surface[..4].try_into().unwrap()) as usize * stride;
        entries[b"STexInfo".as_slice()][start..start + 32].to_vec()
    };
    for (format, stride, expected, portals) in [
        (Format::V50, 76, 0xeb341efb47fd23de, 0x97291a8e0837f1bf),
        (Format::V51, 104, 0x97f2469db6d059f7, 0x4a8a918656c6e5d0),
    ] {
        let mut sidecar = BspSidecar::None;
        let bsp = compile_with_assets(
            &entities,
            Some(data.join("Textures").as_path()).into(),
            Stages::default(),
            BspOptions {
                format,
                legacy_bugs: true,
                ..Default::default()
            },
            None,
            Some(&mut sidecar),
        )
        .unwrap();
        let BspSidecar::Portals(text) = sidecar else {
            panic!("missing portals")
        };
        assert_eq!(lump_hash(text.replace('\n', "\r\n").as_bytes()), portals);
        if format == Format::V50 {
            // Serial Wine +bsp +vis -fast on the adjusted PRT1.
            let fast = shinemap::vis::compile(&text, 1339, true, false).unwrap();
            assert_eq!(fast.len(), 460_017);
            assert_eq!(lump_hash(&fast), 0xa52ced6c7166acfb);
        }
        let entries = decoded(&bsp);
        for i in [1940, 2161, 2193] {
            assert_eq!(projection(&entries, i, stride), projection(&stock, i, 76));
        }
        // The base texture on this face already selected XY. The lightmap
        // needs the tie to project onto YZ instead of XY.
        let basis = 940 * 136 + 56..940 * 136 + 112;
        assert_eq!(
            entries[b"SSurfaces".as_slice()][basis.clone()],
            stock[b"SSurfaces".as_slice()][basis]
        );
        assert_eq!(decoded_hash(entries), expected);
    }
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with shipped v50 levels"]
fn reexport_grazing_collision_maps() {
    use shinemap::slv::decompile_map;
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let textures = data.join("Textures");
    let options = BspOptions {
        legacy_bugs: true,
        keep_v50_contents: true,
        ..Default::default()
    };
    // Axial side reordering can permute faces within a brush. Compare the
    // multiset of material and U/V offsets, excluding generated bevels.
    let offsets = |source: &[u8]| {
        parse_map(source)
            .unwrap()
            .into_iter()
            .flat_map(|e| e.brushes)
            .map(|brush| {
                let mut sides = brush
                    .into_iter()
                    .map(|f| {
                        (
                            f.material.to_vec(),
                            f.texture[0].to_bits(),
                            f.texture[1].to_bits(),
                        )
                    })
                    .collect::<Vec<_>>();
                sides.sort_unstable();
                sides
            })
            .collect::<Vec<_>>()
    };
    for (name, links, hash) in [
        ("konst", [1389, 1374], 0x8fd7e0ecd58f77e1),
        ("Orcstone", [1616, 1616], 0xb54e1f61553595fb),
    ] {
        let compile = |source| {
            compile_with_options(
                &parse_map(source).unwrap(),
                Some(&textures),
                Stages::default(),
                options,
            )
            .unwrap()
        };
        let stock = fs::read(data.join(format!("Maps/{name}.slv"))).unwrap();
        let first = decompile_map(&stock).unwrap();
        let bsp = compile(&first.source);
        let second = decompile_map(&bsp).unwrap();
        assert_eq!(offsets(&first.source), offsets(&second.source), "{name}");
        let a = decoded(&bsp);
        let second_bsp = compile(&second.source);
        let b = decoded(&second_bsp);
        assert_eq!(a[b"SBrushes".as_slice()], b[b"SBrushes".as_slice()]);
        let refs = b"SLeafBrushes".as_slice();
        assert_eq!([&a, &b].map(|d| d[refs].len() / 4), links);
        if name == "Orcstone" {
            assert_eq!(a[refs], b[refs]);
            use shinemap::slv::restore_inline_collision;
            for (input, expected) in [
                (&bsp, 0xc2b0627e32ad8181),
                (&second_bsp, 0xad7f700741f45115),
            ] {
                let (fixed, count) = restore_inline_collision(&stock, input).unwrap();
                assert_eq!(count, 4);
                assert_eq!(
                    decompile_map(&fixed).unwrap().collapsed,
                    [542, 543, 559, 560]
                );
                let restored = decoded(&fixed);
                assert_eq!(restored[refs].len(), 1620 * 4);
                assert_eq!(
                    restored[b"SBrushes".as_slice()],
                    decoded(&stock)[b"SBrushes".as_slice()]
                );
                assert_eq!(decoded_hash(restored), expected);
                assert!(restore_inline_collision(&stock, &fixed).is_err());
            }
        } else {
            assert!(shinemap::slv::restore_inline_collision(&stock, &bsp).is_err());
        }
        // Serial v50 +bsp on the second export, retaining Rust's zeroed
        // effect texture fields for LampFlareN90 in Orcstone.
        assert_eq!(decoded_hash(b), hash, "{name}");
    }
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with shipped Summoning"]
fn restore_summoning_world_window() {
    use shinemap::slv::{decompile_map, restore_world_collision};
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let stock = fs::read(data.join("Maps/Summoning.slv")).unwrap();
    let map = decompile_map(&stock).unwrap();
    assert_eq!(map.collapsed, [67]);
    let entities = parse_map(&map.source).unwrap();
    let original = decoded(&stock);
    // Both restored BSPs matched every non-pointer word of all 22,680
    // original-engine sweeps through the missing line and its endpoints.
    for (keep_v50_contents, leaf, first, hash) in [
        (true, 592, 749, 0xd20c6267e06f830e),
        (false, 586, 745, 0x49e2d207e94a4297),
    ] {
        let bsp = compile_with_options(
            &entities,
            Some(&data.join("Textures")),
            Stages::default(),
            BspOptions {
                legacy_bugs: true,
                keep_v50_contents,
                ..Default::default()
            },
        )
        .unwrap();
        let (fixed, count) = restore_world_collision(&stock, &bsp).unwrap();
        assert_eq!(count, 1);
        let a = decoded(&bsp);
        let b = decoded(&fixed);
        let word = |r: &[u8], i: usize| u32::from_le_bytes(r[i..i + 4].try_into().unwrap());
        let refs = b"SLeafBrushes".as_slice();
        assert_eq!(
            word(&b[b"SLeafs".as_slice()], leaf * 48 + 40),
            first as u32 + (3 << 16)
        );
        assert_eq!(
            [0, 1, 2].map(|j| word(&b[refs], (first + j) * 4)),
            [69, 67, 66]
        );
        let expected: Vec<_> = a[refs]
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .flat_map(|(i, r)| {
                let id = word(r, 0);
                (i == first + 1)
                    .then_some(67u32)
                    .into_iter()
                    .chain([id + u32::from(id >= 67)])
            })
            .flat_map(u32::to_le_bytes)
            .collect();
        assert!(b[refs] == expected);
        let brushes = b"SBrushes".as_slice();
        assert_eq!(
            word(&b[brushes], 65 * 12 + 8),
            word(&a[brushes], 65 * 12 + 8)
        );
        assert_eq!(word(&b[brushes], 67 * 12 + 8), 0x18000002);
        assert_eq!(b[b"SFog".as_slice()], original[b"SFog".as_slice()]);
        for key in ["SNodes", "SSurfaces", "SVertexes", "SObjects"] {
            assert!(a[key.as_bytes()] == b[key.as_bytes()], "{key}");
        }
        assert_eq!(decoded_hash(b), hash);
    }
}

#[test]
#[cfg(not(debug_assertions))]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with shipped Summoning and textures"]
fn summoning_collinear_vis_and_classic_light() {
    use shinemap::slv::{Format, decompile_map};
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let textures = data.join("Textures");
    let stock = fs::read(data.join("Maps/Summoning.slv")).unwrap();
    let map = decompile_map(&stock).unwrap();
    let entities = parse_map(&map.source).unwrap();
    let workers = shinemap::Workers::new(4).unwrap();
    let light = LightOptions {
        legacy_bugs: true,
        x87: true,
        workers,
        ..Default::default()
    };
    // Wine +bsp +vis -threads 1 -fast +light -threads 1, with deterministic
    // unused lightmap UVs and v50 effect texture fields in the Rust hashes.
    for (format, expected) in [
        (Format::V50, 0xfae792870f8bd007),
        (Format::V51, 0x0f7d0b10c7c74617),
    ] {
        let output = compile_with_options(
            &entities,
            Some(&textures),
            Stages {
                vis: Some(shinemap::vis::VisOptions {
                    fast: true,
                    workers,
                    ..Default::default()
                }),
                light: Some(light),
            },
            BspOptions {
                format,
                legacy_bugs: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(decoded_hash(decoded(&output)), expected, "{format:?}");
        let relit = relight_with_options(&output, light, Some(&textures)).unwrap();
        assert_eq!(
            decoded_hash(decoded(&relit)),
            expected,
            "{format:?} relight"
        );
    }
}

fn reference_dir(name: &str) -> Option<PathBuf> {
    env::var_os(if name.starts_with("v51") {
        "SHINEMAP_V51_REFERENCE_DIR"
    } else {
        "SHINEMAP_REFERENCE_DIR"
    })
    .map(PathBuf::from)
}

// Run after a successful parity export into a fresh directory. Compare
// actual decoded bytes, including entry names, independent of SPCK padding.
#[test]
#[ignore = "optional inventory of staged original compiler outputs"]
fn staged_inventory() {
    let Some(export) = env::var_os("SHINEMAP_AUDIT_EXPORT") else {
        return;
    };
    let cases: std::collections::BTreeSet<_> = fs::read_dir(export)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "map"))
        .map(|p| p.file_stem().unwrap().to_str().unwrap().to_owned())
        // Standalone LIGHT uses lmlit.slv as input and has no separate map.
        .chain(["lmrelit".to_owned()])
        .collect();
    assert!(cases.contains("lmlit"), "expected a complete parity export");
    let directories: std::collections::BTreeSet<_> = ["room", "v51room"]
        .map(|n| reference_dir(n).unwrap().canonicalize().unwrap())
        .into();
    let mut groups = BTreeMap::new();
    let mut found = std::collections::BTreeSet::new();
    for dir in directories {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if !path.extension().is_some_and(|ext| ext == "slv") {
                continue;
            }
            let name = path.file_stem().unwrap().to_str().unwrap().to_owned();
            if cases.contains(&name) {
                assert!(found.insert(name.clone()), "duplicate reference: {name}");
            }
            groups
                .entry(decoded(&fs::read(path).unwrap()))
                .or_insert_with(Vec::new)
                .push(name);
        }
    }
    assert_eq!(found, cases, "missing original references");
    let mut remaining = Vec::new();
    let mut matched = 0;
    for mut names in groups.into_values() {
        if names.iter().any(|n| cases.contains(n)) {
            matched += 1;
        } else {
            names.sort();
            remaining.push(names.join(", "));
        }
    }
    remaining.sort();
    println!(
        "{} cases, {matched} distinct decoded outputs; {} other groups:",
        cases.len(),
        remaining.len()
    );
    for group in remaining {
        println!("{group}");
    }
}

fn compare(name: &str, bytes: &[u8], expected: u64) {
    let lumps = decoded(bytes);
    if let Some(dir) = reference_dir(name) {
        let original = decoded(&fs::read(dir.join(format!("{name}.slv"))).unwrap());
        assert!(
            original.keys().eq(lumps.keys()),
            "{name}: entry set differs"
        );
        for (key, a) in original {
            let b = &lumps[&key];
            let label = String::from_utf8_lossy(&key);
            assert_eq!(a.len(), b.len(), "{name} {label}");
            if let Some(i) = a.iter().zip(b).position(|(x, y)| x != y) {
                panic!("{name} {label} +{i}: original {}, Rust {}", a[i], b[i]);
            }
        }
    }
    assert_eq!(decoded_hash(lumps), expected, "{name}");
}

fn lump_hash(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf29ce484222325u64, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    })
}

// FNV-1a over sorted, length-delimited decoded entries, ignoring packing.
fn decoded_hash(lumps: BTreeMap<Vec<u8>, Vec<u8>>) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for (key, data) in lumps {
        for byte in key
            .into_iter()
            .chain([0])
            .chain((data.len() as u64).to_le_bytes())
            .chain(data)
        {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }
    }
    hash
}

#[test]
#[cfg(not(debug_assertions))]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with ruiner, PONR, halls and textures"]
fn original_scaled_supersampling_on_shipped_bsps() {
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    // Single-worker Wine +light on the installed BSPs. The wide ruiner
    // and PONR commands also reproduce every decoded entry as shipped.
    for (name, point_scale, area_scale, sampling, expected) in [
        ("ruiner", 1., 0.785, Sampling::ExtraWide, 0x493bc5c0169d0e68),
        ("PONR", 0.8, 1., Sampling::Normal, 0x7712e37bbc151bc3),
        ("PONR", 0.8, 1., Sampling::ExtraWide, 0xbe08008727a83a19),
        ("halls", 0.61, 1., Sampling::Normal, 0x695db9a445dad972),
        ("halls", 0.61, 1., Sampling::Extra, 0xfbefcf74107f0138),
        ("halls", 0.61, 1., Sampling::ExtraWide, 0x67c718d69e0878e9),
    ] {
        let base = fs::read(data.join(format!("Maps/{name}.slv"))).unwrap();
        let opts = LightOptions {
            legacy_bugs: true,
            x87: true,
            point_scale,
            area_scale,
            sampling,
            workers: shinemap::Workers::new(4).unwrap(),
            ..Default::default()
        };
        let lit = relight_with_options(&base, opts, Some(&data.join("Textures"))).unwrap();
        assert_eq!(decoded_hash(decoded(&lit)), expected, "{name} {sampling:?}");
        if matches!(name, "ruiner" | "PONR") && sampling == Sampling::ExtraWide {
            assert!(decoded(&base) == decoded(&lit));
        }
    }
}

#[test]
#[cfg(not(debug_assertions))]
#[ignore = "requires shipped blade.slv, textures and effectors"]
fn recovered_blade_stops_at_first_unloadable_style_page() {
    use shinemap::slv::{Format, decompile_map};
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let textures = data.join("Textures");
    let map = decompile_map(&fs::read(data.join("Maps/blade.slv")).unwrap()).unwrap();
    let entities = parse_map(&map.source).unwrap();
    // Serial Wine v51 writes 366 pages. v50 faults during LIGHT.
    // Even legacy mode must stop before publishing an unloadable archive.
    for (format, index) in [(Format::V50, 12439), (Format::V51, 12101)] {
        let bsp = compile_with_options(
            &entities,
            Some(&textures),
            Stages::default(),
            BspOptions {
                format,
                legacy_bugs: true,
                ..Default::default()
            },
        )
        .unwrap();
        let light = shinemap::light::LightOptions {
            no_trace: true,
            legacy_bugs: true,
            x87: true,
            workers: shinemap::Workers::new(4).unwrap(),
            ..Default::default()
        };
        let error = relight_with_options(&bsp, light, Some(&textures)).unwrap_err();
        assert_eq!(
            error,
            format!(
                "switched light rectangle {index} exceeds ShineNative's 256 style atlases; enable tracing or reduce switched light coverage"
            )
        );
        // Serial Wine +light with tracing fits in 36 / 20 style pages.
        let traced = LightOptions {
            no_trace: false,
            ..light
        };
        let lit = relight_with_options(&bsp, traced, Some(&textures)).unwrap();
        let lumps = decoded(&lit);
        if format == Format::V51 {
            assert_eq!(
                &lumps[b"SGridPoints".as_slice()][44479 * 8..44480 * 8],
                &[179, 196, 203, 231, 247, 255, 41, 10]
            );
            assert_eq!(decoded_hash(lumps), 0x92c124ef0283373c);
        } else {
            assert_eq!(decoded_hash(lumps), 0x1e8eb6bacadf1fe1);
        }
    }
}

#[test]
#[cfg(not(debug_assertions))]
#[ignore = "requires all 29 shipped v50 maps, textures, effectors and models"]
fn recovered_v50_sources_both_compilers() {
    assert_eq!(
        check_recovered_sources(include_str!("fixtures/recovered-bsp.txt"), false),
        (58, 848, 0)
    );
}

#[test]
#[cfg(not(debug_assertions))]
#[ignore = "requires all 31 shipped maps, textures, effectors and models"]
fn recovered_diagonal_axes_both_compilers() {
    assert_eq!(
        check_recovered_sources(include_str!("fixtures/recovered-axes.txt"), true),
        (62, 906, 1757)
    );
}

#[cfg(not(debug_assertions))]
fn check_recovered_sources(fixtures: &str, retain_axes: bool) -> (usize, usize, usize) {
    use shinemap::slv::{
        AssetPaths, BspSidecar, Format, compile_with_assets, decompile_map_with_axes,
        recover_model, update_objects_with_assets,
    };
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let textures = data.join("Textures");
    let models = env::temp_dir().join(format!(
        "shinemap-recovered-{retain_axes}-{}",
        std::process::id()
    ));
    let mut entries = 0;
    let mut builds = 0;
    let mut adjustments = 0;
    // Wine +bsp -threads 1: filename, v50 BSP/PRT1 and v51 BSP/SPRT1.
    // The BSP hashes pin deterministic replacements for the unused fields
    // listed in ShineMap-implementation.md. Never mask the actual output.
    for row in fixtures.lines() {
        let fields: Vec<_> = row.split_ascii_whitespace().collect();
        assert_eq!(fields.len(), 5);
        let name = fields[0];
        let original = fs::read(data.join("Maps").join(name)).unwrap();
        let map = decompile_map_with_axes(&original, retain_axes).unwrap();
        adjustments += map.preserved_axes;
        let entities = parse_map(&map.source).unwrap();
        let mut assets = AssetPaths::from(Some(textures.as_path()));
        if let Some(path) = match name {
            "Cross.slv" => Some("decor/viz01.smd"),
            "PONR.slv" => Some("tank.smd"),
            _ => None,
        } {
            fs::create_dir(&models).unwrap();
            let target = models.join(path);
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            let mesh = recover_model(&original, path.as_bytes()).unwrap();
            fs::write(target, mesh).unwrap();
            assets.models = Some(&models);
        }
        for (format, hashes) in [Format::V50, Format::V51]
            .into_iter()
            .zip(fields[1..].as_chunks::<2>().0)
        {
            let options = BspOptions {
                format,
                legacy_bugs: true,
                ..Default::default()
            };
            let mut sidecar = BspSidecar::None;
            let bsp = compile_with_assets(
                &entities,
                assets,
                Stages::default(),
                options,
                None,
                Some(&mut sidecar),
            )
            .unwrap_or_else(|e| panic!("{name} {format:?}: {e}"));
            let BspSidecar::Portals(text) = sidecar else {
                panic!("{name} {format:?}: missing portals")
            };
            let lumps = decoded(&bsp);
            entries += lumps.len();
            assert_eq!(
                format!("{:016x}", decoded_hash(lumps)),
                hashes[0],
                "{name} {format:?} BSP"
            );
            let portals = text.replace('\n', "\r\n");
            assert_eq!(
                format!("{:016x}", lump_hash(portals.as_bytes())),
                hashes[1],
                "{name} {format:?} portals"
            );
            let update = update_objects_with_assets(&bsp, &entities, assets, options).unwrap();
            assert!(update.bytes == bsp, "{name} {format:?} -onlyobjs");
            builds += 1;
        }
        if assets.models.is_some() {
            fs::remove_dir_all(&models).unwrap();
        }
    }
    (builds, entries, adjustments)
}

#[test]
#[ignore = "optional generated EffectLab sections with staged textures"]
fn original_effectlab_sections() {
    use shinemap::slv::{
        BspSidecar, Format, compile_with_assets, update_objects_with_texture_replay,
    };
    use shinemap::vis::VisOptions;
    let Some(root) = env::var_os("SHINEMAP_EFFECTLAB") else {
        return;
    };
    // See effectlab/README.md. Single-worker Wine BSP, fast VIS + LIGHT,
    // and raw CRLF portals. Pin Rust's valid side 2 in place of 13 negative
    // SFog indices in v51 sections 2 and 3. No masking on actual output.
    let mut entries = 0;
    for (section, format, bsp, lit, portals, edited, rebaked) in [
        (
            1,
            Format::V50,
            0x91ba58f7b8871e18,
            0x4777e4ec7646809d,
            0xa2fea74716f2cf41,
            0x84ff01bfad2779df,
            0x6ef16c6d7dd2f0c1,
        ),
        (
            2,
            Format::V50,
            0xb27aa174c581383e,
            0x48536d533b43a399,
            0x68fd6781309b3283,
            0x87b6f6cbc4339e3c,
            0x6b8403667f1fbaea,
        ),
        (
            3,
            Format::V50,
            0xeca8ff72f4204ea7,
            0x4adc35488fdce0a9,
            0xaaf9f8281cb15b61,
            0x9e254c4febbb7e6a,
            0xd043882c1c60f286,
        ),
        (
            1,
            Format::V51,
            0x9da65448051b2d25,
            0x52ba94f295fbd9ed,
            0x41df1836e371a5b2,
            0xf12c90bd3bb7173e,
            0x1210bf436c3191f0,
        ),
        (
            2,
            Format::V51,
            0x998b82a60eab9e4c,
            0x3df59d556c716814,
            0x1349d49eccbbf435,
            0xc3cda9fc471651a4,
            0x0710f4f3926ee228,
        ),
        (
            3,
            Format::V51,
            0xdca72e9e88709c56,
            0x79d224b575aaaf34,
            0x5b30b116914940d7,
            0xbb66016f4a288223,
            0x3049a14a1c95e161,
        ),
    ] {
        let dir = PathBuf::from(&root).join(section.to_string());
        let source = fs::read(dir.join("EffectLab.map")).unwrap();
        let entities = parse_map(&source).unwrap();
        let textures = dir.join("Textures");
        let options = BspOptions {
            format,
            legacy_bugs: true,
            ..Default::default()
        };
        let lighting = Stages {
            vis: Some(VisOptions {
                fast: true,
                ..Default::default()
            }),
            light: Some(LightOptions {
                x87: true,
                ..Default::default()
            }),
        };
        for (stage, expected) in [(Stages::default(), bsp), (lighting, lit)] {
            let mut sidecar = BspSidecar::None;
            let bytes = compile_with_assets(
                &entities,
                Some(textures.as_path()).into(),
                stage,
                options,
                None,
                Some(&mut sidecar),
            )
            .unwrap();
            let BspSidecar::Portals(text) = sidecar else {
                panic!("section {section} {format:?}: missing portals")
            };
            assert_eq!(lump_hash(text.replace('\n', "\r\n").as_bytes()), portals);
            let lumps = decoded(&bytes);
            entries += lumps.len();
            assert_eq!(
                decoded_hash(lumps),
                expected,
                "section {section} {format:?}"
            );
            if let Some(light) = stage.light {
                // Wine standalone LIGHT and -onlyobjs start from the same
                // Rust archive, including its valid fog side indices.
                let light = LightOptions {
                    legacy_bugs: true,
                    ..light
                };
                let bake = |base| relight_with_options(base, light, Some(&textures)).unwrap();
                let relit = decoded(&bake(&bytes));
                entries += relit.len();
                assert_eq!(decoded_hash(relit), lit);
                let changed = std::str::from_utf8(&source).unwrap().replacen(
                    "\"light\" \"540\"",
                    "\"light\" \"137\"",
                    1,
                );
                let update = update_objects_with_texture_replay(
                    &bytes,
                    &parse_map(changed.as_bytes()).unwrap(),
                    Some(textures.as_path()).into(),
                    options,
                )
                .unwrap();
                assert!(update.needs_relight);
                let objects = decoded(&update.bytes);
                let lit_edit = decoded(&bake(&update.bytes));
                entries += objects.len() + lit_edit.len();
                assert_eq!(decoded_hash(objects), edited, "edit {section} {format:?}");
                assert_eq!(
                    decoded_hash(lit_edit),
                    rebaked,
                    "rebake {section} {format:?}"
                );
            }
        }
    }
    assert_eq!(entries, 528);
}

#[test]
#[cfg(not(debug_assertions))]
#[ignore = "requires shipped maps and installed texture archives"]
fn recovered_draw_intersections_and_patch_textures() {
    use shinemap::slv::{Format, decompile_map};
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    // Original +bsp -threads 1 on each exported MAP. The stock
    // installation lacks e1u1.stx; trial uses the legacy fallback.
    for (name, format, expected) in [
        ("enter.SLV", Format::V50, 0x75becf411084ddd8),
        // Inline brush 1241: bevel 3960 inherits NoDraw before translation.
        ("enter.SLV", Format::V51, 0x85854d98e52d6ad3),
        // Brush 1849 keeps both bevels even after plane 5588 is interned.
        ("dem.slv", Format::V51, 0x2277079db7f4961c),
        ("dem_dom.slv", Format::V51, 0xfbe60de455f79a3d),
        // The first patch in emission order supplies the group's +0 Y max.
        ("af.slv", Format::V51, 0x3cd33c21801cc83f),
        // Model 5 retains two distinct snapped heights along surface 2450.
        ("kraft.slv", Format::V50, 0x43f1f1b2244bec52),
        ("kraft.slv", Format::V51, 0x33feddb84979c88c),
        // The reconstructed BSP differs from the shipped tree on two
        // grazing rays, but matches the original compiler on this MAP.
        ("konst.slv", Format::V50, 0xcfde02c94df034d1),
        // Collapsed edges retain -1, including in the center fan average.
        ("Locust.slv", Format::V50, 0x8ecd07037022e879),
        ("dl.slv", Format::V50, 0x9e0d2d058598f512),
        // Diagonals parallel to the basis seed retain their original ID.
        ("Site667.slv", Format::V50, 0xcb66a92601d68418),
        ("Site667.slv", Format::V51, 0x6eaabb170befae4d),
        // Tiny cap ties keep the first extreme. The v50 reference uses
        // deterministic defaults for CoronaN02's unused projection fields.
        ("prayer.slv", Format::V50, 0xcfdbb2d53c2910fa),
        ("prayer.slv", Format::V51, 0x356f2b86905b85bd),
        // Surface 4970: a rotated axis nearly cancels an 8800-texel shift.
        ("tmm_ctf.slv", Format::V50, 0x9b2d7558eb239625),
        ("tmm_dom.slv", Format::V50, 0x829555b36c2244a4),
        // Neighbor deltas on the oblique patches affect 22 normal bytes.
        ("ruiner.slv", Format::V50, 0x1cd6acb75cac3300),
        ("trial.slv", Format::V50, 0xe56f1bc905f41e06),
        // All 15 patches reuse six mixed-case texture records.
        ("trial.slv", Format::V51, 0x8eecde15c51397b2),
    ] {
        let map = decompile_map(&fs::read(data.join("Maps").join(name)).unwrap()).unwrap();
        let bsp = compile_with_options(
            &parse_map(&map.source).unwrap(),
            Some(&data.join("Textures")),
            Stages::default(),
            BspOptions {
                format,
                legacy_bugs: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(decoded_hash(decoded(&bsp)), expected, "{name} {format:?}");
        if name == "kraft.slv" {
            let level = shinemap::slv::build_portals(
                &parse_map(&map.source).unwrap(),
                Some(&data.join("Textures")),
                format,
            )
            .unwrap();
            check_portals("kraft", format, &level);
        }
    }
}

#[test]
#[cfg(not(debug_assertions))]
#[ignore = "requires shipped rng, run_ctf, Requiem, Summoning and installed texture archives"]
fn recovered_fog_intersections_use_stored_planes() {
    use shinemap::slv::{Format, decompile_map};
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    for (name, format, expected) in [
        ("rng.slv", Format::V50, 0xa09a6238323050ab),
        ("run_ctf.slv", Format::V50, 0x8f7f36353c451836),
        // v51 also reuses translated planes when choosing texture axes.
        ("rng.slv", Format::V51, 0xbf932ff1eafe254a),
        ("run_ctf.slv", Format::V51, 0xe617e86b702c470f),
        ("Requiem.slv", Format::V50, 0x47cbbdc8a22565b0),
        ("Requiem.slv", Format::V51, 0x712a01c6e83fb934),
        // NoDraw planes retain tiny X components at five leaf bounds.
        // v50 uses deterministic defaults for LampFlareN90 scratch fields.
        ("Summoning.slv", Format::V50, 0x2feaeb977f90e031),
        ("Summoning.slv", Format::V51, 0x0f3b1c0ba71e09fd),
    ] {
        let map = decompile_map(&fs::read(data.join("Maps").join(name)).unwrap()).unwrap();
        let bsp = compile_with_options(
            &parse_map(&map.source).unwrap(),
            Some(&data.join("Textures")),
            Stages::default(),
            BspOptions {
                format,
                legacy_bugs: true,
                ..Default::default()
            },
        )
        .unwrap();
        let mut entries = decoded(&bsp);
        let mut vertices = entries.remove(b"SVertexes".as_slice()).unwrap();
        // Both compilers leave scratch values in unlit lightmap UVs.
        // Keep all XYZ, texture coordinates, normals and lit UVs.
        for s in entries[b"SSurfaces".as_slice()].as_chunks::<136>().0 {
            let word = |i| u32::from_le_bytes(s[i..i + 4].try_into().unwrap());
            if word(44) == u32::MAX {
                let start = word(12) as usize * 44;
                let end = start + word(16) as usize * 44;
                for v in vertices[start..end].as_chunks_mut::<44>().0 {
                    v[20..28].fill(0);
                }
            }
        }
        entries.insert(b"SVertexes".to_vec(), vertices);
        assert_eq!(decoded_hash(entries), expected, "{name} {format:?}");
    }
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with halls.slv"]
fn recovered_halls_coarse_bsp() {
    use shinemap::slv::decompile_map;
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let map = decompile_map(&fs::read(data.join("Maps/halls.slv")).unwrap()).unwrap();
    // Serial v51 Wine +bsp +vis, excluding SVisibility. Applying the INI
    // before BSP reduces the lightmap layout from 25 pages to four.
    check_coarse_bsp(&map.source, data.join("Textures"), 0xe8100930c4f3bade);
}

#[test]
#[ignore = "requires SHINEMAP_RUSCUS58_MAP and SHINEMAP_RUSCUS58_TEXTURES"]
fn ruscus58_coarse_bsp() {
    let map = fs::read(env::var_os("SHINEMAP_RUSCUS58_MAP").unwrap()).unwrap();
    let textures = PathBuf::from(env::var_os("SHINEMAP_RUSCUS58_TEXTURES").unwrap());
    // Serial v51 Wine +bsp with [LIGHT] LMResolution=64, eight pages.
    check_coarse_bsp(&map, textures, 0x555a3f9a925971e0);
}

fn check_coarse_bsp(map: &[u8], textures: PathBuf, expected: u64) {
    let bsp = compile_with_options(
        &parse_map(map).unwrap(),
        Some(&textures),
        Stages::default(),
        BspOptions {
            format: shinemap::slv::Format::V51,
            legacy_bugs: true,
            lm_resolution: Some(64),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(decoded_hash(decoded(&bsp)), expected);
}

#[cfg(not(debug_assertions))]
fn check_coarse_two_bounces(
    source: &[u8],
    textures: &std::path::Path,
    base_hash: u64,
    lit_hash: u64,
    check: impl Fn(&BTreeMap<Vec<u8>, Vec<u8>>),
) {
    use shinemap::{Workers, light::VolumeOptions, slv::Format, vis::VisOptions};
    let map = parse_map(source).unwrap();
    let workers = Workers::new(4).unwrap();
    let lm_resolution = Some(64);
    let options = LightOptions {
        volume: Some(VolumeOptions {
            radiosity: 2,
            ..Default::default()
        }),
        lm_resolution,
        workers,
        legacy_bugs: true,
        x87: true,
        ..Default::default()
    };
    let build = |light| {
        compile_with_options(
            &map,
            Some(textures),
            Stages {
                vis: Some(VisOptions {
                    workers,
                    ..Default::default()
                }),
                light,
            },
            BspOptions {
                format: Format::V51,
                legacy_bugs: true,
                lm_resolution,
                ..Default::default()
            },
        )
        .unwrap()
    };
    let base = build(None);
    assert_eq!(decoded_hash(decoded(&base)), base_hash);
    let standalone = relight_with_options(&base, options, Some(textures)).unwrap();
    for (mode, bytes) in [
        ("standalone", standalone),
        ("combined", build(Some(options))),
    ] {
        let lit = decoded(&bytes);
        check(&lit);
        assert_eq!(decoded_hash(lit), lit_hash, "{mode}");
    }
}

#[test]
#[cfg(not(debug_assertions))]
#[ignore = "requires installed halls, models and textures; exact VIS and volume LIGHT"]
fn recovered_halls_coarse_two_bounces() {
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let stock = fs::read(data.join("Maps/halls.slv")).unwrap();
    let map = shinemap::slv::decompile_map(&stock).unwrap();
    // Both serial Wine paths produced 160 switched rectangles at 64 units.
    check_coarse_two_bounces(
        &map.source,
        &data.join("Textures"),
        0xd1e216076bdbb14c,
        0x852ef13d79d644f3,
        |lit| {
            check_light_entries(
                lit,
                [0xb0468f294f0e05bc, 0xa66d3b3a4bacfd48, 0x13dfdc981da75eba],
            );
            assert_eq!(lump_hash(&lit[b"SLStyles".as_slice()]), 0xba30f47e5434b965);
            assert_eq!(
                lump_hash(&lit[b"SLStyleData".as_slice()]),
                0x225e5f52f4902370
            );
        },
    );
}

#[test]
#[cfg(not(debug_assertions))]
#[ignore = "requires SHINEMAP_RUSCUS58_MAP and SHINEMAP_RUSCUS58_TEXTURES; exact VIS and volume LIGHT"]
fn ruscus58_coarse_two_bounces() {
    let map = fs::read(env::var_os("SHINEMAP_RUSCUS58_MAP").unwrap()).unwrap();
    let textures = PathBuf::from(env::var_os("SHINEMAP_RUSCUS58_TEXTURES").unwrap());
    check_coarse_two_bounces(
        &map,
        &textures,
        0x4c6076f4ffad249d,
        0xa2397404cf206b71,
        |lit| {
            // Serial Wine changes 18,029 bytes on the second bounce.
            // The first is red at page 0, (59, 0), up from 155.
            assert_eq!(lit[b"SLighting".as_slice()][59 * 3], 156);
            check_light_entries(
                lit,
                [0xa1719fd31b853c8d, 0x0b11740ba778ea39, 0x39b8e237a0decd01],
            );
        },
    );
}

#[test]
#[cfg(not(debug_assertions))]
#[ignore = "requires installed halls, models and textures; expensive exact VIS and volume LIGHT"]
fn recovered_halls_volume_seams_and_flare_order() {
    use shinemap::{
        Workers,
        light::VolumeOptions,
        slv::{Format, decompile_map},
        vis::VisOptions,
    };
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let textures = data.join("Textures");
    let map = decompile_map(&fs::read(data.join("Maps/halls.slv")).unwrap()).unwrap();
    let workers = Workers::new(4).unwrap();
    let base = compile_with_options(
        &parse_map(&map.source).unwrap(),
        Some(&textures),
        Stages {
            vis: Some(VisOptions {
                workers,
                ..Default::default()
            }),
            light: None,
        },
        BspOptions {
            format: Format::V51,
            legacy_bugs: true,
            ..Default::default()
        },
    )
    .unwrap();
    let entries = decoded(&base);
    assert_eq!(
        lump_hash(&entries[b"SVisibility".as_slice()]),
        0xe7815904af27ad60
    );
    // Surface 387: store the Z=-96 cut before snapping to eighths.
    let y = 3770 * 44 + 4;
    assert_eq!(
        entries[b"SVertexes".as_slice()][y..y + 4],
        (-1292.625f32).to_le_bytes()
    );
    assert_eq!(decoded_hash(entries), 0xa8e83df5994e5d75);
    // Original standalone v51 +light -vol -radiosity N -threads 1.
    for (radiosity, seam, floor, hash) in [
        (0, [160, 112, 72], [254, 239, 6], 0x456f5d79e321a471),
        (1, [165, 115, 75], [255, 242, 8], 0xcd86434f038c58d7),
        (2, [255, 229, 127], [254, 200, 18], 0xb138067b3c66fe88),
    ] {
        let options = LightOptions {
            volume: Some(VolumeOptions {
                radiosity,
                ..Default::default()
            }),
            workers,
            legacy_bugs: true,
            x87: true,
            ..Default::default()
        };
        let lit = decoded(&relight_with_options(&base, options, Some(&textures)).unwrap());
        let rgb = &lit[b"SLighting".as_slice()];
        let edge = (14 * 16384 + 97 * 128 + 111) * 3;
        assert_eq!(rgb[edge..edge + 3], seam); // patch 132, column 34
        assert_eq!(rgb[169407..169410], floor); // surface 2271, column 21
        assert_eq!(decoded_hash(lit), hash);
    }
}

#[test]
#[cfg(not(debug_assertions))]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with konst and textures"]
fn portable_konst_normal_sampling_recovers_shipped_styles() {
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let base = fs::read(data.join("Maps/konst.slv")).unwrap();
    let opts = LightOptions {
        point_scale: 0.75,
        styles_min: Some(5),
        x87: true,
        sampling: Sampling::Normal,
        workers: shinemap::Workers::new(4).unwrap(),
        ..Default::default()
    };
    let lit = relight_with_options(&base, opts, Some(&data.join("Textures"))).unwrap();
    let shipped = decoded(&base);
    let fitted = decoded(&lit);
    assert_eq!(shipped.len(), 19);
    assert!(shipped.keys().eq(fitted.keys()));
    for (name, original) in &shipped {
        let baked = &fitted[name];
        assert_eq!(original.len(), baked.len());
        let expected = match name.as_slice() {
            b"SLighting" => 25,
            b"SGridPoints" => 11,
            _ => 0,
        };
        assert_eq!(
            original.iter().zip(baked).filter(|(a, b)| a != b).count(),
            expected,
            "{}",
            String::from_utf8_lossy(name)
        );
    }
    assert_eq!(decoded_hash(fitted), 0x167b8abb46be3e31);
}

#[test]
#[cfg(not(debug_assertions))]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with konst and textures"]
fn konst_cropped_styles_with_original_fan_shadows() {
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let base = fs::read(data.join("Maps/konst.slv")).unwrap();
    let options = LightOptions {
        point_scale: 0.75,
        styles_min: Some(5),
        legacy_fans: true,
        x87: true,
        workers: shinemap::Workers::new(4).unwrap(),
        ..Default::default()
    };
    let lit = relight_with_options(&base, options, Some(&data.join("Textures"))).unwrap();
    let shipped = decoded(&base);
    let fitted = decoded(&lit);
    assert_eq!(shipped.len(), 19);
    assert!(shipped.keys().eq(fitted.keys()));
    for (name, original) in shipped {
        assert!(
            original == fitted[&name],
            "{}",
            String::from_utf8_lossy(&name)
        );
    }
    // The writer reuses matching compressed payloads and keeps SPCK padding.
    assert!(lit == base, "archive representation changed");
}

#[test]
#[cfg(not(debug_assertions))]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with konst and textures"]
fn original_konst_normal_sampling_with_uncropped_styles() {
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let base = fs::read(data.join("Maps/konst.slv")).unwrap();
    let opts = LightOptions {
        legacy_bugs: true,
        point_scale: 0.75,
        x87: true,
        sampling: Sampling::Normal,
        workers: shinemap::Workers::new(4).unwrap(),
        ..Default::default()
    };
    let lit = relight_with_options(&base, opts, Some(&data.join("Textures"))).unwrap();
    let shipped = decoded(&base);
    let baked = decoded(&lit);
    // Serial Wine retains the uncropped style tables, but reproduces
    // the installed lightmaps and grid exactly.
    for name in [b"SLighting".as_slice(), b"SGridPoints"] {
        assert!(
            baked[name] == shipped[name],
            "{}",
            String::from_utf8_lossy(name)
        );
    }
    assert_eq!(decoded_hash(baked), 0x55c3b605373f4156);
}

#[test]
#[cfg(not(debug_assertions))]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with esut and textures"]
fn portable_esut_crop_recovers_shipped_styles() {
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let base = fs::read(data.join("Maps/esut.slv")).unwrap();
    let opts = LightOptions {
        point_scale: 0.7,
        styles_min: Some(5),
        x87: true,
        sampling: Sampling::ExtraWide,
        workers: shinemap::Workers::new(4).unwrap(),
        ..Default::default()
    };
    let lit = relight_with_options(&base, opts, Some(&data.join("Textures"))).unwrap();
    assert!(decoded(&base) == decoded(&lit));
    // The original v50 compiler retains every nonzero style sample.
    // Both paths must reject patch 2's outlying facet hits at (±4,-615,68).
    let legacy = LightOptions {
        legacy_bugs: true,
        styles_min: None,
        ..opts
    };
    let lit = relight_with_options(&base, legacy, Some(&data.join("Textures"))).unwrap();
    assert_eq!(decoded_hash(decoded(&lit)), 0xaa0a282d16137f35);
}

#[test]
#[cfg(not(debug_assertions))]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with Site667 and textures"]
fn original_site667_wide_interior_and_switched_pixels() {
    check_wide_interior(
        "Site667",
        1.0,
        96_848,
        0x82a2f0aabe6f6e92,
        0x96f573e33cf6af7e,
    );
}

#[test]
#[cfg(not(debug_assertions))]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with konst and textures"]
fn original_konst_wide_interior_and_switched_pixels() {
    check_wide_interior(
        "konst",
        0.75,
        52_244,
        0x6830575be8c2c5f0,
        0xaa7e181918be9106,
    );
}

#[cfg(not(debug_assertions))]
fn check_wide_interior(name: &str, point_scale: f64, count: usize, lighting: u64, other: u64) {
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let base = fs::read(data.join(format!("Maps/{name}.slv"))).unwrap();
    let opts = LightOptions {
        point_scale,
        legacy_bugs: true,
        x87: true,
        sampling: Sampling::ExtraWide,
        workers: shinemap::Workers::new(4).unwrap(),
        ..Default::default()
    };
    let lit = relight_with_options(&base, opts, Some(&data.join("Textures"))).unwrap();
    let mut lumps = decoded(&lit);
    let mut pixels = lumps.remove(b"SLighting".as_slice()).unwrap();
    let styles = lumps.remove(b"SLStyles".as_slice()).unwrap();
    let colors = lumps.remove(b"SLStyleData".as_slice()).unwrap();
    let mut switched = BTreeMap::new();
    let word = |s: &[u8], i| u32::from_le_bytes(s[i..i + 4].try_into().unwrap()) as usize;
    // v50 0043b9c0 can read past column 255 of the supersample buffer.
    // Ignore its two affected output columns on full-width surfaces only.
    // Compare expanded style pixels because the reads also change cropping.
    for s in lumps[b"SSurfaces".as_slice()].as_chunks::<136>().0 {
        let [page, y, w, h, count, first] = [44, 52, 56, 60, 112, 116].map(|i| word(s, i));
        if page == u32::MAX as usize {
            continue;
        }
        if w == 128 {
            for row in y..y + h {
                let i = ((page * 128 + row) * 128 + 126) * 3;
                pixels[i..i + 6].fill(0);
            }
        }
        for r in &styles.as_chunks::<24>().0[first..first + count] {
            let [style, x, y, width, height, offset] = [0, 4, 8, 12, 16, 20].map(|i| word(r, i));
            for j in 0..width * height {
                let col = x + j % width;
                let rgb = &colors[offset + j * 3..offset + j * 3 + 3];
                if (w == 128 && col >= 126) || rgb == [0; 3] {
                    continue;
                }
                let pos = (page * 128 + y + j / width) * 128 + col;
                assert!(switched.insert((style as u32, pos as u32), rgb).is_none());
            }
        }
    }
    assert_eq!(switched.len(), count);
    for ((style, pos), rgb) in switched {
        pixels.extend(style.to_le_bytes());
        pixels.extend(pos.to_le_bytes());
        pixels.extend_from_slice(rgb);
    }
    assert_eq!(lump_hash(&pixels), lighting);
    // Cropping also shifts the first rectangle of later surfaces.
    let surfaces = lumps.get_mut(b"SSurfaces".as_slice()).unwrap();
    for surface in surfaces.as_chunks_mut::<136>().0 {
        surface[112..120].fill(0);
    }
    assert_eq!(decoded_hash(lumps), other);
}

#[test]
fn relight_preserves_both_v51_patch_layouts() {
    let entities = parse_map(include_bytes!("../trenchbroom/room.map")).unwrap();
    for legacy_bugs in [false, true] {
        let bsp = BspOptions {
            format: shinemap::slv::Format::V51,
            legacy_bugs,
            ..Default::default()
        };
        let base = compile_with_options(&entities, None, Stages::default(), bsp).unwrap();
        for sampling in [Sampling::Normal, Sampling::Extra] {
            let bake = |legacy_bugs| {
                let light = LightOptions {
                    legacy_bugs,
                    sampling,
                    ..Default::default()
                };
                relight_with_options(&base, light, None).unwrap()
            };
            assert!(
                bake(legacy_bugs) == bake(!legacy_bugs),
                "{legacy_bugs} {sampling:?}"
            );
        }
    }
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY"]
fn original_armor_with_detached_joints_and_unused_vertices() {
    use shinemap::slv::Format;
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let src = include_str!("fixtures/room.map").replace("stone", "a_city_1/Vil1")
        + "\n{ classname map_model model level/armor.smd origin \"80 80 80\" angle 45 }\n";
    let entities = parse_map(src.as_bytes()).unwrap();
    for (format, expected) in [
        (Format::V50, 0xa680c9ff9d9f95fa),
        (Format::V51, 0x6ec9b6143b7a29ec),
    ] {
        let bytes = compile_with_options(
            &entities,
            Some(&data.join("Textures")),
            Stages::default(),
            BspOptions {
                format,
                legacy_bugs: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(decoded_hash(decoded(&bytes)), expected, "{format:?}");
    }
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY"]
fn original_rotating_platform_and_stationary_control() {
    use shinemap::slv::Format;
    let textures =
        PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap()).join("Textures");
    let room = include_str!("../trenchbroom/room.map");
    let walls = room.split_once("// brush 6").unwrap().0;
    let objects = room
        .split_once("// entity 1")
        .unwrap()
        .1
        .replace("info_player_start", "info_player_deathmatch")
        .replace("80 80 80", "104 80 80");
    let platform = include_str!("fixtures/platform.inc");
    // Both versions of +bsp +light -threads 1, also played under ShineEng.
    let door = platform
        .replace("func_rotating", "func_door_rotating")
        .replace(
            "\"spawnflags\" \"1\"",
            "\"targetname\" \"lift\"\n\"distance\" \"90\"",
        );
    let trigger = include_str!("fixtures/platform-trigger.inc");
    for (brushes, v50, v51) in [
        (platform.to_owned(), 0x01abbf5c12bba9e0, 0x29e6c3836b361d72),
        (
            platform.replace("\"spawnflags\" \"1\"", "\"spawnflags\" \"0\""),
            0xca13aabcf0b8ebb3,
            0xd3f72f37aa4adcbd,
        ),
        (
            platform.replace("func_rotating", "func_wall"),
            0x458edd619a6ac000,
            0x42e0c52fd93433d2,
        ),
        (
            format!("{door}\n{trigger}"),
            0xb5863d97dc8458bf,
            0xabe5b3bf182cbf31,
        ),
        (door, 0x61d1edd66658957b, 0x844dcc03256b03f1),
    ] {
        let src = format!("{walls}}}\n{objects}{brushes}");
        let entities = parse_map(src.as_bytes()).unwrap();
        for (format, expected) in [(Format::V50, v50), (Format::V51, v51)] {
            let output = compile_with_options(
                &entities,
                Some(&textures),
                Stages {
                    vis: None,
                    light: Some(LightOptions {
                        x87: true,
                        ..Default::default()
                    }),
                },
                BspOptions {
                    format,
                    legacy_bugs: true,
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(
                decoded_hash(decoded(&output)),
                expected,
                "{format:?} {brushes}"
            );
        }
    }
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY"]
fn original_editor_room_micro_and_patch_shadows() {
    use std::process::Command;
    let dir = env::temp_dir().join(format!("shinemap-editor-room-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let textures =
        PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap()).join("Textures");
    let build = |version: &str, name: &str, args: &[&str]| {
        let out = dir.join(name);
        let output = Command::new(env!("CARGO_BIN_EXE_ShineMap"))
            .args(["--legacy-bugs", "--format", version, "--textures"])
            .arg(&textures)
            .arg("--output")
            .arg(&out)
            .arg("+bsp")
            .args(args)
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/trenchbroom/room.map"))
            .output()
            .unwrap();
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).into_owned());
        }
        Ok(decoded_hash(decoded(&fs::read(out).unwrap())))
    };
    // Both Wine BSPs log the threshold even though it exceeds the wall
    // volumes. v51 LIGHT logs patch shadows but builds no patch facets.
    for (version, hash) in [("50", 0x2c7247a170908e9a), ("51", 0x78eb23e70078ea10)] {
        assert_eq!(
            build(version, &format!("{version}.slv"), &[]).unwrap(),
            hash
        );
        assert_eq!(
            build(
                version,
                &format!("{version}micro.slv"),
                &["-micro", "1000000"]
            )
            .unwrap(),
            hash
        );
    }
    // Relighting the stored 9x11 rectangle should recognize its layout
    // even when new BSPs would use symmetric subdivision.
    let base = fs::read(dir.join("51.slv")).unwrap();
    let light = LightOptions {
        x87: true,
        ..Default::default()
    };
    let relit = relight_with_options(&base, light, Some(&textures)).unwrap();
    assert_eq!(decoded_hash(decoded(&relit)), 0xbabd5cae93407693);
    for extra in [false, true] {
        let mut args = vec!["+light", "-x87"];
        if extra {
            args.push("-patchshadows");
        }
        assert_eq!(
            build("51", &format!("lit{extra}.slv"), &args).unwrap(),
            0xbabd5cae93407693
        );
    }
    assert!(
        build("50", "invalid.slv", &["+light", "-patchshadows"])
            .unwrap_err()
            .contains("requires v51")
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn original_indexed_sky_lights() {
    use shinemap::slv::Format;
    // Clip one corner off the room. Wine reports two area lights for
    // the pentagonal ceiling. Only v51 also illuminates the blue channel.
    let source = include_str!("fixtures/room.map")
        .replace("\"worldspawn\"", "\"worldspawn\"\n\"skycolor\" \"30 40 0\"")
        .replace("a_city_1/SR1 0 0 0 0.5 0.5", "testsky 0 0 0 0.5 0.5 1 4 0")
        .replace(
            "\n}\n}\n{",
            "
}
{
(0 0 0)(0 1 0)(0 0 1) stone 0 0 0 1 1
(0 0 0)(0 0 1)(1 0 0) stone 0 0 0 1 1
(0 0 0)(1 0 0)(0 1 0) stone 0 0 0 1 1
(0 0 160)(0 1 160)(1 0 160) stone 0 0 0 1 1
(80 0 0)(0 80 0)(80 0 -1) stone 0 0 0 1 1
}
}
{",
        );
    let entities = parse_map(source.as_bytes()).unwrap();
    for (format, expected) in [
        (Format::V50, 0x74da5543c7dd1fd0),
        (Format::V51, 0xf668275cc635a995),
    ] {
        let bsp = BspOptions {
            format,
            legacy_bugs: true,
            ..Default::default()
        };
        let light = LightOptions {
            legacy_bugs: true,
            x87: true,
            ..Default::default()
        };
        let base = compile_with_options(&entities, None, Stages::default(), bsp).unwrap();
        let relit = relight_with_options(&base, light, None).unwrap();
        assert_eq!(decoded_hash(decoded(&relit)), expected, "{format:?}");
        let combined = compile_with_options(
            &entities,
            None,
            Stages {
                light: Some(light),
                vis: None,
            },
            bsp,
        )
        .unwrap();
        assert_eq!(decoded_hash(decoded(&combined)), expected, "{format:?}");
    }
}

#[test]
fn original_spot_targets_and_linear_flags() {
    use shinemap::slv::Format;
    // Standalone Wine +light -threads 1 on each Rust BSP, without VIS.
    // A spot still uses the version's point attenuation on the grid.
    let ordinary = [
        (0, "", 0x701707b4bad3f181, 0xa89b3de9431d1f4c),
        (1, "", 0x225462f9f7bd677e, 0x8370a5d0e0b9e217),
        (8, "", 0xdafadd5db3082929, 0x3a2e445ad2ffe1f4),
        (9, "", 0x1fa6ec75cc3b158e, 0xca03dd5daf65b9bf),
        (0, "aim", 0x29df4dea1d146303, 0x73d7f598cc64e05c),
        (1, "aim", 0x3f61945f42145150, 0x30254f3d840d7331),
        (8, "aim", 0x9a2c037b0dddf295, 0x85dc1040aab5fe64),
        (0, "AIM", 0x7752ab14213a168f, 0x96b514126ba4787c),
        (0, "unknown", 0xa7f76d874a392dda, 0xf2c77ba66152b021),
        (0, "zero", 0x31500cf9a51eb56d, 0x8c9c7632de7f454c),
    ];
    // Saturation makes the cone projection's intermediate float stores
    // observable in red, even on a surface that appears fully lit.
    let bright = [
        (36, 0x023f18c4eee5c2c6, 0x0e99396a19a37c21),
        (16, 0xf33d5efb6229864c, 0x96a127a8e1cd4c53),
        (58, 0x31654cf7fe0edfd9, 0xec4f922cc0ae7f55),
    ];
    for (flags, target, intensity, radius, v50, v51) in ordinary
        .map(|(flags, target, a, b)| (flags, target, 180, 36, a, b))
        .into_iter()
        .chain(bright.map(|(radius, a, b)| (0, "aim", 18000, radius, a, b)))
    {
        let source = format!(
            r#"{}
{{ classname light origin "46 67 120" light {intensity} _color "1 .57 .3"
   spawnflags {flags} radius {radius} target "{target}" }}
{{ classname info_null origin "110 96 24" targetname aim }}
{{ classname info_null origin "46 67 120" targetname zero }}
"#,
            include_str!("fixtures/room.map")
        );
        let entities = parse_map(source.as_bytes()).unwrap();
        for (format, expected) in [(Format::V50, v50), (Format::V51, v51)] {
            let bsp = BspOptions {
                format,
                legacy_bugs: true,
                ..Default::default()
            };
            let light = LightOptions {
                legacy_bugs: true,
                x87: true,
                ..Default::default()
            };
            let base = compile_with_options(&entities, None, Stages::default(), bsp).unwrap();
            let relit = relight_with_options(&base, light, None).unwrap();
            let combined = compile_with_options(
                &entities,
                None,
                Stages {
                    light: Some(light),
                    vis: None,
                },
                bsp,
            )
            .unwrap();
            for output in [relit, combined] {
                assert_eq!(
                    decoded_hash(decoded(&output)),
                    expected,
                    "{format:?} flags={flags} target={target:?} intensity={intensity} radius={radius}"
                );
            }
        }
    }
}

#[test]
fn original_extra_patch_sampling() {
    use shinemap::slv::Format;
    // Wine +light -threads 1 on a legacy BSP. Light the underside of an
    // asymmetric patch so that both resampling passes affect the result.
    let source = include_str!("fixtures/room.map").replace(
        "}\n}\n{\n\"classname\" \"info_player_start\"",
        r#"}
{
patchDef2
{
canopy
( 3 3 0 0 0 )
(
( ( 32 48 64 0 0 ) ( 80 48 63 0.5 0 ) ( 128 48 64 1 0 ) )
( ( 32 80 64 0 0.5 ) ( 80 80 98 0.5 0.5 ) ( 128 80 64 1 0.5 ) )
( ( 32 112 67 0 1 ) ( 80 112 64 0.5 1 ) ( 128 112 64 1 1 ) )
)
}
}
}
{
"classname" "info_player_start""#,
    ) + r#"
{ classname light origin "46 67 30" light 18000 _color "1 .57 .3"
  spawnflags 0 radius 36 target "" }
{ classname info_null origin "110 96 24" targetname aim }
{ classname info_null origin "46 67 30" targetname zero }
"#;
    let entities = parse_map(source.as_bytes()).unwrap();
    for (format, extra, wide) in [
        (Format::V50, 0xcd2b57443cb212b6, 0x1a0df985888d43b8),
        (Format::V51, 0xe724443ccce5c726, 0x66f224ede138cedd),
    ] {
        let bsp = BspOptions {
            format,
            legacy_bugs: true,
            ..Default::default()
        };
        let base = compile_with_options(&entities, None, Stages::default(), bsp).unwrap();
        for (sampling, expected) in [(Sampling::Extra, extra), (Sampling::ExtraWide, wide)] {
            let light = LightOptions {
                sampling,
                legacy_bugs: true,
                x87: true,
                ..Default::default()
            };
            let output = relight_with_options(&base, light, None).unwrap();
            assert_eq!(
                decoded_hash(decoded(&output)),
                expected,
                "{format:?} {sampling:?}"
            );
        }
    }
}

#[test]
fn original_close_light_and_switched_ambient() {
    use shinemap::slv::Format;
    // Original standalone +light -threads 1 on Rust BSPs. The center
    // sample is eight units from the light. v51 clamps to sixteen and
    // includes world ambient only in the base style.
    let room = include_str!("fixtures/room.map").to_owned()
        + "\n{\n\"classname\" \"light\"\n\"origin\" \"80 80 25\"\n\"light\" \"1\"\n}\n";
    let switched = room.replace(
        "\"worldspawn\"",
        "\"worldspawn\"\n\"ambient\" \"20\"\n\"_color\" \"1 0 0\"",
    ) + "{\n\"classname\" \"light\"\n\"origin\" \"80 80 80\"\n\"style\" \"3\"\n\"light\" \"10\"\n}\n";
    for (format, source, expected) in [
        (Format::V50, &room, 0x089276c293dabdcd),
        (Format::V51, &room, 0xd57ce17675ca9e3a),
        (Format::V50, &switched, 0xa089b2bbb3d34c4a),
        (Format::V51, &switched, 0x51e59193952fb465),
    ] {
        let entities = parse_map(source.as_bytes()).unwrap();
        let bsp = BspOptions {
            format,
            legacy_bugs: true,
            ..Default::default()
        };
        let light = LightOptions {
            legacy_bugs: true,
            x87: true,
            ..Default::default()
        };
        let base = compile_with_options(&entities, None, Stages::default(), bsp).unwrap();
        let relit = relight_with_options(&base, light, None).unwrap();
        let combined = compile_with_options(
            &entities,
            None,
            Stages {
                light: Some(light),
                vis: None,
            },
            bsp,
        )
        .unwrap();
        assert_eq!(
            decoded_hash(decoded(&relit)),
            expected,
            "{format:?} standalone"
        );
        assert_eq!(
            decoded_hash(decoded(&combined)),
            expected,
            "{format:?} combined"
        );
    }
}

#[test]
#[ignore = "requires SHINEMAP_MAXROOM containing Data/Maps/maxroom.map and overlaid assets"]
fn community_maxroom_bsp() {
    use shinemap::slv::Format;
    for (format, expected) in [
        (Format::V50, 0x4c9b55d822869ab9),
        (Format::V51, 0x886964064076e4cd),
    ] {
        let entries = community_bsp("SHINEMAP_MAXROOM", "maxroom", format);
        assert_eq!(decoded_hash(entries), expected, "{format:?}");
    }
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore = "requires SHINEMAP_HT_DM2 with overlaid assets"]
fn ht_dm2_volume_ramp_seams() {
    use shinemap::slv::Format;
    let root = PathBuf::from(env::var_os("SHINEMAP_HT_DM2").unwrap());
    let src = fs::read(root.join("source.map")).unwrap();
    let textures = root.join("Data/Textures");
    let light = LightOptions {
        volume: Some(Default::default()),
        legacy_bugs: true,
        x87: true,
        ..Default::default()
    };
    let output = compile_with_options(
        &parse_map(&src).unwrap(),
        Some(&textures),
        Stages {
            vis: None,
            light: Some(light),
        },
        BspOptions {
            format: Format::V51,
            legacy_bugs: true,
            ..Default::default()
        },
    )
    .unwrap();
    let data = decoded(&output);
    let rgb = &data[b"SLighting".as_slice()];
    // Wine +bsp +light -vol -threads 1. Surface 1406 ends with a
    // narrow vertical triangle along the wall at x=768.
    for (surface, page, x, y, w, h, expected) in [
        (1289, 13, 75, 15, 3, 6, 0xeb42d99077c68c9a),
        (1293, 13, 36, 15, 11, 10, 0xf4c46d3440ad7069),
        (1406, 17, 0, 39, 16, 12, 0xa791f1afb60016db),
        (1420, 17, 72, 34, 16, 13, 0x25de3e2b6e44c57b),
        // A grazing secondary light used to add a spurious fragment
        // at (6, 5), which margin filling spread across the row.
        (3361, 2, 51, 112, 13, 1, 0x9383dc2d9d859871),
    ] {
        let mut pixels = Vec::new();
        for row in y..y + h {
            let start = ((page * 128 + row) * 128 + x) * 3;
            pixels.extend_from_slice(&rgb[start..start + w * 3]);
        }
        assert_eq!(lump_hash(&pixels), expected, "surface {surface}");
    }
    // The last saturated samples depend on back-first sky traversal.
    assert_eq!(lump_hash(rgb), 0x5a00a63c49e79b45);
    // -area 0 isolates the object lights. Four saturated blue peaks
    // on adjacent faces depend on the x87 seam blend.
    let relit = relight_with_options(
        &output,
        LightOptions {
            area_scale: 0.,
            ..light
        },
        Some(&textures),
    )
    .unwrap();
    assert_eq!(
        lump_hash(&decoded(&relit)[b"SLighting".as_slice()]),
        0x98391b9882b09f3a
    );
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore = "requires SHINEMAP_HT_DM2 with overlaid assets; exact VIS and radiosity"]
fn ht_dm2_standalone_radiosity() {
    check_ht_dm2_radiosity(None, 1, 0xf13b1c707b54a90f, 0x729110f2ad3d4a08);
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore = "requires SHINEMAP_HT_DM2 with overlaid assets; several minutes of volume casting"]
fn ht_dm2_standalone_two_bounces() {
    check_ht_dm2_radiosity(Some(64), 2, 0x96a92c56903bf68c, 0xe50ba10c9021ae81);
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore = "requires SHINEMAP_HT_DM2 with overlaid assets; expensive full-resolution radiosity"]
fn ht_dm2_standalone_two_bounces_default_grid() {
    check_ht_dm2_radiosity(None, 2, 0x6cb51952a7a39a7f, 0x729110f2ad3d4a08);
}

#[cfg(not(debug_assertions))]
fn check_ht_dm2_radiosity(
    lm_resolution: Option<u32>,
    radiosity: i32,
    lighting: u64,
    vertices: u64,
) {
    use shinemap::{light::VolumeOptions, slv::Format, vis::VisOptions};
    let root = PathBuf::from(env::var_os("SHINEMAP_HT_DM2").unwrap());
    let src = fs::read(root.join("source.map")).unwrap();
    let textures = root.join("Data/Textures");
    let workers = shinemap::Workers::new(4).unwrap();
    let base = compile_with_options(
        &parse_map(&src).unwrap(),
        Some(&textures),
        Stages {
            vis: Some(VisOptions {
                workers,
                ..Default::default()
            }),
            light: None,
        },
        BspOptions {
            format: Format::V51,
            legacy_bugs: true,
            lm_resolution,
            ..Default::default()
        },
    )
    .unwrap();
    // Standalone Wine v51 +light -vol -radiosity N -threads 1 with
    // the same base archive and matching SPRT1.
    let light = LightOptions {
        volume: Some(VolumeOptions {
            radiosity,
            ..Default::default()
        }),
        x87: true,
        lm_resolution,
        legacy_bugs: true,
        workers,
        ..Default::default()
    };
    let lit = decoded(&relight_with_options(&base, light, Some(&textures)).unwrap());
    assert_eq!(
        lump_hash(&lit[b"SVisibility".as_slice()]),
        0x5897337ae15bccd0
    );
    check_light_entries(&lit, [lighting, 0x9e8d6ebb71ecec82, vertices]);
}

#[test]
#[ignore = "requires SHINEMAP_MAXROOM with overlaid assets"]
fn maxroom_volume_sources_and_filters() {
    use shinemap::{light::VolumeOptions, slv::Format};
    let root = PathBuf::from(env::var_os("SHINEMAP_MAXROOM").unwrap());
    let src = fs::read(root.join("Data/Maps/maxroom.map")).unwrap();
    let entities = parse_map(&src).unwrap();
    let textures = root.join("Data/Textures");
    // Wine v51 +bsp +light -vol -threads 1. Zero-scale area beams
    // can still filter the contributions of earlier object lights.
    for (point_scale, area_scale, no_filter, no_stitching, expected) in [
        (1., 1., false, false, 0x0a2c5e234f4d68c5),
        (1., 1., false, true, 0x9cc40409d8aef68e),
        (1., 0., false, false, 0xf46d2a5c52f3fd63),
        (1., 0., true, false, 0x33aa5918d6e72154),
        (0., 1., false, false, 0xbe6119e86ccf253b),
    ] {
        let light = LightOptions {
            volume: Some(VolumeOptions {
                no_filter,
                no_stitching,
                ..Default::default()
            }),
            point_scale,
            area_scale,
            legacy_bugs: true,
            x87: true,
            ..Default::default()
        };
        let output = compile_with_options(
            &entities,
            Some(&textures),
            Stages {
                vis: None,
                light: Some(light),
            },
            BspOptions {
                format: Format::V51,
                legacy_bugs: true,
                ..Default::default()
            },
        )
        .unwrap();
        let data = decoded(&output);
        assert_eq!(
            lump_hash(&data[b"SLighting".as_slice()]),
            expected,
            "{light:?}"
        );
        if point_scale == 1. && area_scale == 1. {
            assert_eq!(
                lump_hash(&data[b"SGridPoints".as_slice()]),
                0x912108b3b3f95cd7
            );
        }
    }
}

#[test]
#[ignore = "requires SHINEMAP_MAXROOM with overlaid assets"]
fn maxroom_grid_shadows_and_saturation() {
    use shinemap::slv::Format;
    let root = PathBuf::from(env::var_os("SHINEMAP_MAXROOM").unwrap());
    let src = fs::read(root.join("Data/Maps/maxroom.map")).unwrap();
    let entities = parse_map(&src).unwrap();
    let textures = root.join("Data/Textures");
    for (format, green) in [(Format::V50, 254), (Format::V51, 255)] {
        let output = compile_with_options(
            &entities,
            Some(&textures),
            Stages {
                vis: None,
                light: Some(LightOptions {
                    legacy_bugs: true,
                    x87: true,
                    ..Default::default()
                }),
            },
            BspOptions {
                format,
                legacy_bugs: true,
                ..Default::default()
            },
        )
        .unwrap();
        let data = decoded(&output);
        let grid = data[b"SGridPoints".as_slice()].as_chunks::<8>().0;
        let expected_grid = match format {
            Format::V50 => 0xb55c957cdc215858,
            Format::V51 => 0xf9010ba1d46d794a,
        };
        assert_eq!(lump_hash(&data[b"SGridPoints".as_slice()]), expected_grid);
        // Original single-worker LIGHT: saturated green and three samples
        // along the shadow cast by structural geometry.
        assert_eq!(grid[1868], [132, 132, 126, 255, green, 246, 55, 22]);
        assert_eq!(grid[1956], [57, 57, 51, 139, 139, 122, 60, 2]);
        assert_eq!(grid[1972], [44, 44, 39, 126, 126, 110, 60, 6]);
        assert_eq!(grid[2550], [57, 57, 51, 137, 137, 120, 69, 4]);
        // Two atlas rectangles sample the same shadow. Thin triangles
        // on surface 350 also need the whole-surface sphere rejection.
        let pixels = &data[b"SLighting".as_slice()];
        let expected = match format {
            Format::V50 => 0x10a69c73a991f3ff,
            Format::V51 => 0xbc0926cc5c9fd324,
        };
        assert_eq!(
            lump_hash(pixels),
            expected,
            "{format:?} complete MaxRoom lightmap"
        );
        for (offset, rgb) in [
            (12732, [78, 78, 76]),
            (15033, [78, 78, 76]),
            (16851, [71, 71, 71]),
            (16881, [39, 39, 38]),
            (99810, [56, 56, 56]),
        ] {
            assert_eq!(pixels[offset..offset + 3], rgb, "{format:?} +{offset}");
        }
        let archive = match format {
            Format::V50 => 0xbaec9e3e57c6a5a5,
            Format::V51 => 0xe00c3e08857db090,
        };
        assert_eq!(decoded_hash(data), archive, "{format:?} lit MaxRoom");
    }
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore = "requires SHINEMAP_HT_DM2, SHINEMAP_TERZON01 and SHINEMAP_CUSTOMS with overlaid assets"]
fn community_combined_bsp_light() {
    use shinemap::slv::Format;
    // Original BSP followed by standalone LIGHT, without VIS. Hash all
    // decoded entries to catch changes outside the three lighting buffers.
    for (variable, path, format, sampling, expected) in [
        (
            "SHINEMAP_HT_DM2",
            "source.map",
            Format::V50,
            Sampling::Normal,
            0x049d3b0e99692fc2,
        ),
        (
            "SHINEMAP_HT_DM2",
            "source.map",
            Format::V51,
            Sampling::Normal,
            0xc17bc983bfe36329,
        ),
        // Original +light -extra -notrace -nogrid -threads 1. This catches
        // 29 lightmap bytes affected by patch interpolation precision.
        (
            "SHINEMAP_HT_DM2",
            "source.map",
            Format::V51,
            Sampling::Extra,
            0x86c2c42778ac6b7d,
        ),
        // Original +light -extrawide -threads 1, including shadows and grid.
        (
            "SHINEMAP_HT_DM2",
            "source.map",
            Format::V51,
            Sampling::ExtraWide,
            0xd039433acd8d7bb6,
        ),
        (
            "SHINEMAP_TERZON01",
            "Data/Maps/terzon01.map",
            Format::V50,
            Sampling::Normal,
            0x47c7bfa3e1806d43,
        ),
        (
            "SHINEMAP_TERZON01",
            "Data/Maps/terzon01.map",
            Format::V51,
            Sampling::Normal,
            0xb6d39e7637641f10,
        ),
        (
            "SHINEMAP_CUSTOMS",
            "Data/Maps/customs.map",
            Format::V50,
            Sampling::Normal,
            0x984f755c0dee0be1,
        ),
        (
            "SHINEMAP_CUSTOMS",
            "Data/Maps/customs.map",
            Format::V51,
            Sampling::Normal,
            0x6af0b4e5ce136637,
        ),
    ] {
        let root = PathBuf::from(env::var_os(variable).unwrap());
        let src = fs::read(root.join(path)).unwrap();
        let output = compile_with_options(
            &parse_map(&src).unwrap(),
            Some(&root.join("Data/Textures")),
            Stages {
                vis: None,
                light: Some(LightOptions {
                    sampling,
                    no_trace: sampling == Sampling::Extra,
                    no_grid: sampling == Sampling::Extra,
                    legacy_bugs: true,
                    x87: true,
                    workers: shinemap::Workers::new(4).unwrap(),
                    ..Default::default()
                }),
            },
            BspOptions {
                format,
                legacy_bugs: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            decoded_hash(decoded(&output)),
            expected,
            "{variable} {format:?} {sampling:?}"
        );
    }
}

#[test]
#[ignore = "requires SHINEMAP_TERZON01 containing Data/Maps/terzon01.map and overlaid assets"]
fn community_terzon01_bsp() {
    use shinemap::slv::Format;
    for (format, expected) in [
        (Format::V50, 0xe0db500b75484242),
        (Format::V51, 0x1a171ff2212a820c),
    ] {
        let entries = community_bsp("SHINEMAP_TERZON01", "terzon01", format);
        assert_eq!(decoded_hash(entries), expected, "{format:?}");
    }
}

#[test]
#[ignore = "requires SHINEMAP_CUSTOMS containing Data/Maps/customs.map and overlaid assets"]
fn community_customs_bsp() {
    use shinemap::slv::Format;
    for (format, expected) in [
        (Format::V50, 0x54200695ba09068b),
        (Format::V51, 0x0188e13e72a80d69),
    ] {
        let entries = community_bsp("SHINEMAP_CUSTOMS", "customs", format);
        assert_eq!(decoded_hash(entries), expected, "{format:?}");
    }
}

#[test]
#[ignore = "requires SHINEMAP_CUSTOMS containing Data/Maps/customs.map and overlaid assets"]
fn community_customs_fast_vis() {
    check_fast_vis(
        "SHINEMAP_CUSTOMS",
        "customs",
        [
            (0x3b3a898d25587a84, 0xfcd2010740409b7a),
            (0x5218868e72ce9bca, 0xe63b61e08726f128),
        ],
    );
}

#[test]
#[ignore = "requires SHINEMAP_TERZON01 containing Data/Maps/terzon01.map and overlaid assets"]
fn community_terzon01_fast_vis() {
    check_fast_vis(
        "SHINEMAP_TERZON01",
        "terzon01",
        [
            (0xebffe498983dc910, 0x751d95a9da6910a3),
            (0x05907cf2ba0a977d, 0x876af59ba4e9e2e1),
        ],
    );
}

fn check_fast_vis(variable: &str, name: &str, hashes: [(u64, u64); 2]) {
    use shinemap::{slv::Format, vis::VisOptions};
    let root = PathBuf::from(env::var_os(variable).unwrap());
    let src = fs::read(root.join(format!("Data/Maps/{name}.map"))).unwrap();
    let entities = parse_map(&src).unwrap();
    // Original BSP followed by standalone +vis -fast -threads 1 on
    // its own portal file, then standalone +light -threads 1.
    for (format, (expected, lit)) in [Format::V50, Format::V51].into_iter().zip(hashes) {
        let output = compile_with_options(
            &entities,
            Some(&root.join("Data/Textures")),
            Stages {
                vis: Some(VisOptions {
                    fast: true,
                    workers: shinemap::Workers::new(4).unwrap(),
                    ..Default::default()
                }),
                light: None,
            },
            BspOptions {
                format,
                legacy_bugs: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(decoded_hash(decoded(&output)), expected, "{format:?}");
        if !cfg!(debug_assertions) {
            let lighting = LightOptions {
                legacy_bugs: true,
                x87: true,
                workers: shinemap::Workers::new(4).unwrap(),
                ..Default::default()
            };
            let relit =
                relight_with_options(&output, lighting, Some(&root.join("Data/Textures"))).unwrap();
            assert_eq!(
                decoded_hash(decoded(&relit)),
                lit,
                "{format:?} FastVis + LIGHT"
            );
        }
    }
}

// Fresh original compiler sidecars with CRLF normalized to the library's LF.
fn check_portals(
    name: &str,
    format: shinemap::slv::Format,
    level: &shinemap::bsp::visible::RebuiltWorld,
) -> String {
    use shinemap::slv::Format;
    let text = match format {
        Format::V50 => level.portal_file(),
        Format::V51 => level.sprt_file(),
    }
    .unwrap();
    let hashes = match name {
        "maxroom" => [0xec6d1f34cc7e973b, 0x2e02df770c3abc5b],
        "terzon01" => [0xe5f3767ec13a1838, 0x2a4f94c0da9b637b],
        "customs" => [0xc668b8596c112413, 0x8f8dd32d1cb3f928],
        "ht_dm2" => [0x078b46c1083d8dc7, 0x1f55ddbbd0149d0a],
        "ruscus58" => [0x15601151ac6e298d, 0x4fc9cd2702020c7a],
        "kraft" => [0xdb081ef22c672782, 0xa116bd7fc0dd8f00],
        _ => panic!("missing portal reference for {name}"),
    };
    let hash = text.bytes().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    assert_eq!(
        hash,
        hashes[usize::from(format == Format::V51)],
        "{name} {format:?}"
    );
    text
}

fn community_bsp(
    variable: &str,
    name: &str,
    format: shinemap::slv::Format,
) -> BTreeMap<Vec<u8>, Vec<u8>> {
    let root = PathBuf::from(env::var_os(variable).unwrap());
    let src = fs::read(root.join(format!("Data/Maps/{name}.map"))).unwrap();
    let entities = parse_map(&src).unwrap();
    let textures = root.join("Data/Textures");
    let level = shinemap::slv::build_portals(&entities, Some(&textures), format).unwrap();
    check_portals(name, format, &level);
    let output = compile_with_options(
        &entities,
        Some(&textures),
        Stages::default(),
        BspOptions {
            format,
            legacy_bugs: true,
            ..Default::default()
        },
    )
    .unwrap();
    // Independent +bsp -threads 1, including fan centers and the
    // scratch edge indices left on unlightmapped split faces.
    decoded(&output)
}

// Original standalone +light -threads 1 under Wine, with matching assets.
fn check_light_entries(lit: &BTreeMap<Vec<u8>, Vec<u8>>, expected: [u64; 3]) {
    for (name, hash) in ["SLighting", "SGridPoints", "SVertexes"]
        .into_iter()
        .zip(expected)
    {
        assert_eq!(lump_hash(&lit[name.as_bytes()]), hash, "{name}");
    }
}

#[test]
#[ignore = "requires SHINEMAP_HT_DM2 containing source.map and overlaid Data/Textures"]
fn community_group_and_pivot_order() {
    use shinemap::slv::Format;
    let root = PathBuf::from(env::var_os("SHINEMAP_HT_DM2").unwrap());
    let src = fs::read(root.join("source.map")).unwrap();
    let entities = parse_map(&src).unwrap();
    for (format, expected) in [
        (Format::V50, 0xa0427fc42f2245d5),
        (Format::V51, 0x2cc5997cffbcffd3),
    ] {
        let textures = root.join("Data/Textures");
        let output = compile_with_options(
            &entities,
            Some(&textures),
            Stages {
                vis: Some(shinemap::vis::VisOptions {
                    fast: true,
                    ..Default::default()
                }),
                ..Default::default()
            },
            BspOptions {
                format,
                legacy_bugs: true,
                ..Default::default()
            },
        )
        .unwrap();
        // Moving the groups before registering planes used to produce a
        // different portal order even when the cluster counts agreed.
        let level = shinemap::slv::build_portals(&entities, Some(&textures), format).unwrap();
        let portals = check_portals("ht_dm2", format, &level);
        let standalone = shinemap::slv::update_visibility(&output, &portals, true, false).unwrap();
        assert!(standalone == output, "{format:?} standalone VIS diverged");
        let light = LightOptions {
            x87: true,
            legacy_bugs: true,
            workers: shinemap::Workers::new(4).unwrap(),
            ..Default::default()
        };
        let lit = decoded(&relight_with_options(&output, light, Some(&textures)).unwrap());
        if format == Format::V50 {
            // Includes two odd-row patch samples on surface 3 that require
            // rounding between the vertical and horizontal smoothing passes.
            check_light_entries(
                &lit,
                [0xfa5e8f98e953fd2b, 0xb5bbe1c0695453ba, 0x70724554ea3d2558],
            );
        } else {
            // DayBlue point color, a sun ray without a sky facet, and a
            // model-local vertex on *7.
            check_light_entries(
                &lit,
                [0x9e473dcea0d52147, 0x927b01ce1de918d8, 0xc12da42905c37c28],
            );
            assert_eq!(lit[b"SGridPoints".as_slice()][75750], 2);
            let pixels = &lit[b"SLighting".as_slice()];
            assert_eq!((pixels[204435], pixels[376662]), (255, 101));
            assert_eq!(
                lit[b"SGridPoints".as_slice()][336576..336579],
                [225, 241, 255]
            );
            assert_eq!(lit[b"SLighting".as_slice()][238536..238539], [38, 38, 35]);
            // Surface 1188: rounding the facet hit fraction before
            // testing edges keeps both samples in the shadow.
            assert_eq!(
                lit[b"SLighting".as_slice()][110016..110019],
                [156, 158, 147]
            );
            assert_eq!(
                lit[b"SLighting".as_slice()][110790..110793],
                [138, 139, 130]
            );
            // The second sunlight trace stops at an intervening facet.
            assert_eq!(lit[b"SLighting".as_slice()][899499..899502], [21, 21, 20]);
            assert_eq!(lit[b"SGridPoints".as_slice()][325896..325899], [66, 66, 61]);
            assert_eq!(
                lit[b"SVertexes".as_slice()][862484..862487],
                [152, 159, 158]
            );
        }
        let mut records = decoded(&output);
        let hash = |name: &str| {
            records[name.as_bytes()]
                .iter()
                .fold(0xcbf29ce484222325u64, |h, &b| {
                    (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
                })
        };
        assert_eq!(hash("STexInfo"), expected, "{format:?}");
        if format == Format::V50 {
            assert_eq!(hash("SLeafFaces"), 0x8acfa8deb9066e12);
            assert_eq!(hash("SIndexes"), 0xc75695f9e84004e7);
            assert_eq!(hash("SModels"), 0x54d09987b902d8bc);
            assert_eq!(records[b"SSurfaces".as_slice()].len(), 4227 * 136);
            assert_eq!(hash("SSurfaces"), 0xc5d1cbdf500ebd26);
            assert_eq!(hash("SVertexes"), 0xc7e7d3d5ad71ba5b);
            assert_eq!(hash("SNodes"), 0x1f2ff92bcd9ed817);
            assert_eq!(hash("SLeafs"), 0x575d0a4e31f9bf71);
            assert_eq!(hash("SBrushSides"), 0xaf3b4fa4316aa6f7);
            assert_eq!(hash("SPlanes"), 0x93a892a1d1893bee);
            assert_eq!(hash("SBrushes"), 0x645eaee0a5453e74);
        } else {
            assert_eq!(records[b"SSurfaces".as_slice()].len(), 4219 * 136);
            assert_eq!(hash("SBrushSides"), 0x4b604f1ff658d038);
            assert_eq!(hash("SIndexes"), 0x0cef957c7f2f87bc);
            assert_eq!(hash("SModels"), 0x6b3d74776471dda4);
            assert_eq!(hash("SPlanes"), 0x01cfd7274e7b3b9e);
            assert_eq!(hash("SBrushes"), 0x81da8891bcc8d5d9);
        }
        // The fresh Wine references were compiled with +bsp alone.
        records.remove(b"SVisibility".as_slice()).unwrap();
        let expected_bsp = match format {
            Format::V50 => 0x96b00114d1db4d76,
            Format::V51 => 0x970eada8c6676dda,
        };
        assert_eq!(decoded_hash(records), expected_bsp, "{format:?}");
        let update = shinemap::slv::update_objects_with_options(
            &output,
            &entities,
            Some(&textures),
            BspOptions::default(),
        )
        .unwrap();
        assert_eq!(update.bytes, output);
    }
}

#[test]
#[cfg(not(debug_assertions))]
#[ignore = "requires SHINEMAP_RUSCUS58_MAP and SHINEMAP_RUSCUS58_TEXTURES with overlaid assets"]
fn v50_ruscus58_combined_light() {
    ruscus58_light(shinemap::slv::Format::V50, 254, 0x43b7738ff890fcb4);
}

#[test]
#[cfg(not(debug_assertions))]
#[ignore = "requires SHINEMAP_RUSCUS58_MAP and SHINEMAP_RUSCUS58_TEXTURES with overlaid assets"]
fn v51_ruscus58_combined_light() {
    ruscus58_light(shinemap::slv::Format::V51, 255, 0xceeb05b0c0010d59);
}

#[test]
#[cfg(not(debug_assertions))]
#[ignore = "requires SHINEMAP_RUSCUS58_MAP and SHINEMAP_RUSCUS58_TEXTURES; exact VIS and volume LIGHT"]
fn ruscus58_standalone_volume() {
    // The last run deliberately changes LMResolution *after* BSP.
    check_ruscus58_volume(
        None,
        0xeaf33987a02d1a39,
        &[
            (None, 0, 0x342fe79145f0e302, 0x258c9d70769b5c86),
            (None, 1, 0x9f14e55cc4d3c105, 0x68ff11860f3e819b),
            (None, 2, 0x55d6ced0f174e6c7, 0xe66c7d6213aaa96d),
            (Some(64), 1, 0xb11b1781c75cbd43, 0x432c34891b7e9f7d),
        ],
    );
}

#[test]
#[cfg(not(debug_assertions))]
#[ignore = "requires SHINEMAP_RUSCUS58_MAP and SHINEMAP_RUSCUS58_TEXTURES; exact VIS and volume LIGHT"]
fn ruscus58_coarse_volume() {
    check_ruscus58_volume(
        Some(64),
        0x39b8e237a0decd01,
        &[
            (Some(64), 0, 0x72e865bdd6ea7311, 0xf67b15ec84a31dc1),
            (Some(64), 1, 0xb80b6b8e8739b906, 0x75dffaf8b124b75c),
        ],
    );
}

#[cfg(not(debug_assertions))]
fn check_ruscus58_volume(
    bsp_resolution: Option<u32>,
    vertices: u64,
    cases: &[(Option<u32>, i32, u64, u64)],
) {
    use shinemap::{light::VolumeOptions, slv::Format, vis::VisOptions};
    let src = fs::read(env::var_os("SHINEMAP_RUSCUS58_MAP").unwrap()).unwrap();
    let textures = PathBuf::from(env::var_os("SHINEMAP_RUSCUS58_TEXTURES").unwrap());
    let workers = shinemap::Workers::new(4).unwrap();
    let base = compile_with_options(
        &parse_map(&src).unwrap(),
        Some(&textures),
        Stages {
            vis: Some(VisOptions {
                workers,
                ..Default::default()
            }),
            light: None,
        },
        BspOptions {
            format: Format::V51,
            legacy_bugs: true,
            lm_resolution: bsp_resolution,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        lump_hash(&decoded(&base)[b"SVisibility".as_slice()]),
        0xe64affafee33be5e
    );
    // Original v51 standalone +light -vol -radiosity N -threads 1.
    for &(lm_resolution, radiosity, lighting, archive) in cases {
        let options = LightOptions {
            volume: Some(VolumeOptions {
                radiosity,
                ..Default::default()
            }),
            lm_resolution,
            x87: true,
            legacy_bugs: true,
            workers,
            ..Default::default()
        };
        let lit = decoded(&relight_with_options(&base, options, Some(&textures)).unwrap());
        check_light_entries(&lit, [lighting, 0x0b11740ba778ea39, vertices]);
        assert_eq!(decoded_hash(lit), archive);
    }
}

#[cfg(not(debug_assertions))]
fn ruscus58_light(format: shinemap::slv::Format, red: u8, hash: u64) {
    let src = fs::read(env::var_os("SHINEMAP_RUSCUS58_MAP").unwrap()).unwrap();
    let textures = PathBuf::from(env::var_os("SHINEMAP_RUSCUS58_TEXTURES").unwrap());
    let output = compile_with_options(
        &parse_map(&src).unwrap(),
        Some(&textures),
        Stages {
            vis: None,
            light: Some(LightOptions {
                legacy_bugs: true,
                x87: true,
                workers: shinemap::Workers::new(8).unwrap(),
                ..Default::default()
            }),
        },
        BspOptions {
            format,
            legacy_bugs: true,
            ..Default::default()
        },
    )
    .unwrap();
    let entries = decoded(&output);
    // Original BSP + single-worker Wine LIGHT. The normalized direction's
    // Z precision changes ambient red at (832, -3776, 384).
    assert_eq!(entries[b"SGridPoints".as_slice()][107596 * 8], red);
    assert_eq!(decoded_hash(entries), hash);
}

#[test]
#[ignore = "requires SHINEMAP_RUSCUS58_MAP pointing to the community source"]
fn v50_ruscus58_planes_and_visibility() {
    let src = fs::read(env::var_os("SHINEMAP_RUSCUS58_MAP").unwrap()).unwrap();
    let entities = parse_map(&src).unwrap();
    // Exact VIS is expensive in debug builds.
    let stages = Stages {
        vis: (!cfg!(debug_assertions)).then(|| shinemap::vis::VisOptions {
            workers: shinemap::Workers::new(4).unwrap(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let output = compile_with_options(&entities, None, stages, BspOptions::default()).unwrap();
    let file = ResourceArchive::parse(&output).unwrap();
    let planes = file.read(b"SPlanes", 65536 * 20).unwrap().unwrap();
    // Both the distributed level and an independent original v50 +bsp run.
    assert_eq!(planes.len(), 3864 * 20);
    let hash = |data: &[u8]| {
        data.iter().fold(0xcbf29ce484222325u64, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        })
    };
    assert_eq!(hash(&planes), 0xf2074a7fb9e3da7b);
    let faces = file.read(b"SLeafFaces", 1 << 20).unwrap().unwrap();
    assert_eq!(hash(&faces), 0xa67d6de44474861f);
    if let Some(dir) = env::var_os("SHINEMAP_RUSCUS58_TEXTURES") {
        use shinemap::slv::Format;
        for (format, expected) in [
            (Format::V50, 0x7b3b25dacef0d201),
            (Format::V51, 0x9ac2022136698752),
        ] {
            let textures = std::path::Path::new(&dir);
            let level = shinemap::slv::build_portals(&entities, Some(textures), format).unwrap();
            check_portals("ruscus58", format, &level);
            let bsp = compile_with_options(
                &entities,
                Some(textures),
                Stages::default(),
                BspOptions {
                    format,
                    legacy_bugs: true,
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(decoded_hash(decoded(&bsp)), expected, "{format:?}");
            if format == Format::V51 {
                continue;
            }
            let bsp = ResourceArchive::parse(&bsp).unwrap();
            // Original v50 BSP, before LIGHT updates the five sky records.
            for (name, expected) in [
                ("STexInfo", 0x4cd8c4667a82180a),
                ("SIndexes", 0x57ec3c5241dde01b),
                ("SBrushSides", 0xae3ce8f72916f056),
                ("SSurfaces", 0x4d33fa50631ae596),
                ("SVertexes", 0xd9a73fb96f5ff253),
                ("SNodes", 0x5f14bbd7ca642773),
            ] {
                let data = bsp.read(name.as_bytes(), 1 << 20).unwrap().unwrap();
                assert_eq!(hash(&data), expected, "{name}");
            }
        }
    }
    if stages.vis.is_some() {
        let vis = file.read(b"SVisibility", 1 << 22).unwrap().unwrap();
        assert_eq!(hash(&vis), 0x01b6e64fe15a9218);
    }
}

#[test]
fn v50_corridor_portal_order() {
    // Original bendhall, zigzag, gauntlet and longhall .spt files.
    // The longer two exercise portal transfers across BSP block splits.
    for (count, expected) in [
        (1, 0x80e4e4c95f7a3599),
        (3, 0x3ed1e0fec4916cbd),
        (7, 0x76439284f13ff823),
        (31, 0x74443bd4f985272c),
    ] {
        let src = corridor(count);
        let entities = parse_map(src.as_bytes()).unwrap();
        let level = shinemap::bsp::visible::RebuiltWorld::build(&entities).unwrap();
        let text = level.portal_file().unwrap().replace('\n', "\r\n");
        let hash = text.bytes().fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
        assert_eq!(hash, expected, "partitions={count}");
    }
}

#[test]
fn v51_merged_corridor_visibility() {
    use shinemap::vis::{VisOptions, compile_with_options};
    // FNV-1a of decoded SVisibility from standalone +vis -merge -threads 1.
    for (count, exact, fast_hash) in [
        (1, 0xbf0b1acf92f15717, 0xbf0b1acf92f15717),
        (3, 0x40e7346679a5adce, 0x40e7346679a5adce),
        (7, 0x661b434050a672f9, 0x249653a677ac9be1),
        (31, 0x4ca3e1aa689da035, 0xee43a61979eb5d6c),
    ] {
        let src = corridor(count);
        let entities = parse_map(src.as_bytes()).unwrap();
        let level = shinemap::bsp::visible::RebuiltWorld::build_v51(&entities).unwrap();
        let text = level.sprt_file().unwrap();
        for (fast, expected) in [(false, exact), (true, fast_hash)] {
            let options = VisOptions {
                fast,
                merge: true,
                ..Default::default()
            };
            let data = compile_with_options(&text, level.clusters, options).unwrap();
            let hash = data.iter().fold(0xcbf29ce484222325u64, |h, &b| {
                (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
            });
            assert_eq!(hash, expected, "partitions={count} fast={fast}");
        }
    }
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore = "requires SHINEMAP_HT_DM1_MAP and the SHINEMAP_HT_DM2 asset overlay"]
fn ht_dm1_partial_texture_install() {
    use shinemap::{slv::Format, vis::VisOptions};
    let src = fs::read(env::var_os("SHINEMAP_HT_DM1_MAP").unwrap()).unwrap();
    let entities = parse_map(&src).unwrap();
    let textures = PathBuf::from(env::var_os("SHINEMAP_HT_DM2").unwrap()).join("Data/Textures");
    // Serial Wine +bsp +vis -fast +light. Reference hashes zero only
    // the unused lightmap UVs on seven fenixFog vertices (surfaces
    // 3484/3485, page -1). Rust must emit those zeros itself.
    for (format, expected) in [
        (Format::V50, 0x335daf2bb7ca10f8),
        (Format::V51, 0x8f7203bfc518e052),
    ] {
        let output = compile_with_options(
            &entities,
            Some(&textures),
            Stages {
                vis: Some(VisOptions {
                    fast: true,
                    ..Default::default()
                }),
                light: Some(LightOptions {
                    x87: true,
                    ..Default::default()
                }),
            },
            BspOptions {
                format,
                legacy_bugs: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(decoded_hash(decoded(&output)), expected, "{format:?}");
        let updated = shinemap::slv::update_objects_with_options(
            &output,
            &entities,
            Some(&textures),
            BspOptions {
                format,
                legacy_bugs: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(updated.bytes == output);
    }
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore = "requires SHINEMAP_HT_DM1_MAP; expensive exact VIS"]
fn ht_dm1_original_standalone_visibility() {
    use shinemap::{
        slv::Format,
        vis::{VisOptions, compile_with_options},
    };
    let source = fs::read(env::var_os("SHINEMAP_HT_DM1_MAP").unwrap()).unwrap();
    let entities = parse_map(&source).unwrap();
    // Original standalone +vis -threads 1 using Rust BSPs and sidecars.
    // No STX dimensions: the source-only release lacks fenix.stx.
    for (format, expected) in [
        (Format::V50, 0x4a17486a0902038e),
        (Format::V51, 0x5d38b87bae2c5983),
    ] {
        let level = shinemap::slv::build_portals(&entities, None, format).unwrap();
        let text = match format {
            Format::V50 => level.portal_file(),
            Format::V51 => level.sprt_file(),
        }
        .unwrap();
        let options = VisOptions {
            workers: shinemap::Workers::new(4).unwrap(),
            ..Default::default()
        };
        let vis = compile_with_options(&text, 879, options).unwrap();
        assert_eq!(lump_hash(&vis), expected, "{format:?}");
    }
}

#[cfg(not(debug_assertions))]
fn check_community_vis_modes(
    source: PathBuf,
    clusters: usize,
    portal_hash: u64,
    modes: &[(&str, u64)],
) {
    use shinemap::vis::{VisOptions, compile_with_options};
    let bytes = fs::read(&source).unwrap();
    let entities = parse_map(&bytes).unwrap();
    let world = shinemap::slv::build_portals(&entities, None, shinemap::slv::Format::V51).unwrap();
    let text = world.sprt_file().unwrap();
    // Older exports can have the same cluster count but different boundary
    // faces. Validate the entire SPRT1 before spending time in exact flow.
    assert_eq!(
        lump_hash(text.as_bytes()),
        portal_hash,
        "{}",
        source.display()
    );
    for &(flags, expected) in modes {
        let mut options = VisOptions {
            workers: shinemap::Workers::new(4).unwrap(),
            ..Default::default()
        };
        for flag in flags.split_whitespace() {
            match flag {
                "-merge" => options.merge = true,
                "-nopassage" => options.no_passage = true,
                "-nosort" => options.no_sort = true,
                _ => panic!("unknown reference flag {flag}"),
            }
        }
        let data = compile_with_options(&text, clusters, options).unwrap();
        assert_eq!(lump_hash(&data), expected, "{} {flags}", source.display());
    }
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore = "requires SHINEMAP_HT_DM1_MAP; expensive v51 exact VIS"]
fn ht_dm1_v51_vis_modes() {
    // Original standalone v51 +vis -threads 1, same BSP and SPRT1.
    check_community_vis_modes(
        env::var_os("SHINEMAP_HT_DM1_MAP").unwrap().into(),
        879,
        0x0144fe99800f6df5,
        &[
            ("-merge", 0x2822072154e529f7),
            ("-nopassage", 0x159971c77ed148f8),
            ("-nosort", 0x9e40bb958f5450fe),
            ("-merge -nopassage", 0x3411ec740b6bb38e),
            ("-merge -nosort", 0xef7e385b281dbdc0),
            ("-nopassage -nosort", 0x24483618aa94a9c7),
            ("-merge -nopassage -nosort", 0x349ec78c920cc25c),
        ],
    );
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore = "requires SHINEMAP_HT_DM2/source.map; expensive v51 exact VIS"]
fn ht_dm2_v51_vis_modes() {
    check_community_vis_modes(
        PathBuf::from(env::var_os("SHINEMAP_HT_DM2").unwrap()).join("source.map"),
        827,
        0x1f55ddbbd0149d0a,
        &[
            ("-nosort", 0x013121d241559e3d),
            ("-merge -nosort", 0xbfd277af1b7e19c5),
            ("-nopassage -nosort", 0x2f887062d03a43d9),
        ],
    );
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore = "requires SHINEMAP_RUSCUS58_MAP; expensive v51 exact VIS"]
fn ruscus58_v51_vis_modes() {
    // The older community sidecar below has 783 clusters. This reference
    // uses the current source rebuild, with a different portal graph.
    check_community_vis_modes(
        env::var_os("SHINEMAP_RUSCUS58_MAP").unwrap().into(),
        782,
        0x4fc9cd2702020c7a,
        &[
            ("", 0xe64affafee33be5e),
            ("-merge", 0xb8101ead2b1dbec7),
            ("-nopassage", 0xad4b72b23873aaec),
            ("-nosort", 0x0a0820d753836470),
            ("-merge -nopassage", 0x2b3a69efed38977b),
            ("-nopassage -nosort", 0xe9baaaf98f2fae2a),
            ("-merge -nosort", 0xf4043b6e84f49ca3),
            ("-merge -nopassage -nosort", 0x187966eb991ae52a),
        ],
    );
}

#[test]
#[ignore = "requires SHINEMAP_COMMUNITY_SPRT_DIR; expensive exact VIS"]
fn v51_community_visibility() {
    use shinemap::vis::{VisOptions, compile_with_options};
    let dir = std::path::PathBuf::from(std::env::var_os("SHINEMAP_COMMUNITY_SPRT_DIR").unwrap());
    // FNV-1a of decoded original v51 +vis -threads 1.
    for (name, clusters, plain, merged, direct) in [
        (
            "maxroom",
            14,
            0x0b1e591c806b7d3b,
            0x0b1e591c806b7d3b,
            0x0b1e591c806b7d3b,
        ),
        (
            "ht_dm2",
            827,
            0x16428845c104f5c7,
            0x6eb9a8481fc72542,
            0xe733f0dc4c6bcba0,
        ),
        (
            "ruscus58",
            783,
            0xd8d64f3554d40f6b,
            0x0ff96c95c5100356,
            0xcdb04b89316f7e61,
        ),
    ] {
        let text = std::fs::read_to_string(dir.join(format!("{name}.spt"))).unwrap();
        // Earlier winding precision and group registration order produced
        // different sidecars. Select Wine results by input bytes.
        let input_hash = text
            .bytes()
            .filter(|&b| b != b'\r')
            .fold(0xcbf29ce484222325u64, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
            });
        let (plain, merged, direct) = match (name, input_hash) {
            ("ruscus58", 0x909ea0777593ee8a) => {
                (0x47fabd3f383737ab, 0x13810094aab59e26, 0x6db433195730a91c)
            }
            // Fresh Wine runs with all four exterior boundary faces
            // restored give the same three rows of hashes as before.
            ("ht_dm2", 0x8fa5ba6914a2b5dd | 0x1f55ddbbd0149d0a) => {
                (0x5897337ae15bccd0, 0xa8f795a1ae80774b, 0xa3bd20f16854f401)
            }
            _ => (plain, merged, direct),
        };
        for (merge, no_passage, expected) in [
            (false, false, plain),
            (true, false, merged),
            (true, true, direct),
        ] {
            let options = VisOptions {
                merge,
                no_passage,
                workers: shinemap::Workers::new(4).unwrap(),
                ..Default::default()
            };
            let data = compile_with_options(&text, clusters, options).unwrap();
            let hash = data.iter().fold(0xcbf29ce484222325u64, |h, &b| {
                (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
            });
            assert_eq!(
                hash, expected,
                "{name} merge={merge} no_passage={no_passage}"
            );
        }
    }
}

// A separate sealed world with alternating floor-to-ceiling partitions.
// The longer variants cross the compiler's 1024-unit block boundaries.
#[test]
fn resume_exact_vis_after_partial_row() {
    use std::process::Command;
    let dir = env::temp_dir().join(format!("shinemap-resume-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("test.map"), corridor(6)).unwrap();
    for version in ["50", "51"] {
        let cache = dir.join(format!("{version}.vis"));
        let run = |out: &str, extra: &[&str]| {
            Command::new(env!("CARGO_BIN_EXE_ShineMap"))
                .current_dir(&dir)
                .args(["--format", version, "--output", out, "+bsp", "+vis"])
                .args(extra)
                .arg("test.map")
                .output()
                .unwrap()
        };
        let name = cache.file_name().unwrap().to_str().unwrap();
        let args = ["--vis-checkpoint", name, "-threads", "3"];
        assert!(run("reference.slv", &["-threads", "1"]).status.success());
        assert!(run("first.slv", &args).status.success());
        let data = fs::read(&cache).unwrap();
        fs::write(&cache, &data[..data.len() - 3]).unwrap();
        let resumed = run("resumed.slv", &["--vis-checkpoint", name, "-threads", "1"]);
        assert!(resumed.status.success(), "{:?}", resumed.stderr);
        assert!(String::from_utf8_lossy(&resumed.stderr).contains("reused"));
        assert_eq!(fs::read(&cache).unwrap(), data);
        assert!(run("cached.slv", &args).status.success());
        let expected = fs::read(dir.join("reference.slv")).unwrap();
        for out in ["reference.slv", "first.slv", "resumed.slv", "cached.slv"] {
            let path = dir.join(out);
            assert!(fs::read(&path).unwrap() == expected);
            fs::remove_file(path).unwrap();
        }
        for flag in ["-fast", "-nosort"] {
            assert!(
                !run("bad.slv", &["--vis-checkpoint", name, flag])
                    .status
                    .success()
            );
        }
        let mut damaged = data;
        *damaged.last_mut().unwrap() ^= 1;
        fs::write(&cache, &damaged).unwrap();
        assert!(!run("bad.slv", &args).status.success());
        assert!(!dir.join("bad.slv").exists());
        assert_eq!(fs::read(&cache).unwrap(), damaged);
    }
    fs::remove_dir_all(dir).unwrap();
}

fn corridor(count: i32) -> String {
    corridor_with_gates(count, false)
}

fn corridor_with_gates(count: i32, gates: bool) -> String {
    let w = 192 * (count + 1) + 32;
    let mut boxes = vec![
        [0, 16, 0, 544, 0, 160],
        [w - 16, w, 0, 544, 0, 160],
        [16, w - 16, 0, 16, 0, 160],
        [16, w - 16, 528, 544, 0, 160],
        [16, w - 16, 16, 528, 0, 16],
        [16, w - 16, 16, 528, 144, 160],
    ];
    for i in 0..count {
        let x = 192 * (i + 1);
        let y = 16 + 144 * (i % 2);
        boxes.push([x, x + 32, y, y + 368, 16, 144]);
        if gates && i % 3 == 0 {
            let lo = if y == 160 { 16 } else { 384 };
            let z = 48 + 8 * (i % 5);
            boxes.push([x, x + 32, lo, lo + 144, z, z + 32]);
        } else if gates && i % 3 == 1 {
            boxes.push([x + 72, x + 104, 176, 352, 16, 96]);
        }
    }
    let mut src = String::from("{\n\"classname\" \"worldspawn\"\n");
    for bounds in boxes {
        src += "{\n";
        for (i, d) in bounds.into_iter().enumerate() {
            let axis = i / 2;
            for k in [3, (axis + 1 + i % 2) % 3, (axis + 2 - i % 2) % 3] {
                let mut v = [0; 3];
                v[axis] = d;
                if k < 3 {
                    v[k] = 1;
                }
                let [x, y, z] = v;
                src += &format!("( {x} {y} {z} ) ");
            }
            src += "a_city_1/Vil1 0 0 0 1 1\n";
        }
        src += "}\n";
    }
    src += "}\n{\n\"classname\" \"info_player_start\"\n\"origin\" \"80 80 80\"\n}\n";
    src
}

#[test]
fn v51_gated_corridor_vis_switches_and_ini() {
    use std::process::Command;
    let dir = env::temp_dir().join(format!("shinemap-gates-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let src = corridor_with_gates(10, true);
    let entities = parse_map(src.as_bytes()).unwrap();
    let world = shinemap::bsp::visible::RebuiltWorld::build_v51(&entities).unwrap();
    let text = world.sprt_file().unwrap().replace('\n', "\r\n");
    assert_eq!(world.clusters, 39);
    assert_eq!(lump_hash(text.as_bytes()), 0x2e1bd3b38cf9cbb0);
    fs::write(dir.join("gates.spt"), text).unwrap();
    let base = compile_with_options(
        &entities,
        None,
        Stages::default(),
        BspOptions {
            format: shinemap::slv::Format::V51,
            ..Default::default()
        },
    )
    .unwrap();
    fs::write(dir.join("base.slv"), base).unwrap();
    // Standalone Wine v51 +vis -threads 1. Each hash covers both the
    // PVS and PHS rows, including their offsets and zero runs.
    let passage = 0x6af979e82240731a;
    let direct = 0xb53a34395905e70f;
    let merged_direct = 0xa313954947e265a0;
    let unsorted = 0xb2914295f6dcb8bc;
    for (flags, ini, expected) in [
        ("-merge", "", passage),
        ("-nopassage", "", direct),
        ("-merge -nopassage", "", merged_direct),
        ("-merge -nopassage -nosort", "", unsorted),
        ("-nopassage -nosort", "", 0xad23b0d6420e815d),
        ("-merge -nosort", "", passage),
        ("", "Merge=on\nNoPassage=yes\nNoSort=true", unsorted),
        ("-merge", "Merge=0\nNoPassage=1", merged_direct),
        ("-nopassage", "Merge=1\nNoPassage=0", merged_direct),
        ("", "Merge=0\nMerge=1\nNoPassage=1", direct),
        ("", "Merge=1\n[VIS]\nNoPassage=1", passage),
        ("-nosort", "Merge=1\nNoPassage=1\nNoSort=0", unsorted),
    ] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_ShineMap"));
        cmd.current_dir(&dir).arg("--legacy-bugs");
        if !ini.is_empty() {
            fs::write(
                dir.join("vis.ini"),
                format!("[VIS]\n{ini}\n").replace('\n', "\r\n"),
            )
            .unwrap();
            cmd.args(["--ini", "vis.ini"]);
        }
        let result = cmd
            .args(["--from", "base.slv", "--output", "out.slv", "+vis"])
            .args(flags.split_whitespace())
            .args(["-threads", "1", "gates.spt"])
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let out = dir.join("out.slv");
        let lumps = decoded(&fs::read(&out).unwrap());
        assert_eq!(
            lump_hash(&lumps[b"SVisibility".as_slice()]),
            expected,
            "{flags} {ini}"
        );
        fs::remove_file(out).unwrap();
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "requires installed a_city_1.stx"]
fn original_sky_settings() {
    use std::io::Write;
    let dir = env::temp_dir().join(format!("shinemap-sky-parity-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let textures = dir.join("Textures");
    let effects = dir.join("Effectors");
    fs::create_dir(&textures).unwrap();
    fs::create_dir(&effects).unwrap();
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let city = fs::read_dir(data.join("Textures"))
        .unwrap()
        .flatten()
        .find(|e| e.file_name().eq_ignore_ascii_case("a_city_1.stx"))
        .unwrap();
    fs::copy(city.path(), textures.join("a_city_1.stx")).unwrap();
    let src = inputs("room").0.replace("a_city_1/SR1", "TestDay");
    let entities = parse_map(src.as_bytes()).unwrap();
    let light = LightOptions {
        legacy_bugs: true,
        ..Default::default()
    };
    for (name, settings, hash) in [
        ("sunup", "SunParms (1 3 5 100 0 90)", 0xd0a99dd7db7e3327),
        (
            "sundiff",
            "SurfLight = 80\n SurfColor = '0 1 0'",
            0xa2c9c1cadd010daf,
        ),
        (
            "sundown",
            "NoSkyLight\n SunParms (1 3 5 100 0 90)",
            0x7c34bb222ac4ddf7,
        ),
        (
            "sungreen",
            "SurfLight = 80\n SurfColor (0 1 0)",
            0xa87ab1dbdad87804,
        ),
    ] {
        let script = format!(
            ".StartScript\n.Effector 'TestDay'\n(\n ShineMap\n (\n MapTexture = a_city_1/SR1\n {settings}\n )\n Params\n (\n SkyBox = T99/SKY02\n )\n)\n.EndScript\n"
        );
        fs::write(effects.join("sky.ses"), &script).unwrap();
        if let Some(root) = env::var_os("SHINEMAP_FIXTURE_DIR") {
            let root = PathBuf::from(root);
            fs::File::create_new(root.join(format!("{name}.map")))
                .unwrap()
                .write_all(src.as_bytes())
                .unwrap();
            fs::File::create_new(root.join(format!("{name}.ses")))
                .unwrap()
                .write_all(script.as_bytes())
                .unwrap();
        }
        let mut bytes = compile_with_options(
            &entities,
            Some(&textures),
            Stages {
                vis: None,
                light: Some(light),
            },
            BspOptions {
                legacy_bugs: true,
                ..Default::default()
            },
        )
        .unwrap();
        compare(name, &bytes, hash);
        compare(
            name,
            &relight_with_options(&bytes, light, Some(&textures)).unwrap(),
            hash,
        );
        if let Some(root) = env::var_os("SHINEMAP_REFERENCE_DIR") {
            let original = fs::read(PathBuf::from(root).join(format!("{name}.slv"))).unwrap();
            shinemap::slv::restore_padding(&mut bytes, &original).unwrap();
            assert!(bytes == original, "{name} archive differs");
        }
    }
    let mut script = String::from(".StartScript\n");
    for (name, no, sky) in [
        ("Day", "", "SkyBox = T99/SKY02"),
        ("Night", "NoSkyLight", "SkyBox = T99/SKY02"),
        ("Off", "NoSkyLight", ""),
    ] {
        script += &format!(
            ".Effector '{name}'\n(\n ShineMap\n (\n MapTexture = a_city_1/SR1\n {no}\n )\n Params\n (\n {sky}\n )\n)\n"
        );
    }
    fs::write(effects.join("sky.ses"), script + ".EndScript\n").unwrap();
    for (wall, floor, ceiling, hashes) in [
        (
            "Night",
            "Day",
            "Night",
            [0x10d52dc89d3ced9d, 0xb0560c45b541ce40],
        ),
        (
            "Day",
            "Night",
            "Day",
            [0x9938490938f3af65, 0xcdcd27d198e64360],
        ),
        (
            "Night",
            "Day",
            "a_city_1/SR1",
            [0x9f377a684bc1fbdb, 0xd2724af0d7e4655a],
        ),
        (
            "Off",
            "Day",
            "Off",
            [0xb916b620247d20e6, 0x600b952cc50c99cc],
        ),
        (
            "Day",
            "a_city_1/POL1a",
            "Night",
            [0x0e8d36bb56bfa771, 0x7ee444f3b5d5d646],
        ),
    ] {
        let src = inputs("room").0.replacen("a_city_1/Vil1", wall, 6)
            .replace("a_city_1/POL1a", floor).replace("a_city_1/SR1", ceiling)
            .replace("\"worldspawn\"", "\"worldspawn\"\n\"skycolor\" \"30 40 0\"\n\"sunorg\" \"0 0 1\"\n\"suncolor\" \"100 50 0\"");
        let entities = parse_map(src.as_bytes()).unwrap();
        let opts = LightOptions { x87: true, ..light };
        for (format, hash) in [shinemap::slv::Format::V50, shinemap::slv::Format::V51]
            .into_iter()
            .zip(hashes)
        {
            let bytes = compile_with_options(
                &entities,
                Some(&textures),
                Stages {
                    light: Some(opts),
                    vis: None,
                },
                BspOptions {
                    format,
                    legacy_bugs: true,
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(
                decoded_hash(decoded(&bytes)),
                hash,
                "{format:?} {wall} {floor} {ceiling}"
            );
            let relit = relight_with_options(&bytes, opts, Some(&textures)).unwrap();
            assert_eq!(
                decoded_hash(decoded(&relit)),
                hash,
                "relit {format:?} {wall} {floor} {ceiling}"
            );
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

// Each side leans by (dx,dy) over 64 units of height. The cap has
// independent slopes, so clipping determines the upper ring.
fn prism([dx, dy, u, v]: [i32; 4], offset: [f32; 3]) -> String {
    use std::fmt::Write;
    let ring = [
        (48, 64),
        (65, 45),
        (100, 46),
        (120, 63),
        (121, 92),
        (99, 117),
        (65, 118),
        (49, 101),
    ];
    let mut text = String::from("{\n");
    let mut side = |points: [[i32; 3]; 3]| {
        for [x, y, z] in points {
            write!(
                text,
                "( {} {} {} ) ",
                x as f32 + offset[0],
                y as f32 + offset[1],
                z as f32 + offset[2]
            )
            .unwrap();
        }
        text.push_str("a_city_1/Vil1 0 0 0 1 1\n");
    };
    for (i, (x, y)) in ring.into_iter().enumerate() {
        let (a, b) = ring[(i + 1) % ring.len()];
        side([[x, y, 32], [x + dx, y + dy, 96], [a, b, 32]]);
    }
    side([[80, 80, 32], [112, 80, 32], [80, 112, 32]]);
    side([[80, 80, 96], [80, 112, 96 + v], [112, 80, 96 + u]]);
    text + "}\n"
}

#[test]
fn v51_oblique_merged_and_direct_visibility() {
    use shinemap::vis::{VisOptions, compile_with_options};
    let brushes = prism([7, -5, 7, -5], [0.; 3]) + &prism([-9, 2, 6, 3], [12., 9., 23.]);
    let src = inputs("room")
        .0
        .replace("80 80 80", "32 80 80")
        .replace("\n}\n}\n{", &format!("\n}}\n{brushes}}}\n{{"));
    let entities = parse_map(src.as_bytes()).unwrap();
    let world = shinemap::bsp::visible::RebuiltWorld::build_v51(&entities).unwrap();
    let text = world.sprt_file().unwrap().replace('\n', "\r\n");
    assert_eq!(lump_hash(text.as_bytes()), 0x0351ddf5d31caee1);
    // Wine v51 +vis -threads 1: one leaf and four portals merge.
    // Switching the merged graph to direct flow changes three PVS bits.
    for (merge, no_passage, no_sort, expected) in [
        (true, false, false, 0xcd2ee7722f4376c7),
        (false, true, false, 0xf818e5d464efe93b),
        (true, true, false, 0x0b2ba862acc40b57),
        (true, true, true, 0x0b2ba862acc40b57),
    ] {
        for n in [1, 4] {
            let options = VisOptions {
                merge,
                no_passage,
                no_sort,
                workers: shinemap::Workers::new(n).unwrap(),
                ..Default::default()
            };
            let data = compile_with_options(&text, 26, options).unwrap();
            assert_eq!(lump_hash(&data), expected, "{options:?}");
        }
    }
}

#[test]
#[ignore = "requires installed a_city_1.stx for vertex UVs"]
fn oblique_octagons_match_wine_bsp_portals_and_exact_vis() {
    use shinemap::slv::{Format, build_portals};
    let textures =
        PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap()).join("Textures");
    // Single-worker Wine +bsp +vis. Each pair is the CRLF portal file
    // and all decoded SLV entries, in v50 then v51 order.
    for (lean, overlap, expected) in [
        (
            [7, -5, 7, -5],
            false,
            [
                (0xc5900b9abfca7b27, 0xafb775b698e567d5),
                (0xd406f87df0276747, 0x67d25354f1edf1f8),
            ],
        ),
        (
            [3, 9, -11, 6],
            false,
            [
                (0x58fa346cb0e0aab0, 0xb726128f3a3a5513),
                (0xae5264c1e00d489f, 0xc35c57587e605c21),
            ],
        ),
        (
            [7, -5, 7, -5],
            true,
            [
                (0xca5497e37c808de2, 0xea1ebf14ae947b73),
                (0xee20803a1e005c6f, 0xb73839a9e7a113dc),
            ],
        ),
        (
            [3, 9, -11, 6],
            true,
            [
                (0x1c8e0f6da7923717, 0x0d9e3922be73c807),
                (0xe9d282cda17a444b, 0x09359d1f48f2087c),
            ],
        ),
    ] {
        let mut brushes = prism(lean, [0.; 3]);
        if overlap {
            brushes += &prism([-9, 2, 6, 3], [12.125, 9.25, 23.75]);
        }
        let src = inputs("room")
            .0
            .replace(
                "80 80 80",
                if overlap { "992 -1020 80" } else { "32 80 80" },
            )
            .replace("\n}\n}\n{", &format!("\n}}\n{brushes}}}\n{{"));
        let mut entities = parse_map(src.as_bytes()).unwrap();
        if overlap {
            // Cross two 1024-unit BSP cuts, one at a negative coordinate.
            for face in entities[0].brushes.iter_mut().flatten() {
                for p in &mut face.points {
                    p[0] += 960.;
                    p[1] -= 1100.;
                }
            }
        }
        for (format, (portal_hash, archive_hash)) in
            [Format::V50, Format::V51].into_iter().zip(expected)
        {
            let world = build_portals(&entities, None, format).unwrap();
            let text = match format {
                Format::V50 => world.portal_file(),
                Format::V51 => world.sprt_file(),
            }
            .unwrap()
            .replace('\n', "\r\n");
            assert_eq!(
                lump_hash(text.as_bytes()),
                portal_hash,
                "{lean:?} {overlap} {format:?}"
            );
            let output = compile_with_options(
                &entities,
                Some(&textures),
                Stages {
                    vis: Some(Default::default()),
                    light: None,
                },
                BspOptions {
                    format,
                    legacy_bugs: true,
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(
                decoded_hash(decoded(&output)),
                archive_hash,
                "{lean:?} {overlap} {format:?}"
            );
        }
    }
}

fn inputs(name: &str) -> (String, Stages, BspOptions) {
    let mut src = include_str!("fixtures/room.map")
        .replace("stone", "a_city_1/Vil1")
        .replace(")(", ") (")
        .replace('(', "( ")
        .replace(')', " )");
    let mut stages = Stages::default();
    let bsp = BspOptions {
        legacy_bugs: matches!(
            name,
            "mistx"
                | "fogx"
                | "arcpivot"
                | "patchpivot"
                | "adome"
                | "invball"
                | "curveb"
                | "curvebendb"
                | "curveone"
                | "curvefour"
                | "openhole"
                | "fulldetail"
        ),
        no_fog: name == "skipfog",
        no_water: matches!(name, "dropwater" | "droplava" | "dropslime"),
        no_detail: matches!(
            name,
            "dropdetail" | "dropfirst" | "dropdoor" | "dropclip" | "droptrans" | "bothdetail"
        ),
        full_detail: matches!(
            name,
            "fullsolid" | "fullclip" | "bothdetail" | "fullvis" | "fulldetail"
        ),
        ignore_leak: name == "ignorehole",
        no_tjunctions: matches!(name, "skipjoin" | "skippatch"),
        ..Default::default()
    };
    let fixture = name;
    let name = match fixture {
        "openhole" => "ignorehole",
        "fulldetail" => "keepdetail",
        "tessdiag" => "diagdoor",
        "tesspivot" => "pivot",
        "tess64" | "tess128" => "room",
        "tesslit" => "lit",
        "tessdoor" => "door",
        "tessfog" => "fogbox",
        _ => name,
    };
    match name {
        "room" => (),
        "editor" | "mixededitor" | "emptygroup" | "group" | "discard" => {
            let meta = "{\n\"classname\" \"group_info\"\n\"name\" \"test\"\n}\n";
            let door = include_str!("fixtures/door.inc").replace("\"origin\" \"80 80 80\"\n", "");
            src += &match name {
                "editor" => format!("{meta}{door}"),
                "mixededitor" => meta.replace("group_info", "Group_Info"),
                "emptygroup" => meta.replace("group_info", "func_group"),
                _ => door
                    .replace(
                        "func_door",
                        if name == "discard" {
                            "group_info"
                        } else {
                            "func_group"
                        },
                    )
                    .replace("112", "72"),
            };
        }
        "plain" | "terrain" | "marker" | "otherterr" | "altmat" | "twocell" | "terrshadow"
        | "terrskip" | "terrmix" | "terrlayers" => {
            let group = inputs("group").0;
            let (before, brush) = group.split_once("\"func_group\"\n{").unwrap();
            src = format!(
                "{before}\"func_group\"\n\"terrain\" \"1\"\n\"effector\" \"grass\"\n\"layers\" \"2\"\n\"alphamap\" \"a_city_1/Vil1\"\n{{"
            );
            if name == "marker" {
                src = src.replace("\"terrain\" \"1\"", "\"terrain\" \"0\"");
            }
            if name == "terrlayers" {
                src = src
                    .replace("\"layers\" \"2\"", "\"layers\" \"4\"")
                    .replace("\"grass\"", "\"gravel\"")
                    .replace("\"a_city_1/Vil1\"", "\"a_city_1/Vil2\"");
            }
            src += &match name {
                "terrain" | "marker" => brush.replace("a_city_1/Vil1", "common/terrain"),
                "otherterr" => brush.replace("a_city_1/Vil1", "rockterrain"),
                "terrmix" => brush.replacen("a_city_1/Vil1", "rockterrain", 1),
                "terrskip" => brush.replacen(" 0 0 0 1 1", " 0 0 0 1 1 1 128 0", 1),
                "altmat" => brush
                    .replace("Vil1", "Vil2")
                    .replace(" 0 0 0 1 1", " 3 6 0 1 1"),
                "twocell" => format!(
                    "{}{{\n{}",
                    brush.strip_suffix("}\n").unwrap(),
                    brush
                        .replace("48 ", "100 ")
                        .replace("49 ", "101 ")
                        .replace("72 ", "124 ")
                ),
                _ => brush.to_owned(),
            };
            if name == "terrshadow" {
                src += inputs("lit").0.strip_prefix(&inputs("room").0).unwrap();
                stages.light = Some(LightOptions {
                    x87: true,
                    ..Default::default()
                });
            }
        }
        "fogx" | "fogy" => {
            src = inputs(if name == "fogx" { "mistx" } else { "misty" })
                .0
                .replace("( 3 3 0 0 0 )", "( 3 3 3 0 0 )");
        }
        "nomerge" => {
            src = inputs("keepdetail")
                .0
                .replace("\"80 80 80\"", "\"32 32 32\"")
        }
        "curveb" | "curvebendb" | "curved" | "curveone" | "curvefour" => {
            let (sides, flag) = match name {
                "curveb" => ("0", 16384),
                "curvebendb" => ("02", 16384),
                "curved" => ("0", 262144),
                "curveone" => ("0", 8192),
                _ => ("0123", 8192),
            };
            let base = inputs("keepdetail").0;
            let mut chunks = base.split("134217729 0 0");
            src = chunks.next().unwrap().to_owned();
            for (i, chunk) in chunks.enumerate() {
                let flags = if sides.contains(&i.to_string()) {
                    flag
                } else {
                    0
                };
                src += &format!("256 {flags} 0{chunk}");
            }
        }
        "precfilterred22" => {
            let (src, mut stages, bsp) = inputs("filterred2");
            stages.light.as_mut().unwrap().x87 = false;
            return (src, stages, bsp);
        }
        "extrasolo" | "pointsolo" | "litsolo" | "mistylit" | "fogboxlit" | "preclit1"
        | "preclit2" => {
            let base = match name {
                "mistylit" => "mistylitmany",
                "fogboxlit" => "fogboxlitmany",
                "preclit1" | "preclit2" => "lit",
                _ => name.trim_end_matches("solo"),
            };
            let (src, mut stages, bsp) = inputs(base);
            if name.starts_with("preclit") {
                stages.vis = None;
            }
            stages.light.as_mut().unwrap().x87 = name != "preclit2";
            return (src, stages, bsp);
        }
        name if name.starts_with("bow") => {
            let (height, lit) = name[3..].split_once('l').unwrap();
            src = inputs("arch")
                .0
                .replace("80 80 112", &format!("80 80 {height}"));
            if lit == "1" {
                src += inputs("lit").0.split_once("\"80 80 80\"\n}\n").unwrap().1;
                stages.light = Some(LightOptions {
                    legacy_bugs: true,
                    x87: true,
                    ..Default::default()
                });
            }
        }
        name if name.starts_with("movinglf") => {
            src = inputs(&name[6..]).0;
            let start = src.rfind("\n{\n(").unwrap();
            let end = start + src[start..].find("\n}\n}").unwrap() + 2;
            let brush = src[start..end].to_owned();
            src.replace_range(start..end, "");
            src += &format!("{{\n\"classname\" \"func_door\"{brush}\n}}\n");
            stages.light = Some(LightOptions {
                x87: true,
                ..Default::default()
            });
        }
        name if name.starts_with("pane") => {
            let material = match &name[4..name.len() - 1] {
                "tln01" => "TlN01",
                "tln07" => "TlN07",
                "lightingn17" => "LightingN17",
                "probealpha" => "Probealpha",
                "probepix" => "Probepix",
                _ => unreachable!(),
            };
            src = inputs("arch")
                .0
                .replace("\na_city_1/Vil1\n", &format!("\n{material}\n"));
            if name.ends_with('1') {
                src = src.replace("80 80 112", "80 80 48");
            }
            src += inputs("lit").0.split_once("\"80 80 80\"\n}\n").unwrap().1;
            stages.light = Some(LightOptions {
                x87: true,
                ..Default::default()
            });
        }
        name if name.starts_with("filter") || name.starts_with("lf") => {
            let detail = inputs("keepdetail").0;
            let start = detail.rfind("\n{\n(").unwrap();
            let end = start + detail[start..].find("\n}\n}").unwrap() + 2;
            let material = match name {
                "filterglass" | "filterglasssolid" | "lfglass16" | "lfglass0" => "TlN01",
                "filterred2" => "Probered",
                "filteralpha2" => "Probealpha",
                "filterboth2" => "Probeboth",
                "filterhdr2" => "Probehdr",
                "filterpix2" => "Probepix",
                "lftint0" | "lftint16" => "TlN07",
                "lfuniform0" | "lfuniform16" => "LightingN17",
                "filterclear" | "lfsolid0" | "lfsolid16" => "a_city_1/Vil1",
                _ => unreachable!(),
            };
            let mut brush = detail[start..end].replace("a_city_1/Vil1", material);
            if !name.ends_with('0') && !name.ends_with("solid") {
                brush = brush.replace("134217729 0 0", "134217729 16 0");
            }
            src = inputs("lit").0;
            src.insert_str(src.find("\n}\n}\n{").unwrap() + 2, &brush);
            if name.starts_with("filter") {
                src = src.replace("\"60\"", "\"17\"");
            }
            stages.light = Some(LightOptions {
                x87: true,
                ..Default::default()
            });
        }
        name if name.starts_with("cap") => {
            let (base, sides) = name[3..].split_once('s').unwrap();
            src = inputs(if base.is_empty() { "keepdetail" } else { base })
                .0
                .replace("134217729 0 0", "256 0 0");
            let start = src.rfind("\n{\n(").unwrap();
            let mut side = 0;
            let mut brush = String::new();
            for line in src[start..].split_inclusive('\n') {
                if line.starts_with('(') {
                    if sides.contains(&side.to_string()) {
                        brush += line.split_once(" 0 0 0 1 1").unwrap().0;
                        brush += if sides.ends_with('b') {
                            " 0 0 0 1 1 256 262144 0\n"
                        } else {
                            " 0 0 0 1 1 256 32768 0\n"
                        };
                    } else {
                        brush += line;
                    }
                    side += 1;
                } else {
                    brush += line;
                }
            }
            src.replace_range(start.., &brush);
        }
        name if name.starts_with("vault") => {
            let pair = usize::from(name.as_bytes()[5] - b'0') / 2;
            let crown = usize::from(name.as_bytes()[6] - b'0');
            let base = inputs("keepdetail").0;
            let mut chunks = base.split("134217729 0 0");
            src = chunks.next().unwrap().to_owned();
            for (i, chunk) in chunks.enumerate() {
                let flags = if i / 2 == pair {
                    8192
                } else if i == crown {
                    16384
                } else {
                    0
                };
                src += &format!("256 {flags} 0{chunk}");
            }
        }
        "invbend" | "invlast" | "invpipe" | "invball" => {
            let base = match name {
                "invpipe" => "arc0123",
                "invball" => "arc012345",
                _ => "arc02",
            };
            let flags = if base == "arc02" { 8192 } else { 16384 };
            src = inputs(base).0;
            let token = format!("256 {flags} 0");
            let at = if name == "invlast" {
                src.rfind(&token)
            } else {
                src.find(&token)
            }
            .unwrap();
            src.replace_range(at..at + token.len(), &format!("256 {} 0", flags | 0x100000));
        }
        name if name.starts_with("dome") || name.starts_with("adome") => {
            let open = match name.trim_start_matches('a') {
                "dome" => 5,
                "domedown" => 4,
                "domex" => 0,
                "domexneg" => 1,
                "domey" => 2,
                "domeyneg" => 3,
                _ => unreachable!(),
            };
            let flag = if name.starts_with('a') { 8192 } else { 16384 };
            let base = inputs("arc012345").0;
            let mut chunks = base.split("256 16384 0");
            src = chunks.next().unwrap().to_owned();
            for (i, chunk) in chunks.enumerate() {
                src += &format!("256 {} 0{chunk}", if i == open { 0 } else { flag });
            }
        }
        "oval" | "pipex" | "pipey" | "pipez" | "bendxz" | "widedome" | "widedomex"
        | "widedomey" => {
            let base = match name {
                name if name.starts_with("wide") => &name[4..],
                "oval" => "arc012345",
                "pipex" => "arc2345",
                "pipey" => "arc0145",
                "pipez" => "arc0123",
                _ => "arc04",
            };
            src = inputs(base).0;
            let start = src.rfind("\n{\n(").unwrap();
            let brush = src[start..]
                .replace("112 48 48", "128 48 48")
                .replace("112 48 49", "128 48 49")
                .replace("112 49 48", "128 49 48")
                .replace("48 48 112", "48 48 96")
                .replace("48 49 112", "48 49 96")
                .replace("49 48 112", "49 48 96");
            src.replace_range(start.., &brush);
        }
        "arcdoor" | "arcpivot" | "patchpivot" => {
            let base = inputs("arc02").0;
            let brush = if name == "patchpivot" {
                include_str!("fixtures/arch.inc")
            } else {
                &base[base.rfind("\n{\n(").unwrap() + 1..base.find("\n}\n}\n{").unwrap() + 2]
            };
            src += "{\n\"classname\" \"func_door\"\n";
            if name != "arcdoor" {
                src += "\"origin\" \"80 80 80\"\n";
            }
            src += brush;
            src += "\n}\n";
        }
        "arclight" => {
            src = inputs("arc0123").0;
            stages.light = Some(Default::default());
        }
        name if name
            .strip_prefix("arc")
            .is_some_and(|s| s.bytes().all(|b| b.is_ascii_digit())) =>
        {
            let sides = &name[3..];
            let (base, _, _) = inputs("keepdetail");
            let mut chunks = base.split("134217729 0 0");
            src = chunks.next().unwrap().to_owned();
            for (i, chunk) in chunks.enumerate() {
                let flag = if !sides.contains(&i.to_string()) {
                    0
                } else if sides.len() == 2 {
                    8192
                } else {
                    16384
                };
                src += &format!("256 {flag} 0{chunk}");
            }
        }
        "ignorehole" => {
            let last = src.rfind("\n{\n(").unwrap();
            src.replace_range(last..src.find("\n}\n}\n{").unwrap() + 2, "");
        }
        "dropwater" | "dropslime" | "droplava" | "dropdetail" | "dropfirst" | "dropdoor"
        | "dropclip" | "droptrans" | "fullclip" | "fullsolid" | "bothdetail" | "fullvis"
        | "keepdetail" => {
            let (contents, flags) = match name {
                "dropwater" => (32, 0),
                "dropslime" => (16, 0),
                "droplava" => (8, 0),
                "dropclip" | "fullclip" => (65536, 0),
                "droptrans" => (1, 16),
                _ => (134217729, 0),
            };
            let door = include_str!("fixtures/door.inc")
                .replace("\"origin\" \"80 80 80\"\n", "")
                .replace(" 0 0 0 1 1", &format!(" 0 0 0 1 1 {contents} {flags} 0"));
            if name == "dropdoor" {
                src += &door;
            } else {
                let brush = &door[door.find("\n{\n").unwrap()..door.rfind('}').unwrap()];
                let at = if name == "dropfirst" {
                    src.find("\n{\n(").unwrap()
                } else {
                    src.find("\n}\n}\n{").unwrap() + 2
                };
                src.insert_str(at, brush.trim_end());
            }
            if matches!(name, "fullsolid" | "bothdetail" | "fullvis") {
                src = src.replace("80 80 80", "32 32 32");
            }
            if name == "fullvis" {
                stages.vis = Some(Default::default());
            }
        }
        "mixed" => src = src.replacen("a_city_1/Vil1", "A_CITY_1/VIL1", 1),
        "bendhall" | "zigzag" | "gauntlet" | "longhall" => {
            src = corridor(match name {
                "bendhall" => 1,
                "zigzag" => 3,
                "gauntlet" => 7,
                _ => 31,
            });
            stages.vis = Some(Default::default());
        }
        "fogbox" | "fogarch" | "fogpeak" | "fogabove" | "misty" | "skipfog" | "mistylitmany"
        | "fogboxlitmany" | "mistx" => {
            let base = name.trim_end_matches("litmany");
            let height = match base {
                "fogpeak" | "misty" | "mistx" => 72,
                "fogabove" => 32,
                _ => 160,
            };
            let fog = include_str!("fixtures/fog.inc").replace(" 160 )", &format!(" {height} )"));
            let patch = match base {
                "fogbox" => String::new(),
                "mistx" => {
                    let mut patch = include_str!("fixtures/arch.inc").to_owned();
                    for x in [32, 80, 128] {
                        for y in [32, 80, 128] {
                            let z = if x == 80 && y == 80 { 112 } else { 48 };
                            patch = patch
                                .replace(&format!("( {x} {y} {z} "), &format!("( {x} {y} {x} "));
                        }
                    }
                    patch
                }
                "misty" => include_str!("fixtures/arch.inc")
                    .replace(" 32 48 ", " 32 32 ")
                    .replace(" 80 48 ", " 80 80 ")
                    .replace(" 80 112 ", " 80 80 ")
                    .replace(" 128 48 ", " 128 128 "),
                _ => include_str!("fixtures/arch.inc").to_owned(),
            };
            src = src.replacen("}\n}\n{", &format!("}}\n{patch}{fog}}}\n{{"), 1);
            if base != name {
                src += "{\n\"classname\" \"light\"\n\"origin\" \"45 52 96\"\n\"light\" \"60\"\n\"_color\" \"1 .3 .12\"\n}\n";
                stages.light = Some(Default::default());
            }
        }
        "walllamp1" => {
            src = src.replace("a_city_1/SR1", "Flare11");
            stages.light = Some(Default::default());
        }
        "diagdoor" | "diagpair" | "diagthree" => {
            let door = include_str!("fixtures/door.inc");
            let brush = door
                .split_once("\"80 80 80\"\n")
                .unwrap()
                .1
                .trim_end()
                .strip_suffix('}')
                .unwrap();
            src.push_str("{\n\"classname\" \"func_door\"\n");
            let count = match name {
                "diagdoor" => 1,
                "diagpair" => 2,
                _ => 3,
            };
            for j in 0..count {
                for line in brush.lines() {
                    if !line.starts_with('(') {
                        src.push_str(line);
                    } else {
                        for point in line.split("( ").skip(1) {
                            let mut xyz =
                                point.split_whitespace().map(|v| v.parse::<i32>().unwrap());
                            let [x, y, z] = std::array::from_fn(|_| xyz.next().unwrap());
                            let x = x + (y - 48) * (j + 1) + 128 * j;
                            src += &format!("( {x} {y} {z} ) ");
                        }
                        src += "a_city_1/Vil1 0 0 0 1 1 1 2097152 0";
                    }
                    src.push('\n');
                }
            }
            src += "}\n";
        }
        "door" | "pivot" | "hinge" | "lampdoor" | "lampbake1" | "doorlight1" | "joinedge"
        | "joinpivot" | "skipjoin" => {
            let mut door = include_str!("fixtures/door.inc").to_owned();
            if matches!(name, "joinedge" | "joinpivot" | "skipjoin") {
                door.insert_str(door.rfind('}').unwrap(), include_str!("fixtures/join.inc"));
            }
            if matches!(name, "door" | "doorlight1" | "joinedge" | "skipjoin") {
                door = door.replace("\"origin\" \"80 80 80\"\n", "");
            }
            if matches!(name, "lampdoor" | "lampbake1" | "doorlight1") {
                door = door.replace("( 49 48 112 ) a_city_1/Vil1", "( 49 48 112 ) Flare11");
            }
            if matches!(name, "lampbake1" | "doorlight1") {
                stages.light = Some(Default::default());
            }
            src += &door;
            if name == "hinge" {
                src = src
                    .replace("func_door", "func_rotating")
                    .replace("0 0 0 1 1\n", "1 2 33 0.5 0.5\n");
            }
        }
        "arch" | "patchjoin" | "patchbow" | "flatjoin" | "skippatch" | "nearpatch"
        | "limitpatch" | "farpatch" | "finepatch" => {
            let mut patch = include_str!("fixtures/arch.inc").to_owned();
            if name != "arch" {
                patch = patch.replace(" 32 48 ", " 16 16 ");
            }
            if name == "patchbow" {
                patch = patch.replace("80 16 16 0 0", "80 16 17 0 0");
            }
            if let Some(z) = match name {
                "nearpatch" => Some("16.125"),
                "limitpatch" => Some("16.25"),
                "farpatch" => Some("16.375"),
                "finepatch" => Some("16.21"),
                _ => None,
            } {
                patch = patch.replace(" 16 16 ", &format!(" 16 {z} "));
            }
            if name == "flatjoin" {
                patch = patch
                    .replace(" 80 48 ", " 80 16 ")
                    .replace(" 128 48 ", " 128 16 ")
                    .replace(" 80 112 ", " 80 16 ");
            }
            src = src.replacen("}\n}\n{", &format!("}}\n{patch}\n}}\n{{"), 1);
        }
        "split" => {
            src = src
                .split("( ")
                .enumerate()
                .map(|(i, s)| {
                    if i == 0 {
                        return s.to_owned();
                    }
                    let (x, rest) = s.split_once(' ').unwrap();
                    format!("( {} {rest}", x.parse::<i32>().unwrap() - 80)
                })
                .collect::<String>()
                .replace("80 80 80", "10 80 80");
            stages.vis = Some(Default::default());
        }
        "rotate" => src = src.replace("0 0 0 0.5 0.5", "13 -7 33 0.5 0.5"),
        "lit" | "wide" | "point" | "extra" | "border" => {
            let intensity = if name == "point" { 240 } else { 60 };
            src += &format!(
                "{{\n\"classname\" \"light\"\n\"origin\" \"45 52 96\"\n\"light\" \"{intensity}\"\n\"_color\" \"1 .3 .12\"\n}}\n"
            );
            stages.vis = (name != "point").then(Default::default);
            stages.light = Some(LightOptions {
                workers: Default::default(),
                sampling: match name {
                    "wide" => Sampling::ExtraWide,
                    "extra" => Sampling::Extra,
                    _ => Sampling::Normal,
                },
                border: name == "border",
                no_trace: false,
                ..Default::default()
            });
        }
        "litmesh" | "litangles" | "litplayer" | "darkmesh" | "skipmesh" => {
            let base = name.strip_prefix("lit").unwrap_or("mesh");
            let mesh = inputs(base).0;
            if name != "darkmesh" {
                src = inputs("lit").0;
            }
            src.push_str(mesh.strip_prefix(&inputs("room").0).unwrap());
            stages.light = Some(LightOptions {
                x87: true,
                no_vertex: name == "skipmesh",
                ..Default::default()
            });
        }
        "mesh" | "angles" | "player" => {
            let model = if name == "player" {
                "players/baster.smd"
            } else {
                "dish.smd"
            };
            let angle = if name == "angles" {
                "\"angles\" \"22 43 -75\""
            } else {
                "\"angle\" \"90\""
            };
            src += &format!(
                "{{\n\"classname\" \"map_model\"\n\"origin\" \"80 80 80\"\n\"model\" \"{model}\"\n{angle}\n}}\n"
            );
        }
        _ => unreachable!(),
    }
    let name = fixture;
    src = match name {
        "tessdiag" | "tesspivot" => {
            let (room, door) = src.split_once("\"func_door\"").unwrap();
            format!(
                "{room}\"func_door\"{}",
                door.replace("a_city_1/Vil1", "mymoph1")
            )
        }
        "tessdoor" => src.replace("( 49 48 112 ) a_city_1/Vil1", "( 49 48 112 ) mymoph1"),
        "tess128" => src.replace("a_city_1/SR1", "MMorphN05"),
        "tess64" | "tesslit" | "tessfog" => src.replace("a_city_1/SR1", "mymoph1"),
        _ => src,
    };
    (src, stages, bsp)
}

fn check(name: &str, expected: u64) {
    let textures =
        PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap()).join("Textures");
    check_with_textures(name, expected, textures);
}

fn check_with_textures(name: &str, expected: u64, textures: PathBuf) {
    let (src, mut stages, mut bsp) = inputs(match name {
        n if n.starts_with("link") => "room",
        "nsmesh" | "v51nsmesh" => "litmesh",
        "nsplayer" | "v51nsplayer" => "litplayer",
        "v51nsbow" | "v51sizebow" => "bow48l1",
        n if n.starts_with("v51sty") => "doorlight1",
        n if n.starts_with("v51size") || n.starts_with("v51dim") => "lit",
        "v51light" | "v51novert" | "v51nogrid" | "v51neither" => "lit",
        "v51noflare" | "v51nogridflare" => "doorlight1",
        "v51novertpatch" => "bow48l1",
        _ => name.strip_prefix("v51").unwrap_or(name),
    });
    let src = if name.starts_with("v51dim") {
        src.replace("\"light\" \"60\"", "\"light\" \"4\"\n\"style\" \"3\"")
    } else {
        src
    };
    if name.starts_with("v51size")
        || name.starts_with("v51dim")
        || matches!(
            name,
            "v51light"
                | "v51border"
                | "v51point"
                | "v51extra"
                | "v51wide"
                | "v51novert"
                | "v51nogrid"
                | "v51neither"
        )
    {
        stages.vis = None;
        stages.light.as_mut().unwrap().x87 = true;
    }
    if let Some(light) = &mut stages.light {
        light.no_surface_trace = name.strip_prefix("v51").unwrap_or(name).starts_with("ns");
        if let Some(size) = name.strip_prefix("v51size") {
            light.sample_size = Some(if size == "bow" {
                8
            } else {
                size.parse::<u32>().unwrap().max(1)
            });
        }
        if let Some(min) = name
            .strip_prefix("v51sty")
            .or_else(|| name.strip_prefix("v51dim"))
            .filter(|v| !v.is_empty())
        {
            light.styles_min = Some(min.parse().unwrap());
        }
        light.no_vertex |= matches!(name, "v51novert" | "v51neither" | "v51novertpatch");
        light.no_grid = matches!(name, "v51nogrid" | "v51neither" | "v51nogridflare");
        light.no_flare_lights = name == "v51noflare";
    }
    let portals_dir = if name.starts_with("v51") {
        bsp.format = shinemap::slv::Format::V51;
        bsp.legacy_bugs = [
            "bow", "arc", "curve", "inv", "cap", "vault", "dome", "adome", "widedome", "pipe",
            "oval", "bendxz",
        ]
        .iter()
        .any(|prefix| name[3..].starts_with(prefix))
            || name.contains("patch")
            || matches!(
                name,
                "v51flatjoin" | "v51fogarch" | "v51nsbow" | "v51sizebow"
            );
        "SHINEMAP_V51_PORTAL_DIR"
    } else {
        "SHINEMAP_PORTAL_DIR"
    };
    if let Some(dir) = env::var_os("SHINEMAP_FIXTURE_DIR") {
        use std::io::Write;
        fs::File::create_new(PathBuf::from(dir).join(format!("{name}.map")))
            .unwrap()
            .write_all(src.as_bytes())
            .unwrap();
    }
    let source = parse_map(src.as_bytes()).unwrap();
    let output = compile_with_options(&source, Some(&textures), stages, bsp).unwrap();
    let rewritten = shinemap::map::write_map(&source).unwrap();
    let reopened = parse_map(&rewritten).unwrap();
    assert!(
        compile_with_options(&reopened, Some(&textures), stages, bsp).unwrap() == output,
        "{name}: rewriting the map changed the compiled archive"
    );
    compare(name, &output, expected);
    if stages.vis.is_some()
        && let Some(dir) = env::var_os(portals_dir)
    {
        let portals = fs::read_to_string(PathBuf::from(dir).join(format!("{name}.spt"))).unwrap();
        let rebuilt = shinemap::slv::update_visibility(&output, &portals, false, false).unwrap();
        assert!(
            rebuilt == output,
            "{name}: standalone VIS from original portals differs"
        );
        if portals.starts_with("SPRT1") {
            let entities = parse_map(src.as_bytes()).unwrap();
            let generated = shinemap::bsp::visible::RebuiltWorld::build_v51(&entities)
                .unwrap()
                .sprt_file()
                .unwrap();
            assert_eq!(
                generated.replace('\n', "\r\n"),
                portals,
                "{name}: SPRT1 export"
            );
            let count: usize = portals.lines().nth(2).unwrap().parse().unwrap();
            let mut hinted = String::new();
            for (i, line) in portals.lines().enumerate() {
                if (4..4 + count).contains(&i) {
                    let (ids, winding) = line.split_once(" 0 (").unwrap();
                    hinted.push_str(&format!("{ids} 1 ({winding}"));
                } else {
                    hinted.push_str(line);
                }
                hinted.push('\n');
            }
            let rebuilt = shinemap::slv::update_visibility(&output, &hinted, false, false).unwrap();
            assert!(rebuilt == output, "{name}: hinted portal VIS differs");
        } else {
            let mut entities = source.clone();
            if bsp.full_detail {
                // The fullvis fixture uses explicit detail contents. The
                // public geometry builder has no stage switches.
                for face in entities[0].brushes.iter_mut().flatten() {
                    if let Some(fields) = &mut face.overrides {
                        fields[0] &= !0x0800_0000;
                    }
                }
            }
            let generated = shinemap::bsp::visible::RebuiltWorld::build(&entities)
                .unwrap()
                .portal_file()
                .unwrap();
            assert_eq!(
                generated.replace('\n', "\r\n"),
                portals,
                "{name}: PRT1 export"
            );
        }
    }
    if let Some(dir) = reference_dir(name) {
        let reference = fs::read(dir.join(format!("{name}.slv"))).unwrap();
        let edit = shinemap::slv::update_objects_with_options(
            &reference,
            &parse_map(src.as_bytes()).unwrap(),
            Some(&textures),
            bsp,
        )
        .unwrap_or_else(|e| panic!("{name} object update: {e}"));
        assert!(!edit.needs_relight, "{name}: unchanged lighting inputs");
        assert!(
            edit.bytes == reference,
            "{name}: unchanged object update altered the archive"
        );
        let mut restored = compile_with_options(
            &parse_map(src.as_bytes()).unwrap(),
            Some(&textures),
            stages,
            BspOptions {
                legacy_bugs: true,
                ..bsp
            },
        )
        .unwrap();
        shinemap::slv::restore_padding(&mut restored, &reference).unwrap();
        assert!(
            restored == reference,
            "legacy {name} archive differs after restoring padding"
        );
    }
    if stages.light.is_some() || stages.vis.is_some() {
        let workers = shinemap::Workers::new(4).unwrap();
        if let Some(o) = &mut stages.light {
            o.workers = workers;
        }
        if let Some(o) = &mut stages.vis {
            o.workers = workers;
        }
        let parallel = compile_with_options(
            &parse_map(src.as_bytes()).unwrap(),
            Some(&textures),
            stages,
            bsp,
        )
        .unwrap();
        assert!(
            output == parallel,
            "{name}: output changed with four workers"
        );
    }
    if let Some(options) = stages.light {
        compare(
            name,
            &relight_with_options(&output, options, Some(&textures)).unwrap(),
            expected,
        );
    }
}

#[test]
#[ignore = "requires installed a_city_1.stx"]
fn original_terrain_surfaces_and_planes() {
    let root = env::temp_dir().join(format!("shinemap-slope-{}", std::process::id()));
    let textures = root.join("Textures");
    let effects = root.join("Effectors");
    fs::create_dir(&root).unwrap();
    fs::create_dir(&textures).unwrap();
    fs::create_dir(&effects).unwrap();
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let city = fs::read_dir(data.join("Textures"))
        .unwrap()
        .flatten()
        .find(|e| e.file_name().eq_ignore_ascii_case("a_city_1.stx"))
        .unwrap();
    fs::copy(city.path(), textures.join("a_city_1.stx")).unwrap();
    let (src, stages, mut bsp) = inputs("terrain");
    bsp.format = shinemap::slv::Format::V51;
    bsp.legacy_bugs = true;
    // Missing common.stx: keep the portable 64x64 fallback for editor markers.
    compile_with_options(
        &parse_map(src.as_bytes()).unwrap(),
        Some(&textures),
        stages,
        bsp,
    )
    .unwrap();
    fs::write(effects.join("land.ses"), ".StartScript\n.Effector 'common/terrain'\n(\n ShineMap\n (\n MapTexture = a_city_1/Vil1\n )\n)\n.EndScript\n").unwrap();
    // Wine v51 +bsp -threads 1. Move the floor's outer face away
    // from Z=0 to expose the plane interned by AppendTerrainBrushSide.
    let plain = inputs("plain")
        .0
        .replace("\"layers\" \"2\"", "\"layers\" \"256\"");
    let (prefix, sides) = plain.rsplit_once("{\n").unwrap();
    let marker = src.replace("\"layers\" \"2\"", "\"layers\" \"256\"");
    let groups = parse_map(marker.as_bytes()).unwrap();
    // Wine breakpoint at EmitTerrainDrawSurface (00437070), before
    // the world draw range excludes these cells. The last three sides
    // share a material until -showseams separates the horizontal pair.
    for show_seams in [false, true] {
        let options = BspOptions { show_seams, ..bsp };
        let blends = options
            .terrain_blends(groups.last().unwrap(), &textures)
            .unwrap();
        let output = compile_with_options(&groups, Some(&textures), stages, options).unwrap();
        assert_eq!(decoded_hash(decoded(&output)), 0x4fcd7e0325ffb8ab);
        let horizontal = if show_seams {
            "common/white"
        } else {
            "grass_89to255"
        };
        let materials = [
            "grass_89to92",
            "grass_255",
            "grass_92to255",
            "grass_89to255",
            horizontal,
            horizontal,
        ];
        assert_eq!(blends.len(), materials.len());
        for (i, (blend, material)) in blends.iter().zip(materials).enumerate() {
            assert_eq!(blend.material, material.as_bytes());
            assert_eq!(blend.seam, i >= 4);
            assert_eq!(blend.corners.len(), 4);
            for &([x, y, _], alpha) in &blend.corners {
                let high = if i == 0 { y == 48. } else { x == 72. };
                assert_eq!(alpha, if high { 255 } else { 0 });
            }
        }
    }
    let mut reordered = sides.lines().collect::<Vec<_>>();
    reordered[..6].rotate_left(3);
    for (map, hashes) in [
        (plain.clone(), [0x4fcd7e0325ffb8ab, 0x0c158d82d5a0b87e]),
        (marker, [0x4fcd7e0325ffb8ab, 0x0c158d82d5a0b87e]),
        (
            format!("{prefix}{{\n{}", sides.replace("0 0 0 1 1", "3 7 30 1 1")),
            [0xc1a94b538f356f1a, 0x41b351175a5a83c3],
        ),
        (
            format!("{prefix}{{\n{}\n", reordered.join("\n")),
            [0xfe0b73f1982530f7, 0x7c942613197a684a],
        ),
        (
            format!(
                "{prefix}{{\n{}",
                sides.replace("0 0 0 1 1", "0 0 0 1 1 1 128 0")
            ),
            [0x98444502a09248d0, 0x9887dcd7a29140ed],
        ),
    ] {
        let lowered = map.replace(
            "( 0 0 0 ) ( 1 0 0 ) ( 0 1 0 )",
            "( 0 0 -8 ) ( 1 0 -8 ) ( 0 1 -8 )",
        );
        for (input, expected) in [map, lowered].into_iter().zip(hashes) {
            let entities = parse_map(input.as_bytes()).unwrap();
            let output = compile_with_options(&entities, Some(&textures), stages, bsp).unwrap();
            let entries = decoded(&output);
            assert!(
                entries[b"SSurfaces".as_slice()]
                    .as_chunks::<136>()
                    .0
                    .iter()
                    .all(|s| s[8..12] == 1u32.to_le_bytes())
            );
            assert_eq!(decoded_hash(entries), expected, "{input}");
        }
    }
    for (plane, hash) in [
        ("( 60 48 72 ) ( 60 49 72 ) ( 61 48 71 )", 0x04106340037d0294),
        ("( 60 48 72 ) ( 60 49 72 ) ( 63 48 71 )", 0xd252bddaf39d3ded),
        ("( 60 72 72 ) ( 59 73 72 ) ( 61 72 71 )", 0x6870b2f4cf62f23a),
    ] {
        let body = src.trim_end().strip_suffix("}\n}").unwrap();
        let map = format!("{body}{plane} common/terrain 0 0 0 1 1\n}}\n}}\n");
        let entities = parse_map(map.as_bytes()).unwrap();
        let output = compile_with_options(&entities, Some(&textures), stages, bsp).unwrap();
        assert_eq!(decoded_hash(decoded(&output)), hash, "{plane}");
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "requires installed a_city_1.stx"]
fn original_linked_textures() {
    let dir = env::temp_dir().join(format!("shinemap-links-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let textures = dir.join("Textures");
    fs::create_dir(&textures).unwrap();
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let city = fs::read_dir(data.join("Textures"))
        .unwrap()
        .flatten()
        .find(|e| e.file_name().eq_ignore_ascii_case("a_city_1.stx"))
        .unwrap();
    let original = fs::read(city.path()).unwrap();
    let archive = ResourceArchive::parse(&original).unwrap();
    fs::write(textures.join("a_city_1.stx"), &original).unwrap();
    let effects = dir.join("Effectors");
    fs::create_dir(&effects).unwrap();
    let (src, mut stages, mut bsp) = inputs("room");
    let entities = parse_map(src.as_bytes()).unwrap();
    bsp.legacy_bugs = true;
    stages.light = Some(shinemap::light::LightOptions {
        x87: true,
        ..Default::default()
    });
    // Wine +bsp +light -threads 1: repeated Cull changes SVertexes.
    let front = [0xa43f78cb276781ec, 0x66d2b0ee0ae5b743];
    let both = [0xc56e9816cdd7a0b4, 0xb6624cf8290c846b];
    for (param, directive, hashes) in [
        ("", "", front),
        ("Cull = Back", "", front),
        ("Cull = None", "", both),
        ("Cull = None\n Cull", "", front),
        ("Cull = None\n Cull ()", "", front),
        ("Cull = None\n Cull ''", "", front),
        ("Cull = None\n Cull =", "", front),
        ("Cull = None\n Cull\n NoMipmaps", "", front),
        ("Cull = None\n Cull = BadMode", "", both),
        ("Cull = None\n Cull = Disabled", "", both),
        ("Cull = None\n Cull = NoneX", "", both),
        ("Cull = None\n Cull = FrontFaces", "", front),
        ("Cull = None\n Cull = BackFaces", "", front),
        ("Cull = None\n Cull = Back\n Cull (None)", "", both),
        ("Cull = None\n Cull = Back\n Cull ( None )", "", front),
        ("Cull = None\n Cull = Back\n Cull 'None'", "", both),
        ("Cull = None\n Cull = Back\n Cull = Disable", "", both),
        ("Cull = None\n Cull = Back\n Cull = TwoSided", "", both),
        (
            "",
            "SurfLStyle = 7",
            [0xa43f78cb276781ec, 0xff513505eca6c5ff],
        ),
        (
            "Cull = None",
            "SurfLStyle = 7",
            [0xc56e9816cdd7a0b4, 0xff513505eca6c5ff],
        ),
        (
            "",
            "SurfLStyle = 0x07",
            [0xa43f78cb276781ec, 0xff513505eca6c5ff],
        ),
        (
            "",
            "SurfLStyle = 010",
            [0xa43f78cb276781ec, 0x868745a0e9f98263],
        ),
        (
            "",
            "SurfLStyle = 127",
            [0xa43f78cb276781ec, 0x8594a4660730a74f],
        ),
        (
            "",
            "SurfLStyle = 128",
            [0xa43f78cb276781ec, 0x66d2b0ee0ae5b743],
        ),
        (
            "",
            "SurfLStyle = -1",
            [0xa43f78cb276781ec, 0x66d2b0ee0ae5b743],
        ),
        ("", "LMRes = 0x08", [0xe0a4e6ca16c902b8, 0xe077ad3fe9e270c3]),
        ("", "LMRes = 010", [0xe0a4e6ca16c902b8, 0xe077ad3fe9e270c3]),
    ] {
        let script = format!(
            ".StartScript\n.Effector 'a_city_1/Vil1'\n(\n Params\n (\n {param}\n )\n ShineMap\n (\n MapTexture = a_city_1/Vil1\n SurfLight = 55\n {directive}\n )\n)\n.EndScript\n"
        );
        fs::write(effects.join("emit.ses"), script).unwrap();
        for (format, expected) in [shinemap::slv::Format::V50, shinemap::slv::Format::V51]
            .into_iter()
            .zip(hashes)
        {
            bsp.format = format;
            let output = compile_with_options(&entities, Some(&textures), stages, bsp).unwrap();
            assert_eq!(
                decoded_hash(decoded(&output)),
                expected,
                "{format:?} {param} {directive}"
            );
        }
    }
    fs::remove_dir_all(effects).unwrap();
    let a = "a_city_1/Vil1";
    let b = "a_city_1/Vil2";
    let c = "a_city_1/La1";
    for (name, first, second, expected) in [
        ("linkone", b, "", 0x77bb2a5946a86121),
        ("linkloop", b, a, 0x44520d4b42394ac6),
        ("linkchain", b, c, 0x1e20b6f1067390f3),
        ("linkshort", "La1", "", 0x02161348f7b09231),
        ("linkself", a, "", 0x8d7b58cc7759bd8e),
        ("linkvia", c, b, 0xa05bc2ec5a7cc6e8),
    ] {
        let mut bytes = original.clone();
        for (src, dst) in [(a, first), (first, second)] {
            if dst.is_empty() {
                continue;
            }
            let entry = archive
                .find(src.split_once('/').unwrap().1.as_bytes())
                .unwrap();
            assert_eq!(entry.compression, 0);
            let start = entry.file_offset as usize + 44;
            bytes[start..start + 32].fill(0);
            bytes[start..start + dst.len()].copy_from_slice(dst.as_bytes());
        }
        fs::write(textures.join("a_city_1.stx"), bytes).unwrap();
        check_with_textures(name, expected, textures.clone());
        if name == "linkone" {
            let effects = dir.join("Effectors");
            fs::create_dir(&effects).unwrap();
            for (source, target, image, hash) in [
                ("NoLightmap", "", true, 0x626ce0c9bee896fa),
                ("", "NoLightmap", true, 0x87e8b46008675506),
                ("SurfLight = 55", "SurfLight = 88", true, 0xb88140beb6f75f65),
                ("NoLightmap", "", false, 0x759359e1a51d67fa),
                ("", "NoLightmap", false, 0x7da15a1089cee986),
                (
                    "SurfLight = 55",
                    "SurfLight = 88",
                    false,
                    0x23a6eabc2be5a0cd,
                ),
                (
                    "MapTexture = a_city_1/La1",
                    "TransHole",
                    false,
                    0x015adcde6df8688a,
                ),
            ] {
                let mut script = String::from(".StartScript\n");
                for (texture, settings) in [(a, source), (b, target)] {
                    if settings.is_empty() {
                        continue;
                    }
                    script.push_str(&format!(".Effector '{texture}'\n(\n ShineMap\n (\n"));
                    if image {
                        script.push_str(&format!(" MapTexture = {texture}\n"));
                    }
                    script.push_str(&format!(" {settings}\n )\n)\n"));
                }
                script.push_str(".EndScript\n");
                fs::write(effects.join("links.ses"), script).unwrap();
                let (src, stages, bsp) = inputs("room");
                let entities = parse_map(src.as_bytes()).unwrap();
                let output = compile_with_options(&entities, Some(&textures), stages, bsp).unwrap();
                assert_eq!(
                    decoded_hash(decoded(&output)),
                    hash,
                    "{source} / {target} image={image}"
                );
            }
            fs::remove_dir_all(effects).unwrap();
        }
    }
    // Vil1 -> other/Vil2 -> other/SR1 -> Vil1. The brush and patches
    // share axes, but NoLightmap mutates the record after each lookup.
    let write_links = |file: &str, links: &[(&str, &str)]| {
        let mut bytes = original.clone();
        for &(name, link) in links {
            let entry = archive.find(name.as_bytes()).unwrap();
            assert_eq!(entry.compression, 0);
            let start = entry.file_offset as usize + 44;
            bytes[start..start + 32].fill(0);
            bytes[start..start + link.len()].copy_from_slice(link.as_bytes());
        }
        fs::write(textures.join(file), bytes).unwrap();
    };
    write_links("other.stx", &[("Vil2", "other/SR1"), ("SR1", a)]);
    // Serial +bsp +light: the spelling written to STexInfo and the
    // archive key each lose one extension. v51 ignores STX links.
    for (link, hash) in [
        ("other/Vil2.tga", 0x79648432a37d0616),
        ("other\\Vil2.tga", 0x54d2c883a2a6366a),
        ("other/Vil2.1.tga", 0x9b852611f8a15c7a),
        ("other/Vil2.a.b.c", 0x073ed0ca459c39ef),
    ] {
        write_links("a_city_1.stx", &[("Vil1", link), ("Vil2", "a_city_1/SR1")]);
        for (format, expected) in [
            (shinemap::slv::Format::V50, hash),
            (shinemap::slv::Format::V51, 0xb65409072e057a86),
        ] {
            bsp.format = format;
            let bytes = compile_with_options(&entities, Some(&textures), stages, bsp).unwrap();
            assert_eq!(decoded_hash(decoded(&bytes)), expected, "{format:?} {link}");
            let update =
                shinemap::slv::update_objects_with_options(&bytes, &entities, Some(&textures), bsp)
                    .unwrap();
            assert_eq!(update.bytes, bytes);
        }
    }
    // The divided Deathmatch room used for the original-client comparison.
    // Only Vil1 links out of the first pack in this fixture.
    write_links("a_city_1.stx", &[("Vil1", "other/Vil2.tga")]);
    let bend_source = deathmatch_bend();
    let bend = parse_map(bend_source.as_bytes()).unwrap();
    for (format, expected) in [
        (shinemap::slv::Format::V50, 0x46c4ef0947995368),
        (shinemap::slv::Format::V51, 0x04c87d776704d618),
    ] {
        bsp.format = format;
        let lit = Stages {
            vis: Some(Default::default()),
            ..stages
        };
        let bytes = compile_with_options(&bend, Some(&textures), lit, bsp).unwrap();
        assert_eq!(decoded_hash(decoded(&bytes)), expected, "{format:?}");
        let replay = shinemap::slv::update_objects_with_texture_replay(
            &bytes,
            &bend,
            Some(textures.as_path()).into(),
            bsp,
        )
        .unwrap();
        assert_eq!(replay.bytes, bytes);
    }
    write_links(
        "a_city_1.stx",
        &[("Vil1", "other/Vil2"), ("Vil2", "a_city_1/SR1")],
    );
    let effects = dir.join("Effectors");
    fs::create_dir(&effects).unwrap();
    // Two serial Wine -onlyobjs passes. A cross-pack cycle reuses the
    // original next frame; a self-link must point at each new record.
    fs::write(
        effects.join("links.ses"),
        ".StartScript\n.Effector 'a_city_1/Vil1' (\n ShineMap (\n NoLightmap\n )\n Layer '0' ( Map = a_city_1/Vil1 )\n)\n.EndScript\n",
    )
    .unwrap();
    bsp.format = shinemap::slv::Format::V50;
    for (link, hashes) in [
        (
            a,
            [0xfb9a6f89cf8378da, 0xe96f13655ade0e20, 0x03454350fbfcc91b],
        ),
        (
            "other/Vil2",
            [0xe5dc13ad94915f0b, 0xf05158a7bd89f68e, 0xfb4b254896362c7c],
        ),
    ] {
        write_links("a_city_1.stx", &[("Vil1", link), ("Vil2", "a_city_1/SR1")]);
        let mut bytes =
            compile_with_options(&entities, Some(&textures), Stages::default(), bsp).unwrap();
        for (pass, expected) in hashes.into_iter().enumerate() {
            if pass != 0 {
                bytes = shinemap::slv::update_objects_with_texture_replay(
                    &bytes,
                    &entities,
                    Some(textures.as_path()).into(),
                    bsp,
                )
                .unwrap()
                .bytes;
            }
            assert_eq!(
                decoded_hash(decoded(&bytes)),
                expected,
                "{link} pass {pass}"
            );
        }
    }
    fs::write(
        effects.join("links.ses"),
        ".StartScript\n.Effector 'a_city_1/Vil1' (\n ShineMap (\n NoLightmap\n )\n)\n.EndScript\n",
    )
    .unwrap();
    let room = src.replacen(a, "other/Vil2", 1);
    let door = include_str!("fixtures/door.inc").replace(a, "other/SR1");
    for (count, hashes) in [
        (1, [0x87579da8a9248c7e, 0x6905d417c26a115a]),
        (3, [0x4d814eeb240d8abc, 0x9168fbf941de631f]),
    ] {
        let patches = include_str!("fixtures/arch.inc").repeat(count);
        let source = room.replacen("}\n}\n{", &format!("}}\n{patches}}}\n{{"), 1) + &door;
        let entities = parse_map(source.as_bytes()).unwrap();
        use shinemap::slv::{Format, update_objects_with_options};
        for (format, expected) in [Format::V50, Format::V51].into_iter().zip(hashes) {
            bsp.format = format;
            let bytes =
                compile_with_options(&entities, Some(&textures), Stages::default(), bsp).unwrap();
            assert_eq!(
                decoded_hash(decoded(&bytes)),
                expected,
                "{format:?} {count}"
            );
            let update =
                update_objects_with_options(&bytes, &entities, Some(&textures), bsp).unwrap();
            assert_eq!(update.bytes, bytes);
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with a_city_1.stx"]
fn legacy_volume_relight_appends_inline_styles() {
    use shinemap::{
        light::VolumeOptions,
        slv::{AssetPaths, Format, compile_with_assets, relight_with_assets},
    };
    let effects = env::temp_dir().join(format!("shinemap-door-styles-{}", std::process::id()));
    fs::create_dir(&effects).unwrap();
    let textures =
        PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap()).join("Textures");
    let assets = AssetPaths {
        textures: Some(&textures),
        effectors: Some(&effects),
        ..Default::default()
    };
    fs::write(
        effects.join("flare.ses"),
        ".StartScript
Version (1.00)
.Effector 'glow' (
 ClientEffect 'PolyBlend' ( Trace )
 Layer '0' ( Map = a_city_1/Vil1 )
)
.Effector 'Luma' (
 ShineMap ( SurfLight = 80 )
 Flare ( Flare = glow Offset = 4 )
 Layer '0' ( Map = a_city_1/Vil1 )
)
.Effector 'Lumb' (
 ShineMap ( SurfLight = 80 )
 Flare ( Flare = glow Offset = 4 NoBreakable )
 Layer '0' ( Map = a_city_1/Vil1 )
)
.EndScript\n",
    )
    .unwrap();
    let mut source = inputs("room")
        .0
        .replace("80 80 80", "32 80 80")
        .replace("a_city_1/SR1", "Lumb")
        + &include_str!("fixtures/door.inc")
            .replacen("a_city_1/Vil1", "Luma", 1)
            .replacen("a_city_1/Vil1", "Lumb", 1);
    for (x, name) in [(36, "start"), (124, "stop"), (40, "start")] {
        source +=
            &format!("{{ classname light origin \"{x} 80 80\" light 100 targetname {name} }}\n");
    }
    let classic = LightOptions {
        legacy_bugs: true,
        x87: true,
        ..Default::default()
    };
    let volume = LightOptions {
        volume: Some(VolumeOptions {
            radiosity: 0,
            ..Default::default()
        }),
        ..classic
    };
    let base = compile_with_assets(
        &parse_map(source.as_bytes()).unwrap(),
        assets,
        Stages {
            light: Some(classic),
            vis: None,
        },
        BspOptions {
            format: Format::V51,
            legacy_bugs: true,
            ..Default::default()
        },
        None,
        None,
    )
    .unwrap();
    let relight = |bytes: &[u8], light| relight_with_assets(bytes, light, assets).unwrap();
    let check = |bytes: &[u8], count, hash| {
        let entries = decoded(bytes);
        assert_eq!(entries[b"SLStyles".as_slice()].len(), count * 24);
        assert_eq!(decoded_hash(entries), hash);
    };
    // Serial Wine retains the 12 world spans and appends two door
    // rectangles per volume pass. -tracelight appends all 14 instead.
    check(&base, 14usize, 0x60f9af2a1dee11c8);
    let first = relight(&base, volume);
    check(&first, 16, 0x6fb354bed8692ccf);
    check(&relight(&first, volume), 18, 0xec69dec4764cc32d);
    check(&relight(&first, classic), 14, 0x60f9af2a1dee11c8);
    let mut trace = volume;
    trace.volume.as_mut().unwrap().trace_light = true;
    check(&relight(&base, trace), 28, 0x7df58c2e430594c9);
    let portable = LightOptions {
        legacy_bugs: false,
        ..volume
    };
    let compact = relight(&first, portable);
    assert_eq!(decoded(&compact)[b"SLStyles".as_slice()].len(), 2 * 24);
    assert_eq!(decoded(&compact), decoded(&relight(&compact, portable)));
    fs::remove_dir_all(effects).unwrap();
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY"]
fn original_filters() {
    let dir = env::temp_dir().join(format!("shinemap-filter-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let textures = dir.join("Textures");
    let effects = dir.join("Effectors");
    fs::create_dir(&textures).unwrap();
    fs::create_dir(&effects).unwrap();
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    for entry in fs::read_dir(data.join("Textures")).unwrap().flatten() {
        if entry.file_name().eq_ignore_ascii_case("a_city_1.stx") {
            fs::copy(entry.path(), textures.join("a_city_1.stx")).unwrap();
        }
    }
    for (name, settings, hash) in [
        (
            "red",
            "LFType = Color\nSurfColor ( 1 0.5 0.25 )",
            0x62f7a6bbbb2d09d,
        ),
        ("alpha", "LFType = Alpha", 0xe0b4097f97d5067a),
        (
            "both",
            "LFType = ColorAlpha\nSurfColor ( 0.5 1 1 )",
            0xdf6cc4230ac709c0,
        ),
        (
            "hdr",
            "LFType = Color\nLFNormalizedColor\nLFScale = 0.5",
            0xda62f7a5127a912d,
        ),
        ("pix", "LFType = Color\nLFPerPixel", 0xed62096a8241f25a),
    ] {
        let script = format!(
            ".StartScript\n.Effector 'Probe{name}'\n(\n ShineMap\n (\n {settings}\n )\n Layer '0'\n (\n Map = a_city_1/Vil1\n AlphaGen 'Fixed' ( 0.5 )\n )\n)\n.EndScript\n"
        );
        fs::write(effects.join("probe.ses"), &script).unwrap();
        let fixture = format!("filter{name}2");
        if let Some(root) = env::var_os("SHINEMAP_FIXTURE_DIR") {
            use std::io::Write;
            fs::File::create_new(PathBuf::from(root).join(format!("{fixture}.ses")))
                .unwrap()
                .write_all(script.as_bytes())
                .unwrap();
        }
        check_with_textures(&fixture, hash, textures.clone());
        if name == "red" {
            if let Some(root) = env::var_os("SHINEMAP_FIXTURE_DIR") {
                fs::copy(
                    effects.join("probe.ses"),
                    PathBuf::from(root).join("precfilterred22.ses"),
                )
                .unwrap();
            }
            check_with_textures("precfilterred22", 0xe7bfe44dc8a9fbaa, textures.clone());
        }
        let panes = match name {
            "alpha" => [0xc55e2c551dd3cd2, 0xd2404dc66be3e2a6],
            "pix" => [0xc9805e8abb9841b, 0x10fa5886adcec167],
            _ => continue,
        };
        for (flat, hash) in panes.into_iter().enumerate() {
            let fixture = format!("paneprobe{name}{flat}");
            if let Some(root) = env::var_os("SHINEMAP_FIXTURE_DIR") {
                use std::io::Write;
                fs::File::create_new(PathBuf::from(root).join(format!("{fixture}.ses")))
                    .unwrap()
                    .write_all(script.as_bytes())
                    .unwrap();
            }
            check_with_textures(&fixture, hash, textures.clone());
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with a_city_1.stx"]
fn switched_light_through_stacked_filters() {
    use shinemap::{
        light::VolumeOptions,
        slv::{AssetPaths, Format, compile_with_assets, relight_with_assets},
    };
    let effects = env::temp_dir().join(format!("shinemap-stacked-{}", std::process::id()));
    fs::create_dir(&effects).unwrap();
    let textures =
        PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap()).join("Textures");
    let assets = AssetPaths {
        textures: Some(&textures),
        effectors: Some(&effects),
        ..Default::default()
    };
    let pane = |x: i32, material: &str| {
        let r = x + 4;
        format!(
            "
{{
({x} 0 0)({x} 128 0)({x} 0 1) {material} 0 0 0 1 1 134217729 16 0
({r} 0 0)({r} 0 1)({r} 128 0) {material} 0 0 0 1 1 134217729 16 0
(0 16 0)(0 16 1)(1 16 0) {material} 0 0 0 1 1 134217729 0 0
(0 144 0)(1 144 0)(0 144 1) {material} 0 0 0 1 1 134217729 0 0
(0 0 16)(1 0 16)(0 1 16) {material} 0 0 0 1 1 134217729 0 0
(0 0 144)(0 1 144)(1 0 144) {material} 0 0 0 1 1 134217729 0 0
}}"
        )
    };
    // Serial Wine: v50 classic, v51 classic, then v51 volume with 0/1 bounces.
    for (kind, pixel, order, cropped, hashes) in [
        (
            "Color",
            "",
            ["PaneA", "PaneB"],
            1944,
            [
                0x3deadf7326197690,
                0x965edd73b2ad986a,
                0x1cb287f4a4cb1402,
                0xa2766a78f3e32bf7,
            ],
        ),
        (
            "Color",
            "LFPerPixel",
            ["PaneB", "PaneA"],
            1452,
            [
                0xc1bd37b922f11270,
                0xbb4e03b5307ed756,
                0x9fb142dc55ae794c,
                0x348bae6c1a151ef8,
            ],
        ),
        (
            "ColorAlpha",
            "LFPerPixel",
            ["PaneA", "PaneB"],
            918,
            [
                0x4e74fa6f030a617f,
                0x6b47f3519e1bad46,
                0x8f616d0fe20607d9,
                0x6bbc317202ece974,
            ],
        ),
        (
            "ColorAlpha",
            "LFPerPixel",
            ["PaneB", "PaneA"],
            1377,
            [
                0x57ccb52be8005029,
                0x524aaadc902740bf,
                0x8c2d4576051f393b,
                0x18746701667abd03,
            ],
        ),
    ] {
        fs::write(
            effects.join("probe.ses"),
            format!(
                ".StartScript
Version (1.00)
.Effector 'PaneA' (
 ShineMap ( LFType = Alpha {pixel} SurfColor ( 0.25 0.7 1 ) )
 Layer '0' ( Map = a_city_1/Vil1 AlphaGen 'Fixed' ( 0.35 ) )
)
.Effector 'PaneB' (
 ShineMap ( LFType = {kind} {pixel} SurfColor ( 0.25 0.7 1 ) )
 Layer '0' ( Map = a_city_1/Vil1 AlphaGen 'Fixed' ( 0.65 ) )
)
.EndScript\n"
            ),
        )
        .unwrap();
        let source = inputs("room").0.replace("80 80 80", "32 80 80").replace(
            "\n}\n}\n{",
            &format!("\n}}{}{}\n}}\n{{", pane(52, order[0]), pane(96, order[1])),
        ) + "{ classname light origin \"36 80 80\" light 100 _color \"1 .5 .25\" }\n\
               { classname light origin \"124 80 80\" light 120 targetname switch }\n";
        let map = parse_map(source.as_bytes()).unwrap();
        for ((format, bounce, size), expected) in [
            (Format::V50, None, 1944),
            (Format::V51, None, cropped),
            (Format::V51, Some(0), 0),
            (Format::V51, Some(1), 0),
        ]
        .into_iter()
        .zip(hashes)
        {
            let light = LightOptions {
                volume: bounce.map(|radiosity| VolumeOptions {
                    radiosity,
                    ..Default::default()
                }),
                legacy_bugs: true,
                x87: true,
                ..Default::default()
            };
            let combined = compile_with_assets(
                &map,
                assets,
                Stages {
                    light: Some(light),
                    vis: None,
                },
                BspOptions {
                    format,
                    legacy_bugs: true,
                    ..Default::default()
                },
                None,
                None,
            )
            .unwrap();
            let standalone = relight_with_assets(&combined, light, assets).unwrap();
            for bytes in [&combined, &standalone] {
                let entries = decoded(bytes);
                assert_eq!(
                    entries.get(b"SLStyleData".as_slice()).map_or(0, Vec::len),
                    size
                );
                assert_eq!(
                    decoded_hash(entries),
                    expected,
                    "{format:?} {bounce:?} {order:?}"
                );
            }
        }
    }
    fs::remove_dir_all(effects).unwrap();
}

fn divided_curve(name: &str) -> String {
    inputs(name).0.replacen(
        "\n}\n}\n",
        concat!("\n}\n", include_str!("fixtures/curve-divider.inc"), "}\n"),
        1,
    )
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY"]
fn original_patch_crossing_an_unlinked_leaf() {
    use shinemap::slv::Format;
    let textures =
        PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap()).join("Textures");
    // The divider creates a strip between Y=60 and Y=76. No v50 patch
    // sample falls in that strip, although the flat grid crosses it.
    let divider = include_str!("fixtures/curve-divider.inc")
        .replace(" 16 0 )", " 60 0 )")
        .replace(" 16 1 )", " 60 1 )")
        .replace(" 72 0 )", " 76 0 )")
        .replace(" 72 1 )", " 76 1 )");
    let patch = include_str!("fixtures/arch.inc").replace("112", "48");
    let source =
        inputs("room")
            .0
            .replacen("\n}\n}\n{", &format!("\n}}\n{divider}{patch}}}\n{{"), 1)
            + "{\n\"classname\" \"light\"\n\"origin\" \"120 64 112\"\n\"light\" \"100\"\n}\n";
    let entities = parse_map(source.as_bytes()).unwrap();
    let light = LightOptions {
        legacy_bugs: true,
        x87: true,
        ..Default::default()
    };
    for (format, expected) in [
        (Format::V50, 0x9d2342024a996b76),
        (Format::V51, 0x7325ce1b80506b80),
    ] {
        let bytes = compile_with_options(
            &entities,
            Some(&textures),
            Stages {
                light: Some(light),
                vis: None,
            },
            BspOptions {
                format,
                legacy_bugs: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(decoded_hash(decoded(&bytes)), expected);
        let relit = relight_with_options(&bytes, light, Some(&textures)).unwrap();
        assert_eq!(decoded_hash(decoded(&relit)), expected);
    }
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY"]
fn original_inline_patch_receives_light_without_casting_world_shadows() {
    use shinemap::slv::Format;
    let textures =
        PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap()).join("Textures");
    let patch = include_str!("fixtures/arch.inc").replace("112", "48");
    for (format, origin, sampling, expected) in [
        (Format::V50, "0 0 0", Sampling::Normal, 0x1f4803abcf67c9f1),
        (
            Format::V50,
            "0 0 16",
            Sampling::ExtraWide,
            0xdccc6b2a9b0e4ed1,
        ),
        (Format::V51, "0 0 0", Sampling::Normal, 0xf2b2316f81102602),
        (
            Format::V51,
            "0 0 16",
            Sampling::ExtraWide,
            0xe798719a25e6be31,
        ),
    ] {
        let source = inputs("room").0
            + &format!(
                "{{\n\"classname\" \"func_wall\"\n\"origin\" \"{origin}\"\n{patch}}}\n\
             {{\n\"classname\" \"light\"\n\"origin\" \"64 64 112\"\n\"light\" \"100\"\n\"_color\" \"1 .3 .12\"\n}}\n"
            );
        let light = LightOptions {
            legacy_bugs: true,
            x87: true,
            sampling,
            ..Default::default()
        };
        let bytes = compile_with_options(
            &parse_map(source.as_bytes()).unwrap(),
            Some(&textures),
            Stages {
                light: Some(light),
                vis: None,
            },
            BspOptions {
                format,
                legacy_bugs: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(decoded_hash(decoded(&bytes)), expected);
        let relit = relight_with_options(&bytes, light, Some(&textures)).unwrap();
        assert_eq!(decoded_hash(decoded(&relit)), expected);
    }
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY"]
fn original_translated_door_light_sources() {
    use shinemap::slv::Format;
    let dir = env::temp_dir().join(format!("shinemap-door-power-{}", std::process::id()));
    let textures = dir.join("Textures");
    let effects = dir.join("Effectors");
    fs::create_dir_all(&textures).unwrap();
    fs::create_dir(&effects).unwrap();
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let city = fs::read_dir(data.join("Textures"))
        .unwrap()
        .flatten()
        .find(|e| e.file_name().eq_ignore_ascii_case("a_city_1.stx"))
        .unwrap();
    fs::copy(city.path(), textures.join("a_city_1.stx")).unwrap();
    fs::write(effects.join("links.ses"),
        ".StartScript\n.Effector 'a_city_1/Vil1' (\n ShineMap (\n SurfLight = 55\n NoLightmap\n )\n)\n.EndScript\n").unwrap();
    let on = "a_city_1/Vil1";
    let off = "a_city_1/SR1";
    let room = inputs("room").0.replace(on, off);
    let light = LightOptions {
        legacy_bugs: true,
        x87: true,
        sampling: Sampling::ExtraWide,
        ..Default::default()
    };
    // Serial Wine +bsp +light -extrawide, toggling each emitter separately.
    for (wall, arch, hashes) in [
        (on, on, [0x4ca94361ac45aa8a, 0xbe38d1d148c2c74e]),
        (off, on, [0xfc8d0f7821278fb5, 0x94bcc3c47d803798]),
        (on, off, [0xf245d9ebc20fef52, 0x89d20e61fd551955]),
        (off, off, [0x3f0fb946c4fb9b2b, 0x861b3cd7a95d6429]),
    ] {
        let door = include_str!("fixtures/door.inc")
            .replace("80 80 80", "77 78 79")
            .replace(on, wall);
        let patch = include_str!("fixtures/arch.inc").replace(on, arch);
        let source = room.clone() + door.trim_end().strip_suffix('}').unwrap() + &patch + "}\n";
        let entities = parse_map(source.as_bytes()).unwrap();
        for (format, expected) in [Format::V50, Format::V51].into_iter().zip(hashes) {
            let bsp = BspOptions {
                format,
                legacy_bugs: true,
                ..Default::default()
            };
            let bytes = compile_with_options(
                &entities,
                Some(&textures),
                Stages {
                    light: Some(light),
                    vis: None,
                },
                bsp,
            )
            .unwrap();
            assert_eq!(
                decoded_hash(decoded(&bytes)),
                expected,
                "{format:?} {wall} {arch}"
            );
            let relit = relight_with_options(&bytes, light, Some(&textures)).unwrap();
            assert_eq!(decoded_hash(decoded(&relit)), expected);
        }
    }
    // The top cap's forward fan has zero area. Its reverse contributes
    // 372 summed lightmap bytes in serial Wine +light -vol -radiosity 1.
    let door = include_str!("fixtures/door.inc").replace("80 80 80", "77 78 79");
    let mut curve = String::from("{\n");
    for (side, flags) in door
        .lines()
        .filter(|l| l.starts_with('('))
        .zip([8192, 0, 8192, 0, 32768, 32768])
    {
        curve.push_str(&format!("{side} 256 {flags} 0\n"));
    }
    let check_volume = |source: String, point_scale, radiosity, expected| {
        let light = LightOptions {
            point_scale,
            sampling: Sampling::Normal,
            volume: Some(shinemap::light::VolumeOptions {
                radiosity,
                ..Default::default()
            }),
            ..light
        };
        let bytes = compile_with_options(
            &parse_map(source.as_bytes()).unwrap(),
            Some(&textures),
            Stages {
                light: Some(light),
                vis: None,
            },
            BspOptions {
                format: Format::V51,
                legacy_bugs: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(decoded_hash(decoded(&bytes)), expected);
        let relit = relight_with_options(&bytes, light, Some(&textures)).unwrap();
        assert_eq!(decoded_hash(decoded(&relit)), expected);
    };
    let source = room.clone() + door.trim_end().strip_suffix('}').unwrap() + &curve + "}\n}\n";
    check_volume(source, 1., 1, 0xa0e7a5f700784703);

    // At 1000 units 004642f0 splits the winding and suppresses the
    // extra point light. These inline controls have a zero surface normal.
    let wide = room
        .replace("( 144 ", "( 1250 ")
        .replace("( 160 ", "( 1266 ")
        + "{\n\"classname\" \"func_wall\"\n\"origin\" \"16 16 16\"\n";
    for (params, hashes) in [
        ("", [0x2c7889803a6850a6, 0xc3181c83b20ce5fd]),
        (
            "Params (\n Cull = None\n )\n",
            [0xd10e80a4353718d2, 0x70139bf98b169f43],
        ),
    ] {
        fs::write(effects.join("links.ses"), format!(
            ".StartScript\n.Effector '{on}' (\n {params} ShineMap (\n SurfLight = 55\n NoLightmap\n )\n)\n.EndScript\n"
        )).unwrap();
        for (end, expected) in [1047, 1048].into_iter().zip(hashes) {
            let body = curve.replace("( 112 ", &format!("( {end} "));
            check_volume(wide.clone() + &body + "}\n}\n", 1., 0, expected);
        }
    }
    // Serial Wine, world patches with fractional, oblique facets. The
    // flat patch discriminates reversing before vs after subdivision
    // (SLighting+10548: 41 vs 40). The twisted patch distinguishes a
    // full pass per side from alternating sides per facet (+11931: 61 vs 62).
    let gallery = room
        .replace("( 144 ", "( 2200 ")
        .replace("( 160 ", "( 2216 ");
    let flat = "\
( ( 48.25 32.125 51.375 -1 0 ) ( 56.8125 74.375 57.9375 -1 1 ) ( 65.375 116.625 64.5 -1 2 ) )
( ( 1068.9375 37.3125 63.6875 0 0 ) ( 1077.5 79.5625 70.25 0 1 ) ( 1086.0625 121.8125 76.8125 0 2 ) )
( ( 2089.625 42.5 76.0 1 0 ) ( 2098.1875 84.75 82.5625 1 1 ) ( 2106.75 127.0 89.125 1 2 ) )";
    let twisted = "\
( ( 48.250000 32.981812 54.412788 -1 0 ) ( 57.139216 75.231812 65.100288 -1 1 ) ( 66.028432 117.481812 67.537788 -1 2 ) )
( ( 1107.883500 38.169312 66.725288 0 0 ) ( 1116.772716 80.419312 83.975288 0 1 ) ( 1125.661932 122.669312 92.975288 0 2 ) )
( ( 2167.517000 43.356812 79.037788 1 0 ) ( 2176.406216 85.606812 102.850288 1 1 ) ( 2185.295432 127.856812 118.412788 1 2 ) )";
    for (controls, power, point, bounces, expected) in [
        (flat, 55, 1., 0, 0x7bffe1f34ad91927),
        (twisted, 67, 1., 0, 0x26fab42ec78e4e31),
        // Stronger emission makes the bounce change 11,471 lighting bytes.
        (flat, 320, 8., 0, 0x22a39578685b46c4),
        (flat, 320, 8., 1, 0x87656121c12b3776),
    ] {
        fs::write(effects.join("links.ses"), format!(
            ".StartScript\n.Effector '{on}' (\n Params (\n Cull = None\n )\n ShineMap (\n SurfLight = {power}\n )\n)\n.EndScript\n"
        )).unwrap();
        let patch = format!(
            "\n}}\n{{\npatchDef2\n{{\n{on}\n( 3 3 0 0 0 )\n(\n{controls}\n)\n}}\n}}\n}}\n{{"
        );
        check_volume(
            gallery.replace("\n}\n}\n{", &patch),
            point,
            bounces,
            expected,
        );
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY"]
fn original_caps_without_effector_image() {
    use shinemap::slv::{Format, update_objects_with_options};
    let dir = env::temp_dir().join(format!("shinemap-cap-uv-{}", std::process::id()));
    let textures = dir.join("Textures");
    let effects = dir.join("Effectors");
    fs::create_dir_all(&textures).unwrap();
    fs::create_dir(&effects).unwrap();
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let city = fs::read_dir(data.join("Textures"))
        .unwrap()
        .flatten()
        .find(|e| e.file_name().eq_ignore_ascii_case("a_city_1.stx"))
        .unwrap();
    fs::copy(city.path(), textures.join("a_city_1.stx")).unwrap();
    fs::write(
        effects.join("caps.ses"),
        ".StartScript\n.Effector 'a_city_1/Vil1' (\n ShineMap (\n NoLightmap\n )\n)\n.EndScript\n",
    )
    .unwrap();
    let room = inputs("room").0;
    let ends = [
        ("02", 8192, 32768, [0xb6d20c6f5d9f05d3, 0x80572d41a6284364]),
        ("03", 8192, 32768, [0xc7777897e19dd390, 0x39e9967f01af620f]),
        ("04", 8192, 32768, [0xd25945b55767d35a, 0x520b0fb0bb1059e1]),
        ("12", 8192, 32768, [0x57c724790a4dc90e, 0x2f863fda2b61209d]),
        ("15", 8192, 32768, [0xf59d56f2406a2930, 0x1346eb268c56cc77]),
        ("34", 8192, 32768, [0x59b3e7d664df7b2d, 0xd83080a1c6829a4e]),
        ("02", 8192, 262144, [0x523348a3f892a963, 0x50e3660ecfef347c]),
        ("14", 8192, 262144, [0xbedfc777ae6817e7, 0xab28e12925d84938]),
        ("15", 8192, 262144, [0xc10037043b2a7770, 0x5bd55b1cebfdc6cf]),
        ("25", 8192, 262144, [0xb432271f1753e488, 0x0de5ed147d7be7a7]),
        (
            "0123",
            16384,
            32768,
            [0x98fc76d1ace5c5d2, 0x2006df1d504eec25],
        ),
        (
            "0145",
            16384,
            32768,
            [0x6e8c4b869d4b23a6, 0x5e8b7332d02888e1],
        ),
        (
            "2345",
            16384,
            32768,
            [0x5748884da5e97ec5, 0x09f222e54812377a],
        ),
        ("", 0, 32768, [0xfa6b01d6f857f664, 0x642254d57a486aab]),
        // A vault uses two corners followed by one rounded side.
        ("012", 8192, 32768, [0x689047013542857b, 0x6bc0de8d6c91b078]),
        ("234", 8192, 32768, [0x12fe91693f238274, 0xc8568833b685d0cf]),
        ("451", 8192, 32768, [0x3ada1b8a5b6a0b02, 0x33e3797a0f25b435]),
        (
            "012",
            8192,
            262144,
            [0x2e2cc44d2a59bb3f, 0x5cadf683ee75fd1c],
        ),
        (
            "450",
            8192,
            262144,
            [0x52353252cee86923, 0x8ff98040cbf58e68],
        ),
        (
            "2345",
            16384,
            262144,
            [0xfcb43329e0cc80ee, 0x2d8a62fa15d38fe5],
        ),
        (
            "0145",
            16384,
            262144,
            [0x8d5ba80b362627ba, 0xd536ca3eefe790e1],
        ),
        (
            "0123",
            16384,
            262144,
            [0xa7ab278ccd70492a, 0x800aa0e733084d29],
        ),
    ];
    let all_sides = [
        ("02", 8192, 32768, [0xdb665601dfdb0763, 0xf2831b8e5f4add68]),
        ("14", 8192, 32768, [0x3576f0703d9b0f44, 0x969e623cd249e1e7]),
        // The off-plane lateral control leaves deferred edge 19 in lightmap U.
        ("25", 8192, 32768, [0x57caa19a7ae1142c, 0xb402d206468865cf]),
        ("012", 8192, 32768, [0x9f5f28e32efb80b6, 0x2e5636d54ad43339]),
        ("451", 8192, 32768, [0xad53bfd7b4350cce, 0x33596b030813d201]),
        (
            "12345",
            8192,
            32768,
            [0x098aa2b97947de6a, 0x0f506b244f80e639],
        ),
        (
            "01234",
            8192,
            32768,
            [0xf66b3a3418b19fcc, 0x2e1ef8dee672202f],
        ),
        (
            "01245",
            16384,
            32768,
            [0xedc8e3dea387a0b9, 0x3b9f83a9ffe8de8e],
        ),
    ];
    let sheared = [
        ("02", 8192, 32768, [0xa1652d83a0d8ebda, 0x387ed12b92b5fc1d]),
        ("13", 8192, 32768, [0x37517a17312bd3d8, 0x521e7a1ec1f141d7]),
        ("24", 8192, 32768, [0x1dc8c5011a88d33b, 0xc8ccea6270621a70]),
        ("04", 8192, 32768, [0x11f9bcd11cf4803c, 0x195489c5c26c6b57]),
        ("012", 8192, 32768, [0x0a4a479fc7c63367, 0x524eeb1c9152ca6c]),
        (
            "0123",
            16384,
            32768,
            [0x6afcbfcac59ffbe8, 0x81696234f6ae529f],
        ),
        ("", 0, 32768, [0xad1937ee047f3004, 0x6b89cbbc8559edb7]),
        (
            "012",
            8192,
            262144,
            [0x55de53e2ac5bf634, 0x46415b6dcf665a4f],
        ),
        (
            "0123",
            16384,
            262144,
            [0xc91f8b26d4d7f9e7, 0x63b0a2115418a054],
        ),
    ];
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Shape {
        Box,
        Shear,
        Taper,
        Rotate,
        Both,
    }
    use Shape::{Both, Rotate, Taper};
    let transformed = [
        (
            Taper,
            ("450", 8192, 32768, [0xe3854bd23f662fd4, 0x22b9dd96fba20faf]),
        ),
        (
            Taper,
            (
                "0145",
                16384,
                32768,
                [0x361731703a330dc9, 0x43e55cbd99314eea],
            ),
        ),
        (
            Taper,
            (
                "2345",
                16384,
                32768,
                [0xd8ed11ff7affeda5, 0x24ec5b8a0edd8602],
            ),
        ),
        (
            Taper,
            (
                "2345",
                16384,
                262144,
                [0xd9be2f0b70c579f9, 0x8f0e7fcef682974a],
            ),
        ),
        (
            Rotate,
            (
                "0123",
                16384,
                32768,
                [0x1679ea848092fcaf, 0xa9ff330d8c2bba8c],
            ),
        ),
        (
            Both,
            (
                "0123",
                16384,
                32768,
                [0x710277669a91265e, 0x4d2009e6c966631a],
            ),
        ),
        (
            Both,
            (
                "0145",
                16384,
                32768,
                [0x4a1ac92a4e18bd05, 0xb1374a6557a5ca09],
            ),
        ),
    ];
    for (lateral, shape, (body, mark, cap, hashes)) in ends
        .into_iter()
        .map(|case| (false, Shape::Box, case))
        .chain(all_sides.into_iter().map(|case| (true, Shape::Box, case)))
        .chain(sheared.into_iter().map(|case| (true, Shape::Shear, case)))
        .chain(
            transformed
                .into_iter()
                .map(|(shape, case)| (true, shape, case)),
        )
    {
        let mut entities = parse_map(room.as_bytes()).unwrap();
        let mut brush = parse_map(include_bytes!("fixtures/door.inc")).unwrap()[0]
            .brushes
            .remove(0);
        for (i, face) in brush.iter_mut().enumerate() {
            match shape {
                Shape::Box => {
                    for point in &mut face.points {
                        for (coordinate, extent) in point.iter_mut().zip([112., 128., 144.]) {
                            if *coordinate == 112. {
                                *coordinate = extent;
                            }
                        }
                    }
                }
                Shape::Shear => {
                    for point in &mut face.points {
                        point[0] += point[1] - 48.;
                    }
                }
                Taper | Rotate | Both => {
                    let ids = [
                        [0, 2, 4],
                        [1, 5, 3],
                        [0, 4, 1],
                        [2, 3, 6],
                        [0, 1, 2],
                        [4, 6, 5],
                    ];
                    face.points = ids[i].map(|id| {
                        let h = (id >> 2) as f32;
                        let taper = if shape == Rotate { 0. } else { h };
                        let x = (if id & 1 == 0 { -1. } else { 1. }) * (30. - 10. * taper);
                        let y = (if id & 2 == 0 { -1. } else { 1. }) * (25. - 5. * taper);
                        let (x, y) = if shape == Taper {
                            (x, y)
                        } else {
                            ((4. * x - 3. * y) / 5., (3. * x + 4. * y) / 5.)
                        };
                        [80. + x, 80. + y, 48. + 64. * h]
                    });
                }
            }
            let side = b'0' + i as u8;
            let flag = if body.len() == 3 && body.as_bytes()[2] == side {
                16384
            } else if body.as_bytes().contains(&side) {
                mark
            } else if !lateral && body.bytes().any(|b| (b - b'0') / 2 == i as u8 / 2) {
                0
            } else {
                cap
            };
            face.overrides = Some([256, flag, 0]);
        }
        entities[0].brushes.push(brush);
        for (format, expected) in [Format::V50, Format::V51].into_iter().zip(hashes) {
            let bsp = BspOptions {
                format,
                legacy_bugs: true,
                ..Default::default()
            };
            let bytes =
                compile_with_options(&entities, Some(&textures), Stages::default(), bsp).unwrap();
            assert_eq!(
                decoded_hash(decoded(&bytes)),
                expected,
                "{format:?} {body} {cap} lateral={lateral} {shape:?}"
            );
            assert_eq!(
                update_objects_with_options(&bytes, &entities, Some(&textures), bsp)
                    .unwrap()
                    .bytes,
                bytes
            );
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY"]
fn original_curve_and_explicit_patch_order() {
    use shinemap::slv::{Format, update_objects_with_options};
    let textures =
        PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap()).join("Textures");
    let room = inputs("room").0;
    let door = include_str!("fixtures/door.inc");
    let brush = &door[door.rfind("\n{\n(").unwrap() + 1..door.rfind('}').unwrap()];
    let detail = brush.replace("1 1\n", "1 1 134217729 0 0\n");
    let mut curve = brush.replace("1 1\n", "1 1 256 0 0\n");
    for i in [2, 0] {
        let at = curve.match_indices("256 0 0").nth(i).unwrap().0;
        curve.replace_range(at..at + 7, "256 8192 0");
    }
    let patch = include_str!("fixtures/arch.inc");
    for (curve_first, no_detail, hashes) in [
        (false, false, [0xeb6dee9d85cd3bd4, 0x5ed9e3cf88ff3490]),
        (true, false, [0xe738dc44dd9f1004, 0x7664cd3c2e147510]),
        (false, true, [0x36ed261a97eddaa6, 0xdc6274ae169f643c]),
        (true, true, [0x5d03a50d960d3fb6, 0xf9e96394c124dee4]),
    ] {
        let mut grids = [patch, curve.as_str()];
        if curve_first {
            grids.reverse();
        }
        let source = format!(
            "{room}{{\n\"classname\" \"func_door\"\n\"origin\" \"77 78 79\"\n{detail}{}{}{brush}}}\n",
            grids[0], grids[1]
        );
        let entities = parse_map(source.as_bytes()).unwrap();
        for (format, expected) in [Format::V50, Format::V51].into_iter().zip(hashes) {
            let bsp = BspOptions {
                format,
                no_detail,
                legacy_bugs: true,
                ..Default::default()
            };
            let bytes = compile_with_options(
                &entities,
                Some(&textures),
                Stages {
                    light: None,
                    vis: None,
                },
                bsp,
            )
            .unwrap();
            assert_eq!(decoded_hash(decoded(&bytes)), expected);
            let update = |map: &[_]| update_objects_with_options(&bytes, map, Some(&textures), bsp);
            assert_eq!(update(&entities).unwrap().bytes, bytes);
            let mut swapped = entities.clone();
            swapped.last_mut().unwrap().patch_brush_counts[0] = if curve_first { 1 } else { 2 };
            assert!(update(&swapped).is_err());
        }
    }
}

fn mixed_models(source: &str) -> Vec<shinemap::map::Entity<'_>> {
    let mut entities = parse_map(source.as_bytes()).unwrap();
    let mut door = parse_map(include_bytes!("fixtures/door.inc"))
        .unwrap()
        .remove(0);
    let marked = |contents| {
        let mut brush = door.brushes[0].clone();
        for side in &mut brush {
            side.overrides = Some([contents, 0, 0]);
        }
        brush
    };
    let mut button = door.clone();
    button.properties = vec![(b"classname", b"func_button")];
    button.brushes.insert(0, marked(0x01000000));
    button.brushes.push(marked(32));
    button.patches = entities[0].patches.clone();
    button.patch_brush_counts.push(2);
    let detail = marked(0x08000001);
    door.brushes.insert(0, detail);
    door.patches = button.patches.clone();
    for point in &mut door.patches[0].points {
        point[2] = point[1];
    }
    door.patch_brush_counts.push(1);
    entities.extend([door, button]);
    entities
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY"]
fn original_sloped_fog_fragments_and_translated_pivots() {
    use shinemap::slv::{Format, update_objects_with_options};
    let textures =
        PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap()).join("Textures");
    let (source, stages, options) = inputs("mistx");
    for (axis, height, band, hashes) in [
        (1, "89.625", false, [0x1fc69dec2385e4d8, 0xaa7379b43170ca38]),
        (0, "71.75", false, [0x08db985c25431dd3, 0xbbbff2668a2eb471]),
        // The v50 upper fragment crosses the lower plane again. The v51
        // hash substitutes valid side 5 for Wine's -379 at SFog+68.
        (1, "89.625", true, [0xb9e14d08fbfd8652, 0x5f90542f92ba9e57]),
        (0, "71.75", true, [0x52535b3bf57f7519, 0x3c1ba228e22ec3f8]),
    ] {
        let source = source.replace(" 72 )", &format!(" {height} )"));
        let mut entities = mixed_models(&source);
        if band {
            for point in &mut entities[0].brushes.last_mut().unwrap()[4].points {
                point[2] = 51.25;
            }
        }
        for p in &mut entities[0].patches[0].points {
            p[2] = (f64::from(p[axis]) + (f64::from(p[1 - axis]) - 80.) * 0.065 + 0.125) as f32;
        }
        for (key, value) in &mut entities[2].properties {
            if *key == b"origin" {
                *value = b"77 78 79";
            }
        }
        for face in &mut entities[3].brushes[0] {
            for p in &mut face.points {
                for (x, shift) in p.iter_mut().zip([7., -9., 5.]) {
                    *x += shift;
                }
            }
        }
        for (format, expected) in [Format::V50, Format::V51].into_iter().zip(hashes) {
            let bsp = BspOptions {
                format,
                no_water: axis == 1,
                no_tjunctions: axis == 0,
                ..options
            };
            let bytes = compile_with_options(&entities, Some(&textures), stages, bsp).unwrap();
            assert_eq!(decoded_hash(decoded(&bytes)), expected, "{format:?} {axis}");
            let update =
                update_objects_with_options(&bytes, &entities, Some(&textures), bsp).unwrap();
            assert_eq!(update.bytes, bytes);
        }
    }
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY"]
fn original_fog_split_with_two_mixed_models() {
    use shinemap::slv::{Format, update_objects_with_options};
    let textures =
        PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap()).join("Textures");
    let (source, stages, options) = inputs("mistx");
    let entities = mixed_models(&source);
    // Serial Wine +bsp: v50 overwrites the world patch endpoint; v51 pads the seam.
    for (format, no_detail, no_water, expected) in [
        (Format::V50, false, false, 0x248f4dde3b7250f8),
        (Format::V51, false, false, 0x73197f880c25f137),
        (Format::V50, true, false, 0xe84639275040a6bc),
        (Format::V51, true, false, 0xa7379aed27cdeb74),
        (Format::V50, false, true, 0xdd0044071ba5963e),
        (Format::V51, false, true, 0x3e0933ba3e04bf76),
    ] {
        let bsp = BspOptions {
            format,
            no_detail,
            no_water,
            ..options
        };
        let bytes = compile_with_options(&entities, Some(&textures), stages, bsp).unwrap();
        assert_eq!(decoded_hash(decoded(&bytes)), expected, "{format:?}");
        let update = |map: &[_]| update_objects_with_options(&bytes, map, Some(&textures), bsp);
        assert_eq!(update(&entities).unwrap().bytes, bytes);
        let mut changed = entities.clone();
        let (first, second) = changed.split_at_mut(3);
        std::mem::swap(&mut first[2].patches, &mut second[0].patches);
        assert!(update(&changed).is_err_and(|e| e.contains("model *1: patch controls")));
    }
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY"]
fn original_mixed_curve_flags() {
    use shinemap::slv::Format;
    let textures =
        PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap()).join("Textures");
    for (shape, side, flags, hashes) in [
        ("arc02", 0, 0x6000, [0xf7895fa52f4a80d0, 0x0acc445ea84a9c02]),
        ("arc02", 0, 0xa000, [0x1e0a202d36f8d4e9, 0x8d910e59e0c5ac85]),
        (
            "arc02",
            5,
            0x48000,
            [0x675bf1e6ac2a49e8, 0x46479f275e38d060],
        ),
        (
            "arc0123",
            5,
            0x148000,
            [0x48e623249589aea9, 0x1141feb4a1ee3fa4],
        ),
    ] {
        let source = inputs(shape).0;
        let mut entities = parse_map(source.as_bytes()).unwrap();
        entities[0].brushes.last_mut().unwrap()[side].overrides = Some([256, flags, 0]);
        for (format, expected) in [Format::V50, Format::V51].into_iter().zip(hashes) {
            let bsp = BspOptions {
                format,
                legacy_bugs: true,
                ..Default::default()
            };
            let output =
                compile_with_options(&entities, Some(&textures), Stages::default(), bsp).unwrap();
            assert_eq!(
                decoded_hash(decoded(&output)),
                expected,
                "{shape} {flags:#x} {format:?}"
            );
        }
    }
}

fn deathmatch_bend() -> String {
    let mut source = divided_curve("arc02")
        .replace("info_player_start", "info_player_deathmatch")
        .replace("\"80 80 80\"", "\"48 120 80\"\n\"angle\" \"-45\"");
    source += "\n{\n\"classname\" \"light\"\n\"origin\" \"80 80 120\"\n\"light\" \"300\"\n}\n";
    source
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY"]
fn original_lit_deathmatch_bend() {
    use shinemap::{light::VolumeOptions, slv::Format};
    let textures =
        PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap()).join("Textures");
    let source = deathmatch_bend();
    let entities = parse_map(source.as_bytes()).unwrap();
    for (format, expected) in [
        (Format::V50, 0x4fc6f96dee48e932),
        (Format::V51, 0x03486d287969a699),
    ] {
        let bsp = BspOptions {
            format,
            legacy_bugs: true,
            ..Default::default()
        };
        let mut light = LightOptions {
            legacy_bugs: true,
            x87: true,
            ..Default::default()
        };
        match format {
            Format::V50 => light.sampling = Sampling::ExtraWide,
            Format::V51 => {
                light.volume = Some(VolumeOptions {
                    radiosity: 2,
                    ..Default::default()
                })
            }
        }
        let stages = Stages {
            vis: Some(Default::default()),
            light: Some(light),
        };
        let output = compile_with_options(&entities, Some(&textures), stages, bsp).unwrap();
        assert_eq!(decoded_hash(decoded(&output)), expected, "{format:?}");
    }
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY"]
fn original_curves_with_exact_vis() {
    use shinemap::slv::{Format, build_portals_with_options};
    let textures =
        PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap()).join("Textures");
    for (name, hashes) in [
        ("curveb", [0xb18af35a018602e0, 0xcff78bff6d79ec40]),
        ("arcpivot", [0x2d0a55a15babb2fa, 0x773293fd942de8b0]),
        ("arc02", [0xaa695e0cd26274df, 0x63a0970046221bdd]),
        ("invpipe", [0x589fd9cd0c261627, 0xb9900469b94788f0]),
    ] {
        let source = divided_curve(name);
        let entities = parse_map(source.as_bytes()).unwrap();
        for (format, expected) in [Format::V50, Format::V51].into_iter().zip(hashes) {
            let bsp = BspOptions {
                format,
                legacy_bugs: true,
                ..Default::default()
            };
            let world = build_portals_with_options(&entities, Some(&textures), bsp).unwrap();
            let (text, hash) = match format {
                Format::V50 => (world.portal_file().unwrap(), 0x53825b7c8bb09d44),
                Format::V51 => (world.sprt_file().unwrap(), 0x0c253eca29c775bb),
            };
            assert_eq!(lump_hash(text.as_bytes()), hash, "{name} {format:?}");
            let stages = Stages {
                vis: Some(Default::default()),
                light: None,
            };
            let output = compile_with_options(&entities, Some(&textures), stages, bsp).unwrap();
            assert_eq!(
                decoded_hash(decoded(&output)),
                expected,
                "{name} {format:?}"
            );
        }
    }
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY"]
fn original_v51_compiler() {
    for (name, expected) in [
        ("v51arch", 0x9eea6b2db06df427),
        ("v51arcdoor", 0xfd389e27bec5afc7),
        ("v51arcpivot", 0x2b3895d2edbf4d39),
        ("v51arc02", 0xb028d0ba48408c42),
        ("v51arc0123", 0x9fb4f726cd4d439e),
        ("v51arc012345", 0x7d8afc98bf28f2ce),
        ("v51curveb", 0x6699885b14ad41eb),
        ("v51curvebendb", 0x83a63edbd4924b05),
        ("v51curved", 0x2ff2dbea2540d95b),
        ("v51curveone", 0xc1f63c355f9d6d8b),
        ("v51curvefour", 0xcb03335c15911a05),
        ("v51invbend", 0xe35986708ba8864a),
        ("v51invlast", 0x01f4a7a8d015022a),
        ("v51invpipe", 0x9873929d58f7e2fd),
        ("v51invball", 0x29bcab958b5726c8),
        ("v51caps0", 0xa65045f8f1ab70af),
        ("v51caps1", 0x7073fce27a2bda6c),
        ("v51caps2", 0x3a9fc442b9b9d82c),
        ("v51caps3", 0xb720df7393e5f86f),
        ("v51caps4", 0xcfc0ba21f10f1a4f),
        ("v51caps5", 0x3931f8197c81608c),
        ("v51caps012345", 0x3461f47bb12ad0a5),
        ("v51caparc0123s4", 0xb44cd32e40e542a0),
        ("v51caparc0123s5", 0x743887beddc915d8),
        ("v51caparc0123s45", 0x366522fde2cd4d1c),
        ("v51caparc0145s23", 0x73e8fb99c456231c),
        ("v51caparc2345s01", 0x89d82aa6b7041205),
        ("v51caparc02s4", 0xf49779b008871714),
        ("v51caparc02s5", 0x396d9a2aacfbeef4),
        ("v51caparc04s23", 0x546872f768bcd2e7),
        ("v51caparc24s01", 0x42fa24429d80f460),
        ("v51capvault02s4", 0x80830e82af947c1b),
        ("v51capvault02s5", 0xe0501fbd5b859e03),
        ("v51caparc0123s45b", 0x81fda3159b6f3276),
        ("v51caparc0145s23b", 0x956c16313aba4e6a),
        ("v51caparc2345s01b", 0x8156104ffb9652f9),
        ("v51caparc02s4b", 0x07b045a9698637d2),
        ("v51caparc02s5b", 0x8d05992a0b938648),
        ("v51caparc04s23b", 0xe01089f85dfb98fb),
        ("v51caparc24s01b", 0xf17e4fa0a0306a84),
        ("v51capvault02s4b", 0xbd2f5d03a8b90c30),
        ("v51capvault02s5b", 0x967019b2976759e4),
        ("v51caps012345b", 0x92275445fefef429),
        ("v51vault02", 0x6cf8d02e8f6faed2),
        ("v51vault03", 0xf52b9d9e90840632),
        ("v51vault04", 0x19b67772ef4b6b1a),
        ("v51vault05", 0x4e66706e0b0933ba),
        ("v51vault20", 0x6781d79d8f6072b6),
        ("v51vault21", 0x5198d18ccd4ead96),
        ("v51vault24", 0xa4d085a0adb10fd6),
        ("v51vault25", 0x8bf63400e8391936),
        ("v51vault40", 0xc4468ea1a9d8f86a),
        ("v51vault41", 0xc9b8e9c8c7e2160a),
        ("v51vault42", 0xb4e734f4a1874c82),
        ("v51vault43", 0x7e98ff7572e73562),
        ("v51dome", 0xa032afa20a21886b),
        ("v51domedown", 0x3b808e12d493818b),
        ("v51domex", 0x8029cfa2a1f561e7),
        ("v51domexneg", 0x1647c2f0de554c87),
        ("v51domey", 0x5527f1903c84d6bc),
        ("v51domeyneg", 0xd6b981f21b2b1adc),
        ("v51adome", 0x535f6d0dae69a951),
        ("v51adomedown", 0x685bae47a851c778),
        ("v51adomex", 0x2a6602a1997782b8),
        ("v51adomexneg", 0x1df0f80a67cb14b8),
        ("v51adomey", 0x93de88696876c36e),
        ("v51adomeyneg", 0x40f28cebb8557e6e),
        ("v51widedome", 0x238d0b44b1c38336),
        ("v51widedomex", 0x7e0a57178b7776fb),
        ("v51widedomey", 0x90b00cbb16215fb5),
        ("v51oval", 0x773c82d5065cece4),
        ("v51pipex", 0x4f09eab096bc21e5),
        ("v51pipey", 0xc6dd8c07ee4e8e1a),
        ("v51pipez", 0xdf33675c40d305b1),
        ("v51bendxz", 0x29710015976a794b),
        ("v51arc03", 0xacf8fcba568b523a),
        ("v51arc04", 0xc1439565a61a9512),
        ("v51arc05", 0x01d22ed9ac8dac4a),
        ("v51arc12", 0x7926e3cbfee8defa),
        ("v51arc13", 0x27a3f738bf1a9e02),
        ("v51arc14", 0x30b874b923446b8a),
        ("v51arc15", 0xe2cefb805a7713d2),
        ("v51arc24", 0x5f049f1774dde282),
        ("v51arc25", 0xb676207898504b3a),
        ("v51arc34", 0xcf42f19c7ec2dfe2),
        ("v51arc35", 0x7647c301e52c1742),
        ("v51arc0145", 0x6b1fed863e19044e),
        ("v51arc2345", 0x2fba39ff6e5cac0e),
        ("v51patchpivot", 0x4a1c71936ed850e6),
        ("v51joinedge", 0x8f597f48d0ae4e9e),
        ("v51joinpivot", 0xf4e545b3250e7ed1),
        ("v51skipjoin", 0xe10cae35d0a49d31),
        ("v51patchjoin", 0xb9bf7dbff0db0e37),
        ("v51flatjoin", 0xaa9a401a269ef790),
        ("v51patchbow", 0x72ec38f5e7258427),
        ("v51limitpatch", 0x8fd6f268eceb1301),
        ("v51farpatch", 0x485a8a473073b059),
        ("v51finepatch", 0xe4a4dd027ae685ff),
        ("v51skippatch", 0xf87aa8fa9d0e6f2a),
        ("v51nearpatch", 0x471239db32da4054),
        ("v51fogarch", 0x5e0522a73563104d),
        ("v51lampbake1", 0xa4176d2950438845),
        ("v51bow48l0", 0x457688a0d69f19d),
        ("v51bow48l1", 0x71bfff882d7464c6),
        ("v51bow64l0", 0x4b4210779c8aedf5),
        ("v51bow64l1", 0x8501a43acc8cbc8),
        ("v51bow80l0", 0x1c0cd1e634985320),
        ("v51bow80l1", 0x588844f5b7e379da),
        ("v51bow96l0", 0x2d2648066051c30c),
        ("v51bow96l1", 0xfcec48edd82df293),
        ("v51bow112l1", 0xd71632c6650d3909),
        ("v51bow128l0", 0xb279a7f1c69cc231),
        ("v51bow128l1", 0xa13ae6c2492c3431),
        ("v51light", 0x314445e49a1aaed6),
        ("v51extra", 0x6e1317057990ffd1),
        ("v51novert", 0xef5f1d87e199aabb),
        ("v51nogrid", 0xbc6a44aaa4eef7a5),
        ("v51neither", 0xf9f3f1cce4b515bc),
        ("v51noflare", 0x21b9c4b6c918fc87),
        ("v51nogridflare", 0x63799b50e7d591fa),
        ("v51novertpatch", 0xc48e2e7ffd77e39b),
        ("v51litmesh", 0x3212ae2267c3fa81),
        ("v51litangles", 0x5203a1b9400dd01d),
        ("v51litplayer", 0x4c1086f6ddfa9865),
        ("v51darkmesh", 0x54e91eaacba4326d),
        ("v51skipmesh", 0xf245dfbe7a17028c),
        ("v51nsmesh", 0x5e8e0df7d4626123),
        ("v51nsplayer", 0xfa4d8320e92a2892),
        ("v51nsbow", 0x71bfff882d7464c6),
        ("v51size8", 0x2aac5b27b86f72a6),
        ("v51size32", 0x7ed4747c13f75fc9),
        ("v51sizebow", 0x1918ec71addcbc27),
        ("v51size0", 0xdc1fad48e8a7dd14),
        ("v51size96", 0xcaf5a3a4932d3273),
        ("v51sty0", 0x47c64ccfbf33e6fa),
        ("v51sty1", 0x47c64ccfbf33e6fa),
        ("v51sty32", 0x3a2a08997e71ce9e),
        ("v51sty128", 0x4747793f7ba9f1bf),
        ("v51sty500", 0xe5a28ec79e44e2cf),
        ("v51dim", 0x83607a07269591b9),
        ("v51dim0", 0xf11026cd7495f65d),
        ("v51dim5", 0x83607a07269591b9),
        ("v51dim100", 0xa1d38549d546516d),
        ("v51wide", 0x146f05552e950929),
        ("v51border", 0x1faceff4d569cbe9),
        ("v51point", 0x1804db1d27a648e3),
        ("v51room", 0x496349920e89906d),
        ("v51editor", 0xd1ea923f846f4f1f),
        ("v51mixededitor", 0x6d8921389cc542f8),
        ("v51group", 0xb9dc08b744d7a9aa),
        ("v51emptygroup", 0x496349920e89906d),
        ("v51discard", 0x3d355db2291b0b1a),
        ("v51terrain", 0x34b73f910e4cd3bb),
        ("v51plain", 0x34b73f910e4cd3bb),
        ("v51marker", 0x34b73f910e4cd3bb),
        ("v51altmat", 0x3a5a70d6efde5095),
        ("v51otherterr", 0x4426aafe8c56cf96),
        ("v51twocell", 0x6bcd165caaf0fa98),
        ("v51terrshadow", 0x134d07e40e19b5bf),
        ("v51terrskip", 0x770ab565642f4317),
        ("v51terrmix", 0xfe73345e206b511f),
        ("v51terrlayers", 0x34b73f910e4cd3bb),
        ("v51mixed", 0x496349920e89906d),
        ("v51bendhall", 0x3cd4d57e84a71cc5),
        ("v51zigzag", 0xef5886c5c5b5d7a4),
        ("v51gauntlet", 0x5603b4c675ca9ae6),
        ("v51longhall", 0x7145969ce18891f5),
        ("v51door", 0xd1ea923f846f4f1f),
        ("v51pivot", 0x50104421a5e819ba),
        ("v51hinge", 0x76f4719ba2cdeaad),
        ("v51diagdoor", 0xca2e7768e3a5024),
        ("v51diagpair", 0xa0c3ffc307c5e651),
        ("v51diagthree", 0xe67827619710d2e2),
        ("v51tess64", 0x2398e78ef7ebe6ce),
        ("v51tess128", 0xce5534dee7f3d89b),
        ("v51tessdiag", 0x405938d124e702a2),
        ("v51tesspivot", 0x87fbbab1d85bcd26),
        ("v51tessdoor", 0x2a7bd93f00e067d),
        ("v51mesh", 0xeeebc655e9f075f6),
        ("v51angles", 0x7ad3f290fda3b474),
        ("v51player", 0x5acbc4bcf6685745),
        ("v51lampdoor", 0x9d450da27c61c740),
        ("v51doorlight1", 0x47c64ccfbf33e6fa),
    ] {
        check(name, expected);
    }
    // Applying -noflarelights to a previously lit door also clears its
    // existing style binding and removes the two switched style entries.
    if let Some(dir) = reference_dir("v51doorlight1") {
        let lit = fs::read(dir.join("v51doorlight1.slv")).unwrap();
        let textures =
            PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap()).join("Textures");
        let options = LightOptions {
            no_flare_lights: true,
            ..Default::default()
        };
        compare(
            "v51noflare",
            &relight_with_options(&lit, options, Some(&textures)).unwrap(),
            0x21b9c4b6c918fc87,
        );
    }
}

#[test]
#[ignore = "requires installed a_city_1.stx and T00.stx"]
fn original_layer_and_flare_directives() {
    let root = env::temp_dir().join(format!("shinemap-layers-{}", std::process::id()));
    let effects = root.join("Effectors");
    let textures = root.join("Textures");
    fs::create_dir_all(&effects).unwrap();
    fs::create_dir(&textures).unwrap();
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    for file in ["a_city_1.stx", "T00.stx"] {
        let entry = fs::read_dir(data.join("Textures"))
            .unwrap()
            .flatten()
            .find(|e| e.file_name().eq_ignore_ascii_case(file))
            .unwrap();
        fs::copy(entry.path(), textures.join(file)).unwrap();
    }
    let (room, mut stages, mut bsp) = inputs("room");
    bsp.legacy_bugs = true;
    stages.light = Some(shinemap::light::LightOptions {
        x87: true,
        ..Default::default()
    });
    let check = |src: &str, script: &str, hashes: [u64; 2]| {
        let entities = parse_map(src.as_bytes()).unwrap();
        fs::write(
            effects.join("flare.ses"),
            format!(".StartScript\nVersion (1.00)\n{script}\n.EndScript\n"),
        )
        .unwrap();
        for (format, expected) in [shinemap::slv::Format::V50, shinemap::slv::Format::V51]
            .into_iter()
            .zip(hashes)
        {
            let output = compile_with_options(
                &entities,
                Some(&textures),
                stages,
                BspOptions { format, ..bsp },
            )
            .unwrap();
            assert_eq!(
                decoded_hash(decoded(&output)),
                expected,
                "{format:?} {script}"
            );
        }
    };
    // ReadEffectorDirective distinguishes a single assignment word,
    // a verbatim block, an empty block and a missing argument.
    for (directive, hashes) in [
        (
            "SurfColor ( Red )",
            [0xd58986936753e7b6, 0xd9a5e6d5c2242b3e],
        ),
        (
            "SurfColor = 0.3 0.6 0.2",
            [0x643716b97949329b, 0x5f6662d05749bbf8],
        ),
        (
            "SurfColor (Red)\n SurfColor",
            [0x1e9d3f510e93e6f9, 0xa5fdbbc6238b4608],
        ),
        ("SurfLight ()", [0xbbd1c59608dc33d9, 0x7c0552b30dc0d0e2]),
        (
            "MapTexture (a_city_1/Vil1)",
            [0x600a0d2b01fd61bd, 0x2e475747d8ff69ec],
        ),
    ] {
        check(
            &room,
            &format!(
                ".Effector 'a_city_1/SR1' (\n ShineMap (\n SurfLight = 80\n {directive}\n )\n Layer '1' ( Map = a_city_1/SR1 )\n)"
            ),
            hashes,
        );
    }
    // Point effects accept Flare even without ClientEffect. Only the two
    // uninitialized v50 texture shifts were zeroed in the Wine references.
    let point = format!("{room}\n{{ classname map_effect clefname Probe origin \"80 80 64\" }}\n");
    let unlinked = [0x4745abbf156d8f89, 0x03bb5cfaab4ec16d];
    let default_flare = [0x7b14ef7ebb5c3519, 0x138baac8d2a9e545];
    let powered = [0x02320bd15c632a21, 0x138baac8d2a9e545];
    for (stage, hashes) in [
        (
            "ShineMap ( NoLightmap )",
            [0xee97c69e86674bb9, 0x87fc6f85175e787a],
        ),
        ("ClientEffect 'PolyBlend' ( Trace )", unlinked),
        ("Flare ( )", unlinked),
        ("Flare ( Flare = missing )", unlinked),
        ("Flare ( Flare = glow )", default_flare),
        (
            "ShineMap ( NoLightmap ) Flare ( Flare = glow )",
            default_flare,
        ),
        (
            "ShineMap ( SurfLight = 0 ) Flare ( Flare = glow )",
            default_flare,
        ),
        (
            "ShineMap ( SurfLight = 80 ) Flare ( Flare = glow )",
            powered,
        ),
        (
            "ShineMap ( SurfLight = 0.5 ) Flare ( Flare = glow )",
            powered,
        ),
        (
            "Flare ( Flare = glow RgbStyle 'Fixed' (0.9 0.5 0 0.5) ColorScale = 2 )",
            [0x556dd6d99032f78c, 0xf8b885fb31ace2cc],
        ),
    ] {
        check(
            &point,
            &format!(
                ".Effector 'glow' ( ClientEffect 'PolyBlend' ( Trace ) Layer '0' ( Map = a_city_1/Vil1 ) )\n.Effector 'Probe' (\n {stage}\n Layer '0' ( Map = a_city_1/SR1 )\n)"
            ),
            hashes,
        );
    }
    // Wine +bsp +light -threads 1. Different image dimensions expose the
    // winning layer and sequence in SVertexes even without a light source.
    let wall = room.replace("a_city_1/Vil1", "TestStone");
    let vil = [0xd88a6b58a4562119, 0xf05356235f8dbbee];
    let la = [0x31985d99aa2d1d51, 0xfd1d7a3b108b815e];
    let default = [0x365f19d5ff22af69, 0x64a7c07c7ebc9c9e];
    for (layer, hashes) in [
        ("Map = a_city_1/Vil1\n Map = a_city_1/La1", la),
        ("Map = a_city_1/La1\n Map = a_city_1/Vil1", vil),
        ("Map = a_city_1/Vil1\n Map", vil),
        ("Map (a_city_1/Vil1)", vil),
        ("Map 'a_city_1/Vil1'", vil),
        ("Bogus\n Map = a_city_1/Vil1", default),
        ("Map = a_city_1/Vil1\n Bogus\n Map = a_city_1/SR1", vil),
        ("Map = a_city_1/Vil1\n Map = $lightmap", default),
        ("Map = $lightmap\n )\n Layer '1' (\n Map = a_city_1/La1", la),
        (
            "Map = $Whiteimage\n )\n Layer '1' (\n Map = a_city_1/La1",
            default,
        ),
        (
            "Map = a_city_1/La1\n )\n Layer '1' (\n Map = a_city_1/Vil1",
            la,
        ),
        ("Sequence ( Maps = a_city_1/La1 )", la),
        (
            "Map = $lightmap\n Sequence ( Maps = a_city_1/La1 )",
            default,
        ),
        (
            "Map = $lightmap\n Sequence ( Maps = a_city_1/La1 )\n )\n Layer '1' (\n Map = a_city_1/Vil1",
            vil,
        ),
        (
            "Sequence ( Maps = a_city_1/La1\n Time )\n )\n Layer '1' (\n Map = a_city_1/Vil1",
            vil,
        ),
        (
            "Map = a_city_1/La1\n TexGen = Lightmap\n )\n Layer '1' (\n Map = a_city_1/Vil1",
            la,
        ),
        (
            "Map = a_city_1/La1\n TexType = Bump\n )\n Layer '1' (\n Map = a_city_1/Vil1",
            la,
        ),
        ("Sequence ( Maps = a_city_1/Vil#1_2 )", vil),
        ("Sequence ( Maps = a_city_1/Vil#1-2 )", vil),
        ("Sequence ( Maps = a_city_1/La#1.1 )", la),
        (
            "Sequence ( Maps = a_city_1/Vil1 )\n Sequence ( Maps = a_city_1/La1\n Time )",
            vil,
        ),
        (
            "Sequence ( Maps = a_city_1/Vil1 )\n Sequence ( Maps = a_city_1/La#2_1 )",
            vil,
        ),
        (
            "Sequence ( Maps = a_city_1/Vil1 )\n Sequence ( Maps = a_city_1/La1 )",
            la,
        ),
        ("Sequence ( Time = 2 Loop Maps = a_city_1/La1 )", la),
        (
            "Sequence ( Maps = a_city_1/Vil1\n Maps = a_city_1/La1 )",
            la,
        ),
        ("Sequence ( Bogus\n Maps = a_city_1/La1 )", default),
        (
            "Map = a_city_1/Vil1\n Sequence ( Maps = a_city_1/La1 )",
            vil,
        ),
        (
            "Sequence ( Maps = a_city_1/La1 )\n Map = a_city_1/Vil1",
            vil,
        ),
    ] {
        check(
            &wall,
            &format!(".Effector 'TestStone' (\n Layer '0' (\n {layer}\n )\n)"),
            hashes,
        );
    }
    let pane = inputs("filteralpha2").0;
    let opaque = [0x0e3e59c3cee6ae5b, 0x7da1adc4344a1f21];
    let half = [0xe0b4097f97d5067a, 0x369fec915a528d9c];
    let clear = [0x84ebf73b5dd759a1, 0xe6bbb93a120461eb];
    for (generator, hashes) in [
        ("AlphaGen 'Fixed' (.5)\n AlphaGen 'Wave' ()", opaque),
        (
            "AlphaGen 'Fixed' (.5)\n AlphaGen 'Wave' ( Type = Sin\n Level = 0.9\n Amp = 0.1\n Phase = 0\n Freq = 0.5\n Clamp\n )",
            opaque,
        ),
        (
            "AlphaGen 'Fixed' (.5)\n AlphaGen 'Wave' { Type = Triangle }",
            opaque,
        ),
        (
            "AlphaGen 'Fixed' (.5)\n AlphaGen 'Wave' ( Type = Unknown )",
            opaque,
        ),
        (
            "AlphaGen 'Fixed' (.5)\n AlphaGen 'Wave' ( Amp = Bad )",
            opaque,
        ),
        (
            "AlphaGen 'Fixed' (.5)\n AlphaGen 'Wave' ( Type = Sin\n Bogus = 1\n )\n AlphaGen 'Fixed' (.5)",
            half,
        ),
        ("AlphaGen 'Fixed' (.5)\n rgbGen 'Wave' ( Type = Sin )", half),
        ("AlphaGen 'Fixed' (.5)\n AlphaGen Wave", half),
        ("AlphaGen 'Fixed' ( .5px )", half),
        (
            "AlphaGen 'Fixed' ( 1.5 )",
            [0xdd3ec1fe73467028, 0x3fb45e25486cc846],
        ),
        (
            "AlphaGen 'Fixed' ( -0.5 )",
            [0x05468f5cdd2dc4a1, 0x41a75e5534dc80e7],
        ),
        ("AlphaGen 'Fixed' ( 0.5 )\n AlphaGen = Identity", opaque),
        ("AlphaGen 'Fixed' ( 0.5 )\n AlphaGen = Invalid", half),
        ("AlphaGen 'Fixed' ( 0.5 )\n AlphaGen = Fixed", clear),
        ("AlphaGen 'Fixed' ( 0.5 )\n AlphaGen 'Fixed'", opaque),
        (
            "AlphaGen 'Fixed' ( 0.25 )\n rgbGen 'Fixed' ( 1 1 1 .5 )",
            half,
        ),
        (
            "AlphaGen 'Fixed' ( 0.5 )\n rgbGen 'Fixed' (1 1 1 -.5)",
            clear,
        ),
        ("AlphaGen 'Fixed' ( 0.5 )\n rgbGen 'Fixed' (Red)", opaque),
    ] {
        check(
            &pane,
            &format!(
                ".Effector 'Probealpha' (
 ShineMap ( LFType = Alpha )
 Layer '0' (
 Map = a_city_1/Vil1
 {generator}
 )
)"
            ),
            hashes,
        );
    }
    // Both originals exited without an archive. Report the offending
    // effector instead of reproducing the original access violation.
    let entities = parse_map(pane.as_bytes()).unwrap();
    for bad in [
        "AlphaGen = Wave",
        "AlphaGen 'Wave'",
        "AlphaGen 'Wave' ( Bogus = 1 )",
        "AlphaGen 'Wave' ( Type )",
        "AlphaGen 'Wave' ( Level )",
        "AlphaGen (Wave)",
        "AlphaGen = Wave ( Type = Sin )",
        "rgbGen = Wave",
    ] {
        fs::write(effects.join("flare.ses"), format!(".StartScript\nVersion (1.00)\n.Effector 'Probealpha' (\n ShineMap ( LFType = Alpha )\n Layer '0' (\n Map = a_city_1/Vil1\n AlphaGen 'Fixed' (.5)\n {bad}\n )\n)\n.EndScript\n")).unwrap();
        for format in [shinemap::slv::Format::V50, shinemap::slv::Format::V51] {
            let error = compile_with_options(
                &entities,
                Some(&textures),
                stages,
                BspOptions { format, ..bsp },
            )
            .unwrap_err();
            assert!(
                error.contains("Wave") && error.to_ascii_lowercase().contains("probealpha"),
                "{bad}: {error}"
            );
        }
    }
    let automatic = [0xa44827cc4ff99756, 0x2dbc31933ad58643];
    let suppressed = [0x84b2dda320bce308, 0xd91042d4d27dc75b];
    let absent = [0x33257c9420e4f7c6, 0x106372f371b6189c];
    let no_layer = [0x62183956c99c0101, 0xff40ed31dcbc6526];
    let white_emission = [0x8adde18b5b298056, 0xb45294c8498f349e];
    let vil_emission = [0x600a0d2b01fd61bd, 0x2e475747d8ff69ec];
    for (prefix, expected) in [
        ("Bogus", no_layer),
        ("Bogus ( Map = a_city_1/Vil1 )", no_layer),
        ("Orient 'Layer' ( Map = a_city_1/Vil1 )", absent),
        ("Layer 'Params' ( Map = a_city_1/Vil1 )", vil_emission),
        ("Layer 'ShineMap' ( Map = a_city_1/Vil1 )", vil_emission),
        (
            "Layer '0' ( Map = a_city_1/Vil1 )\n Bogus",
            [0x84b1c057ff1bca61, 0xb65409072e057a86],
        ),
    ] {
        check(
            &room,
            &format!(
                ".Effector 'a_city_1/SR1' (\n {prefix}\n ShineMap ( SurfLight = 80 )\n Layer '1' ( Map = a_city_1/SR1 )\n)"
            ),
            expected,
        );
    }
    for suffix in ["", "Bogus", "Layer ( Map = $lightmap )"] {
        check(
            &room,
            &format!(".Effector 'a_city_1/SR1' (\n ShineMap ( SurfLight = 80 )\n {suffix}\n)"),
            white_emission,
        );
    }
    let offset = [0xf5aedca8e9d73cf3, 0x60f4877e3b942196];
    let red = [0xcbab2cce55daa6a2, 0x425d828984920207];
    let flare_script = |reference: &str, settings: &str| {
        format!(
            ".Effector 'glow' (
 ClientEffect 'PolyBlend' ( Trace )
 Layer '0' ( Map = a_city_1/Vil1 )
)
.Effector 'a_city_1/SR1' (
 ShineMap ( SurfLight = 80 )
 Flare (
 {reference}
 Offset = 4
 {settings}
 )
 Layer '0' ( Map = a_city_1/SR1 )
)"
        )
    };
    // Both directives write the explicit style on the flare record;
    // its automatic breakable style stays at 128.
    for (style, rgb, hashes) in [
        (7, "", [0x1973c17be2aaf977, 0xbbbc0b05dd1816b2]),
        (128, "", [0x4dac67918fb147d6, automatic[1]]),
        (
            7,
            "RgbStyle 'LightStyle' (9)",
            [0xd2eeafc2770fae31, 0x381bf7a06da3a888],
        ),
        (32, "RgbStyle 'LightStyle' (0)", automatic),
        (
            8,
            "RgbStyle 'Fixed' (Red)",
            [0x3a20151ff62f779a, 0x512fcc90b9aefdef],
        ),
    ] {
        let script = flare_script("Flare = glow", rgb).replace(
            "SurfLight = 80",
            &format!("SurfLight = 80 SurfLStyle = {style}"),
        );
        check(&room, &script, hashes);
    }
    for (reference, settings, hashes) in [
        ("", "NoBreakable", absent),
        ("Flare = missing", "NoBreakable", absent),
        ("Flare = glow", "Flare = a_city_1/Vil1", absent),
        ("Flare = glow", "NoBreakable", suppressed),
        (
            "Flare = glow",
            "NoLStyle\n NoBreakable",
            [automatic[0], suppressed[1]],
        ),
        (
            "Flare = glow",
            "RgbStyle 'LightStyle' (7)\n NoLStyle",
            [0x1973c17be2aaf977, 0x0fccef202bab6942],
        ),
        (
            "Flare = glow",
            "NoLStyle\n RgbStyle 'LightStyle' (7)",
            [automatic[0], 0x0fccef202bab6942],
        ),
        ("Flare = glow", "EmitType = NoBreakable", automatic),
        ("Flare = glow", "RgbStyle = Map", automatic),
        (
            "Flare = glow",
            "RgbStyle = Poly",
            [0x70877e1038b5a65d, 0x9d111684ff211df0],
        ),
        (
            "Flare = glow",
            "RgbStyle = Poly\n ColorScale = .3",
            [0x6801148cc55af308, 0x95eebd02f398e805],
        ),
        (
            "Flare = glow",
            "RgbStyle = Poly\n ColorScale = 2.1",
            [0xd0ee57497f640202, 0x5f9e2d28e1ac10db],
        ),
        (
            "Flare = glow",
            "RgbStyle 'Fixed' (.23 .42 .76 .65)\n ColorScale = .3",
            [0xd57a7086889b448a, 0x9538fd3ae1bec8e3],
        ),
        (
            "Flare = glow",
            "RgbStyle 'Fixed' (.23 .42 .76 1)\n ColorScale = .3",
            [0xc37651313adde449, 0x8102260bd289f934],
        ),
        ("Flare = glow", "ColorScale = 2", automatic),
        ("Flare = glow", "Bogus\n NoBreakable", automatic),
        ("Flare = glow", "NoBreakableFoo\n Offset = 9", suppressed),
        ("Flare = glow", "Offset = 9\n Offset", offset),
        ("Flare = glow", "Offset = 9\n Offset ()", offset),
        ("Flare = glow", "RgbStyle 'Fixed' (Red)\n RgbStyle", red),
        (
            "Flare = glow",
            "RgbStyle 'Fixed' (Red)\n Bogus\n RgbStyle = Identity",
            red,
        ),
    ] {
        check(&room, &flare_script(reference, settings), hashes);
    }
    // v51 +bsp +light -vol -radiosity 0 -threads 1. Only a resolved
    // flare suppresses the parent material's SurfLight area source.
    let mut volume = stages;
    volume.light.as_mut().unwrap().volume = Some(shinemap::light::VolumeOptions {
        radiosity: 0,
        ..Default::default()
    });
    let entities = parse_map(room.as_bytes()).unwrap();
    // Relight an existing breakable flare after changing its SES. The
    // old automatic style must not survive NoBreakable or v51 NoLStyle.
    let write_flare = |style, flags| {
        let script = flare_script("Flare = glow", flags).replace(
            "SurfLight = 80",
            &format!("SurfLight = 80 SurfLStyle = {style}"),
        );
        fs::write(
            effects.join("flare.ses"),
            format!(".StartScript\nVersion (1.00)\n{script}\n.EndScript\n"),
        )
        .unwrap();
    };
    for (format, opts, expected) in [
        (
            shinemap::slv::Format::V50,
            stages,
            [0x80512c15dda4ffd9, 0x0b05bd04ef95823b],
        ),
        (shinemap::slv::Format::V51, stages, [0x995ec2236bb17e36; 2]),
        (shinemap::slv::Format::V51, volume, [0x08adf4b0f1c56409; 2]),
    ] {
        write_flare(7, "");
        let input = compile_with_options(
            &entities,
            Some(&textures),
            stages,
            BspOptions { format, ..bsp },
        )
        .unwrap();
        let light = LightOptions {
            legacy_bugs: true,
            ..opts.light.unwrap()
        };
        for (flags, hash) in ["NoBreakable", "NoLStyle"].into_iter().zip(expected) {
            write_flare(11, flags);
            let lit = relight_with_options(&input, light, Some(&textures)).unwrap();
            assert_eq!(decoded_hash(decoded(&lit)), hash, "{format:?} {flags}");
        }
        if format == shinemap::slv::Format::V51 && light.volume.is_none() {
            let disabled = LightOptions {
                no_flare_lights: true,
                ..light
            };
            let fresh = compile_with_options(
                &entities,
                Some(&textures),
                Stages {
                    light: Some(disabled),
                    vis: None,
                },
                BspOptions { format, ..bsp },
            )
            .unwrap();
            assert_eq!(decoded_hash(decoded(&fresh)), 0xf53ac03560cba8de);
            let relit = decoded(&relight_with_options(&input, disabled, Some(&textures)).unwrap());
            assert_eq!(
                &relit[b"SSurfaces".as_slice()][6 * 136 + 128..7 * 136],
                &[7, 0, 0, 0, 0, 0, 0, 0]
            );
        }
    }
    for (reference, settings, expected) in [
        ("Flare = glow", "", 0xa34302ede95ac4e8),
        ("Flare = glow", "NoLStyle", 0xa3c7c82cd6621c83),
        ("Flare = glow", "NoBreakable", 0xa3c7c82cd6621c83),
        ("", "NoBreakable", 0x7f54f3e26bc9c067),
        ("Flare = missing", "NoBreakable", 0x7f54f3e26bc9c067),
        (
            "Flare = glow",
            "RgbStyle 'LightStyle' (7)",
            0xf59b347e27bb8855,
        ),
    ] {
        let script = flare_script(reference, settings);
        fs::write(
            effects.join("flare.ses"),
            format!(".StartScript\nVersion (1.00)\n{script}\n.EndScript\n"),
        )
        .unwrap();
        let output = compile_with_options(
            &entities,
            Some(&textures),
            volume,
            BspOptions {
                format: shinemap::slv::Format::V51,
                ..bsp
            },
        )
        .unwrap();
        assert_eq!(decoded_hash(decoded(&output)), expected, "{script}");
    }
    // Serial Wine, with automatic styles disabled so the static atlas
    // captures both fractional power and the offset along a tilted normal.
    let tilted = room.replace(
        "( 0 0 144 ) ( 1 0 144 ) ( 0 1 144 )",
        "( 0 0 128.375 ) ( 128 0 144.8125 ) ( 0 128 134.1875 )",
    );
    // Clip the ceiling to five vertices. At offset 7.12 rounding
    // normal.y * offset before addition changes the stored flare origin.
    let clipped = tilted.replace(
        "\n}\n}\n{",
        "
}
{
( 0 0 0 ) ( 0 1 0 ) ( 0 0 1 ) a_city_1/Vil1 0 0 0 1 1
( 0 0 0 ) ( 0 0 1 ) ( 1 0 0 ) a_city_1/Vil1 0 0 0 1 1
( 0 0 0 ) ( 1 0 0 ) ( 0 1 0 ) a_city_1/Vil1 0 0 0 1 1
( 0 0 160 ) ( 0 1 160 ) ( 1 0 160 ) a_city_1/Vil1 0 0 0 1 1
( 134.25 0 0 ) ( 134.25 0 1 ) ( 0 134.25 0 ) a_city_1/Vil1 0 0 0 1 1
}
}
{",
    );
    // Both horizontal coordinate sums are 367.875. Reloading 1/5 as
    // float raises only the Y center by one unit in the last place.
    let reciprocal = clipped.replace("134.25", "63.875");
    for (source, power, offset, hashes) in [
        (
            &reciprocal,
            "80",
            "1.75",
            [0x2192c27c0afb646e, 0x4b284ce12b7f79db, 0x06eed4f074b53925],
        ),
        (
            &clipped,
            "80",
            "7.12",
            [0xed9b5dbf6f6d75e6, 0x65bb37caeda91261, 0x4fb25fc048982c27],
        ),
        (
            &room,
            "1.75",
            "4",
            [0x3ae4805f9e858801, 0x1f6346f124a05624, 0x5f289746633a38fc],
        ),
        (
            &tilted,
            "80",
            "1.75",
            [0x5c8fb5eadff5179c, 0xce4766c879fd801f, 0x8dd2b9ca0a72c2ea],
        ),
        (
            &tilted,
            "80",
            "13.65",
            [0x5df20b14efcd2c4c, 0x2b4a4012fc43a227, 0x71821a5d7ee7d538],
        ),
    ] {
        let script = flare_script(
            "Flare = glow",
            "NoBreakable\n ColorScale = 0.7\n RgbStyle 'Fixed' (0.25 0.6 1 0.5)",
        )
        .replace("SurfLight = 80", &format!("SurfLight = {power}"))
        .replace("Offset = 4", &format!("Offset = {offset}"));
        check(source, &script, [hashes[0], hashes[1]]);
        let bytes = compile_with_options(
            &parse_map(source.as_bytes()).unwrap(),
            Some(&textures),
            volume,
            BspOptions {
                format: shinemap::slv::Format::V51,
                ..bsp
            },
        )
        .unwrap();
        assert_eq!(decoded_hash(decoded(&bytes)), hashes[2]);
        let relit = relight_with_options(&bytes, volume.light.unwrap(), Some(&textures)).unwrap();
        assert_eq!(decoded_hash(decoded(&relit)), hashes[2]);
    }
    // Missing T00 produced nonfinite coordinates in Wine. Keep the
    // deterministic 64-unit projection and do not select a later layer.
    fs::remove_file(textures.join("T00.stx")).unwrap();
    check(
        &wall,
        ".Effector 'TestStone' ( Layer '0' ( Map = $Whiteimage ) Layer '1' ( Map = a_city_1/La1 ) )",
        default,
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "requires installed a_city_1.stx"]
fn original_params_and_ini_boundaries() {
    let root = env::temp_dir().join(format!("shinemap-params-{}", std::process::id()));
    let effects = root.join("Effectors");
    let textures = root.join("Textures");
    fs::create_dir(&root).unwrap();
    fs::create_dir(&effects).unwrap();
    fs::create_dir(&textures).unwrap();
    let data = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let city = fs::read_dir(data.join("Textures"))
        .unwrap()
        .flatten()
        .find(|e| e.file_name().eq_ignore_ascii_case("a_city_1.stx"))
        .unwrap();
    fs::copy(city.path(), textures.join("a_city_1.stx")).unwrap();
    fs::write(
        root.join("room.map"),
        inputs("room").0.replace("a_city_1/Vil1", "TestStone"),
    )
    .unwrap();
    // Wine +bsp -threads 1. MapTexture after Params must survive
    // termination of the preceding block in both versions.
    let plain = [0x51d51d0f928eb996, 0x0a33dcd012af1b65];
    let tess = [0xddb2666c666a9cb4, 0x6ce33f7a34fabb9b];
    let small = [0x4a25fcd690ec075e, 0x14dfdbdda6471cc5];
    for (params, ini, hashes) in [
        ("Foo = 7\n TessSize = 32", "", plain),
        ("TessSize = 32\n Bogus\n TessSize = 64", "", tess),
        ("LightMaterial = 1\n TessSize = 32", "", [plain[0], tess[1]]),
        ("NoMipmaps\n TessSize = 32", "", tess),
        ("NoMipmapsFoo\n FogOnly", "", plain),
        ("Sort = FogOnly", "", plain),
        ("SkyBox", "", plain),
        ("Cull = None\n Cull", "", plain),
        ("Cull = None\n Cull = BadMode", "", plain),
        ("SkyBox\n TessSize = 32", "", tess),
        (
            "SkyBox = T99/SKY02",
            "",
            [0xfff386252f7a7352, 0x01164b20a8a908bd],
        ),
        ("TessSize = 040", "", tess),
        ("TessSize '040'", "", tess),
        ("DeformVertexes 'Wave' ( )\n TessSize = 32", "", tess),
        ("TessSize = 0x20", "", tess),
        ("TessSize = 32e1", "", tess),
        ("TessSize (32)", "", tess),
        ("", "\u{feff}[LIGHT]\nLMResolution=8", plain),
        (
            "",
            "\u{feff}[BSP]\nNoWater=1\n[LIGHT]\nLMResolution=8",
            small,
        ),
        ("", "[LIGHT]\nLMResolution=\nLMResolution=8", plain),
    ] {
        fs::write(effects.join("land.ses"),format!(".StartScript\n.Effector 'TestStone'\n(\n Params\n (\n {params}\n )\n ShineMap\n (\n MapTexture = a_city_1/Vil1\n )\n)\n.EndScript\n")).unwrap();
        fs::write(
            root.join("ShineMap.ini"),
            format!("{ini}\n").replace('\n', "\r\n"),
        )
        .unwrap();
        for (version, hash) in ["50", "51"].into_iter().zip(hashes) {
            let result = std::process::Command::new(env!("CARGO_BIN_EXE_ShineMap"))
                .current_dir(&root)
                .args([
                    "--format",
                    version,
                    "--legacy-bugs",
                    "--textures",
                    "Textures",
                    "--ini",
                    "ShineMap.ini",
                    "--output",
                    "room.slv",
                    "+bsp",
                    "-threads",
                    "1",
                    "room.map",
                ])
                .output()
                .unwrap();
            let stderr = String::from_utf8_lossy(&result.stderr);
            assert!(result.status.success(), "{stderr}");
            let name = if version == "50" {
                "TestStone"
            } else {
                "teststone"
            };
            let warning = match params {
                "Cull = None\n Cull" => Some("missing Cull argument"),
                "Cull = None\n Cull = BadMode" => Some("invalid Cull parm 'BadMode'"),
                "SkyBox" => Some("missing SkyBox argument"),
                _ => None,
            };
            if let Some(message) = warning {
                assert!(
                    stderr.contains(&format!("{message} in Effector '{name}'")),
                    "{stderr}"
                );
            }
            if params.starts_with("Foo") {
                assert!(stderr.contains("Found token 'Foo = 7'"));
                assert_eq!(stderr.contains("LightMaterial"), version == "51");
            }
            let path = root.join("room.slv");
            assert_eq!(
                decoded_hash(decoded(&fs::read(&path).unwrap())),
                hash,
                "v{version} {params} {ini}"
            );
            fs::remove_file(path).unwrap();
        }
    }
    check_mixed_light_options(&root);
    fs::remove_dir_all(root).unwrap();
}

// Single-worker Wine BSP + LIGHT. Use the same isolated texture install
// as the Params tests so installed SES overrides cannot affect the room.
fn check_mixed_light_options(root: &std::path::Path) {
    fs::write(root.join("room.map"), inputs("room").0).unwrap();
    fs::write(
        root.join("Effectors/land.ses"),
        "\
.StartScript
Version (1.00)
.Effector 'a_city_1/SR1' (
 ShineMap ( SurfLight = 80 SurfColor (.35 .6 .85) )
 Layer '0' ( Map = a_city_1/SR1 )
)
.EndScript\n",
    )
    .unwrap();
    fs::write(
        root.join("ShineMap.ini"),
        "\
[LIGHT]
ScalePointLight=1.145
ScaleAreaLight=0.365
ExtraWide=1
StylesMin=11
LMResolution=16\n",
    )
    .unwrap();
    let check = |version: &str, switches: &str, expected: u64| {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_ShineMap"))
            .current_dir(root)
            .args([
                "--format",
                version,
                "--legacy-bugs",
                "--textures",
                "Textures",
                "--ini",
                "ShineMap.ini",
                "--output",
                "room.slv",
                "+bsp",
                "+light",
                "-threads",
                "1",
            ])
            .args(switches.split_ascii_whitespace())
            .args(["-x87", "room.map"])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let path = root.join("room.slv");
        assert_eq!(
            decoded_hash(decoded(&fs::read(&path).unwrap())),
            expected,
            "v{version} {switches}"
        );
        fs::remove_file(path).unwrap();
    };
    for (switches, v50, v51) in [
        ("-extra -extrawide", 0x88d42dd5dd47f1df, 0x6316fcbde73df537),
        ("-extrawide -extra", 0x88d42dd5dd47f1df, 0x6316fcbde73df537),
        (
            "-point .762 -area .8 -point 1.314",
            0x56b4a4e5d2b5a900,
            0x6039263f0099ba9a,
        ),
        ("-point 0 -area 0", 0x380c59b35627d018, 0x3ec2641a883b6c27),
        ("-nosurf -notrace", 0xf36aba5467bbb5a7, 0x03dec8bba2cd5cbe),
        ("-border -extra", 0x9a0dc319b9291470, 0x73736981cdc4f57f),
    ] {
        check("50", switches, v50);
        check("51", switches, v51);
    }
    for (switches, hash) in [
        ("-volumetric -radiosity 1 -extrawide", 0x43580ddd4302f841),
        ("-new -radiosity 1 -samplesize 24", 0x2dfa1015cb7ca793),
        ("-samplesize 8 -samplesize 24", 0xfa02dbf231c963a5),
        ("-samplesize 24 -samplesize 8", 0x20db0e41018199c2),
        ("-nogrid -novertex -stylesmin 128", 0xc11117f9dd5a2d90),
        ("-stylesmin 0 -novertexlighting", 0x7ac426cfb8fb3f16),
        (
            "-vol -notrace -nosurf -novertex -nogrid",
            0x64674557c5626987,
        ),
        (
            "-vol -radiosity 1 -nofilter -accuratefilter",
            0x43580ddd4302f841,
        ),
    ] {
        check("51", switches, hash);
    }
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY"]
fn original_ini_settings() {
    let dir = env::temp_dir().join(format!("shinemap-ini-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let textures =
        PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap()).join("Textures");
    for (name, base, settings, expected) in [
        ("lm8", "room", "[LIGHT]\nLMResolution=8", 0x4c1038852fc86816),
        (
            "inowater",
            "dropwater",
            "[BSP]\nNoWater=1",
            0xf127fa65a4b75619,
        ),
        (
            "lm32",
            "room",
            "[LIGHT]\nLMResolution=32",
            0xbd23eefe1c240ceb,
        ),
        (
            "lmarch",
            "arch",
            "[LIGHT]\nLMResolution=8",
            0x69ce7c56696ada88,
        ),
        (
            "lmmin",
            "room",
            "[LIGHT]\nLMResolution=1",
            0x20b44c9a3375165e,
        ),
        (
            "lmmax",
            "room",
            "[LIGHT]\nLMResolution=100",
            0x5fecdeb2cf06ae35,
        ),
        (
            "lmfrac",
            "room",
            "[LIGHT]\nLMResolution=11.9",
            0x26339383f166e2ef,
        ),
        (
            "lmoverride",
            "room",
            "[LIGHT]\nLMResolution=8",
            0x80089d7cbcc16b20,
        ),
        (
            "lmcurve",
            "arch",
            "[LIGHT]\nLMResolution=32",
            0x1e328ef1ebc4d4fa,
        ),
        (
            "lmtess",
            "tess64",
            "[LIGHT]\nLMResolution=8",
            0xbd73a1898a8f0629,
        ),
        (
            "lmdoor",
            "door",
            "[LIGHT]\nLMResolution=8",
            0xdb40284042abc532,
        ),
        (
            "lmwide",
            "wide",
            "[LIGHT]\nLMResolution=32",
            0xad4dfbf90ac5f3c7,
        ),
        (
            "lmlit",
            "lit",
            "[LIGHT]\nLMResolution=8",
            0x5f972a9697732874,
        ),
        ("foggrid", "fogbox", "[BSP]\nFogTess=64", 0x57ba46a6cc150902),
        (
            "fogfine",
            "tessfog",
            "[BSP]\nFogTess=32",
            0x674e3686b0cddfe9,
        ),
        (
            "fogcoarse",
            "tessfog",
            "[BSP]\nFogTess=128",
            0x62ece55aa5f31ae9,
        ),
        ("fogoff", "fogbox", "[BSP]\nFogTess=0", 0x82f0583357761428),
        ("fogplain", "room", "[BSP]\nFogTess=32", 0x897d2938ae49b14e),
        (
            "inifog",
            "fogbox",
            "[BSP]\nFogTess=32\nNoFog=1",
            0x9b47ce1b39647331,
        ),
        (
            "inijoin",
            "joinedge",
            "[BSP]\nNoTJunctions=on",
            0x71e9bc118f45bd74,
        ),
        (
            "inivis",
            "longhall",
            "[VIS]\nFast=yes\nNoSort=on",
            0xf0d71e2f29c70c4d,
        ),
        (
            "iniwide",
            "lit",
            "[LIGHT]\nExtraWide=True",
            0x139fe5a98815fa64,
        ),
        (
            "iniboth",
            "lit",
            "[LIGHT]\nExtraWide=True\nExtra=1",
            0x6099311348bdb719,
        ),
        ("iniextra", "lit", "[LIGHT]\nExtra=yes", 0xf5ed462282e45766),
        (
            "inipoint",
            "lit",
            "[LIGHT]\nScalePointLight=0.5",
            0x0ef38b2364452ae6,
        ),
        (
            "clipoint",
            "lit",
            "[LIGHT]\nScalePointLight=0.5",
            0x4f08311bbdae978d,
        ),
        (
            "iniunity",
            "lit",
            "[LIGHT]\nScalePointLight=0",
            0x139fe5a98815fa64,
        ),
        (
            "iniarea",
            "lit",
            "[LIGHT]\nScaleAreaLight=0.5",
            0x3ae8d095f2d7e277,
        ),
        ("cliarea", "lit", "[LIGHT]", 0xd67d700c5ff368a4),
    ] {
        let (mut src, mut stages, _) = inputs(base);
        if name == "lmoverride" {
            src = src.replace("a_city_1/SR1", "T12/HOLE01A2");
        }
        if name == "lmcurve" {
            stages.light = Some(Default::default());
        }
        if matches!(name, "iniarea" | "cliarea") {
            src = src.replace(
                "a_city_1/SR1 0 0 0 0.5 0.5",
                "a_city_1/SR1 0 0 0 0.5 0.5 1 1 100",
            );
        }
        let ini = format!("{settings}\n").replace('\n', "\r\n");
        let map = dir.join(format!("{name}.map"));
        let config = dir.join("ShineMap.ini");
        let output = dir.join(format!("{name}.slv"));
        fs::write(&map, &src).unwrap();
        fs::write(&config, &ini).unwrap();
        if let Some(export) = env::var_os("SHINEMAP_FIXTURE_DIR") {
            use std::io::Write;
            for (ext, data) in [("map", &src), ("ini", &ini)] {
                fs::File::create_new(PathBuf::from(&export).join(format!("{name}.{ext}")))
                    .unwrap()
                    .write_all(data.as_bytes())
                    .unwrap();
            }
        }
        let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_ShineMap"));
        cmd.arg("--ini")
            .arg(&config)
            .arg("--textures")
            .arg(&textures)
            .arg("--output")
            .arg(&output);
        let reference = env::var_os("SHINEMAP_REFERENCE_DIR")
            .map(|root| PathBuf::from(root).join(format!("{name}.slv")));
        if let Some(path) = &reference {
            cmd.args(["--legacy-bugs", "--padding-from"]).arg(path);
        }
        cmd.arg("+bsp");
        if stages.vis.is_some() {
            cmd.arg("+vis");
        }
        let flags: &[&str] = match name {
            "lmwide" => &["-extrawide"],
            "clipoint" => &["-point", "3"],
            "cliarea" => &["-area", "2"],
            _ => &[],
        };
        if stages.light.is_some() {
            cmd.arg("+light").args(flags);
        }
        let result = cmd.arg(&map).output().unwrap();
        assert!(
            result.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        let bytes = fs::read(&output).unwrap();
        compare(name, &bytes, expected);
        if stages.light.is_some() {
            let relit = dir.join(format!("{name}-relit.slv"));
            let mut light = std::process::Command::new(env!("CARGO_BIN_EXE_ShineMap"));
            light
                .arg("--ini")
                .arg(&config)
                .arg("--textures")
                .arg(&textures)
                .arg("--output")
                .arg(&relit)
                .arg("+light");
            light.args(flags);
            let result = light.arg(&output).output().unwrap();
            assert!(
                result.status.success(),
                "{name}: {}",
                String::from_utf8_lossy(&result.stderr)
            );
            compare(name, &fs::read(relit).unwrap(), expected);
            if name == "lmlit" {
                // Changing the LIGHT setting changes sample offsets only.
                // BSP's 8-unit rectangles and projection axes survive.
                let mut rebaked =
                    relight_with_options(&bytes, Default::default(), Some(&textures)).unwrap();
                compare("lmrelit", &rebaked, 0x94ac2ae6672fdb88);
                if let Some(root) = env::var_os("SHINEMAP_REFERENCE_DIR") {
                    let original = fs::read(PathBuf::from(root).join("lmrelit.slv")).unwrap();
                    shinemap::slv::restore_padding(&mut rebaked, &original).unwrap();
                    assert!(rebaked == original, "lmrelit archive differs");
                }
            }
        }
        if let Some(path) = reference {
            assert!(
                bytes == fs::read(path).unwrap(),
                "{name}: legacy archive differs"
            );
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY"]
fn original_compiler() {
    for (name, expected) in [
        ("movinglfglass16", 0x3b90e2db990b0307),
        ("movinglfsolid0", 0x3ee64511da584788),
        ("movinglftint16", 0x9c5a710f6b9e7e1b),
        ("movinglfuniform16", 0x8c180a9dc0b201d3),
        ("panetln010", 0x41f2b2cba12e2e4),
        ("panetln011", 0x9b9e9b535682def4),
        ("panetln070", 0xd329b06b56aff1f1),
        ("panetln071", 0x982758c18a2ff3b0),
        ("panelightingn170", 0xd9583f25c6fed661),
        ("panelightingn171", 0xdd45b69a59d81e39),
        ("filterglass", 0x8f757078ddaf3876),
        ("filterglasssolid", 0x65d6f47f05b90246),
        ("filterclear", 0xb1da04d3d4051101),
        ("lfglass0", 0xe805efc9a8a5a252),
        ("lfglass16", 0xfe0798dfe4dacaee),
        ("lftint0", 0x6cc4a81cf0e8564),
        ("lftint16", 0x8a7fe132fe78eb88),
        ("lfuniform0", 0x8b160106900e70e9),
        ("lfuniform16", 0xcda6c4ea851f7325),
        ("lfsolid0", 0xcf5adf1002370ae8),
        ("lfsolid16", 0xbaac19ad3ccd2b70),
        ("room", 0x897d2938ae49b14e),
        ("editor", 0xd891511fe2e30251),
        ("mixededitor", 0xde9c571a95acd119),
        ("group", 0x2bb664528edefe11),
        ("emptygroup", 0xae4d32a82df73eb7),
        ("discard", 0x2fdb7069b527b3d0),
        ("arc02", 0x724b6c1c35644f90),
        ("curveb", 0xcb1a763193b705e7),
        ("curvebendb", 0x2b280a0852ed98a9),
        ("curved", 0xd72d142100e0b646),
        ("curveone", 0x537da326f61b9f47),
        ("curvefour", 0x634080fc026f5b69),
        ("fogx", 0x77be0b9f600f7874),
        ("fogy", 0xea76cb4ccd1129cf),
        ("nomerge", 0x9500d5ce34e78fe1),
        ("openhole", 0x5de45ff74613600f),
        ("fulldetail", 0x924172a56a95c160),
        ("caps0", 0xde3888331a568bfa),
        ("caps1", 0x552c230a855d75b5),
        ("caps2", 0x950226b8cdc2b3f5),
        ("caps3", 0x609cd492549d09fa),
        ("caps4", 0xa245dd4f886dce5a),
        ("caps5", 0x69783c91a0d56695),
        ("caps012345", 0x2f7be84e07e61d75),
        ("caparc0123s4", 0x3353d05f494b6f6d),
        ("caparc0123s5", 0xae6bb29df6650105),
        ("caparc0123s45", 0xfb18409480be98e7),
        ("caparc0145s23", 0x1c3fee63aaccc1d7),
        ("caparc2345s01", 0xd9a7b827be184536),
        ("caparc02s4", 0x9473710e1348d984),
        ("caparc02s5", 0x4b10890d40e9a364),
        ("caparc04s23", 0x2b222e5540ea00c7),
        ("caparc24s01", 0x127a89096d841750),
        ("capvault02s4", 0x8b4f2fd90fd387fe),
        ("capvault02s5", 0xa6cebfd5f8cd7c8e),
        ("caparc0123s45b", 0x837834d35662df61),
        ("caparc0145s23b", 0x98d8ca156283c22d),
        ("caparc2345s01b", 0xd4a3505f3decf18e),
        ("caparc02s4b", 0x1ada7b6e424d8ef4),
        ("caparc02s5b", 0x6a85dd4b39423894),
        ("caparc04s23b", 0xaf5fd76e0e8d25a7),
        ("caparc24s01b", 0xf5e18010ecfe8984),
        ("capvault02s4b", 0xb3c6efef0ba4303c),
        ("capvault02s5b", 0xf70296fb8bc29fd8),
        ("caps012345b", 0xde2f6e723b530ac9),
        ("vault02", 0x46423ad1c9596c58),
        ("vault03", 0x4990e40733fedf78),
        ("vault04", 0x49e90794714c4978),
        ("vault05", 0xa0f701345ffbf398),
        ("vault20", 0xa5914ec03b11a894),
        ("vault21", 0xa14e39e2639a0134),
        ("vault24", 0x4f7274f975020edc),
        ("vault25", 0x5ae8857e3331277c),
        ("vault40", 0x9706365eaad6ee50),
        ("vault41", 0x7d7033a6ede38630),
        ("vault42", 0x142afff03a8bb920),
        ("vault43", 0x9fa669fff5f94b80),
        ("invbend", 0x27bc22887ef6f240),
        ("invpipe", 0xd958d4ba8c9ee896),
        ("invball", 0xfdd9df488f4bfc35),
        ("invlast", 0x6e510050b75b7840),
        ("dome", 0xda65dc696f588cc8),
        ("domedown", 0x1540b5c79e36c8a8),
        ("domex", 0x9f18a742cc922414),
        ("domexneg", 0x8322de77a4fbf2f4),
        ("domey", 0xcd0d4f6cfee9146f),
        ("domeyneg", 0xf8da93222b7a274f),
        ("adome", 0x7793b639296d8688),
        ("adomedown", 0xd53a21718ff8b5d),
        ("adomex", 0xa7b26add8c34a59d),
        ("adomexneg", 0xca31e563c592b95d),
        ("adomey", 0xf94bee8d569aeaf3),
        ("adomeyneg", 0xbf4c8580b4049473),
        ("widedome", 0x95a1448530b78c59),
        ("widedomex", 0x905277b73fefc3bf),
        ("widedomey", 0x1aa1cc9cb76ef7f),
        ("oval", 0x3deea996cbcecbd0),
        ("pipex", 0xb32272e65328045c),
        ("pipey", 0x6ef027f196d580f6),
        ("pipez", 0xdb974dff9f7c40d8),
        ("bendxz", 0x61fd8cf02629d3b0),
        ("arcdoor", 0xcd2ae71771bae09b),
        ("arcpivot", 0x15c26c68abb77583),
        ("patchpivot", 0xf513a9871c2a99b1),
        ("arclight", 0xc6db266850fb4c72),
        ("arc03", 0x36c7362f9dfb1af8),
        ("arc04", 0x66957fb4a85336c0),
        ("arc05", 0x81858a964f0cc528),
        ("arc12", 0x49fb64a4c6c1cfb8),
        ("arc13", 0x3b3e6e5a36cb3610),
        ("arc14", 0x3748dfd46bd7cc28),
        ("arc15", 0xf465246a3f878c40),
        ("arc24", 0x11f45aaae62f9b90),
        ("arc25", 0x37dcfabf511eb4b8),
        ("arc34", 0xe130649b7338f670),
        ("arc35", 0x9aeac86958ed04d0),
        ("arc0123", 0xa01b119f5c72cae0),
        ("arc0145", 0xec49f2d6194cdb20),
        ("arc2345", 0x34e88ff177c2e4d0),
        ("arc012345", 0x15bbc4af02aaac5f),
        ("ignorehole", 0x1dc86a710b25fb24),
        ("dropwater", 0xf127fa65a4b75619),
        ("dropslime", 0xf127fa65a4b75619),
        ("droplava", 0xf127fa65a4b75619),
        ("dropdetail", 0xf127fa65a4b75619),
        ("dropclip", 0xf127fa65a4b75619),
        ("droptrans", 0xd7f575d335d43237),
        ("dropfirst", 0xa3e779d795546509),
        ("dropdoor", 0x40210e696baa0799),
        ("keepdetail", 0x380470ed6346fa0a),
        ("fullclip", 0xd69615c103abce7d),
        ("fullsolid", 0xc9349414b6e5470),
        ("bothdetail", 0xc9349414b6e5470),
        ("fullvis", 0xf7fc22707330da79),
        ("tess64", 0x1ce2929ba3f536b9),
        ("tess128", 0x5273f3fa2fffefdc),
        ("tesslit", 0xacd1b972f21be7e3),
        ("tessdoor", 0xcce5c02f86f560bf),
        ("tessfog", 0xa14570c9f62c5e5d),
        ("tessdiag", 0xdb801e3efc35656d),
        ("tesspivot", 0x44d1dfff25b0d86d),
        ("bendhall", 0xa5018c7abb29a785),
        ("zigzag", 0x23b7cb595d4f6cf0),
        ("gauntlet", 0x9b54b7261a27e592),
        ("longhall", 0x4520e278bd4ad3e1),
        ("arch", 0x218e37be79f5700e),
        ("fogbox", 0x82f0583357761428),
        ("fogarch", 0xd28019e512077552),
        ("skipfog", 0xbb610266e895697e),
        ("skipjoin", 0x71e9bc118f45bd74),
        ("skippatch", 0x6d43a54bc786ff44),
        ("misty", 0x3d44c786daaf0025),
        ("mistx", 0x6e7475f257a4fca6),
        ("mistylitmany", 0x5472d441f4d00f20),
        ("fogboxlitmany", 0x9b64090d8864cf6e),
        ("fogpeak", 0x294d576b6bfa5e33),
        ("fogabove", 0x77aa628da8313d90),
        ("split", 0x2db3f846bb6a1980),
        ("rotate", 0xea528929fc07a346),
        ("lit", 0x139fe5a98815fa64),
        ("point", 0xc48763288123ede2),
        ("wide", 0x6099311348bdb719),
        ("extrasolo", 0x7a377742da967d89),
        ("litsolo", 0xda7b05020c5fa328),
        ("pointsolo", 0xbde2a2dbe82f9518),
        ("mistylit", 0x6b5fcafaf5509c7e),
        ("fogboxlit", 0x7fec9ee6b424762),
        ("preclit1", 0x9be21664565de36b),
        ("preclit2", 0x92791bf4c7ace1e7),
        ("mesh", 0xd80a361495377c12),
        ("angles", 0xb76605fb7da870d0),
        ("player", 0x5d2e2f4dc4bf23c1),
        ("extra", 0xf5ed462282e45766),
        ("border", 0xe845590a49d241c7),
        ("door", 0xb20bff1c02b8ea4a),
        ("diagdoor", 0x5aa4890fef76543f),
        ("diagpair", 0x94507fc75e6e8cba),
        ("diagthree", 0xde39504f1a8d93d9),
        ("joinedge", 0x0c37730e9f8f6095),
        ("joinpivot", 0x6df8da384964bf90),
        ("patchjoin", 0x4f532363582d2865),
        ("nearpatch", 0xb5706557031f8246),
        ("limitpatch", 0x43ed94a7322eb8fb),
        ("farpatch", 0xb869bfb933d9f943),
        ("finepatch", 0xaad71b315a5fb1a5),
        ("patchbow", 0x40b61e78ca80cd59),
        ("flatjoin", 0xb97c6d5696f83cbc),
        ("pivot", 0x18372518ed2988f1),
        ("hinge", 0x6b2396754e9a9406),
        ("lampdoor", 0x689622c06f92cdf8),
        ("lampbake1", 0xb7723a97abb80c09),
        ("walllamp1", 0x96266641084ac2e5),
        ("litmesh", 0xdb0f17469b57b),
        ("litangles", 0x295a3628d5fcea7),
        ("litplayer", 0x8ff9b117703fcf33),
        ("darkmesh", 0xdf3c90fe010c3be5),
        ("nsmesh", 0x2744725d6e847475),
        ("nsplayer", 0x3ad6711177cd5a08),
        ("doorlight1", 0xf13c2f1d1a9ef556),
    ] {
        check(name, expected);
    }
}
