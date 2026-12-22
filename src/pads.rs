//! Controllers, read on a thread of their own with SDL2, as the ports read them: buttons are positions (0 is the bottom
//! face button on any pad). While a game runs they are let go altogether, so PortBox never shares a pad with it.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// One pad: its buttons by SDL_GameControllerButton number, and the axes left x, left y, right x, right y, LT, RT.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Pad {
    pub id: u32,
    pub buttons: u32,
    pub axes: [f32; 6],
}
impl Pad {
    pub fn down(&self, b: u32) -> bool { self.buttons >> b & 1 == 1 }
    /// What a capture may bind, one bit each: the buttons, then LT and RT.
    pub fn bits(&self) -> u32 { self.buttons & 0xFF_FFFF | (self.axes[4] > 0.5) as u32 * LT | (self.axes[5] > 0.5) as u32 * RT }
}
pub const LT: u32 = 1 << 24;
pub const RT: u32 = 1 << 25;

#[derive(Default)]
pub struct Shared {
    pub pads: Mutex<Vec<Pad>>,
    /// The window has the focus: only then are pads looked at closely.
    pub focused: AtomicBool,
    /// A game runs: let go of every pad.
    pub released: AtomicBool,
}

pub fn start(wake: impl Fn() + Send + 'static) -> Arc<Shared> {
    let s = Arc::new(Shared::default());
    let t = s.clone();
    let _ = std::thread::Builder::new().name("pads".into()).spawn(move || run(&t, wake));
    s
}
fn publish(s: &Shared, now: Vec<Pad>, wake: &impl Fn()) {
    let mut old = s.pads.lock().unwrap();
    // A stick at rest trembles: only what can matter wakes the window.
    let key = |l: &[Pad]| l.iter().map(|p| (p.id, p.bits(), p.axes.map(|a| (a > 0.6) as i8 - (a < -0.6) as i8))).collect::<Vec<_>>();
    let changed = key(&old) != key(&now);
    *old = now;
    drop(old);
    if changed { wake() }
}

#[cfg(windows)]
fn run(s: &Shared, wake: impl Fn()) {
    use sdl2::controller::{Axis, Button, GameController};
    use std::time::Duration;
    for (k, v) in [("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1"), ("SDL_GAMECONTROLLER_USE_BUTTON_LABELS", "0"), ("SDL_JOYSTICK_THREAD", "1")] {
        sdl2::hint::set(k, v);
    }
    const AXES: [Axis; 6] = [Axis::LeftX, Axis::LeftY, Axis::RightX, Axis::RightY, Axis::TriggerLeft, Axis::TriggerRight];
    const BUTTONS: [Button; 21] = [Button::A, Button::B, Button::X, Button::Y, Button::Back, Button::Guide, Button::Start, Button::LeftStick,
        Button::RightStick, Button::LeftShoulder, Button::RightShoulder, Button::DPadUp, Button::DPadDown, Button::DPadLeft, Button::DPadRight,
        Button::Misc1, Button::Paddle1, Button::Paddle2, Button::Paddle3, Button::Paddle4, Button::Touchpad];
    loop {
        if s.released.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        }
        let Ok(sdl) = sdl2::init() else { return };
        let (Ok(sys), Ok(mut events)) = (sdl.game_controller(), sdl.event_pump()) else { return };
        let mut open: Vec<GameController> = Vec::new();
        let mut seen = u32::MAX;
        while !s.released.load(Ordering::Relaxed) {
            let mut changed = false;
            for e in events.poll_iter() {
                use sdl2::event::Event::*;
                changed |= matches!(e, ControllerDeviceAdded { .. } | ControllerDeviceRemoved { .. } | JoyDeviceAdded { .. } | JoyDeviceRemoved { .. });
            }
            let n = sys.num_joysticks().unwrap_or(0);
            if changed || n != seen {
                seen = n;
                open = (0..n).filter(|i| sys.is_game_controller(*i)).filter_map(|i| sys.open(i).ok()).collect();
            }
            let now = open.iter().filter(|c| c.attached()).map(|c| Pad {
                id: c.instance_id(),
                buttons: BUTTONS.iter().enumerate().fold(0, |m, (i, b)| m | (c.button(*b) as u32) << i),
                axes: AXES.map(|a| c.axis(a) as f32 / 32767.0),
            }).collect();
            publish(s, now, &wake);
            std::thread::sleep(Duration::from_millis(if s.focused.load(Ordering::Relaxed) { 8 } else { 120 }));
        }
        drop(open);
        publish(s, Vec::new(), &wake);
    }
}

/// Elsewhere (only to try the window): the buttons named in the file PORTBOX_PADS points to, e.g. "0 14".
#[cfg(not(windows))]
fn run(s: &Shared, wake: impl Fn()) {
    let Ok(file) = std::env::var("PORTBOX_PADS") else { return };
    loop {
        let t = std::fs::read_to_string(&file).unwrap_or_default();
        let buttons = t.split_whitespace().filter_map(|b| b.parse::<u32>().ok()).fold(0, |m, b| m | 1 << b);
        publish(s, if s.released.load(Ordering::Relaxed) { vec![] } else { vec![Pad { buttons, ..Default::default() }] }, &wake);
        std::thread::sleep(std::time::Duration::from_millis(8));
    }
}
