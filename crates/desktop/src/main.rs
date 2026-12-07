// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if let Err(e) = scoutreporter_desktop::run() {
        eprintln!("Scout Reporter could not start: {e}");
        std::process::exit(1);
    }
}
