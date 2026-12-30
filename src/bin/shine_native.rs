fn main() {
    let args: Vec<_> = std::env::args_os().collect();
    if args.get(1).is_some_and(|arg| arg == "--projectile-trace") {
        if let Err(error) = shine_launcher::frontend::map_view::trace_projectiles(&args[2..]) {
            eprintln!("Cannot run projectile trace: {error}");
            std::process::exit(1);
        }
        return;
    }
    if args.get(1).is_some_and(|arg| arg == "--physics-trace") {
        if let Err(error) = shine_launcher::frontend::map_view::trace_physics(&args[2..]) {
            eprintln!("Cannot run physics trace: {error}");
            std::process::exit(1);
        }
        return;
    }
    if args.get(1).is_some_and(|arg| arg == "--inspect-demo") {
        if args.len() != 3 {
            eprintln!("Usage: ShineNative --inspect-demo <file.sdm>");
            std::process::exit(2);
        }
        if let Err(error) = inspect_demo(&args[2]) {
            eprintln!("Cannot inspect demo: {error}");
            std::process::exit(1);
        }
        return;
    }
    if args.get(1).is_some_and(|arg| arg == "--ai-trace") {
        let str_args: Vec<String> = args[2..]
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        if let Err(error) = run_headless_ai_trace(&str_args) {
            eprintln!("Cannot run headless AI trace: {error}");
            std::process::exit(1);
        }
        return;
    }
    if args.get(1).is_some_and(|arg| arg == "--render-snapshot") {
        let str_args: Vec<String> = args[2..]
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        if let Err(error) = run_render_snapshot(&str_args) {
            eprintln!("Cannot render snapshot: {error}");
            std::process::exit(1);
        }
        return;
    }
    println!("ShineNative {} ({})", env!("CARGO_PKG_VERSION"), env!("SHINE_GIT_VERSION"));
    let mut custom_maps_dirs = Vec::new();
    let mut filtered = Vec::new();
    let mut i = 1usize;
    while i < args.len() {
        if args[i] == "--legacy" {
            shine_launcher::set_legacy_mode(true);
            i += 1;
        } else if args[i] == "--custom-maps" {
            let Some(dir) = args.get(i + 1) else {
                eprintln!("Missing directory after --custom-maps");
                std::process::exit(2);
            };
            custom_maps_dirs.push(std::path::PathBuf::from(dir));
            i += 2;
        } else {
            filtered.push(args[i].to_string_lossy().as_bytes().to_vec());
            i += 1;
        }
    }
    if !custom_maps_dirs.is_empty() {
        shine_launcher::engine::custom_maps::set_cli_custom_maps_dirs(custom_maps_dirs);
    }
    shine_launcher::engine::runtime::run_with_args(&filtered);
}

fn run_render_snapshot(args: &[String]) -> Result<(), String> {
    use shine_launcher::frontend::sdl3_window::{
        render_parity_snapshots, GlBackendKind, RenderSnapshotConfig, RenderSnapshotShot,
    };
    use std::path::PathBuf;

    let mut cfg = RenderSnapshotConfig {
        replay_frames: false,
        spawn_draw: false,
        mirror_player: None,
        sonic_at: None,
        lab_scenario: None,
        lab_trace: None,
        lab_spray_rng: None,
        lab_spray_draws: None,
        data_dir: PathBuf::from("../NMG/HTT/Data"),
        custom_maps_dirs: Vec::new(),
        map_name: String::from("enter"),
        backend: GlBackendKind::Legacy,
        width: 640,
        height: 480,
        out_dir: PathBuf::from("/tmp/shine_parity_shots"),
        shots: Vec::new(),
        save_shots: Default::default(),
        portals: true,
        portals_recursive: true,
        detail_textures: true,
        show_fog: true,
        coronas: true,
        sky_texture: true,
        lightmaps: true,
        mip_mapping: true,
        sky_quality_high: true,
        bump_mapping: false,
        enhanced_shadows: false,
        smoke_trails: false,
        show_weapon: true,
        gamma: 1.8,
    };

    let parse_bool = |s: &str, flag: &str| -> Result<bool, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Ok(true),
            "0" | "false" | "no" | "off" => Ok(false),
            _ => Err(format!("invalid boolean for {flag}: {s:?}")),
        }
    };

    let mut i = 0usize;
    while i < args.len() {
        let flag = args[i].as_str();
        let next = |idx: usize| -> Result<&str, String> {
            args.get(idx + 1)
                .map(String::as_str)
                .ok_or_else(|| format!("missing value for {flag}"))
        };
        match flag {
            "--data" => { cfg.data_dir = PathBuf::from(next(i)?); i += 2; }
            "--custom-maps" => { cfg.custom_maps_dirs.push(PathBuf::from(next(i)?)); i += 2; }
            "--map" => { cfg.map_name = next(i)?.to_string(); i += 2; }
            "--backend" => {
                let val = next(i)?;
                cfg.backend = GlBackendKind::parse_config(val)
                    .ok_or_else(|| format!("invalid --backend: {val:?} (expected legacy|modern)"))?;
                i += 2;
            }
            "--width" => { cfg.width = next(i)?.parse().map_err(|_| "invalid --width")?; i += 2; }
            "--height" => { cfg.height = next(i)?.parse().map_err(|_| "invalid --height")?; i += 2; }
            "--out-dir" => { cfg.out_dir = PathBuf::from(next(i)?); i += 2; }
            "--sonic-at" => {
                let values = next(i)?.split(',').map(|v| v.trim().parse::<f32>())
                    .collect::<Result<Vec<_>, _>>().map_err(|_| "invalid --sonic-at")?;
                if values.len() != 3 || !values.iter().all(|v| v.is_finite()) {
                    return Err("--sonic-at requires finite x,y,z coordinates".into());
                }
                cfg.sonic_at = Some([values[0], values[1], values[2]]);
                i += 2;
            }
            "--lab-scenario" => {
                cfg.lab_scenario = Some(next(i)?.to_string());
                i += 2;
            }
            "--lab-spray-draws" => {
                let (name, values) = next(i)?.split_once(':').ok_or("expected spray:draws,draws,...")?;
                let draws = values.split(',').map(str::parse).collect::<Result<Vec<u32>, _>>()
                    .map_err(|_| "invalid spray draw count")?;
                if draws.iter().any(|&n| n > 10_000_000) { return Err("invalid spray draw count".into()); }
                cfg.lab_spray_draws = Some((name.to_owned(), draws));
                i += 2;
            }
            "--lab-spray-rng" => {
                let (name, values) = next(i)?.split_once(':').ok_or("expected spray:seed,seed,...")?;
                let seeds = values.split(',').map(str::parse).collect::<Result<Vec<u32>, _>>()
                    .map_err(|_| "invalid spray seed")?;
                cfg.lab_spray_rng = Some((name.to_owned(), seeds));
                i += 2;
            }
            "--lab-trace" => {
                cfg.lab_trace = Some(PathBuf::from(next(i)?));
                i += 2;
            }
            "--save-shot" => {
                cfg.save_shots.insert(next(i)?.to_owned());
                i += 2;
            }
            "--shots" => {
                for spec in next(i)?.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                    let (name, rest) = spec
                        .split_once(':')
                        .ok_or_else(|| format!("shot must be name:x,y,z,yaw,pitch,time, got {spec:?}"))?;
                    let nums: Vec<f32> = rest
                        .split(',')
                        .map(|p| p.trim().parse::<f32>())
                        .collect::<Result<_, _>>()
                        .map_err(|_| format!("invalid floats in shot {spec:?}"))?;
                    if !matches!(nums.len(), 6..=9 | 12 | 14 | 20) || nums.iter().any(|v| !v.is_finite()) {
                        return Err(format!("shot needs finite x,y,z,yaw,pitch,time[,vfov[,material_time[,aspect[,gun_forward,gun_right,gun_up[,speed,signed_stride[,forward_xyz,up_xyz]]]]]]: {spec:?}"));
                    }
                    let projection_aspect = nums.get(8).copied();
                    if projection_aspect.is_some_and(|v| !(0.1..=10.0).contains(&v)) {
                        return Err(format!("projection aspect out of range: {spec:?}"));
                    }
                    let vfov = nums.get(6).copied();
                    if vfov.is_some_and(|v| !(0.01..=179.0).contains(&v)) {
                        return Err(format!("vertical FOV out of range: {}", vfov.unwrap()));
                    }
                    cfg.shots.push(RenderSnapshotShot {
                        name: name.trim().to_string(),
                        pos: [nums[0], nums[1], nums[2]],
                        yaw_deg: nums[3],
                        pitch_deg: nums[4],
                        time_sec: nums[5],
                        material_time: nums.get(7).copied(),
                        projection_aspect,
                        gun_offset: if nums.len() >= 12 { [nums[9], nums[10], nums[11]] } else { [0.0; 3] },
                        horizontal_speed: nums.get(12).copied().unwrap_or_default(),
                        signed_stride: nums.get(13).copied().unwrap_or_default(),
                        view_axes: (nums.len() == 20).then(|| [[nums[14],nums[15],nums[16]], [nums[17],nums[18],nums[19]]]),
                        vfov,
                    });
                }
                i += 2;
            }
            "--portals" => { cfg.portals = parse_bool(next(i)?, flag)?; i += 2; }
            "--portals-recursive" => { cfg.portals_recursive = parse_bool(next(i)?, flag)?; i += 2; }
            "--detail" => { cfg.detail_textures = parse_bool(next(i)?, flag)?; i += 2; }
            "--fog" => { cfg.show_fog = parse_bool(next(i)?, flag)?; i += 2; }
            "--coronas" => { cfg.coronas = parse_bool(next(i)?, flag)?; i += 2; }
            "--sky" => { cfg.sky_texture = parse_bool(next(i)?, flag)?; i += 2; }
            "--sky-quality" => { cfg.sky_quality_high = parse_bool(next(i)?, flag)?; i += 2; }
            "--replay-frames" => { cfg.replay_frames = parse_bool(next(i)?, flag)?; i += 2; }
            "--spawn-draw" => { cfg.spawn_draw = parse_bool(next(i)?, flag)?; i += 2; }
            "--mirror-player" => {
                let (model, color) = next(i)?.split_once(':').ok_or("expected MODEL:COLOR")?;
                cfg.mirror_player = Some((model.to_owned(), color.parse().map_err(|_| "invalid player color")?));
                i += 2;
            }
            "--lightmaps" => { cfg.lightmaps = parse_bool(next(i)?, flag)?; i += 2; }
            "--mipmaps" => { cfg.mip_mapping = parse_bool(next(i)?, flag)?; i += 2; }
            "--bump" => { cfg.bump_mapping = parse_bool(next(i)?, flag)?; i += 2; }
            "--enhanced-shadows" => { cfg.enhanced_shadows = parse_bool(next(i)?, flag)?; i += 2; }
            "--smoke-trails" => { cfg.smoke_trails = parse_bool(next(i)?, flag)?; i += 2; }
            "--show-weapon" => { cfg.show_weapon = parse_bool(next(i)?, flag)?; i += 2; }
            "--legacy" => {
                shine_launcher::set_legacy_mode(true);
                i += 1;
            }
            "--gamma" => {
                cfg.gamma = next(i)?.parse::<f32>().map_err(|_| "invalid --gamma")?;
                i += 2;
            }
            "--help" | "-h" => {
                eprintln!(
                    "Usage: ShineNative --render-snapshot --backend legacy|modern --map <name>\n\
                     \x20 --shots \"name:x,y,z,yaw,pitch,time[,vfov[,material_time[,aspect]]];...\" --out-dir <dir> (defaults to OG 90 deg horizontal FOV)\n\
                     \x20 [--save-shot name] (repeat to save selected shots only; all shots still render)\n\
                     \x20 [--sonic-at x,y,z] (cloud at 0s, burst at 0.1s; chronological shots)\n\
                     \x20 [--data ../NMG/HTT/Data] [--width 640] [--height 480] [--gamma 1.8] [--legacy]\n\
                     \x20 [--portals 1] [--portals-recursive 1] [--detail 1] [--fog 1]\n\
                     \x20 [--coronas 1] [--sky 1] [--sky-quality 1] [--lightmaps 1] [--mipmaps 1] [--bump 0] [--enhanced-shadows 0] [--smoke-trails 0] [--show-weapon 1] [--replay-frames 0] [--spawn-draw 0] [--mirror-player MODEL:COLOR]"
                );
                return Ok(());
            }
            other => return Err(format!("unknown --render-snapshot flag: {other}")),
        }
    }
    if cfg.shots.is_empty() {
        return Err("at least one --shots entry is required".to_string());
    }
    for name in &cfg.save_shots {
        if !cfg.shots.iter().any(|shot| &shot.name == name) {
            return Err(format!("--save-shot names an unknown shot: {name}"));
        }
    }
    if cfg.sonic_at.is_some() && (cfg.shots[0].time_sec < 0.0
        || cfg.shots.windows(2).any(|s| s[1].time_sec < s[0].time_sec)) {
        return Err("--sonic-at needs chronological shots starting at or after 0s".into());
    }
    render_parity_snapshots(cfg)
}

fn run_headless_ai_trace(args: &[String]) -> Result<(), String> {
    use shine_launcher::engine::bot_logic::BotRosterEntry;
    use shine_launcher::engine::ctf::{Actor, CtfMatch, Team};
    use shine_launcher::frontend::map_view::WeaponRulesOverrides;
    use std::path::PathBuf;

    let mut data_dir = PathBuf::from("../NMG/HTT/Data");
    let mut custom_maps_dirs: Vec<PathBuf> = Vec::new();
    let mut map_name = String::from("af");
    let mut mode = String::from("ctf");
    let mut bots_spec = String::from("Baster t=1 s=0 n=Baster;LR300 t=2 s=0 n=LR300");
    let mut duration: f32 = 10.0;
    let mut dt: f32 = 0.05;
    let mut start_time: f32 = 1.0;
    let mut pin_spawns: Option<String> = None;
    let mut developer_override: Option<f32> = None;

    let mut i = 0usize;
    while i < args.len() {
        let flag = args[i].as_str();
        let next = |idx: usize| -> Result<&str, String> {
            args.get(idx + 1)
                .map(String::as_str)
                .ok_or_else(|| format!("missing value for {flag}"))
        };
        match flag {
            "--data" => {
                data_dir = PathBuf::from(next(i)?);
                i += 2;
            }
            "--custom-maps" => {
                custom_maps_dirs.push(PathBuf::from(next(i)?));
                i += 2;
            }
            "--map" => {
                map_name = next(i)?.to_string();
                i += 2;
            }
            "--mode" => {
                mode = next(i)?.to_ascii_lowercase();
                i += 2;
            }
            "--bots" => {
                bots_spec = next(i)?.to_string();
                i += 2;
            }
            "--duration" => {
                duration = next(i)?
                    .parse::<f32>()
                    .map_err(|_| "invalid --duration".to_string())?;
                i += 2;
            }
            "--dt" => {
                dt = next(i)?
                    .parse::<f32>()
                    .map_err(|_| "invalid --dt".to_string())?;
                i += 2;
            }
            "--start-time" => {
                start_time = next(i)?
                    .parse::<f32>()
                    .map_err(|_| "invalid --start-time".to_string())?;
                i += 2;
            }
            "--pin-spawns" => {
                pin_spawns = Some(next(i)?.to_string());
                i += 2;
            }
            "--developer" => {
                developer_override = Some(
                    next(i)?
                        .parse::<f32>()
                        .map_err(|_| "invalid --developer".to_string())?,
                );
                i += 2;
            }
            "--legacy" => {
                shine_launcher::set_legacy_mode(true);
                i += 1;
            }
            "--legacy-og-bugs" => {
                shine_launcher::engine::bot_logic::set_legacy_og_bugs(true);
                i += 1;
            }
            "--help" | "-h" => {
                eprintln!(
                    "Usage: ShineNative --ai-trace [--data <dir>] [--map <name>] [--mode dm|tdm|ctf|dom]\n\
                     \x20 [--bots \"Baster t=1 s=0 n=Baster;LR300 t=2 s=0 n=LR300\"]\n\
                     \x20 [--duration 10.0] [--dt 0.05] [--start-time 1.0] [--pin-spawns \"x,y,z,yaw;...\"]\n\
                     \x20 [--legacy] [--legacy-og-bugs]\n\
                     Env: SHINE_LEGACY=1 SHINE_AI_DETERMINISTIC=1 SHINE_AI_TRACE=1 SHINE_AI_TRACE_STEP=0.1 SHINE_AI_TRACE_OUT=<path> SHINE_AI_LEGACY_OG_BUGS=1"
                );
                return Ok(());
            }
            other => return Err(format!("unknown --ai-trace flag: {other}")),
        }
    }

    if !dt.is_finite() || dt <= 0.0 || !duration.is_finite() || duration <= 0.0 {
        return Err("dt and duration must be positive finite floats".into());
    }

    let maps_dir = data_dir.join("Maps");
    let (slv_path, layers) = if let Some(og_path) = shine_launcher::frontend::map_view::find_map_file_ci(&maps_dir, &map_name) {
        (og_path, shine_launcher::engine::custom_maps::DataLayers::single(data_dir.clone()))
    } else {
        let roots = if custom_maps_dirs.is_empty() {
            shine_launcher::engine::custom_maps::discover_custom_map_roots(Some(&data_dir), None)
        } else {
            custom_maps_dirs.clone()
        };
        let packs = shine_launcher::engine::custom_maps::discover_custom_maps(&roots);
        let pack = packs
            .iter()
            .find(|p| p.matches_query(&map_name))
            .ok_or_else(|| format!("map '{map_name}' not found in {} or custom maps", maps_dir.display()))?;
        (pack.slv_path.clone(), pack.data_layers(&data_dir))
    };
    let mut map = shine_launcher::frontend::map_view::load_slv_map_with_layers(
        &slv_path,
        Some(&layers),
        |_| None,
        None::<fn(&[u8]) -> Option<u32>>,
        1,
        0,
    )
    .map_err(|e| format!("failed to load map '{map_name}': {e}"))?;

    let roster: Vec<BotRosterEntry> = bots_spec
        .split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            BotRosterEntry::parse(s.as_bytes())
                .ok_or_else(|| format!("invalid bot roster entry: {s:?}"))
        })
        .collect::<Result<_, _>>()?;

    let mut ctf = if mode == "ctf" {
        map.ctf_bases.map(|[b, r]| CtfMatch::new(b, r))
    } else {
        None
    };
    map.sv_game_type = if mode.eq_ignore_ascii_case("sex") {
        "sex".to_string()
    } else {
        mode.clone()
    };
    map.developer_cvar = developer_override.unwrap_or(if mode.eq_ignore_ascii_case("sex") {
        std::f32::consts::PI
    } else {
        0.0
    });
    let team_game = matches!(mode.as_str(), "tdm" | "team" | "ctf" | "dom" | "domination");

    let mut sim_time = start_time;
    map.set_sim_time(sim_time);
    map.set_rotator_time(sim_time);
    map.set_lift_time(sim_time);

    if pin_spawns.is_none() {
        let use_team_spawns = matches!(mode.as_str(), "ctf" | "dom" | "domination");
        map.spawn_bots_og_rules_with_layers(&layers, &roster, team_game, use_team_spawns, |_| None);
    } else {
        map.spawn_bot_previews_with_layers(&layers, &roster, team_game, |_| None);
    }
    if map.bots.is_empty() {
        return Err(format!("no bots spawned on map '{map_name}'"));
    }

    if let Some(ref pins) = pin_spawns {
        for (idx, entry) in pins.split(';').map(str::trim).filter(|s| !s.is_empty()).enumerate() {
            let parts: Vec<f32> = entry
                .split(',')
                .map(|p| p.trim().parse::<f32>())
                .collect::<Result<_, _>>()
                .map_err(|_| format!("invalid --pin-spawns entry: {entry:?}"))?;
            if parts.len() != 4 {
                return Err(format!("--pin-spawns entry needs 4 floats (x,y,z,yaw): {entry:?}"));
            }
            if let Some(bot) = map.bots.get_mut(idx) {
                bot.feet = [parts[0], parts[1], parts[2]];
                bot.yaw = parts[3];
                bot.velocity = [0.0; 3];
                bot.on_ground = false;
            }
        }
    }

    let mut dummy_feet = [99999.0f32, 99999.0, 99999.0];
    let mut dummy_vel = [0.0f32; 3];
    let rules = WeaponRulesOverrides::default();
    let ticks = (duration / dt).round() as usize;

    for _ in 0..ticks {
        sim_time += dt;
        map.set_sim_time(sim_time);
        map.set_rotator_time(sim_time);
        map.step_lifts_og_motion(&mut dummy_feet, &mut dummy_vel, dt);
        map.step_rotators_og_motion(&mut dummy_feet, dt);
        let _ = map.step_bots_with_rules_and_projectiles(
            dummy_feet,
            0.0,
            team_game,
            false,
            dt,
            ctf.as_ref(),
            &rules,
            &[],
        );
        map.step_lifts_og_triggers(dummy_feet);
        map.step_rotators_og_triggers(dummy_feet);
        map.step_pickups(dummy_feet, 0, 0, dt);
        if let Some(ref mut ctf_match) = ctf {
            let actors: Vec<Actor> = map
                .bots
                .iter()
                .enumerate()
                .filter_map(|(index, bot)| {
                    let team = match bot.roster.option(b"t") {
                        Some(b"1") => Team::Blue,
                        Some(b"2") => Team::Red,
                        _ => return None,
                    };
                    Some(Actor {
                        id: index + 1,
                        team,
                        position: bot.feet,
                        alive: bot.health > 0,
                        deaths: bot.deaths,
                    })
                })
                .collect();
            let _ = ctf_match.step(&actors, dt);
        }
        if matches!(mode.as_str(), "dom" | "domination") && !map.dom_points.is_empty() {
            map.step_domination(dummy_feet, false, dt);
        }
    }
    Ok(())
}

fn inspect_demo(path: &std::ffi::OsStr) -> std::io::Result<()> {
    use shine_launcher::engine::demo::{DemoPoll, DemoReader, DemoRecord, DemoSession, ServerEvent};
    use std::collections::{BTreeMap, BTreeSet};

    let file = std::fs::File::open(path)?;
    let mut reader = DemoReader::new(std::io::BufReader::new(file))?;
    let (mut messages, mut empty) = (0u64, 0u64);
    while let Some(record) = reader.next_record()? {
        match record {
            DemoRecord::Empty => empty += 1,
            DemoRecord::Message(_) => messages += 1,
        }
    }
    println!("SDM header: {:#010x}; messages: {messages}; empty records: {empty}", reader.header);

    let file = std::fs::File::open(path)?;
    let mut session = DemoSession::new(std::io::BufReader::new(file))?;
    let mut models: Vec<String> = Vec::new();
    let mut sounds: Vec<String> = Vec::new();
    let mut player_names: BTreeMap<u8, String> = BTreeMap::new();
    let mut snapshots = 0u64;
    let mut first_time: Option<f32> = None;
    let mut last_time: Option<f32> = None;
    let mut max_objects = 0usize;
    let mut kinds_and_models = BTreeSet::new();
    let mut kinds_and_events = BTreeSet::new();
    let mut fire = shine_launcher::engine::demo::fire::FireState::default();
    let mut local_fire = BTreeMap::<i16, u64>::new();
    let mut actor_fire = BTreeMap::<(u16, i16), u64>::new();
    let mut stat_ranges: [(i16, i16); 16] = [(i16::MAX, i16::MIN); 16];
    let mut decode_err: Option<std::io::Error> = None;

    loop {
        match session.poll(|event| match event {
            ServerEvent::Context(ctx) => {
                fire = Default::default();
                models = ctx.prefix.models.iter().map(|m| String::from_utf8_lossy(m).into_owned()).collect();
                sounds = ctx.sounds.iter().map(|s| String::from_utf8_lossy(s).into_owned()).collect();
                println!(
                    "Context: version={} game_type=0x{:02x} game_mode={} max_clients={} models={} sounds={} effects={} vars={}",
                    ctx.prefix.version,
                    ctx.prefix.game_type,
                    ctx.prefix.game_mode,
                    ctx.prefix.max_clients,
                    models.len(),
                    sounds.len(),
                    ctx.effects.len(),
                    ctx.variables.len(),
                );
            }
            ServerEvent::ModelName(name) => models.push(String::from_utf8_lossy(name).into_owned()),
            ServerEvent::SoundName(name) => sounds.push(String::from_utf8_lossy(name).into_owned()),
            ServerEvent::PlayerName { index, name } => {
                player_names.insert(index, String::from_utf8_lossy(name).into_owned());
            }
            ServerEvent::Snapshot(snap) => {
                snapshots += 1;
                fire.observe(&snap, |actor, weapon| match actor {
                    Some(number) => *actor_fire.entry((number, weapon)).or_default() += 1,
                    None => *local_fire.entry(weapon).or_default() += 1,
                });
                if first_time.is_none() {
                    first_time = Some(snap.server_time);
                }
                last_time = Some(snap.server_time);
                max_objects = max_objects.max(snap.objects.len());
                for obj in snap.objects.values() {
                    kinds_and_models.insert((obj.entity_type(), obj.model_index()));
                    kinds_and_events.insert((obj.entity_type(), obj.event_id()));
                }
                for (i, &v) in snap.player.stats.iter().enumerate() {
                    let s = v as i16;
                    stat_ranges[i].0 = stat_ranges[i].0.min(s);
                    stat_ranges[i].1 = stat_ranges[i].1.max(s);
                }
            }
            _ => {}
        }) {
            Ok(DemoPoll::FrameBoundary) => {}
            Ok(DemoPoll::Finished) => break,
            Err(e) => {
                decode_err = Some(e);
                break;
            }
        }
    }

    println!("Snapshots: {snapshots}; time: {:?}..{:?}; max_objects: {max_objects}", first_time, last_time);
    println!("Models ({}):", models.len());
    for (i, m) in models.iter().enumerate() {
        println!("  [{i:2}] {m}");
    }
    println!("Players ({}): {:?}", player_names.len(), player_names);
    println!("Object (kind, model_index) pairs seen ({}): {:?}", kinds_and_models.len(), kinds_and_models);
    println!("Object (kind, event_id) pairs seen ({}): {:?}", kinds_and_events.len(), kinds_and_events);
    println!("Local fire events by weapon: {local_fire:?}");
    println!("Object fire events by (number, weapon): {actor_fire:?}");
    print!("Player stats ranges:");
    for (i, &(lo, hi)) in stat_ranges.iter().enumerate() {
        if lo <= hi && (lo != 0 || hi != 0) {
            print!(" [{i}]={lo}..{hi}");
        }
    }
    println!();
    if let Some(err) = decode_err {
        return Err(err);
    }
    Ok(())
}
