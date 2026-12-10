//! Where the app keeps its data: the same folder as the Electron app, so existing users' settings
//! and scans carry over.
//!
//! `%APPDATA%/Scout Reporter`: settings.json, local-storage.json (what the web app kept in
//! localStorage, see store.rs), scans/<id>/scan.sqlite, scans/index.json and scans/latest (the work
//! folder of a running scan). Electron's "Local Storage" folder there is left alone (read once,
//! read only, to fill local-storage.json: electron_import).
//!
//! `--user-data-dir=<folder>` keeps all of it there instead (the smoke test runs with a throwaway
//! folder). Such an instance also skips the single-instance lock, as Electron's lock was per
//! user-data folder.

use std::path::{Path, PathBuf};

/// The folder name under %APPDATA% (Electron's `userData` for productName "Scout Reporter").
pub const APP_FOLDER: &str = "Scout Reporter";

#[derive(Clone, Debug)]
pub struct AppPaths {
    pub user_data: PathBuf,
    /// Set with `--user-data-dir`.
    pub custom: bool,
}

impl AppPaths {
    /// From the command line, else `%APPDATA%/Scout Reporter`.
    pub fn from_args<I: IntoIterator<Item = String>>(args: I) -> AppPaths {
        match custom_user_data(args) {
            Some(dir) => AppPaths { user_data: dir, custom: true },
            None => AppPaths { user_data: default_user_data(), custom: false },
        }
    }

    pub fn at(dir: impl Into<PathBuf>) -> AppPaths {
        AppPaths { user_data: dir.into(), custom: true }
    }

    pub fn settings_file(&self) -> PathBuf {
        self.user_data.join("settings.json")
    }

    pub fn scans(&self) -> PathBuf {
        self.user_data.join("scans")
    }

    /// Where a scan is written while it runs (diagnostics.txt, the database being filled).
    pub fn work_dir(&self) -> PathBuf {
        self.scans().join("latest")
    }

    /// Installers are downloaded here; the folder is cleared on the next start.
    pub fn update_dir() -> PathBuf {
        std::env::temp_dir().join("scout-reporter-update")
    }
}

/// `--user-data-dir=<folder>` or `--user-data-dir <folder>`.
pub fn custom_user_data<I: IntoIterator<Item = String>>(args: I) -> Option<PathBuf> {
    let mut args = args.into_iter();
    while let Some(a) = args.next() {
        if let Some(v) = a.strip_prefix("--user-data-dir=") {
            return (!v.is_empty()).then(|| PathBuf::from(v));
        }
        if a == "--user-data-dir" {
            return args.next().filter(|v| !v.is_empty()).map(PathBuf::from);
        }
    }
    None
}

fn default_user_data() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| {
        // Not Windows (the app is Windows-only; this keeps it runnable for development elsewhere).
        std::env::var_os("HOME").map(|h| Path::new(&h).join(".config")).unwrap_or_else(std::env::temp_dir)
    });
    base.join(APP_FOLDER)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_data_from_the_command_line() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(custom_user_data(args(&["app", "--user-data-dir=C:/x"])), Some(PathBuf::from("C:/x")));
        assert_eq!(custom_user_data(args(&["app", "--user-data-dir", "C:/y"])), Some(PathBuf::from("C:/y")));
        assert_eq!(custom_user_data(args(&["app", "--user-data-dir="])), None);
        assert_eq!(custom_user_data(args(&["app"])), None);
        let p = AppPaths::from_args(args(&["app", "--user-data-dir=C:/z"]));
        assert!(p.custom);
        assert_eq!(p.settings_file(), PathBuf::from("C:/z").join("settings.json"));
        assert_eq!(p.work_dir(), PathBuf::from("C:/z").join("scans").join("latest"));
        let d = AppPaths::from_args(args(&["app"]));
        assert!(!d.custom);
        assert!(d.user_data.ends_with(APP_FOLDER));
    }
}
