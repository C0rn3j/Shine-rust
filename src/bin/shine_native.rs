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
    use shine_launcher::engine::demo::{DemoReader, DemoRecord};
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
    println!("Inspection only: native demo playback is not implemented.");
    Ok(())
}
