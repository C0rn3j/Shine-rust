//! Portable front end for the ShineMap v50 compiler.
mod plan;

use plan::CompilePlan;
use std::{env, process::ExitCode};

const HELP: &str = "\
Usage: ShineMap --dry-run <stages> <map name or path>
  +bsp   [-onlyobjs]      Build geometry or update objects in an existing SLV
  +vis   [-fast] [-nosort]  Compute visibility using the SLV and SPT
  +light [-extrawide] [-notrace]  Bake lighting into the SLV

Select one or more stages. Options follow their stage.
This scaffold only prints plans. It does not read or write map files.";

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1).peekable();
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
