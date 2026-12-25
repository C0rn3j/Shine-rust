//! Portable front end for the ShineMap v50 compiler.
mod plan;

use plan::CompilePlan;
use std::{env, fs::File, io::Read, path::Path, process::ExitCode};

const HELP: &str = "\
Usage: ShineMap --dry-run <stages> <map name or path>
       ShineMap --check <source.map>  Check source syntax and count objects
  +bsp   [-onlyobjs]      Build geometry or update objects in an existing SLV
  +vis   [-fast] [-nosort]  Compute visibility using the SLV and SPT
  +light [-extrawide] [-notrace]  Bake lighting into the SLV

Select one or more stages. Options follow their stage.
Compilation and SLV output are not implemented.";

fn check_map(path: &Path) -> Result<(), String> {
    const LIMIT: u64 = 64 * 1024 * 1024;
    let mut source = Vec::new();
    File::open(path)
        .and_then(|file| file.take(LIMIT + 1).read_to_end(&mut source))
        .map_err(|e| e.to_string())?;
    if source.len() as u64 > LIMIT {
        return Err("map exceeds the 64 MiB input limit".into());
    }
    let entities = shinemap::map::parse_map(&source)?;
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

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1).peekable();
    if args.next_if(|s| s == "--check").is_some() {
        if args.len() != 1 {
            eprintln!("{HELP}");
            return ExitCode::from(2);
        }
        let arg = args.next().unwrap();
        let path = Path::new(&arg);
        return match check_map(path) {
            Ok(()) => ExitCode::SUCCESS,
            Err(message) => {
                eprintln!("ShineMap: {}: {message}", path.display());
                ExitCode::FAILURE
            }
        };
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
    let plan = match CompilePlan::parse(args) {
        Ok(plan) => plan,
        Err(message) => {
            eprintln!("ShineMap: {message}\n\n{HELP}");
            return ExitCode::from(2);
        }
    };
    if !dry_run {
        eprintln!("ShineMap: compilation is not implemented; use --dry-run to inspect the plan");
        return ExitCode::FAILURE;
    }
    println!("Map: {}", plan.map.display());
    for pass in plan.passes {
        println!("{pass:?}");
    }
    ExitCode::SUCCESS
}
