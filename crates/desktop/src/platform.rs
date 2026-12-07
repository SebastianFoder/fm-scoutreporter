//! Windows glue: the taskbar identity, a single running instance, opening folders and links, and
//! the channel that carries tray, menu, hotkey and second-instance events into the app.

use std::path::Path;
use std::sync::{LazyLock, Mutex};

use iced::Subscription;
use iced::futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use iced::futures::stream::{self, BoxStream, StreamExt};

/// Same id as the installer's shortcuts (the Electron app's appId), so Windows groups the window
/// under the Scout Reporter shortcut and its pin on the taskbar.
pub const APP_ID: &str = "com.sebastianfoder.scoutreporter";

/// Something from outside the window's event loop.
#[derive(Clone, Debug)]
pub enum External {
    /// The app was started again (shortcut, Start menu): show this one.
    SecondInstance,
    /// Tray icon clicked.
    TrayClick,
    /// A tray menu item, by id ("open", "quit").
    Menu(String),
    /// F9.
    Hotkey,
    /// A test command (the `automation` feature; see [`start_automation`]).
    Auto(String),
}

type Channel = (UnboundedSender<External>, Mutex<Option<UnboundedReceiver<External>>>);

static CHANNEL: LazyLock<Channel> = LazyLock::new(|| {
    let (tx, rx) = unbounded();
    (tx, Mutex::new(Some(rx)))
});

/// Send an event to the app (from any thread).
pub fn send(event: External) {
    let _ = CHANNEL.0.unbounded_send(event);
}

fn external_stream() -> BoxStream<'static, External> {
    match CHANNEL.1.lock().ok().and_then(|mut r| r.take()) {
        Some(rx) => rx.boxed(),
        None => stream::pending().boxed(),
    }
}

/// The external events as a subscription (started once).
pub fn subscription() -> Subscription<External> {
    Subscription::run(external_stream)
}

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
pub fn set_app_user_model_id() {
    let id = wide(APP_ID);
    // SAFETY: a valid NUL-terminated UTF-16 string for the duration of the call.
    unsafe {
        windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(id.as_ptr());
    }
}

#[cfg(not(windows))]
pub fn set_app_user_model_id() {}

/// The single-instance lock, held while the app runs.
pub struct InstanceLock {
    #[cfg(windows)]
    _mutex: isize,
}

/// The lock's names for a user data folder: one instance per folder, as Electron's lock was.
fn lock_names(user_data: &Path) -> (String, String) {
    // FNV-1a of the folder, case-insensitive (Windows paths).
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in user_data.to_string_lossy().to_lowercase().bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    (format!("Local\\ScoutReporterDesktop.{h:016x}.Instance"), format!("Local\\ScoutReporterDesktop.{h:016x}.Show"))
}

/// Take the lock for `user_data`, or, when another instance holds it, ask that one to show its
/// window and return None (this process should then exit). The running instance hears of it as
/// [`External::SecondInstance`].
#[cfg(windows)]
pub fn single_instance(user_data: &Path) -> Option<InstanceLock> {
    use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows_sys::Win32::System::Threading::{CreateEventW, CreateMutexW, INFINITE, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE};
    use windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;

    let (mutex_name, show_name) = lock_names(user_data);
    let name = wide(&mutex_name);
    let event_name = wide(&show_name);
    // SAFETY: plain Win32 calls with valid NUL-terminated names; handles are kept for the process.
    unsafe {
        let mutex = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if !mutex.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            // Let the running instance take the foreground (this process has the user's click).
            AllowSetForegroundWindow(u32::MAX);
            let event = OpenEventW(EVENT_MODIFY_STATE, 0, event_name.as_ptr());
            if !event.is_null() {
                SetEvent(event);
            }
            return None;
        }
        let event = CreateEventW(std::ptr::null(), 0, 0, event_name.as_ptr()) as usize;
        if event != 0 {
            std::thread::Builder::new()
                .name("second-instance".into())
                .spawn(move || {
                    loop {
                        if WaitForSingleObject(event as _, INFINITE) != 0 {
                            return;
                        }
                        send(External::SecondInstance);
                    }
                })
                .ok();
        }
        Some(InstanceLock { _mutex: mutex as isize })
    }
}

#[cfg(not(windows))]
pub fn single_instance(_user_data: &Path) -> Option<InstanceLock> {
    Some(InstanceLock {})
}

/// Open a folder in Explorer.
pub fn open_folder(dir: &Path) {
    #[cfg(windows)]
    shell_open(&dir.to_string_lossy());
    #[cfg(not(windows))]
    let _ = dir;
}

/// Open a web page in the browser (http and https only).
pub fn open_url(url: &str) {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return;
    }
    #[cfg(windows)]
    shell_open(url);
}

#[cfg(windows)]
fn shell_open(target: &str) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let verb = wide("open");
    let target = wide(target);
    // SAFETY: valid NUL-terminated strings; the call does not keep them.
    unsafe {
        ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), target.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL);
    }
}

/// Bring a window to the front by its handle (after it was shown again).
#[cfg(windows)]
pub fn bring_to_front(hwnd: u64) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SW_RESTORE, SetForegroundWindow, ShowWindow, IsIconic};
    let hwnd = hwnd as usize as windows_sys::Win32::Foundation::HWND;
    // SAFETY: the handle is our own window's (from winit); the calls fail harmlessly otherwise.
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        SetForegroundWindow(hwnd);
    }
}

#[cfg(not(windows))]
pub fn bring_to_front(_hwnd: u64) {}

/// Milliseconds since this process was created (for the startup measurements).
#[cfg(windows)]
pub fn ms_since_process_start() -> f64 {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let zero = || FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut created, mut exited, mut kernel, mut user, mut now) = (zero(), zero(), zero(), zero(), zero());
    let ticks = |f: &FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64;
    // SAFETY: valid out-pointers for the duration of the calls.
    unsafe {
        if GetProcessTimes(GetCurrentProcess(), &mut created, &mut exited, &mut kernel, &mut user) == 0 {
            return 0.0;
        }
        GetSystemTimePreciseAsFileTime(&mut now);
    }
    (ticks(&now) - ticks(&created)) / 10_000.0
}

#[cfg(not(windows))]
pub fn ms_since_process_start() -> f64 {
    0.0
}

/// Test automation (feature `automation`, off in user builds): with `SR_AUTOMATION=<file>`, every
/// line appended to the file is sent to the app as [`External::Auto`] ("go growth", "theme dark",
/// "scan search", ...; see `App::automation`).
#[cfg(feature = "automation")]
pub fn start_automation() {
    let Some(file) = std::env::var_os("SR_AUTOMATION") else { return };
    let _ = std::fs::write(&file, "");
    std::thread::spawn(move || {
        let mut done = 0;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(100));
            let Ok(text) = std::fs::read_to_string(&file) else { continue };
            let lines: Vec<&str> = text.lines().collect();
            for line in lines.iter().skip(done) {
                send(External::Auto(line.trim().to_string()));
            }
            done = lines.len().max(done);
        }
    });
}

#[cfg(not(feature = "automation"))]
pub fn start_automation() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_lock_per_data_folder() {
        let (a, show) = lock_names(Path::new("C:/Users/x/AppData/Roaming/Scout Reporter"));
        assert!(a.starts_with(r"Local\ScoutReporterDesktop.") && a.ends_with(".Instance"));
        assert!(show.ends_with(".Show"));
        assert_eq!(lock_names(Path::new("c:/users/X/appdata/roaming/scout reporter")).0, a);
        assert_ne!(lock_names(Path::new("C:/elsewhere")).0, a);
    }
}
