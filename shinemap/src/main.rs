//! Portable front end for the ShineMap v50/v51 compiler.
mod ini;
mod plan;

use plan::{CompilePlan, Pass};
use shinemap::{map::read_source, objects, slv};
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
       ShineMap --rewrite-map <source.map> <new.map>  Expand includes and write classic map syntax
       ShineMap --restore-patch-headers <backup.map> <edited.map> <new.map>
       ShineMap --check-geometry <source.map>  Validate brushes and build the first world BSP
       ShineMap [--format 50|51] [--legacy-bugs] --check-leaks <source.map> [new.lin]  Flood the world and optionally save a leak trail
       ShineMap [--format 50|51] [--legacy-bugs] --export-portals <source.map> <new.spt>  Write PRT1 or SPRT1
       ShineMap --export-collision <source.map> <new.slv>  Test world collision without render surfaces
       ShineMap --export-objects <base.slv> <new.map>
       ShineMap --export-model-preview <model.smd> <new.obj>
       ShineMap --recover-model <base.slv> <model-name.smd> <new.smd>  Recover a rigid compiler input
       ShineMap [--format 50|51] --list-effector-images <Effectors directory>  Print tab-separated SES names and images
       ShineMap --decompile-map [--preserve-axes] <base.slv> <new.map>  Recover editable brushes and patch grids
           --preserve-axes keeps texture and lightmap axis ties on diagonal faces when possible
       ShineMap --restore-inline-collision <original.slv> <rebuilt.slv> <new.slv>
           Restore omitted zero-thickness v50 inline brushes after all compiler stages
       ShineMap --restore-world-collision <original.slv> <rebuilt.slv> <new.slv>
           Restore one omitted v50 world brush with matching leaf geometry after LIGHT
       ShineMap --format <50|51> --convert <base.slv> <new.slv>
       ShineMap [--format <50|51>] [--legacy-bugs] [--textures <directory>] --output <new.slv> +bsp [+vis] [+light] <source.map>
       ShineMap --from <base.slv> --output <new.slv> +vis [+light] <portals.spt>
       ShineMap [--textures <directory>] --output <new.slv> +light <base.slv>
       ShineMap [--textures <dir>] --from <base.slv> --output <new.slv> +bsp -onlyobjs [brush filters] [+light] <source.map>
  +bsp   [-nofog] [-notjunc]  Build geometry, optionally skipping fog or edge repair
         [-showseams]         v51: show terrain seams
         [-fakemap] [-testexpand]  v51: write fakemap.map or expanded.map beside the output;
                              -testexpand stops with an error before writing the SLV
         [-nowater] [-nodetail] [-fulldetail]  Omit liquids, omit detail or make it structural
         [-ignoreleak]        Continue through exterior leaves; still requires a flood seed
         [-leaktest]          Require a sealed world; legacy -ignoreleak takes precedence
         [-micro V]           Legacy volume diagnostic; leaves brushes intact
  +bsp   -onlyobjs            Update objects in an existing SLV
  +vis   [-fast] [-nosort] [-merge]  Compute visibility; v51 -merge joins convex clusters
         [-nopassage]        Use direct portal flow instead of v51 passage filtering
         [-level N]          Legacy diagnostic setting; does not change visibility
  +light [-extra|-extrawide] [-border] [-notrace]  Bake lighting into the SLV
         [-novertex] [-nogrid] [-noflarelights]    v51: skip selected lighting passes
         [-nosurf]            Classic tracing: skip surface shadows and filters
         [-patchshadows]      v51 compatibility; zero-index patches still cast no shadows
         [-samplesize N]      v51: set BSP and LIGHT spacing (minimum 1)
                              Legacy relights default to 16; match the BSP spacing
         [-stylesmin N]       crop switched styles (v50 portable only; v51)
         [-notracetrees]      Skip procedural tree shadows in v51 LIGHT
  +rad*                       Alias for +light; +vis* also selects +vis
  -vol* | -new                After +light or +rad*, use v51 volume lighting
                              -notrace and -nosurf leave volume beams enabled
         [-radiosity N] [-nostitching] [-nofilter] [-accuratefilter]
         [-nobackfaceculling] [-tracelight]  Volume settings alone do not enable it
  -v                          Print the resolved compiler plan
  -x87                        Match original single-worker LIGHT red rounding
  -legacyfans                 Match original planar fan shadows, including collapsed edges
  -area N  -point N           After +light, multiply area or point light intensity
  -threads N                  Select 1–16 workers per stage (BSP serial, VIS/LIGHT auto up to 8)
  BSP compatibility: -noweld -nomerge -nosubdiv -nofill -verboseobjects -draw -glview
  -dump                       Print classic v51 LIGHT occlusion masks (1 = blocked)
  -tmpin / -tmpout            Resolve implicit SLV paths under the system temp directory
  -delprt                     Remove the standalone .spt after successful VIS output
  --ini <ShineMap.ini>        Read stage defaults and resolve bare map names via [Directories]
  --log <new.log>             Record resolved inputs, stage options and build result
  --format 50|51              BSP, portal or collision export (default 50); required for conversion
  --legacy-bugs               Reproduce v51 row splitting and allow unsealed BSP without VIS
  --padding-from <old.slv>    With --legacy-bugs, restore unused SPCK bytes from a trusted copy
  --keep-v50-contents         Preserve recovered v50 collision on translucent brushes
  --replay-textures           With --legacy-bugs +bsp -onlyobjs, append original duplicate texture records
  --allow-overlapping-faces   Skip the coplanar overlapping world-face check during +bsp
  --vis-checkpoint <file>     Save or resume exact +vis rows using a trusted local file

Use --dry-run to inspect stage order. Diagnostics also accept a leading --textures <directory>.
Existing SLV edits retain their format. Collision exports are not playable. All output paths must be new.
With -onlyobjs keep geometry unchanged. Full maps must match stored collision brushes in model order.
Full maps also check patches and texture projections. Property-only exports cannot verify geometry.
Append +light to rebake lighting after editing objects. Existing visibility is retained.";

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

fn warn_patch_headers(count: usize) {
    if count > 0 {
        eprintln!(
            "Warning: patches with nonzero header parameters: {count}. TrenchBroom 2026.2 resets them to zero on save. Keep a backup for --restore-patch-headers."
        );
    }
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

fn build_input<'a>(
    path: &Path,
    source: &'a [u8],
    only_objects: bool,
) -> Result<Vec<shinemap::map::Entity<'a>>, String> {
    let mut entities =
        shinemap::map::parse_map(source).map_err(|e| format!("{}: {e}", path.display()))?;
    let has_geometry = |items: &[shinemap::map::Entity<'_>]| {
        items
            .iter()
            .any(|e| !e.brushes.is_empty() || !e.patches.is_empty())
    };
    let check_geometry = only_objects && has_geometry(&entities);
    shinemap::map::prepare_build(&mut entities).map_err(|e| format!("{}: {e}", path.display()))?;
    if check_geometry && !has_geometry(&entities) {
        return Err("all geometry excluded by TrenchBroom layers; cannot verify -onlyobjs".into());
    }
    Ok(entities)
}

fn diagnostic_map<'a>(
    path: &Path,
    source: &'a [u8],
    textures: Option<&Path>,
    format: slv::Format,
) -> Result<Vec<shinemap::map::Entity<'a>>, String> {
    let mut entities = build_input(path, source, false)?;
    if let Some(dir) = textures {
        slv::resolve_materials_as(dir, &mut entities, format)?;
    }
    shinemap::map::move_world_geometry(&mut entities)?;
    Ok(entities)
}

fn check_map(path: &Path, geometry: bool, textures: Option<&Path>) -> Result<(), String> {
    let source = read_source(path)?;
    let entities = diagnostic_map(path, &source, textures, slv::Format::V50)?;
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

fn check_leaks(
    path: &Path,
    output: Option<&Path>,
    textures: Option<&Path>,
    format: slv::Format,
    legacy_bugs: bool,
) -> Result<(), String> {
    use shinemap::bsp::portals::{Flood, line_file};
    let source = read_source(path)?;
    let entities = build_input(path, &source, false)?;
    let (count, flood) = slv::check_leaks_with_options(
        &entities,
        textures,
        slv::BspOptions {
            format,
            legacy_bugs,
            ..Default::default()
        },
    )?;
    println!("world portals={count}");
    match flood {
        Flood::NoSeed => Err("no usable entity origin in open space".into()),
        Flood::Sealed { inside, filled } => {
            println!("sealed: interior leaves={inside}, filled leaves={filled}");
            Ok(())
        }
        Flood::Leak { entity, trail } => {
            if let Some(output) = output {
                write_new(output, line_file(&trail).replace('\n', "\r\n").as_bytes())?;
            }
            Err(format!(
                "leak from entity {entity} to outside ({} trail points)",
                trail.len()
            ))
        }
    }
}

// The output itself is normally absent. Resolve its directory to catch
// aliases such as Bin/../Data/Maps and Data/Maps before creating any file.
fn same_destination(a: &Path, b: &Path) -> bool {
    let resolve = |path: &Path| {
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let parent = parent.canonicalize().ok()?;
        Some(parent.join(path.file_name()?))
    };
    if a == b {
        return true;
    }
    match (resolve(a), resolve(b)) {
        (Some(a), Some(b)) => {
            a == b || (cfg!(windows) && a.as_os_str().eq_ignore_ascii_case(b.as_os_str()))
        }
        _ => false,
    }
}

const DELETED_PORTALS: &str = "LoadPortals: couldn't read .spt: omit -delprt before volume LIGHT";

fn build_bsp(
    path: &Path,
    output: &Path,
    assets: slv::AssetPaths<'_>,
    mut stages: slv::Stages,
    mut options: slv::BspOptions,
    (padding, sidecar, delete_portals): (Option<&Path>, Option<&Path>, bool),
    checkpoint: Option<&Path>,
) -> Result<(), String> {
    let bytes = read_source(path)?;
    let entities = build_input(path, &bytes, false)?;
    // Original VIS deletes the SPRT1 before volume LIGHT opens it.
    // Run BSP and VIS first so their diagnostics and checkpoints survive.
    let missing_portals =
        options.legacy_bugs && delete_portals && stages.light.is_some_and(|o| o.volume.is_some());
    if missing_portals {
        options.lm_resolution = stages
            .light
            .and_then(|o| o.sample_size)
            .or(options.lm_resolution);
        stages.light = None;
    }
    let mut diagnostic = slv::BspSidecar::None;
    let result = slv::compile_with_assets(
        &entities,
        assets,
        stages,
        options,
        checkpoint,
        sidecar.map(|_| &mut diagnostic),
    );
    if let (Some(path), slv::BspSidecar::Leak(text)) = (sidecar, &diagnostic) {
        let trail = path.with_extension("lin");
        if same_destination(&trail, output) {
            return Err("BSP and leak outputs require separate paths".into());
        }
        write_sidecar(&trail, text)?;
    }
    let mut result = result?;
    if missing_portals {
        return Err(DELETED_PORTALS.into());
    }
    if let Some(path) = padding {
        slv::restore_padding(&mut result, &read_file(path, slv::FILE_LIMIT)?)?;
    }
    if let (Some(path), slv::BspSidecar::Portals(portals)) = (sidecar, diagnostic)
        && !delete_portals
    {
        if same_destination(path, output) || output.try_exists().map_err(|e| e.to_string())? {
            return Err("BSP and portal outputs require separate fresh paths".into());
        }
        write_sidecar(path, &portals)?;
    }
    println!(
        "v{} world BSP. Materials without STX dimensions use 64x64.",
        options.format.version()
    );
    write_new(output, &result)
}

fn write_sidecar(path: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    write_new(path, text.replace('\n', "\r\n").as_bytes())
}

fn update_vis(
    base: &[u8],
    output: &Path,
    (portals, delete_portals): (&Path, bool),
    (options, legacy): (shinemap::vis::VisOptions, bool),
    lighting: Option<shinemap::light::LightOptions>,
    textures: slv::AssetPaths<'_>,
    checkpoint: Option<&Path>,
) -> Result<(), String> {
    let text = read_file(portals, MAP_LIMIT)?;
    let vis = slv::update_visibility_with_checkpoint(
        base,
        std::str::from_utf8(&text).map_err(|_| "invalid portal text")?,
        options,
        checkpoint,
    )?;
    // Let VIS validate the sidecar and finish any checkpoint first.
    // Simulate Wine's deletion before LIGHT without losing the input.
    if legacy && delete_portals && lighting.is_some_and(|o| o.volume.is_some()) {
        return Err(DELETED_PORTALS.into());
    }
    if legacy && lighting.is_none() {
        write_new(output, &slv::legacy_order(vis)?)?;
    } else {
        write_update(output, &vis, lighting, textures)?;
    }
    if delete_portals {
        std::fs::remove_file(portals).map_err(|e| format!("{}: {e}", portals.display()))?;
    }
    Ok(())
}

// Keep intermediate archives in memory. A failed LIGHT pass must leave
// the output path available for a corrected command.
fn write_update(
    output: &Path,
    bytes: &[u8],
    lighting: Option<shinemap::light::LightOptions>,
    textures: slv::AssetPaths<'_>,
) -> Result<(), String> {
    match lighting {
        Some(options) => {
            let mut result = slv::relight_with_assets(bytes, options, textures)?;
            if options.legacy_bugs {
                result = slv::legacy_order(result)?;
            }
            write_new(output, &result)
        }
        None => write_new(output, bytes),
    }
}

fn export_collision(
    path: &Path,
    output: &Path,
    textures: Option<&Path>,
    format: slv::Format,
) -> Result<(), String> {
    let bytes = read_source(path)?;
    let entities = diagnostic_map(path, &bytes, textures, format)?;
    let result = slv::compile_collision_as(&entities, format)?;
    println!(
        "Collision-only v{} SLV: no render surfaces or lighting.",
        format.version()
    );
    write_new(output, &result)
}

fn export_portals(
    path: &Path,
    output: &Path,
    textures: Option<&Path>,
    format: slv::Format,
    legacy_bugs: bool,
) -> Result<(), String> {
    let source = read_source(path)?;
    let entities = build_input(path, &source, false)?;
    let rebuilt = slv::build_portals_with_options(
        &entities,
        textures,
        slv::BspOptions {
            format,
            legacy_bugs,
            ..Default::default()
        },
    )?;
    println!(
        "visible faces={}, clusters={}, portals={}, areas={}",
        rebuilt.faces.len(),
        rebuilt.clusters,
        rebuilt.portals.len(),
        rebuilt.areas
    );
    let text = match format {
        slv::Format::V50 => rebuilt.portal_file()?,
        slv::Format::V51 => rebuilt.sprt_file()?,
    }
    .replace('\n', "\r\n");
    write_new(output, text.as_bytes())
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

fn update_objects(
    base: &[u8],
    output: &Path,
    path: &Path,
    textures: slv::AssetPaths<'_>,
    options: slv::BspOptions,
    lighting: Option<shinemap::light::LightOptions>,
    replay_textures: bool,
) -> Result<(), String> {
    let source = read_source(path)?;
    let entities = build_input(path, &source, true)?;
    let update = if replay_textures {
        slv::update_objects_with_texture_replay
    } else {
        slv::update_objects_with_assets
    };
    let result = update(base, &entities, textures, options)?;
    // v51 starts BSP by removing the old SPRT1. -onlyobjs never
    // regenerates it, so even -tracelight fails in the volume loader.
    // Keep the user's files intact instead of publishing a partial edit.
    // The archive version was checked during option validation; v50
    // rejects volume switches there, before loading the MAP.
    if options.legacy_bugs && lighting.is_some_and(|o| o.volume.is_some()) {
        return Err("LoadPortals: couldn't read .spt: -onlyobjs does not rebuild portals; run standalone +light -vol after the edit".into());
    }
    write_update(output, &result.bytes, lighting, textures)?;
    if lighting.is_none() && result.needs_relight {
        eprintln!(
            "ShineMap: lighting inputs changed; run +light on {} to refresh baked lighting",
            output.display()
        );
    }
    Ok(())
}

fn main() -> ExitCode {
    let mut raw = env::args_os().skip(1);
    let mut format = None;
    let mut legacy_bugs = false;
    let mut keep_v50_contents = false;
    let mut replay_textures = false;
    let mut allow_overlapping_faces = false;
    let mut padding = None;
    let mut checkpoint = None;
    let mut ini = None;
    let mut log = None;
    let mut rest = Vec::new();
    while let Some(arg) = raw.next() {
        if arg == "--format" {
            if format.is_some() {
                eprintln!("duplicate --format");
                return ExitCode::from(2);
            }
            format = Some(match raw.next().as_deref().and_then(|v| v.to_str()) {
                Some("50") => slv::Format::V50,
                Some("51") => slv::Format::V51,
                _ => {
                    eprintln!("expected --format 50 or --format 51");
                    return ExitCode::from(2);
                }
            });
        } else if arg == "--log" {
            if log.is_some() || {
                log = raw.next();
                log.is_none()
            } {
                eprintln!("expected one --log <new.log>");
                return ExitCode::from(2);
            }
        } else if arg == "--ini" {
            if ini.is_some() || {
                ini = raw.next();
                ini.is_none()
            } {
                eprintln!("expected one --ini <ShineMap.ini>");
                return ExitCode::from(2);
            }
        } else if arg == "--vis-checkpoint" {
            if checkpoint.is_some() || {
                checkpoint = raw.next();
                checkpoint.is_none()
            } {
                eprintln!("expected one --vis-checkpoint <file>");
                return ExitCode::from(2);
            }
        } else if arg == "--padding-from" {
            if padding.is_some() || {
                padding = raw.next();
                padding.is_none()
            } {
                eprintln!("expected one --padding-from <old.slv>");
                return ExitCode::from(2);
            }
        } else if arg == "--legacy-bugs" {
            legacy_bugs = true;
        } else if arg == "--keep-v50-contents" {
            keep_v50_contents = true;
        } else if arg == "--replay-textures" {
            replay_textures = true;
        } else if arg == "--allow-overlapping-faces" {
            allow_overlapping_faces = true;
        } else {
            let takes_path = matches!(arg.to_str(), Some("--textures" | "--from" | "--output"));
            rest.push(arg);
            if takes_path && let Some(path) = raw.next() {
                rest.push(path);
            }
        }
    }
    let checkpoint = checkpoint.as_deref().map(Path::new);
    if let Some(path) = checkpoint
        && (!rest.iter().any(|arg| plan::is_vis(arg))
            || rest
                .windows(2)
                .any(|p| p[0] == "--output" && Path::new(&p[1]) == path))
    {
        eprintln!("--vis-checkpoint requires +vis and a separate checkpoint path");
        return ExitCode::from(2);
    }
    if (ini.is_some() || log.is_some())
        && !rest
            .iter()
            .any(|arg| arg.to_string_lossy().starts_with('+'))
    {
        eprintln!("--ini and --log require a compiler stage");
        return ExitCode::from(2);
    }
    let bsp_selected = rest.iter().any(|s| s.eq_ignore_ascii_case("+bsp"));
    if replay_textures
        && (!legacy_bugs
            || !bsp_selected
            || !rest.iter().any(|s| s.eq_ignore_ascii_case("-onlyobjs")))
    {
        eprintln!("--replay-textures requires --legacy-bugs +bsp -onlyobjs");
        return ExitCode::from(2);
    }
    if keep_v50_contents && !bsp_selected {
        eprintln!("--keep-v50-contents requires +bsp");
        return ExitCode::from(2);
    }
    if padding.is_some() && !legacy_bugs {
        eprintln!("--padding-from requires --legacy-bugs");
        return ExitCode::from(2);
    }
    if rest.iter().any(|a| a == "--convert") {
        let paths = match rest.as_slice() {
            [mode, src, dst] if mode == "--convert" => Some((src, dst)),
            [mode, src, out, dst] if mode == "--convert" && out == "--output" => Some((src, dst)),
            [out, dst, mode, src] if mode == "--convert" && out == "--output" => Some((src, dst)),
            _ => None,
        };
        let (Some((src, dst)), Some(target), false) = (paths, format, legacy_bugs) else {
            eprintln!("expected --format <50|51> --convert <base.slv> <new.slv>");
            return ExitCode::from(2);
        };
        return finish(
            read_file(Path::new(src), slv::FILE_LIMIT)
                .and_then(|bytes| slv::convert(&bytes, target))
                .and_then(|bytes| write_new(Path::new(dst), &bytes)),
        );
    }
    let build = bsp_selected && !rest.iter().any(|s| s.eq_ignore_ascii_case("-onlyobjs"));
    if allow_overlapping_faces && !build {
        eprintln!("--allow-overlapping-faces requires a new BSP (+bsp without -onlyobjs)");
        return ExitCode::from(2);
    }
    if !build && padding.is_some() {
        eprintln!("--padding-from requires a new BSP");
        return ExitCode::from(2);
    }
    if legacy_bugs
        && !bsp_selected
        && !rest.iter().any(|s| {
            plan::is_light(s) || plan::is_vis(s) || s == "--export-portals" || s == "--check-leaks"
        })
    {
        eprintln!("--legacy-bugs requires BSP, VIS, LIGHT, --export-portals or --check-leaks");
        return ExitCode::from(2);
    }
    if !build
        && format.is_some()
        && !rest.iter().any(|s| {
            s == "--export-collision"
                || s == "--export-portals"
                || s == "--check-leaks"
                || s == "--list-effector-images"
        })
    {
        if bsp_selected {
            eprintln!("omit --format with -onlyobjs; the output keeps the input SLV version");
        } else {
            eprintln!("use --convert to change an existing SLV's format");
        }
        return ExitCode::from(2);
    }
    let format = format.unwrap_or_default();
    let mut args = rest.into_iter().peekable();
    if args.next_if(|s| s == "--list-effector-images").is_some() {
        let (Some(root), None) = (args.next(), args.next()) else {
            eprintln!("{HELP}");
            return ExitCode::from(2);
        };
        return finish(
            slv::effector_images(Path::new(&root), format).and_then(|images| {
                let mut out = std::io::stdout().lock();
                for (name, image) in images {
                    if name.iter().chain(&image).any(u8::is_ascii_control) {
                        return Err("control character in SES name or image".into());
                    }
                    out.write_all(&name)
                        .and_then(|_| out.write_all(b"\t"))
                        .and_then(|_| out.write_all(&image))
                        .and_then(|_| out.write_all(b"\n"))
                        .map_err(|e| e.to_string())?;
                }
                Ok(())
            }),
        );
    }
    if args.next_if(|s| s == "--restore-patch-headers").is_some() {
        let (Some(backup), Some(edited), Some(output), None) =
            (args.next(), args.next(), args.next(), args.next())
        else {
            eprintln!("{HELP}");
            return ExitCode::from(2);
        };
        return finish((|| {
            let original = read_file(Path::new(&backup), MAP_LIMIT)?;
            let edited = read_file(Path::new(&edited), MAP_LIMIT)?;
            let (source, count) = shinemap::map::restore_patch_headers(&original, &edited)?;
            write_new(Path::new(&output), &source)?;
            println!("Restored patch headers: {count}");
            Ok(())
        })());
    }
    if let Some(action) =
        args.next_if(|s| s == "--restore-inline-collision" || s == "--restore-world-collision")
    {
        let (Some(source), Some(rebuilt), Some(output), None) =
            (args.next(), args.next(), args.next(), args.next())
        else {
            eprintln!("{HELP}");
            return ExitCode::from(2);
        };
        return finish((|| {
            let original = read_file(Path::new(&source), slv::FILE_LIMIT)?;
            let rebuilt = read_file(Path::new(&rebuilt), slv::FILE_LIMIT)?;
            let (bytes, count) = if action == "--restore-world-collision" {
                slv::restore_world_collision(&original, &rebuilt)?
            } else {
                slv::restore_inline_collision(&original, &rebuilt)?
            };
            write_new(Path::new(&output), &bytes)?;
            println!(
                "Restored zero-thickness brushes: {count}. Keep the unmodified rebuild for further edits."
            );
            Ok(())
        })());
    }
    if args.next_if(|s| s == "--decompile-map").is_some() {
        let retain_axes = args.next_if(|s| s == "--preserve-axes").is_some();
        let (Some(source), Some(output), None) = (args.next(), args.next(), args.next()) else {
            eprintln!("{HELP}");
            return ExitCode::from(2);
        };
        return finish(
            read_file(Path::new(&source), slv::FILE_LIMIT)
                .and_then(|bytes| slv::decompile_map_with_axes(&bytes, retain_axes))
                .and_then(|map| {
                    if retain_axes {
                        println!("Preserved diagonal axes: {}", map.preserved_axes);
                    }
                    warn_patch_headers(map.nonzero_patch_headers);
                    if !map.collapsed.is_empty() {
                        eprintln!("Warning: omitted zero-thickness collision brushes: {:?}", map.collapsed);
                    }
                    if !map.restored_solids.is_empty() {
                        eprintln!("Warning: cleared Trans on hidden v50 brushes to preserve solid collision: {:?}", map.restored_solids);
                    }
                    eprintln!(
                        "Reconstructed {} brushes and {} patches; {} fallback materials, {} approximate projections.",
                        map.brushes, map.patches, map.fallbacks, map.approximations
                    );
                    if map.off_axis_projections != 0 {
                        eprintln!(
                            "Projections using a coordinate omitted by classic MAP for the face normal: {}.",
                            map.off_axis_projections
                        );
                    }
                    eprintln!("Original groups and face order are lost; embedded models and effects need their assets.");
                    write_new(Path::new(&output), &map.source)
                }),
        );
    }
    if args.next_if(|s| s == "--rewrite-map").is_some() {
        let (Some(source), Some(output), None) = (args.next(), args.next(), args.next()) else {
            eprintln!("{HELP}");
            return ExitCode::from(2);
        };
        return finish(read_source(Path::new(&source)).and_then(|bytes| {
            let entities = shinemap::map::parse_map(&bytes)?;
            warn_patch_headers(
                entities
                    .iter()
                    .flat_map(|e| &e.patches)
                    .filter(|p| p.parameters != [0.; 3])
                    .count(),
            );
            write_new(Path::new(&output), &shinemap::map::write_map(&entities)?)
        }));
    }
    if args.next_if(|s| s == "--recover-model").is_some() {
        let (Some(source), Some(model), Some(output), None) =
            (args.next(), args.next(), args.next(), args.next())
        else {
            eprintln!("{HELP}");
            return ExitCode::from(2);
        };
        return finish(
            read_file(Path::new(&source), slv::FILE_LIMIT)
                .and_then(|bytes| {
                    slv::recover_model(
                        &bytes,
                        model.to_str().ok_or("invalid model name")?.as_bytes(),
                    )
                })
                .and_then(|smd| write_new(Path::new(&output), &smd)),
        );
    }
    if args.next_if(|s| s == "--export-model-preview").is_some() {
        let (Some(model), Some(output), None) = (args.next(), args.next(), args.next()) else {
            eprintln!("{HELP}");
            return ExitCode::from(2);
        };
        return finish(
            read_file(Path::new(&model), 64 << 20)
                .and_then(|bytes| slv::model_preview(&bytes))
                .and_then(|obj| write_new(Path::new(&output), &obj)),
        );
    }
    if args.next_if(|s| s == "--export-objects").is_some() {
        let (Some(base), Some(output), None) = (args.next(), args.next(), args.next()) else {
            eprintln!("{HELP}");
            return ExitCode::from(2);
        };
        return finish(export_objects(Path::new(&base), Path::new(&output)));
    }
    let textures = if args.next_if(|s| s == "--textures").is_some() {
        let Some(dir) = args.next() else {
            eprintln!("{HELP}");
            return ExitCode::from(2);
        };
        Some(dir)
    } else {
        None
    };
    let dir = textures.as_deref().map(Path::new);
    if let Some(mode) = args.next_if(|s| s == "--export-portals" || s == "--export-collision") {
        let (Some(source), Some(output), None) = (args.next(), args.next(), args.next()) else {
            eprintln!("{HELP}");
            return ExitCode::from(2);
        };
        if mode == "--export-collision" {
            return finish(export_collision(
                Path::new(&source),
                Path::new(&output),
                dir,
                format,
            ));
        }
        return finish(export_portals(
            Path::new(&source),
            Path::new(&output),
            dir,
            format,
            legacy_bugs,
        ));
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
            dir,
            format,
            legacy_bugs,
        ));
    }
    if let Some(mode) = args.next_if(|s| s == "--check" || s == "--check-geometry") {
        if args.len() != 1 {
            eprintln!("{HELP}");
            return ExitCode::from(2);
        }
        let arg = args.next().unwrap();
        let path = Path::new(&arg);
        return finish(check_map(path, mode == "--check-geometry", dir));
    }
    if args.len() == 1 {
        if args.peek().is_some_and(|s| s == "--help" || s == "-h") {
            println!("{HELP}");
            return ExitCode::SUCCESS;
        }
        if args.peek().is_some_and(|s| s == "--version") {
            println!("ShineMap {} (SBSP v50/v51)", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
    }
    let dry_run = args.next_if(|s| s == "--dry-run").is_some();
    let mut output = if !dry_run && args.next_if(|s| s == "--output").is_some() {
        let Some(path) = args.next() else {
            eprintln!("{HELP}");
            return ExitCode::from(2);
        };
        Some(path)
    } else {
        None
    };
    let mut paths = if !dry_run && args.next_if(|s| s == "--from").is_some() {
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
    let (mut plan, scales) = match CompilePlan::parse_stages(args, legacy_bugs) {
        Ok(plan) => plan,
        Err(message) => {
            eprintln!("ShineMap: {message}\n\n{HELP}");
            return ExitCode::from(2);
        }
    };
    let ini = match ini
        .as_deref()
        .map(Path::new)
        .map(|p| read_file(p, 1024 * 1024).map(|bytes| (p, bytes)))
        .transpose()
    {
        Ok(v) => v,
        Err(e) => return finish(Err(e)),
    };
    let bare = plan.map.file_name() == Some(plan.map.as_os_str()) && plan.map.extension().is_none();
    let dirs = match &ini {
        Some((path, bytes)) if bare => {
            match ini::directories(bytes, path, dir.is_some(), legacy_bugs) {
                Ok(d) => d,
                Err(e) => return finish(Err(e)),
            }
        }
        _ => ini::Directories::default(),
    };
    let standalone_vis = matches!(plan.passes.first(), Some(Pass::Vis(_)));
    let assets = slv::AssetPaths {
        textures: dir.or(dirs.textures.as_deref()),
        effectors: dirs.effectors.as_deref(),
        models: dirs.models.as_deref(),
    };
    let mut sidecar = None;
    if bare && (ini.is_some() || plan.tmp_in || plan.tmp_out) {
        let stem = plan.map.clone();
        let temporary = env::temp_dir();
        let input = if plan.tmp_in {
            Some(&temporary)
        } else {
            dirs.slv.as_ref()
        };
        let dest = if plan.tmp_out {
            Some(&temporary)
        } else {
            dirs.slv.as_ref()
        };
        let slv = stem.with_extension("slv");
        let portals = stem.with_extension("spt");
        if !dry_run && paths.is_none() && output.is_none() && build {
            output = dest.map(|p| p.join(&slv).into_os_string());
        }
        if !dry_run
            && paths.is_none()
            && (standalone_vis
                || matches!(
                    plan.passes.first(),
                    Some(Pass::Bsp {
                        only_objects: true,
                        ..
                    })
                ))
            && let Some(base) = input
        {
            let target = output
                .take()
                .or_else(|| dest.map(|p| p.join(&slv).into_os_string()));
            paths = target.map(|out| (base.join(&slv).into_os_string(), out));
        }
        if standalone_vis {
            plan.map = dirs.temp.as_deref().unwrap_or(Path::new("")).join(portals);
        } else if matches!(plan.passes.first(), Some(Pass::Light(_))) {
            plan.map = input.map_or(slv.clone(), |p| p.join(&slv));
        } else {
            plan.map = dirs
                .maps
                .as_deref()
                .unwrap_or(Path::new(""))
                .join(stem.with_extension("map"));
            if build {
                sidecar = dirs.temp.map(|p| p.join(portals));
            }
        }
    }
    // Existing archives determine which INI keys are meaningful. Preview
    // never opens a map. Show the full standalone option set unless the
    // recovery switch already establishes a v50 input for -onlyobjs.
    let (base_path, output) = match (output.as_deref(), &paths) {
        (None, None) if dry_run => (None, None),
        (Some(out), None) if build => (None, Some(Path::new(out))),
        (Some(out), None) if matches!(plan.passes.as_slice(), [Pass::Light(_)]) => {
            (Some(plan.map.as_path()), Some(Path::new(out)))
        }
        (None, Some((base, out)))
            if !build && !matches!(plan.passes.first(), Some(Pass::Light(_))) =>
        {
            (Some(Path::new(base)), Some(Path::new(out)))
        }
        _ => {
            eprintln!("ShineMap: invalid stage combination or missing --output/--from\n{HELP}");
            return ExitCode::from(2);
        }
    };
    let base = match base_path
        .map(|path| read_file(path, slv::FILE_LIMIT))
        .transpose()
    {
        Ok(bytes) => bytes,
        Err(message) => return finish(Err(message)),
    };
    let v51 = if let Some(bytes) = &base {
        match shinemap::spck::ResourceArchive::parse(bytes).and_then(|a| a.read(b"SHeader", 8)) {
            Ok(Some(header)) => header == b"SBSP\x33\0\0\0",
            _ => return finish(Err("invalid SLV header".into())),
        }
    } else {
        (!build && !keep_v50_contents) || format == slv::Format::V51
    };
    if legacy_bugs && let Err(message) = plan.validate_legacy_options(v51) {
        return finish(Err(message));
    }
    if let Some((path, bytes)) = ini {
        match ini::apply(
            &bytes,
            &mut plan.passes,
            v51,
            legacy_bugs,
            &mut plan.diagnostics,
        ) {
            Ok(verbose) => plan.verbose |= verbose,
            Err(message) => {
                eprintln!("ShineMap: {}: {message}", path.display());
                return ExitCode::from(2);
            }
        }
    }
    // v51 0043cf30 prints only a nonzero final level. Keep Some(0)
    // through INI lookup so -level 0 can suppress a configured level.
    // v50 004370d0 prints the switch value even when zero.
    if v51 && plan.diagnostics.test_level == Some(0) {
        plan.diagnostics.test_level = None;
    }
    if let Err(message) = plan::apply_light_scales(&mut plan.passes, scales) {
        eprintln!("ShineMap: {message}");
        return ExitCode::from(2);
    }
    if checkpoint.is_some()
        && !plan
            .passes
            .iter()
            .any(|p| matches!(p, Pass::Vis(v) if !v.fast))
    {
        eprintln!("--vis-checkpoint requires exact +vis");
        return ExitCode::from(2);
    }
    if let Some(Pass::Bsp { options, .. }) = plan.passes.first_mut() {
        if keep_v50_contents && (v51 || options.full_detail) {
            eprintln!("--keep-v50-contents requires v50 without -fulldetail");
            return ExitCode::from(2);
        }
        options.keep_v50_contents = keep_v50_contents;
        options.allow_overlapping_faces = allow_overlapping_faces;
        options.format = format;
        options.legacy_bugs = legacy_bugs;
    }
    if let Some(Pass::Light(options)) = plan.passes.last_mut() {
        options.legacy_bugs = legacy_bugs;
        // Original standalone LIGHT uses 16 even with no INI or a zero
        // LMResolution. Leave None for portable archive recovery.
        if legacy_bugs && v51 && !build {
            options.lm_resolution.get_or_insert(16);
        }
    }
    if (plan.fake_map || plan.test_expand)
        && !matches!(plan.passes.first(), Some(Pass::Bsp { only_objects:false, options }) if options.format == slv::Format::V51)
    {
        eprintln!("ShineMap: -fakemap and -testexpand require a new v51 BSP");
        return ExitCode::from(2);
    }
    if dry_run || plan.verbose {
        println!("Map: {}", plan.map.display());
        for pass in &plan.passes {
            println!("{pass:?}");
            for line in plan.diagnostics.lines(pass, v51) {
                println!("\t{line}");
            }
        }
    }
    let Some(out) = output else {
        return ExitCode::SUCCESS;
    };
    let mut destinations = vec![out.to_path_buf()];
    let log = log.as_deref().map(Path::new);
    if let Some(path) = log {
        if same_destination(path, &plan.map)
            || padding
                .as_deref()
                .is_some_and(|p| same_destination(path, Path::new(p)))
        {
            eprintln!("ShineMap: --log requires a separate path from compiler inputs");
            return ExitCode::from(2);
        }
        destinations.push(path.to_path_buf());
    }
    if let Some(path) = &sidecar {
        destinations.push(path.with_extension("lin"));
        if !plan.delete_portals {
            destinations.push(path.clone());
        }
    }
    if plan.fake_map {
        destinations.push(out.with_file_name("fakemap.map"));
    }
    if plan.test_expand {
        destinations.push(out.with_file_name("expanded.map"));
    }
    if let Some(path) = checkpoint {
        destinations.push(path.to_path_buf());
    }
    for (i, path) in destinations.iter().enumerate() {
        if destinations[..i]
            .iter()
            .any(|other| same_destination(path, other))
        {
            eprintln!(
                "ShineMap: compiler outputs and VIS checkpoint require separate paths: {}",
                path.display()
            );
            return ExitCode::from(2);
        }
    }
    if matches!(
        plan.passes.as_slice(),
        [
            Pass::Bsp {
                only_objects: true,
                ..
            },
            Pass::Vis(_),
            ..
        ]
    ) {
        eprintln!(
            "ShineMap: -onlyobjs retains existing visibility; use standalone +vis with a portal file"
        );
        return ExitCode::from(2);
    }
    if dir.is_some() && matches!(plan.passes.as_slice(), [Pass::Vis(_)]) {
        eprintln!("ShineMap: standalone +vis does not use --textures");
        return ExitCode::from(2);
    }
    let started = std::time::Instant::now();
    let mut report = match log
        .map(|path| -> std::io::Result<_> {
            let mut file = File::create_new(path)?;
            write!(
                file,
                "*** Begin ShineMap ***\r\nMap: {}\r\n",
                plan.map.display()
            )?;
            if let Some(base) = base_path {
                write!(file, "Base: {}\r\n", base.display())?;
            }
            for pass in &plan.passes {
                write!(file, "{pass:?}\r\n")?;
                for line in plan.diagnostics.lines(pass, v51) {
                    write!(file, "\t{line}\r\n")?;
                }
            }
            write!(file, "Output: {}\r\n", out.display())?;
            Ok(file)
        })
        .transpose()
    {
        Ok(file) => file,
        Err(e) => return finish(Err(format!("{}: {e}", log.unwrap().display()))),
    };
    let mut complete = |result: Result<(), String>| {
        if let Some(file) = &mut report {
            let status = match &result {
                Ok(()) => format!("Done compile level file '{}'", out.display()),
                Err(e) => format!("ERROR: {e}"),
            };
            if let Err(e) = write!(
                file,
                "{status}\r\n{:.3} seconds elapsed\r\n",
                started.elapsed().as_secs_f64()
            )
            .and_then(|_| file.sync_all())
            {
                eprintln!("ShineMap: writing compiler log: {e}");
                if result.is_ok() {
                    return ExitCode::FAILURE;
                }
            }
        }
        finish(result)
    };
    match (plan.passes.as_slice(), base.as_deref()) {
        (
            [
                Pass::Bsp {
                    only_objects: false,
                    options,
                },
                rest @ ..,
            ],
            None,
        ) => {
            if plan.fake_map || plan.test_expand {
                let dump = || -> Result<(), String> {
                    let bytes = read_source(&plan.map)?;
                    let entities = build_input(&plan.map, &bytes, false)?;
                    for (enabled, expand, name) in [
                        (plan.fake_map, false, "fakemap.map"),
                        (plan.test_expand, true, "expanded.map"),
                    ] {
                        if enabled {
                            let text = slv::debug_map(&entities, assets, *options, expand)?;
                            write_new(&out.with_file_name(name), text.as_bytes())?;
                        }
                    }
                    if plan.test_expand {
                        return Err("can't proceed after expanding brushes".into());
                    }
                    Ok(())
                };
                if let Err(e) = dump() {
                    return complete(Err(e));
                }
            }
            let mut stages = slv::Stages::default();
            for pass in rest {
                match *pass {
                    Pass::Vis(options) => stages.vis = Some(options),
                    Pass::Light(options) => stages.light = Some(options),
                    Pass::Bsp { .. } => unreachable!(),
                }
            }
            complete(build_bsp(
                &plan.map,
                out,
                assets,
                stages,
                *options,
                (
                    padding.as_deref().map(Path::new),
                    sidecar.as_deref(),
                    plan.delete_portals,
                ),
                checkpoint,
            ))
        }
        (
            [
                Pass::Bsp {
                    only_objects: true,
                    options,
                },
                rest @ ..,
            ],
            Some(base),
        ) => {
            let lighting = match rest {
                [] => None,
                [Pass::Light(options)] => Some(*options),
                _ => unreachable!(),
            };
            complete(update_objects(
                base,
                out,
                &plan.map,
                assets,
                *options,
                lighting,
                replay_textures,
            ))
        }
        ([Pass::Light(options)], Some(base)) => {
            complete(write_update(out, base, Some(*options), assets))
        }
        ([Pass::Vis(options), rest @ ..], Some(base)) => {
            let lighting = match rest {
                [Pass::Light(options)] => Some(*options),
                [] => None,
                _ => unreachable!(),
            };
            if plan.delete_portals
                && !plan
                    .map
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("spt"))
            {
                return complete(Err("-delprt requires an .spt input".into()));
            }
            complete(update_vis(
                base,
                out,
                (&plan.map, plan.delete_portals),
                (*options, legacy_bugs),
                lighting,
                assets,
                checkpoint,
            ))
        }
        _ => {
            eprintln!("ShineMap: invalid stage combination or missing --output/--from\n{HELP}");
            ExitCode::from(2)
        }
    }
}
