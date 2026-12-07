//! Desktop app releases on GitHub (port of desktop/releases.ts). Desktop releases are tagged
//! `desktop-vX.Y.Z` (.github/workflows/desktop-release.yml) and share the release list with the
//! website's semantic-release releases (vX.Y.Z), so GitHub's "latest" cannot be used: the list is
//! searched. Used by the website's /download page and by the desktop app's update check.

use crate::util::js_parse_int;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const GITHUB_REPO: &str = "SebastianFoder/fm-scoutreporter";
pub const REPO_URL: &str = "https://github.com/SebastianFoder/fm-scoutreporter";
/// The release list from GitHub's API (newest first). The website caches this request.
pub const RELEASES_API_URL: &str =
    "https://api.github.com/repos/SebastianFoder/fm-scoutreporter/releases?per_page=50&page=1";
/// Where release files are downloaded from; the app downloads updates from nowhere else.
pub const RELEASE_DOWNLOAD_PREFIX: &str =
    "https://github.com/SebastianFoder/fm-scoutreporter/releases/download/desktop-v";
/// Every desktop release, newest first. GitHub's release search matches titles and notes, not tags,
/// so it searches for the desktop releases' title ("Scout Reporter desktop X.Y.Z").
pub const DESKTOP_RELEASES_URL: &str =
    "https://github.com/SebastianFoder/fm-scoutreporter/releases?q=%22Scout+Reporter+desktop%22&expanded=true";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopRelease {
    pub version: String,
    /// The release page (notes and checksum).
    pub page_url: String,
    /// The installer itself.
    pub download_url: String,
    pub file_name: String,
    #[serde(serialize_with = "crate::weights::ser_js_number")]
    pub bytes: f64,
    /// SHA256SUMS.txt, when the release has one.
    pub checksums_url: Option<String>,
    /// ISO date.
    pub published_at: String,
}

fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

/// `String(value)` for the JSON values GitHub sends.
fn js_string(v: Option<&Value>) -> String {
    match v {
        None => "undefined".into(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) => "null".into(),
        Some(Value::Number(n)) => crate::util::js_number_string(n.as_f64().unwrap_or(f64::NAN)),
        Some(Value::Bool(b)) => b.to_string(),
        Some(other) => other.to_string(),
    }
}

/// The newest published, non-pre-release desktop release with an installer, from GitHub's list.
pub fn pick_desktop_release(list: &Value) -> Option<DesktopRelease> {
    let list = list.as_array()?;
    for r in list {
        let Some(tag) = r.get("tag_name").and_then(Value::as_str) else { continue };
        if !tag.starts_with("desktop-v") || truthy(r.get("draft")) || truthy(r.get("prerelease")) {
            continue;
        }
        let assets: &[Value] = r.get("assets").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
        let installer = assets.iter().find(|a| {
            a.get("name")
                .and_then(Value::as_str)
                .is_some_and(|n| n.len() >= 4 && n[n.len() - 4..].eq_ignore_ascii_case(".exe"))
        });
        let Some(installer) = installer else { continue };
        let Some(download_url) = installer.get("browser_download_url").and_then(Value::as_str) else { continue };
        let sums = assets.iter().find(|a| {
            a.get("name").and_then(Value::as_str) == Some("SHA256SUMS.txt")
                && a.get("browser_download_url").is_some_and(Value::is_string)
        });
        return Some(DesktopRelease {
            version: tag["desktop-v".len()..].to_string(),
            page_url: r.get("html_url").and_then(Value::as_str).unwrap_or(DESKTOP_RELEASES_URL).to_string(),
            download_url: download_url.to_string(),
            file_name: js_string(installer.get("name")),
            bytes: installer.get("size").and_then(Value::as_f64).unwrap_or(0.0),
            checksums_url: sums.map(|s| js_string(s.get("browser_download_url"))),
            published_at: r.get("published_at").and_then(Value::as_str).unwrap_or("").to_string(),
        });
    }
    None
}

/// Compare two versions (X.Y.Z, optionally with a pre-release suffix such as 0.3.0-beta.1, which sorts
/// before 0.3.0): negative when a is older than b, 0 when equal, positive when newer.
pub fn compare_versions(a: &str, b: &str) -> f64 {
    fn parse(v: &str) -> ([f64; 3], String) {
        let t = v.trim();
        let t = t.strip_prefix('v').unwrap_or(t);
        let mut parts = t.split('-');
        let core = parts.next().unwrap_or("");
        let pre = parts.next().unwrap_or("").to_string();
        let mut nums = [0.0; 3];
        for (i, n) in core.split('.').take(3).enumerate() {
            let v = js_parse_int(n);
            nums[i] = if v.is_nan() || v == 0.0 { 0.0 } else { v };
        }
        (nums, pre)
    }
    let (xn, xp) = parse(a);
    let (yn, yp) = parse(b);
    for i in 0..3 {
        if xn[i] != yn[i] {
            return xn[i] - yn[i];
        }
    }
    if xp == yp {
        return 0.0;
    }
    if xp.is_empty() {
        return 1.0;
    }
    if yp.is_empty() {
        return -1.0;
    }
    if xp < yp { -1.0 } else { 1.0 }
}

/// The SHA-256 (lower-case hex) listed for `file_name` in a SHA256SUMS.txt, or None.
pub fn checksum_for(sums: &str, file_name: &str) -> Option<String> {
    for line in sums.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.len() < 65 || !line.is_char_boundary(64) {
            continue;
        }
        let (hash, rest) = line.split_at(64);
        if !hash.bytes().all(|b| b.is_ascii_hexdigit()) || !rest.starts_with(char::is_whitespace) {
            continue;
        }
        let rest = rest.trim_start_matches(char::is_whitespace);
        let rest = rest.strip_prefix('*').unwrap_or(rest);
        let name = rest.trim_end_matches(char::is_whitespace);
        if !name.is_empty() && name == file_name {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}
