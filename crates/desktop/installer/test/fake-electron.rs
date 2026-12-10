//! A stand-in for the Electron app in the installer tests (test-install.ps1 builds it with plain
//! rustc). It is copied into a fake Electron install as "Scout Reporter.exe", the uninstaller and
//! the reader, and started like the app: it starts helper processes from the same folder (as
//! Electron's GPU and renderer processes and the reader), then quits after a while, as the app does
//! right after starting an update, or never.
//!
//!   fake-electron.exe [--exit-after <s>] [--helper <exe>]...
//!
//! Every start and clean exit is appended to the file in SR_FAKE_LOG: "<pid> start|exit <exe>".
//! A process that was ended has no "exit" line.

#![windows_subsystem = "windows"]

use std::io::Write;
use std::time::Duration;

fn log(what: &str) {
    let Some(file) = std::env::var_os("SR_FAKE_LOG") else { return };
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = writeln!(f, "{} {what} {exe}", std::process::id());
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut exit_after = 0u64;
    let mut helpers = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--exit-after" => {
                exit_after = args.get(i + 1).and_then(|v| v.parse().ok()).unwrap_or(0);
                i += 1;
            }
            "--helper" => {
                if let Some(h) = args.get(i + 1) {
                    helpers.push(h.clone());
                }
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }
    log("start");
    // Helpers quit a second after the main process, or never.
    let helper_exit = if exit_after == 0 { 0 } else { exit_after + 1 };
    for h in &helpers {
        let _ = std::process::Command::new(h).args(["--exit-after", &helper_exit.to_string()]).spawn();
    }
    if exit_after == 0 {
        loop {
            std::thread::sleep(Duration::from_secs(3600));
        }
    }
    std::thread::sleep(Duration::from_secs(exit_after));
    log("exit");
}
