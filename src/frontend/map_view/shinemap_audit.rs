//! Opt-in inventory for docs/ShineMap-audit.md. No GL context or original EXEs.
use super::loader_entities::parse_entities;
use super::loader_materials::{
    classify_material, is_editor_utility_texture,
};
use crate::engine::custom_maps::find_relative_file_ci;
use super::sky::sky_script;
use super::types::{SurfaceBlend, parse_fog_effector_parms};
use crate::renderer::formats::effector::{EffectorScriptIndex, tokenize_effector_script};
use crate::renderer::formats::resource::wall_effect_spec;
use crate::renderer::formats::slv::SlvMetadata;
use crate::renderer::formats::slv_geometry::Geometry;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

fn standard_effects(data: &Path) -> BTreeSet<String> {
    let guide =
        fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/ShineMap.md")).unwrap();
    let (_, table) = guide.split_once("### Standard effects").unwrap();
    let rows = table
        .lines()
        .skip_while(|line| !line.starts_with('|'))
        .skip(2)
        .take_while(|line| line.starts_with('|'));
    let mut names = BTreeSet::new();
    for row in rows {
        let name = row.split('|').nth(1).unwrap().trim().to_ascii_lowercase();
        match name.trim_end_matches(".tga") {
            "tesla1 - 4" => names.extend((1..=4).map(|i| format!("tesla{i}"))),
            "t12/hole????" => {
                let path =
                    find_relative_file_ci(data, &["Effectors", "Vicont", "Transhole.ses"]).unwrap();
                let tokens = tokenize_effector_script(&fs::read(path).unwrap()).unwrap();
                let before = names.len();
                for pair in tokens.windows(2) {
                    if pair[0] == ".effector"
                        && pair[1].starts_with("t12/hole")
                        && pair[1].len() == 12
                    {
                        names.insert(pair[1].clone());
                    }
                }
                assert!(names.len() > before, "no T12/HOLE???? definitions");
            }
            literal => {
                names.insert(literal.to_owned());
            }
        }
    }
    assert!(names.contains("flagpinkdirthole") && names.contains("overflaren01"));
    names
}

#[test]
#[ignore = "requires installed SES and loose SLV files; prints the guide inventory"]
fn shinemap_standard_effects_inventory() {
    let root =
        std::env::var_os("SHINE_TEST_DATA_DIRECTORY").expect("set SHINE_TEST_DATA_DIRECTORY");
    let data = Path::new(&root);
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    let mut maps = BTreeMap::<String, BTreeSet<String>>::new();
    let mut entities = BTreeMap::<String, usize>::new();
    let names = standard_effects(data);
    let mut opaque_ge128 = BTreeMap::<String, BTreeSet<String>>::new();
    let mut map_count = 0;
    for entry in fs::read_dir(data.join("Maps")).unwrap() {
        let path = entry.unwrap().path();
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("slv"))
        {
            continue;
        }
        let bytes = fs::read(&path).unwrap();
        let geom = Geometry::parse(&bytes).unwrap();
        let metadata = SlvMetadata::parse(&bytes).unwrap();
        let objects = String::from_utf8_lossy(&metadata.objects);
        for ent in parse_entities(&objects) {
            if let Some(class) = ent.get("classname") {
                *entities.entry(class.to_ascii_lowercase()).or_default() += 1;
            }
        }
        map_count += 1;
        let map = path.file_stem().unwrap().to_string_lossy().into_owned();
        for surface in &geom.surfaces {
            let Some(info) = geom.texture_info.get(surface.texture_info as usize) else {
                continue;
            };
            let key = String::from_utf8_lossy(&info.name).to_ascii_lowercase();
            if names.contains(&key)
                && scripts.get(&key).is_some_and(has_ge128)
                && matches!(
                    classify_material(&info.name, info.flags, Some(&scripts)),
                    Some((_, SurfaceBlend::Opaque))
                )
            {
                opaque_ge128.entry(key).or_default().insert(map.clone());
            }
        }
        for info in geom.texture_info {
            let key = String::from_utf8_lossy(&info.name).to_ascii_lowercase();
            maps.entry(key).or_default().insert(map.clone());
        }
    }
    assert!(map_count > 0);
    let mut counts = BTreeMap::new();
    let mut referenced = 0;
    println!(
        "name\tpath\tblend (flags=0)\twave\tGE128 without cutout\tSLV texture-info references"
    );
    for name in &names {
        let tokens = scripts.get(name);
        let wall = tokens.and_then(wall_effect_spec);
        let blend = classify_material(name.as_bytes(), 0, Some(&scripts)).map(|(_, b)| b);
        let kind = if tokens.is_none() {
            "absent"
        } else if tokens.and_then(parse_fog_effector_parms).is_some() {
            "fog"
        } else if is_editor_utility_texture(name.as_bytes()) {
            "utility"
        } else if wall.is_some() {
            "wall"
        } else {
            "other"
        };
        *counts.entry(kind).or_insert(0usize) += 1;
        let wave = wall.is_some_and(|w| w.wave_deform.is_some());
        let missed = tokens.is_some_and(has_ge128) && blend != Some(SurfaceBlend::Cutout);
        let refs = maps.get(name);
        referenced += usize::from(refs.is_some());
        println!("{name}\t{kind}\t{blend:?}\t{wave}\t{missed}\t{refs:?}");
    }
    println!(
        "{} names: {counts:?}; {referenced} referenced across {map_count} maps",
        names.len()
    );
    println!("Opaque GE128 surfaces (SLV flags): {opaque_ge128:?}");
    for sky in [
        "InfRedGalLi",
        "EveYellowGal",
        "InfRed",
        "NightBlueGal",
        "NightBlueLi",
        "NightStar",
        "StormBlueLi",
        "DayBlue",
    ] {
        let result = scripts.get(sky).map(|tokens| sky_script(tokens).is_some());
        println!("sky {sky}: {result:?}");
    }
    for (class, count) in entities {
        println!("entity {class}: {count}");
    }
}

fn has_ge128(tokens: &[String]) -> bool {
    tokens.windows(3).any(|p| p == ["alphafunc", "=", "ge128"])
}
