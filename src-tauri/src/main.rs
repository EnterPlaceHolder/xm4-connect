// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let has = |flag: &str| args.iter().any(|arg| arg == flag);
    if has("--probe") || has("--probe-write") {
        xm4_connect_lib::bluetooth::probe::run(has("--probe-write"));
        return;
    }
    if let Some(pos) = args.iter().position(|arg| arg == "--probe-pairing") {
        let seconds = args
            .get(pos + 1)
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(20);
        xm4_connect_lib::pairing::probe(seconds);
        return;
    }
    xm4_connect_lib::run()
}
