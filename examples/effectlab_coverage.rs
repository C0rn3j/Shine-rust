//! Compare shipped map references with an actual compiled EffectLab.
use shine_launcher::renderer::formats::{
    effector::EffectorScriptIndex, slv::SlvMetadata, slv_geometry::Geometry,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

fn references(path: &Path) -> BTreeSet<String> {
    let bytes = std::fs::read(path).unwrap();
    let geometry = Geometry::parse(&bytes).unwrap_or_else(|e| panic!("{}: {e:?}", path.display()));
    let mut names = BTreeSet::new();
    for surface in &geometry.surfaces {
        if let Some(info) = geometry.texture_info.get(surface.texture_info as usize) {
            names.insert(String::from_utf8_lossy(&info.name).to_ascii_lowercase());
        }
    }
    let metadata = SlvMetadata::parse(&bytes).unwrap();
    for line in String::from_utf8_lossy(&metadata.objects).lines() {
        let mut quoted = line.split('"').skip(1).step_by(2);
        if let (Some(key), Some(name)) = (quoted.next(), quoted.next())
            && key.eq_ignore_ascii_case("clefname")
        {
            names.insert(name.to_ascii_lowercase());
        }
    }
    names
}

fn main() {
    let data =
        std::env::var("SHINE_TEST_DATA_DIRECTORY").unwrap_or_else(|_| "../NMG/HTT/Data".into());
    let data = Path::new(&data);
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    let lab = references(Path::new(
        &std::env::args().nth(1).expect("EffectLab.slv path"),
    ));
    let mut uses = BTreeMap::<String, BTreeSet<String>>::new();
    for entry in std::fs::read_dir(data.join("Maps")).unwrap() {
        let path = entry.unwrap().path();
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("slv"))
        {
            continue;
        }
        for name in references(&path) {
            uses.entry(name)
                .or_default()
                .insert(path.file_stem().unwrap().to_string_lossy().into());
        }
    }
    println!("effect\tcovered\tfeatures\tmaps");
    for (name, maps) in uses {
        let Some(tokens) = scripts.get(&name) else {
            continue;
        };
        let features = [
            "procedure",
            "texcoordmod",
            "animmap",
            "deformvertexes",
            "clienteffect",
            "skybox",
            "fogparms",
            "blend",
            "corona",
            "portal",
            "mirror",
            "rgbgen",
            "alphagen",
        ]
        .into_iter()
        .filter(|&key| tokens.iter().any(|t| t == key))
        .collect::<Vec<_>>();
        if features.is_empty() {
            continue;
        }
        println!(
            "{name}\t{}\t{}\t{}",
            lab.contains(&name),
            features.join(","),
            maps.into_iter().collect::<Vec<_>>().join(",")
        );
    }
}
