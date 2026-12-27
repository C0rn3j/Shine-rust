//! Static inventory. Parser acceptance is not evidence that a draw uses that parser.
use shine_launcher::renderer::formats::{
    effector::{EffectorScriptIndex, parse_ui_effector_body},
    resource::{cutout_wall_script, surface_detail_texture, wall_effect_spec, WallAlphaFunc},
};
use std::collections::{BTreeMap, BTreeSet};

const FLAGS: &[&str] = &[
    "nomipmaps",
    "nodetail",
    "nospots",
    "clamptexcoords",
    "polygonoffset",
    "depthmask",
    "depthfunc",
    "alphafunc",
    "nodepthtest",
    "cull",
    "sort",
    "blend",
    "texgen",
    "texcolorop",
    "textype",
    "bumpdetect",
    "tcmod",
    "texcoordmod",
    "rgbgen",
    "alphagen",
    "sequence",
];

fn main() -> Result<(), String> {
    let paths: Vec<_> = std::env::args_os()
        .skip(1)
        .map(std::path::PathBuf::from)
        .collect();
    if paths.is_empty() {
        return Err(
            "usage: cargo run --example material_audit -- DATA [LOWER_PRIORITY_DATA ...]".into(),
        );
    }
    let index = EffectorScriptIndex::scan_directories(&paths)?;
    let defs: BTreeMap<_, _> = index.definitions().collect();
    if defs.is_empty() {
        return Err("no effector definitions".into());
    }
    let mut counts = BTreeMap::new();
    let mut uses: BTreeMap<_, [BTreeSet<&str>; 2]> = BTreeMap::new();
    let mut rows = Vec::new();
    let mut cutouts = 0;
    let mut wall_cutouts = 0;
    let mut discrepancies = 0;
    for (&name, &tokens) in &defs {
        let flags: Vec<_> = FLAGS
            .iter()
            .copied()
            .filter(|&f| tokens.iter().any(|t| t == f))
            .collect();
        let nomip = flags.contains(&"nomipmaps");
        let ui = parse_ui_effector_body(tokens);
        let wall_spec = wall_effect_spec(tokens);
        let wall = wall_spec.is_some();
        if ui.as_ref().is_ok_and(|parsed| parsed.no_mipmaps != nomip) {
            eprintln!("{name}: UI mipmap flag differs from script");
            discrepancies += 1;
        }
        if flags.contains(&"nodetail") && surface_detail_texture(Some(tokens)).is_some() {
            eprintln!("{name}: NoDetail resolved to a detail texture");
            discrepancies += 1;
        }
        if flags.contains(&"alphafunc") && cutout_wall_script(tokens).is_some() {
            cutouts += 1;
        }
        if flags.contains(&"alphafunc")
            && (cutout_wall_script(tokens).is_some()
                || wall_spec
                    .as_ref()
                    .is_some_and(|w| w.alpha_func == Some(WallAlphaFunc::Ge128)))
        {
            wall_cutouts += 1;
        }
        for &flag in &flags {
            let n = counts.entry(flag).or_insert([0usize; 3]);
            n[0] += 1;
            n[1] += usize::from(ui.is_ok());
            n[2] += usize::from(wall);
        }
        let mut maps = Vec::new();
        let mut depth = 0usize;
        let mut layer = false;
        let mut start = 0;
        for (i, t) in tokens.iter().enumerate() {
            match t.as_str() {
                "layer" if depth == 0 => layer = true,
                "(" => {
                    if depth == 0 {
                        start = i + 1;
                    }
                    depth += 1;
                }
                ")" => {
                    depth -= 1;
                    if depth == 0 && layer {
                        let body = &tokens[start..i];
                        let kind = body
                            .windows(3)
                            .find(|w| w[0] == "textype" && w[1] == "=")
                            .map_or("default", |w| w[2].as_str());
                        for w in body.windows(3).filter(|w| w[0] == "map" && w[1] == "=") {
                            let path = w[2].replace('\\', "/");
                            if !path.starts_with('$') {
                                uses.entry((path.clone(), kind)).or_default()[usize::from(nomip)]
                                    .insert(name);
                            }
                            maps.push((path, kind));
                        }
                        layer = false;
                    }
                }
                _ => {}
            }
        }
        rows.push((
            name,
            flags.join(","),
            ui.ok().map(|u| u.no_mipmaps),
            wall,
            maps,
        ));
    }
    eprintln!(
        "{} effective materials; flag: total / UI parsed / generic wall parsed",
        defs.len()
    );
    for (flag, n) in counts {
        eprintln!("{flag}: {n:?}");
    }
    eprintln!("AlphaFunc recognized by specialized cutout parser: {cutouts}");
    eprintln!("AlphaFunc recognized by cutout or wall_effect_spec: {wall_cutouts}");
    eprintln!("UI mipmap / detail selection discrepancies: {discrepancies}");
    let mixed: BTreeSet<_> = uses
        .iter()
        .filter(|(_, sets)| sets.iter().all(|s| !s.is_empty()))
        .map(|(key, _)| key)
        .collect();
    eprintln!(
        "{} mixed mip policies among {} literal map/type pairs",
        mixed.len(),
        uses.len()
    );
    for key in &mixed {
        eprintln!("{key:?}: default / nomip {:?}", uses[*key]);
    }
    println!(
        "material\tflags\tui_nomip_or_unparsed\tgeneric_wall_parsed\tliteral_maps\tmixed_mip_maps"
    );
    for (name, flags, ui, wall, maps) in rows {
        let conflicts = maps
            .iter()
            .filter(|k| mixed.contains(k))
            .map(|k| k.0.as_str())
            .collect::<Vec<_>>()
            .join(",");
        let names = maps
            .iter()
            .map(|k| k.0.as_str())
            .collect::<Vec<_>>()
            .join(",");
        println!(
            "{name}\t{flags}\t{}\t{wall}\t{names}\t{conflicts}",
            ui.map_or("unparsed", |v| if v { "true" } else { "false" })
        );
    }
    Ok(())
}
