//! Port of desktop/releases.test.ts.

use scoutreporter_core::desktop::releases::{checksum_for, compare_versions, pick_desktop_release};
use serde_json::{Value, json};

fn exe(version: &str) -> Value {
    json!({
        "name": format!("Scout-Reporter-Setup-{version}.exe"),
        "browser_download_url": format!("https://github.com/x/y/releases/download/desktop-v{version}/Scout-Reporter-Setup-{version}.exe"),
        "size": 134_000_000,
    })
}

fn sums() -> Value {
    json!({ "name": "SHA256SUMS.txt", "browser_download_url": "https://example.test/sums", "size": 90 })
}

#[test]
fn picks_the_newest_desktop_release_with_an_installer_skipping_website_releases() {
    let list = json!([
        { "tag_name": "v1.16.0", "html_url": "https://github.com/x/y/releases/tag/v1.16.0", "assets": [] },
        { "tag_name": "desktop-v0.3.0-beta.1", "prerelease": true, "assets": [exe("0.3.0-beta.1")] },
        { "tag_name": "desktop-v0.2.1", "draft": true, "assets": [exe("0.2.1")] },
        { "tag_name": "desktop-v0.2.0", "html_url": "https://github.com/x/y/releases/tag/desktop-v0.2.0", "published_at": "2026-11-20T10:00:00Z", "assets": [sums(), exe("0.2.0")] },
        { "tag_name": "desktop-v0.1.0", "assets": [exe("0.1.0")] },
    ]);
    let r = pick_desktop_release(&list).unwrap();
    assert_eq!(r.version, "0.2.0");
    assert_eq!(r.file_name, "Scout-Reporter-Setup-0.2.0.exe");
    assert_eq!(r.page_url, "https://github.com/x/y/releases/tag/desktop-v0.2.0");
    assert_eq!(r.bytes, 134_000_000.0);
    assert_eq!(r.published_at, "2026-11-20T10:00:00Z");
    assert_eq!(r.checksums_url.as_deref(), Some("https://example.test/sums"));
    let only = json!([{ "tag_name": "desktop-v0.1.0", "assets": [exe("0.1.0")] }]);
    assert_eq!(pick_desktop_release(&only).unwrap().checksums_url, None);
    // Stored like the TypeScript object.
    let stored = serde_json::to_value(&r).unwrap();
    assert_eq!(stored["bytes"], json!(134_000_000));
    assert_eq!(stored["checksumsUrl"], "https://example.test/sums");
}

#[test]
fn no_desktop_release_an_upload_still_running_or_a_bad_answer_gives_none() {
    assert_eq!(pick_desktop_release(&json!([{ "tag_name": "v1.15.0", "assets": [] }])), None);
    assert_eq!(pick_desktop_release(&json!([{ "tag_name": "desktop-v0.1.0", "assets": [sums()] }])), None);
    assert_eq!(pick_desktop_release(&json!({ "message": "API rate limit exceeded" })), None);
    assert_eq!(pick_desktop_release(&Value::Null), None);
}

#[test]
fn versions_compare_by_number_and_a_pre_release_comes_before_its_release() {
    assert!(compare_versions("0.2.0", "0.10.0") < 0.0);
    assert!(compare_versions("1.0.0", "0.99.99") > 0.0);
    assert_eq!(compare_versions("0.2.0", "0.2.0"), 0.0);
    assert_eq!(compare_versions("v0.2.0", "0.2.0"), 0.0);
    assert!(compare_versions("0.3.0-beta.1", "0.3.0") < 0.0);
    assert!(compare_versions("0.3.0-beta.2", "0.3.0-beta.1") > 0.0);
    assert!(compare_versions("0.3.0-beta.1", "0.2.9") > 0.0);
}

#[test]
fn the_checksum_for_a_file_is_read_from_sha256sums() {
    let a = "7809157782dc558ce285a7583535875d34d9490e5de50c0cbeea12b150b3a51f";
    let b = "A".repeat(64);
    let file = format!("{a}  Scout-Reporter-Setup-0.1.0.exe\r\n{b} *Other.exe\n");
    assert_eq!(checksum_for(&file, "Scout-Reporter-Setup-0.1.0.exe").as_deref(), Some(a));
    assert_eq!(checksum_for(&file, "Other.exe"), Some("a".repeat(64)));
    assert_eq!(checksum_for(&file, "Scout-Reporter-Setup-0.2.0.exe"), None);
    assert_eq!(checksum_for("not a checksum file", "x.exe"), None);
}
