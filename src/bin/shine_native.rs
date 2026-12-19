fn main() {
    let args: Vec<_> = std::env::args_os().collect();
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
    println!("ShineNative {} ({})", env!("CARGO_PKG_VERSION"), env!("SHINE_GIT_VERSION"));
    shine_launcher::engine::runtime::run();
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
    let mut kinds_and_models: BTreeSet<(u32, u32)> = BTreeSet::new();
    let mut stat_ranges: [(i16, i16); 16] = [(i16::MAX, i16::MIN); 16];
    let mut decode_err: Option<std::io::Error> = None;

    loop {
        match session.poll(|event| match event {
            ServerEvent::Context(ctx) => {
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
                if first_time.is_none() {
                    first_time = Some(snap.server_time);
                }
                last_time = Some(snap.server_time);
                max_objects = max_objects.max(snap.objects.len());
                for obj in snap.objects.values() {
                    kinds_and_models.insert((obj.fields[0], obj.fields[48]));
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
    print!("Player stats ranges:");
    for (i, &(lo, hi)) in stat_ranges.iter().enumerate() {
        if lo != 0 || hi != 0 {
            print!(" [{i}]={lo}..{hi}");
        }
    }
    println!();
    if let Some(err) = decode_err {
        println!("Decode stopped with error: {err}");
    }
    Ok(())
}
