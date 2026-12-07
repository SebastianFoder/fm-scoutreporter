//! Embeds the app icon (the Electron app's build/icon.ico) and the version info in the exe.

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
        if let Err(e) = res.compile() {
            panic!("could not embed the icon: {e}");
        }
    }
}
