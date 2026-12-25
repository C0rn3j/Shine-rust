//! Portable front end for the ShineMap v50 compiler.
mod plan;

use plan::{CompilePlan, Pass};
use shinemap::{objects, slv};
use std::{
    env,
    fs::File,
    io::{Read, Write},
    path::Path,
    process::ExitCode,
};

const HELP: &str = "\
Usage: ShineMap --dry-run <stages> <map name or path>
       ShineMap --check <source.map>  Check source syntax and count objects
       ShineMap --check-geometry <source.map>  Validate brushes and build the first world BSP
       ShineMap --check-leaks <source.map> [new.lin]  Flood the world and optionally save a leak trail
       ShineMap --export-portals <source.map> <new.spt>  Rebuild a sealed world and write PRT1
       ShineMap --export-collision <source.map> <new.slv>  Test world collision without render surfaces
       ShineMap --export-objects <base.slv> <new.map>
       ShineMap [--textures <directory>] --output <new.slv> +bsp <source.map>
       ShineMap --from <base.slv> --output <new.slv> +bsp -onlyobjs <source.map>
  +bsp   [-onlyobjs]      Build geometry or update objects in an existing SLV
  +vis   [-fast] [-nosort]  Compute visibility using the SLV and SPT
  +light [-extrawide] [-notrace]  Bake lighting into the SLV

Use --dry-run for stage combinations, +vis and +light. Only standalone +bsp writes SLVs.
Collision exports are not playable. All output paths must be new.
With -onlyobjs keep geometry unchanged; model counts, classes and origins are checked, brush shapes are not.";

const MAP_LIMIT: usize = 64 * 1024 * 1024;

fn read_file(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    let mut source = Vec::new();
    File::open(path)
        .and_then(|file| file.take(limit as u64 + 1).read_to_end(&mut source))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if source.len() > limit {
        return Err(format!("{} exceeds {limit} bytes", path.display()));
    }
    Ok(source)
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = File::create_new(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if let Err(e) = file.write_all(bytes).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(format!("{}: {e}", path.display()));
    }
    println!("Wrote {} ({} bytes)", path.display(), bytes.len());
    Ok(())
}

fn check_map(path: &Path, geometry: bool) -> Result<(), String> {
    let source = read_file(path, MAP_LIMIT)?;
    let entities =
        shinemap::map::parse_map(&source).map_err(|e| format!("{}: {e}", path.display()))?;
    if geometry {
        use shinemap::bsp::{Node, World};
        let mut world = World::build(&entities[0].brushes)
            .map_err(|e| format!("{}: entity 0: {e}", path.display()))?;
        let mut leaves = 0;
        let mut opaque = 0;
        for node in &world.nodes {
            if let Node::Leaf(leaf) = node {
                leaves += 1;
                opaque += usize::from(leaf.opaque);
            }
        }
        println!(
            "world BSP: nodes={}, leaves={leaves}, opaque={opaque}",
            world.nodes.len() - leaves
        );
        for (i, entity) in entities.iter().enumerate() {
            for (j, faces) in entity.brushes.iter().enumerate() {
                let brush = if i == 0 {
                    &world.brushes[j]
                } else {
                    &shinemap::brush::Brush::build_indexed(faces, &mut world.planes)
                        .map_err(|e| format!("{}: entity {i}, brush {j}: {e}", path.display()))?
                };
                println!(
                    "entity {i}, brush {j}: {:?} .. {:?}, volume={}, bevels={}",
                    brush.mins,
                    brush.maxs,
                    brush.volume(),
                    brush.sides.len() - faces.len()
                );
            }
        }
        println!("paired plane records={}", world.planes.planes().len());
    }
    let brushes = entities.iter().flat_map(|e| &e.brushes);
    let patches: usize = entities.iter().map(|e| e.patches.len()).sum();
    let faces: usize = brushes.clone().map(Vec::len).sum();
    println!(
        "{}: entities={}, brushes={}, faces={faces}, patches={patches}",
        path.display(),
        entities.len(),
        brushes.count()
    );
    Ok(())
}

fn check_leaks(path: &Path, output: Option<&Path>) -> Result<(), String> {
    use shinemap::bsp::{
        World,
        portals::{Flood, line_file},
    };
    let source = read_file(path, MAP_LIMIT)?;
    let entities =
        shinemap::map::parse_map(&source).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut world = World::build(&entities[0].brushes)?;
    let portals = world.portals()?;
    println!("world portals={}", portals.len());
    match world.flood(&portals, &entities)? {
        Flood::NoSeed => Err("no usable entity origin in open space".into()),
        Flood::Sealed { inside, filled } => {
            println!("sealed: interior leaves={inside}, filled leaves={filled}");
            Ok(())
        }
        Flood::Leak { entity, trail } => {
            if let Some(output) = output {
                write_new(output, line_file(&trail).as_bytes())?;
            }
            Err(format!(
                "leak from entity {entity} to outside ({} trail points)",
                trail.len()
            ))
        }
    }
}

fn build_bsp(path: &Path, output: &Path, textures: Option<&Path>) -> Result<(), String> {
    let bytes = read_file(path, MAP_LIMIT)?;
    let entities =
        shinemap::map::parse_map(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    let result = slv::compile_bsp(&entities, textures)?;
    println!("Unlit v50 world BSP. Materials without STX dimensions use 64x64.");
    write_new(output, &result)
}

fn export_collision(path: &Path, output: &Path) -> Result<(), String> {
    let bytes = read_file(path, MAP_LIMIT)?;
    let entities =
        shinemap::map::parse_map(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    let result = slv::compile_collision(&entities)?;
    println!("Collision-only v50 SLV: no render surfaces or lighting.");
    write_new(output, &result)
}

fn export_portals(path: &Path, output: &Path) -> Result<(), String> {
    let source = read_file(path, MAP_LIMIT)?;
    let entities =
        shinemap::map::parse_map(&source).map_err(|e| format!("{}: {e}", path.display()))?;
    let rebuilt = shinemap::bsp::visible::RebuiltWorld::build(&entities)?;
    println!(
        "visible faces={}, clusters={}, portals={}, areas={}",
        rebuilt.faces.len(),
        rebuilt.clusters,
        rebuilt.portals.len(),
        rebuilt.areas
    );
    write_new(output, rebuilt.portal_file()?.as_bytes())
}

fn finish(result: Result<(), String>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("ShineMap: {message}");
            ExitCode::FAILURE
        }
    }
}

fn export_objects(base: &Path, output: &Path) -> Result<(), String> {
    let bytes = read_file(base, slv::FILE_LIMIT)?;
    let text = slv::object_text(&bytes)?;
    write_new(output, &objects::export_source(&text)?)
}

fn update_objects(base: &Path, output: &Path, path: &Path) -> Result<(), String> {
    let source = read_file(path, MAP_LIMIT)?;
    let entities =
        shinemap::map::parse_map(&source).map_err(|e| format!("{}: {e}", path.display()))?;
    let bytes = read_file(base, slv::FILE_LIMIT)?;
    let result = slv::update_objects(&bytes, &entities)?;
    write_new(output, &result)
}

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1).peekable();
    if args.next_if(|s| s == "--export-objects").is_some() {
        let (Some(base), Some(output), None) = (args.next(), args.next(), args.next()) else {
            eprintln!("{HELP}");
            return ExitCode::from(2);
        };
        return finish(export_objects(Path::new(&base), Path::new(&output)));
    }
    if let Some(mode) = args.next_if(|s| s == "--export-portals" || s == "--export-collision") {
        let (Some(source), Some(output), None) = (args.next(), args.next(), args.next()) else {
            eprintln!("{HELP}");
            return ExitCode::from(2);
        };
        if mode == "--export-collision" {
            return finish(export_collision(Path::new(&source), Path::new(&output)));
        }
        return finish(export_portals(Path::new(&source), Path::new(&output)));
    }
    if args.next_if(|s| s == "--check-leaks").is_some() {
        if !(1..=2).contains(&args.len()) {
            eprintln!("{HELP}");
            return ExitCode::from(2);
        }
        let path = args.next().unwrap();
        let output = args.next();
        return finish(check_leaks(
            Path::new(&path),
            output.as_deref().map(Path::new),
        ));
    }
    if let Some(mode) = args.next_if(|s| s == "--check" || s == "--check-geometry") {
        if args.len() != 1 {
            eprintln!("{HELP}");
            return ExitCode::from(2);
        }
        let arg = args.next().unwrap();
        let path = Path::new(&arg);
        return finish(check_map(path, mode == "--check-geometry"));
    }
    if args.len() == 1 {
        if args.peek().is_some_and(|s| s == "--help" || s == "-h") {
            println!("{HELP}");
            return ExitCode::SUCCESS;
        }
        if args.peek().is_some_and(|s| s == "--version") {
            println!("ShineMap {} (scaffold)", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
    }
    let dry_run = args.next_if(|s| s == "--dry-run").is_some();
    let textures = if !dry_run && args.next_if(|s| s == "--textures").is_some() {
        let Some(dir) = args.next() else {
            eprintln!("{HELP}");
            return ExitCode::from(2);
        };
        Some(dir)
    } else {
        None
    };
    let output = if !dry_run && args.next_if(|s| s == "--output").is_some() {
        let Some(path) = args.next() else {
            eprintln!("{HELP}");
            return ExitCode::from(2);
        };
        Some(path)
    } else {
        None
    };
    let paths = if !dry_run && args.next_if(|s| s == "--from").is_some() {
        let (Some(base), Some(_), Some(output)) =
            (args.next(), args.next_if(|s| s == "--output"), args.next())
        else {
            eprintln!("{HELP}");
            return ExitCode::from(2);
        };
        Some((base, output))
    } else {
        None
    };
    let plan = match CompilePlan::parse(args) {
        Ok(plan) => plan,
        Err(message) => {
            eprintln!("ShineMap: {message}\n\n{HELP}");
            return ExitCode::from(2);
        }
    };
    if !dry_run {
        if plan.passes
            == [Pass::Bsp {
                only_objects: false,
            }]
            && output.is_none()
        {
            eprintln!("ShineMap: +bsp requires --output <new.slv>");
            return ExitCode::from(2);
        }
        if output.is_some() || textures.is_some() {
            if let Some(output) = output
                && paths.is_none()
                && plan.passes
                    == [Pass::Bsp {
                        only_objects: false,
                    }]
            {
                return finish(build_bsp(
                    &plan.map,
                    Path::new(&output),
                    textures.as_deref().map(Path::new),
                ));
            }
            eprintln!("{HELP}");
            return ExitCode::from(2);
        }
        if plan.passes == [Pass::Bsp { only_objects: true }] {
            let Some((base, output)) = paths else {
                eprintln!("ShineMap: -onlyobjs requires --from and --output\n{HELP}");
                return ExitCode::from(2);
            };
            return finish(update_objects(
                Path::new(&base),
                Path::new(&output),
                &plan.map,
            ));
        }
        eprintln!(
            "ShineMap: the selected compilation is not implemented; use --dry-run to inspect the plan"
        );
        return ExitCode::FAILURE;
    }
    println!("Map: {}", plan.map.display());
    for pass in plan.passes {
        println!("{pass:?}");
    }
    ExitCode::SUCCESS
}
