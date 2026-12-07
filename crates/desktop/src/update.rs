//! Updates (port of apps/desktop/src/update.ts): find the newest desktop release on GitHub,
//! download its installer, check it against the release's SHA256SUMS.txt, and start it silently.
//!
//! The installer (NSIS, per user) replaces the program files only. Settings, scans and everything
//! the screens store (weights, highlights, formations) live in the user data folder, which an update
//! never touches.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use scoutreporter_core::desktop::releases::{
    DesktopRelease, RELEASE_DOWNLOAD_PREFIX, RELEASES_API_URL, checksum_for, pick_desktop_release,
};
use sha2::{Digest, Sha256};

/// One HTTP GET's answer.
pub struct HttpResponse {
    pub status: u16,
    pub content_length: Option<u64>,
    pub body: Box<dyn Read + Send>,
}

/// GET, so the download logic can be tested without the network.
pub trait Http: Sync {
    fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<HttpResponse, String>;
}

/// The real thing: ureq with Windows' own TLS and certificate store.
pub struct Ureq {
    agent: ureq::Agent,
}

impl Default for Ureq {
    fn default() -> Self {
        use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
        let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .tls_config(tls)
            .timeout_connect(Some(std::time::Duration::from_secs(15)))
            .build()
            .new_agent();
        Ureq { agent }
    }
}

impl Http for Ureq {
    fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<HttpResponse, String> {
        let mut req = self.agent.get(url);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        let res = req.call().map_err(|e| e.to_string())?;
        let status = res.status().as_u16();
        let content_length = res.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok());
        Ok(HttpResponse { status, content_length, body: Box::new(res.into_body().into_reader()) })
    }
}

fn read_text(res: HttpResponse, limit: u64) -> Result<String, String> {
    let mut out = String::new();
    res.body.take(limit).read_to_string(&mut out).map_err(|e| e.to_string())?;
    Ok(out)
}

/// The newest desktop release, or None when there is none. Errs when GitHub cannot be asked.
pub fn find_latest_release(http: &dyn Http, user_agent: &str) -> Result<Option<DesktopRelease>, String> {
    let res = http.get(
        RELEASES_API_URL,
        &[("Accept", "application/vnd.github+json"), ("X-GitHub-Api-Version", "2022-11-28"), ("User-Agent", user_agent)],
    )?;
    if !(200..300).contains(&res.status) {
        return Err(format!("GitHub answered {}", res.status));
    }
    let text = read_text(res, 20 << 20)?;
    let list: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    Ok(pick_desktop_release(&list))
}

fn is_installer_name(name: &str) -> bool {
    name.len() > 4
        && name.to_ascii_lowercase().ends_with(".exe")
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
}

/// Download the release's installer into `dir` and check its SHA-256 against the release's
/// SHA256SUMS.txt. Returns the installer's path; errs (and leaves nothing behind) when anything is
/// off. Only files from this project's desktop releases are accepted.
pub fn download_installer(
    release: &DesktopRelease,
    dir: &Path,
    http: &dyn Http,
    on_progress: &mut dyn FnMut(f64),
) -> Result<PathBuf, String> {
    if !release.download_url.starts_with(RELEASE_DOWNLOAD_PREFIX) || !is_installer_name(&release.file_name) {
        return Err("the update is not one of Scout Reporter's releases".into());
    }
    let Some(sums_url) = release.checksums_url.as_deref().filter(|u| u.starts_with(RELEASE_DOWNLOAD_PREFIX)) else {
        return Err("the release has no checksum to check the download against".into());
    };
    let sums = http.get(sums_url, &[])?;
    if !(200..300).contains(&sums.status) {
        return Err(format!("the checksum file could not be downloaded ({})", sums.status));
    }
    let Some(expected) = checksum_for(&read_text(sums, 1 << 20)?, &release.file_name) else {
        return Err("the release's checksum file does not list the installer".into());
    };

    let mut res = http.get(&release.download_url, &[])?;
    if !(200..300).contains(&res.status) {
        return Err(format!("the installer could not be downloaded ({})", res.status));
    }
    let total = res.content_length.unwrap_or(release.bytes as u64);
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let file = dir.join(&release.file_name);
    let mut part = file.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let written = (|| -> std::io::Result<String> {
        let mut out = fs::File::create(&part)?;
        let mut hash = Sha256::new();
        let mut buf = vec![0u8; 1 << 16];
        let mut received = 0u64;
        loop {
            let n = res.body.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hash.update(&buf[..n]);
            out.write_all(&buf[..n])?;
            received += n as u64;
            if total > 0 {
                on_progress((received as f64 / total as f64).min(1.0));
            }
        }
        out.flush()?;
        Ok(format!("{:x}", hash.finalize()))
    })();
    let actual = match written {
        Ok(h) => h,
        Err(e) => {
            let _ = fs::remove_file(&part);
            return Err(e.to_string());
        }
    };
    if actual != expected {
        let _ = fs::remove_file(&part);
        return Err("the download does not match the release's checksum, so it was not installed".into());
    }
    fs::rename(&part, &file).map_err(|e| e.to_string())?;
    Ok(file)
}

/// The installer's arguments for an update. `/S`: no wizard. `/UPDATE`: this is an update, not a
/// fresh install (the old version's uninstaller keeps the shortcuts and the taskbar pin). `/R`:
/// start the app again when it is done. The native installer (Phase 4) also accepts the Electron
/// app's `--updated --force-run`, so an Electron install updates to this one.
pub const INSTALLER_UPDATE_ARGS: [&str; 3] = ["/S", "/UPDATE", "/R"];

/// Start the installer silently, detached, so it can replace the app once the app has closed.
pub fn start_installer(file: &Path) -> std::io::Result<()> {
    let mut cmd = Command::new(file);
    cmd.args(INSTALLER_UPDATE_ARGS);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP: it outlives the app.
        cmd.creation_flags(0x0000_0008 | 0x0000_0200);
    }
    cmd.spawn().map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::io::Cursor;
    use std::sync::Mutex;

    /// Answers from a table of URLs; records the headers it was sent.
    struct FakeHttp {
        files: HashMap<String, (u16, Vec<u8>)>,
        headers: Mutex<Vec<(String, String)>>,
    }

    impl Http for FakeHttp {
        fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<HttpResponse, String> {
            self.headers.lock().unwrap().extend(headers.iter().map(|(k, v)| (k.to_string(), v.to_string())));
            let (status, body) = self.files.get(url).cloned().unwrap_or((404, b"not found".to_vec()));
            Ok(HttpResponse { status, content_length: Some(body.len() as u64), body: Box::new(Cursor::new(body)) })
        }
    }

    const BASE: &str = "https://github.com/SebastianFoder/fm-scoutreporter/releases/download/desktop-v0.3.0";

    fn release_for(body: &[u8], sums: &str) -> (DesktopRelease, FakeHttp) {
        let mut files = HashMap::new();
        files.insert(format!("{BASE}/SHA256SUMS.txt"), (200, sums.as_bytes().to_vec()));
        files.insert(format!("{BASE}/Scout-Reporter-Setup-0.3.0.exe"), (200, body.to_vec()));
        let release = DesktopRelease {
            version: "0.3.0".into(),
            page_url: "https://github.com/SebastianFoder/fm-scoutreporter/releases/tag/desktop-v0.3.0".into(),
            download_url: format!("{BASE}/Scout-Reporter-Setup-0.3.0.exe"),
            file_name: "Scout-Reporter-Setup-0.3.0.exe".into(),
            bytes: body.len() as f64,
            checksums_url: Some(format!("{BASE}/SHA256SUMS.txt")),
            published_at: "2026-11-20T10:00:00Z".into(),
        };
        (release, FakeHttp { files, headers: Mutex::new(Vec::new()) })
    }

    #[test]
    fn an_update_is_kept_only_when_it_matches_the_releases_checksum() {
        let body = "pretend installer ".repeat(10_000).into_bytes();
        let good = format!("{:x}", Sha256::digest(&body));
        let dir = tempfile::tempdir().unwrap();

        let (release, http) = release_for(&body, &format!("{good}  Scout-Reporter-Setup-0.3.0.exe\n"));
        let mut progress = Vec::new();
        let file = download_installer(&release, dir.path(), &http, &mut |p| progress.push(p)).unwrap();
        assert_eq!(file, dir.path().join("Scout-Reporter-Setup-0.3.0.exe"));
        assert_eq!(fs::read(&file).unwrap(), body);
        assert_eq!(progress.last(), Some(&1.0));

        // A tampered download is refused and nothing is left behind.
        let (bad, http) = release_for(&body, &format!("{}  Scout-Reporter-Setup-0.3.0.exe\n", "0".repeat(64)));
        let dir2 = tempfile::tempdir().unwrap();
        let err = download_installer(&bad, dir2.path(), &http, &mut |_| {}).unwrap_err();
        assert!(err.contains("does not match"), "{err}");
        assert!(fs::read_dir(dir2.path()).unwrap().next().is_none());

        // No checksum, or a file from anywhere else: refused before downloading.
        let (release, http) = release_for(&body, "");
        let none = DesktopRelease { checksums_url: None, ..release.clone() };
        assert!(download_installer(&none, dir2.path(), &http, &mut |_| {}).unwrap_err().contains("no checksum"));
        let elsewhere = DesktopRelease { download_url: "https://example.com/Scout-Reporter-Setup-0.3.0.exe".into(), ..release.clone() };
        assert!(download_installer(&elsewhere, dir2.path(), &http, &mut |_| {}).unwrap_err().contains("not one of Scout Reporter's releases"));
        let spaces = DesktopRelease { file_name: "Scout Reporter_0.3.0_x64-setup.exe".into(), ..release.clone() };
        assert!(download_installer(&spaces, dir2.path(), &http, &mut |_| {}).is_err());
        assert!(download_installer(&release, dir2.path(), &http, &mut |_| {}).unwrap_err().contains("does not list the installer"));
    }

    #[test]
    fn the_update_check_finds_the_newest_desktop_release_and_reports_githubs_errors() {
        let list = serde_json::json!([
            { "tag_name": "v1.17.2", "assets": [] },
            { "tag_name": "desktop-v0.3.0", "assets": [{ "name": "Scout-Reporter-Setup-0.3.0.exe", "browser_download_url": "https://x/a.exe", "size": 1 }] },
        ]);
        let mut files = HashMap::new();
        files.insert(RELEASES_API_URL.to_string(), (200, list.to_string().into_bytes()));
        let http = FakeHttp { files, headers: Mutex::new(Vec::new()) };
        let latest = find_latest_release(&http, "ScoutReporter-Desktop/0.2.0").unwrap();
        assert_eq!(latest.unwrap().version, "0.3.0");
        assert!(http.headers.lock().unwrap().contains(&("User-Agent".into(), "ScoutReporter-Desktop/0.2.0".into())));

        let mut files = HashMap::new();
        files.insert(RELEASES_API_URL.to_string(), (403, b"{}".to_vec()));
        let err = find_latest_release(&FakeHttp { files, headers: Mutex::new(Vec::new()) }, "x").unwrap_err();
        assert_eq!(err, "GitHub answered 403");
    }

    #[test]
    fn the_installer_runs_silently_as_an_update_and_restarts_the_app() {
        assert_eq!(INSTALLER_UPDATE_ARGS, ["/S", "/UPDATE", "/R"]);
        assert!(is_installer_name("Scout-Reporter-Setup-0.3.0.exe"));
        assert!(!is_installer_name("../evil.exe"));
        assert!(!is_installer_name("setup.msi"));
    }
}
