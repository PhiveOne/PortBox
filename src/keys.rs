//! Which key was pressed while a key binding is captured, as an SDL scancode: the key's place on the keyboard, whatever the
//! layout, left and right Shift apart, the keypad's keys apart from the rest. The window's own key events do not tell those,
//! so on Windows the keys come from a hook on this thread's messages.
use std::sync::atomic::{AtomicBool, AtomicU32};
use std::sync::Mutex;

pub static CAPTURING: AtomicBool = AtomicBool::new(false);
/// SDL scancodes pressed while capturing (0: a key the ports do not know).
pub static PRESSED: Mutex<Vec<u32>> = Mutex::new(Vec::new());
/// The key that ended a capture: its repeats and its release do nothing more.
static EATEN: AtomicU32 = AtomicU32::new(0);

/// Whether Ctrl is held right now, asked of Windows itself.
#[cfg(windows)]
pub fn ctrl_down() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL};
    unsafe { GetAsyncKeyState(VK_CONTROL as i32) < 0 }
}
#[cfg(not(windows))]
pub fn ctrl_down() -> bool { false }

/// An SDL scancode for a PC keyboard scan code (set 1; `ext` for the E0 ones).
pub fn sdl_of(scan: u32, ext: bool) -> u32 {
    const PLAIN: [u8; 0x59] = [
        0, 41, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 45, 46, 42, 43, // Esc 1-0 - = Backspace Tab
        20, 26, 8, 21, 23, 28, 24, 12, 18, 19, 47, 48, 40, 224, 4, 22, // Q-P [ ] Enter LCtrl A S
        7, 9, 10, 11, 13, 14, 15, 51, 52, 53, 225, 49, 29, 27, 6, 25, // D-L ; ' ` LShift \ Z X C V
        5, 17, 16, 54, 55, 56, 229, 85, 226, 44, 57, 58, 59, 60, 61, 62, // B N M , . / RShift KP* LAlt Space Caps F1-F5
        63, 64, 65, 66, 67, 72, 71, 95, 96, 97, 86, 92, 93, 94, 87, 89, // F6-F10 Pause Scroll KP7-9 - 4-6 + 1
        90, 91, 98, 99, 0, 0, 100, 68, 69, // KP2 3 0 . . . <> F11 F12
    ];
    if !ext {
        return PLAIN.get(scan as usize).map_or(0, |v| *v as u32);
    }
    match scan {
        0x1C => 88, 0x1D => 228, 0x35 => 84, 0x37 => 70, 0x38 => 230, 0x45 => 83, 0x46 => 72, 0x47 => 74, 0x48 => 82, 0x49 => 75, 0x4B => 80,
        0x4D => 79, 0x4F => 77, 0x50 => 81, 0x51 => 78, 0x52 => 73, 0x53 => 76, 0x5B => 227, 0x5C => 231, 0x5D => 101,
        _ => 0,
    }
}

#[cfg(windows)]
pub fn install(wake: impl Fn() + Send + Sync + 'static) {
    use std::sync::atomic::Ordering::Relaxed;
    use std::sync::OnceLock;
    use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{CallNextHookEx, SetWindowsHookExW, HC_ACTION, WH_KEYBOARD};
    static WAKE: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
    let _ = WAKE.set(Box::new(wake));
    unsafe extern "system" fn hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
        if code == HC_ACTION as i32 {
            let l = l as u32;
            let (scan, ext, up, repeat) = (l >> 16 & 0xFF, l >> 24 & 1 == 1, l >> 31 == 1, l >> 30 & 1 == 1);
            let place = scan | (ext as u32) << 8 | 1 << 9;
            if EATEN.load(Relaxed) == place {
                if up {
                    EATEN.store(0, Relaxed);
                }
                return 1;
            }
            if CAPTURING.load(Relaxed) {
                // Print Screen sends only its release.
                if !up && !repeat || up && ext && scan == 0x37 {
                    PRESSED.lock().unwrap().push(sdl_of(scan, ext));
                    if !up {
                        EATEN.store(place, Relaxed);
                    }
                    if let Some(f) = WAKE.get() {
                        f()
                    }
                }
                return 1;
            }
        }
        CallNextHookEx(std::ptr::null_mut(), code, w, l)
    }
    unsafe {
        SetWindowsHookExW(WH_KEYBOARD, Some(hook), std::ptr::null_mut(), GetCurrentThreadId());
    }
}
#[cfg(not(windows))]
pub fn install(_: impl Fn() + Send + Sync + 'static) {}

/// The keys pressed since the last call.
pub fn take() -> Vec<u32> { std::mem::take(&mut PRESSED.lock().unwrap()) }

#[cfg(test)]
mod tests {
    use super::sdl_of;
    #[test]
    fn places() {
        // Shift (R) is 229 and Enter 40 in the ports' settings.ini; the keypad's Enter is another key.
        assert_eq!((sdl_of(0x36, false), sdl_of(0x2A, false)), (229, 225));
        assert_eq!((sdl_of(0x1C, false), sdl_of(0x1C, true)), (40, 88));
        assert_eq!((sdl_of(0x1E, false), sdl_of(0x2C, false), sdl_of(0x32, false)), (4, 29, 16)); // A Z M
        assert_eq!((sdl_of(0x3B, false), sdl_of(0x44, false), sdl_of(0x57, false), sdl_of(0x58, false)), (58, 67, 68, 69)); // F1 F10 F11 F12
        assert_eq!((sdl_of(0x48, true), sdl_of(0x48, false)), (82, 96)); // Up, keypad 8
        assert_eq!((sdl_of(0x52, false), sdl_of(0x53, false), sdl_of(0x39, false)), (98, 99, 44)); // keypad 0 . Space
        assert_eq!((sdl_of(0x02, false), sdl_of(0x0B, false), sdl_of(0x29, false), sdl_of(0x2B, false)), (30, 39, 53, 49)); // 1 0 ` \
        assert_eq!((sdl_of(0x45, false), sdl_of(0x45, true)), (72, 83)); // Pause, Num Lock
    }
}
