//! One window for each data folder: a second start brings the first window to the front and ends, since two windows would
//! save over each other's changes. The WebView2 PortBox, with its own data, is not affected.

#[cfg(windows)]
mod imp {
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject, INFINITE};
    use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};
    static EVENT: AtomicIsize = AtomicIsize::new(0);
    static LEFT: AtomicBool = AtomicBool::new(false);

    pub fn first(name: &str) -> bool {
        let name: Vec<u16> = format!("Local\\PortBox-egui-{name}").encode_utf16().chain([0]).collect();
        unsafe {
            let e = CreateEventW(std::ptr::null(), 0, 0, name.as_ptr());
            if !e.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
                // Only the program just started may hand on the right to come to the front.
                AllowSetForegroundWindow(ASFW_ANY);
                SetEvent(e);
                return false;
            }
            // Kept open until the program ends. Should Windows refuse to make it, PortBox opens all the same.
            EVENT.store(e as isize, Ordering::Relaxed);
        }
        true
    }
    pub fn listen(front: impl Fn() + Send + 'static) {
        let e = EVENT.load(Ordering::Relaxed);
        if e != 0 {
            std::thread::spawn(move || {
                while unsafe { WaitForSingleObject(e as HANDLE, INFINITE) } == WAIT_OBJECT_0 {
                    if left() { unsafe { CloseHandle(e as HANDLE); } return }
                    front();
                }
            });
        }
    }
    pub fn leave() {
        LEFT.store(true, Ordering::Relaxed);
        let e = EVENT.load(Ordering::Relaxed);
        if e != 0 { unsafe { SetEvent(e as HANDLE); } }
    }
    pub fn left() -> bool { LEFT.load(Ordering::Relaxed) }
}
#[cfg(not(windows))]
mod imp {
    pub fn first(_: &str) -> bool { true }
    pub fn listen(_: impl Fn() + Send + 'static) {}
    pub fn leave() {}
    pub fn left() -> bool { false }
}

/// Where a second start leaves the game it was asked to play (`--play <id>`).
fn handed() -> std::path::PathBuf { crate::core::home_dir().join("data").join("play.txt") }
/// The game a second start was asked to play, once.
pub fn take() -> Option<String> {
    let id = std::fs::read_to_string(handed()).ok()?;
    let _ = std::fs::remove_file(handed());
    Some(id.trim().to_string()).filter(|i| !i.is_empty())
}

/// Whether this is the first PortBox on its data folder; if not, the first is told to come to the front, and to start `play`.
pub fn first(play: Option<&str>) -> bool {
    // Written before the first is told. If this is the first, it is taken back at once.
    if let Some(id) = play { let _ = std::fs::write(handed(), id); }
    let first = imp::first(&crate::core::pc_key(&crate::core::home_dir().to_string_lossy()));
    if first { let _ = std::fs::remove_file(handed()); }
    first
}
/// Calls `front` whenever PortBox is started again.
pub fn listen(front: impl Fn() + Send + 'static) { imp::listen(front) }
/// The window is closed: from now on another start opens a window of its own, though this PortBox may still wait for a game.
pub fn leave() { imp::leave() }
pub fn left() -> bool { imp::left() }
