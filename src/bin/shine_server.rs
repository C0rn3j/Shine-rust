//! Headless dedicated match runner with zero SDL3, OpenGL, display, or audio dependencies.
//!
//! Build with:
//! `cargo build --release --no-default-features --bin ShineServer`

use std::path::PathBuf;

use shine_launcher::engine::bot_logic::BotRosterEntry;
use shine_launcher::engine::sim::{GameplayEvent, DEFAULT_GAMEPLAY_SEED, DEFAULT_TICK_HZ};
use shine_launcher::frontend::match_sim::{MatchConfig, MatchRunner};

fn usage() {
    eprintln!(
        "Usage: ShineServer [OPTIONS]

Options:
  --data <dir>           Game Data directory (default: $SHINE_TEST_DATA_DIRECTORY or ./Data)
  --map <name>           Map stem to load (default: enter)
  --mode <mode>          dm | tdm | ctf | dom (default: dm)
  --bots <roster>        Semicolon-separated bot specs (e.g. \"LR300 t=2 s=1 n=BotA;Baster t=2 s=1 n=BotB\")
  --frag-limit <n>       Score/frag limit (default: 20)
  --time-limit <secs>    Time limit in seconds (optional)
  --skill <0..3>         Bot skill level (default: 1)
  --tick-hz <hz>         Simulation tick rate (default: {DEFAULT_TICK_HZ})
  --ticks <n>            Maximum fixed ticks to run per match (default: 600)
  --seed <u32>           Gameplay RNG seed (default: {DEFAULT_GAMEPLAY_SEED})
  --restart-count <n>    Number of clean restarts to run after the first match (default: 0)
  -h, --help             Show this help message"
    );
}

fn parse_mode(raw: &str) -> Result<String, String> {
    match raw.to_ascii_lowercase().as_str() {
        "dm" | "deathmatch" => Ok("Deathmatch".to_string()),
        "tdm" | "team" => Ok("Team".to_string()),
        "ctf" => Ok("CTF".to_string()),
        "dom" | "domination" => Ok("Domination".to_string()),
        other => Err(format!("unsupported mode '{other}' (expected dm, tdm, ctf, or dom)")),
    }
}

fn main() {
    if let Err(err) = run() {
        eprintln!("ShineServer: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut data_dir = std::env::var_os("SHINE_TEST_DATA_DIRECTORY")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("Data"));
    let mut config = MatchConfig::default();
    let mut max_ticks: u64 = 600;
    let mut restart_count: u32 = 0;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let next_val = |flag: &str, it: &mut std::iter::Skip<std::env::Args>| -> Result<String, String> {
            it.next().ok_or_else(|| format!("missing value for {flag}"))
        };
        match arg.as_str() {
            "-h" | "--help" => {
                usage();
                return Ok(());
            }
            "--data" => data_dir = PathBuf::from(next_val("--data", &mut args)?),
            "--map" => config.map_name = next_val("--map", &mut args)?,
            "--mode" => config.task_type = parse_mode(&next_val("--mode", &mut args)?)?,
            "--bots" => {
                let raw = next_val("--bots", &mut args)?;
                config.bot_roster = raw
                    .split(';')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .filter_map(|s| BotRosterEntry::parse(s.as_bytes()))
                    .collect();
            }
            "--frag-limit" => {
                let v: i32 = next_val("--frag-limit", &mut args)?
                    .parse()
                    .map_err(|_| "invalid --frag-limit integer")?;
                config.score_limit = (v > 0).then_some(v);
            }
            "--time-limit" => {
                let v: f32 = next_val("--time-limit", &mut args)?
                    .parse()
                    .map_err(|_| "invalid --time-limit float")?;
                config.time_limit_secs = (v.is_finite() && v > 0.0).then_some(v);
            }
            "--skill" => {
                let v: usize = next_val("--skill", &mut args)?
                    .parse()
                    .map_err(|_| "invalid --skill integer")?;
                config.bot_skill = v.min(3);
            }
            "--tick-hz" => {
                let v: u32 = next_val("--tick-hz", &mut args)?
                    .parse()
                    .map_err(|_| "invalid --tick-hz integer")?;
                if v == 0 {
                    return Err("--tick-hz must be > 0".to_string());
                }
                config.tick_hz = v;
            }
            "--ticks" => {
                max_ticks = next_val("--ticks", &mut args)?
                    .parse()
                    .map_err(|_| "invalid --ticks integer")?;
            }
            "--seed" => {
                config.gameplay_seed = next_val("--seed", &mut args)?
                    .parse()
                    .map_err(|_| "invalid --seed u32")?;
            }
            "--restart-count" => {
                restart_count = next_val("--restart-count", &mut args)?
                    .parse()
                    .map_err(|_| "invalid --restart-count integer")?;
            }
            other => return Err(format!("unknown argument '{other}' (use --help)")),
        }
    }

    let maps_dir = data_dir.join("Maps");
    let mut runner = MatchRunner::load(config, &maps_dir, Some(&data_dir))?;

    for run_idx in 0..=restart_count {
        if run_idx > 0 {
            runner.restart();
        }
        let mut ticks_run = 0u64;
        let mut kills = 0u64;
        let mut pickups = 0u64;
        while ticks_run < max_ticks && runner.match_state.match_outcome.is_none() {
            let events = runner.step_tick(&[]);
            ticks_run += 1;
            for ev in &events {
                match ev {
                    GameplayEvent::BotKilled { .. } | GameplayEvent::PlayerDied { .. } => {
                        kills += 1;
                    }
                    GameplayEvent::PickupCollected { .. } => pickups += 1,
                    _ => {}
                }
            }
        }
        let bot_summary: Vec<String> = runner
            .world
            .bots
            .iter()
            .map(|b| {
                let name = String::from_utf8_lossy(
                    b.roster.option(b"n").unwrap_or(&b.roster.logic),
                );
                format!("{name}:{}/{}", b.frags, b.deaths)
            })
            .collect();
        println!(
            "run={run_idx} map={} mode={} ticks={ticks_run} elapsed={:.3}s bots=[{}] kills={kills} pickups={pickups} projectiles={} outcome={:?}",
            runner.world.name,
            runner.match_state.task_type,
            runner.match_state.match_elapsed,
            bot_summary.join(", "),
            runner.match_state.projectiles.len(),
            runner.match_state.match_outcome,
        );
    }

    Ok(())
}
