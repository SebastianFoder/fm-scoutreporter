//! Embeds the app icon (the Electron app's build/icon.ico) and the version info in the exe. The
//! version (FileVersion, ProductVersion) is the package's, from Cargo.toml (winresource reads it).

fn main() {
    println!("cargo:rerun-if-changed=../../apps/desktop/build/icon.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        // Resource id 1: the exe's icon in Explorer and the taskbar, and the tray icon.
        res.set_icon_with_id("../../apps/desktop/build/icon.ico", "1");
        res.set("ProductName", "Scout Reporter");
        res.set("FileDescription", "Scout Reporter");
        res.set("CompanyName", "Sebastian Foder");
        res.set("LegalCopyright", "MIT licence");
        // The installer installs it under the Electron app's name.
        res.set("OriginalFilename", "Scout Reporter.exe");
        res.set("InternalName", "scout-reporter");
        if let Err(e) = res.compile() {
            panic!("could not embed the icon: {e}");
        }
    }
}
