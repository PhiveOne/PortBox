# CLAUDE.md — PortBox (egui)

PortBox is a launcher for the ports built by the recompiler projects beside it (neogeorecomp, nesrecomp,
capcomcps1/2/3recomp...), in pure Rust: eframe/egui with the glow (OpenGL) backend, no WebView2. README.md says what it does and how.
It was made from the Tauri PortBox (`..\portbox`); the two share file formats, not data.

- `src/core.rs` — what it does, with no window in it: scanning, the global settings layer (applied at launch where a port has no setting of its own, taken back at exit),
  starting games, export/import, and its tests. `src/machines.rs` — which machine a `*Port.exe` is for, where a port's program is
  (both layouts), finding games under a folder. `src/meta.rs` — titles and metadata from `meta/meta.json`. `src/ini.rs` —
  settings.ini editing that keeps comments. `src/choices.rs` — which games keep a setting of their own; using Settings' for
  them, copying a game's settings to others, undo. `src/saves.rs` — backing up saves, and the histories of ports whose folder has another name
  now. `src/pcrun.rs` — starting PC games (job object, administrator rights, `.lnk`, addresses) and writing shortcuts. `src/search.rs` — matching what is typed in the search box. `src/origin.rs` — a PC game's original platform.
- `src/main.rs` — the window: state (`App`), the top bar, what a click does (`Act`), keyboard and controller, captures, dialogs. What
  touches the disk runs in order on one worker thread and answers with `Msg`s. `src/library.rs` — tiles, and what is shown in which group
  (`grouped`, kept until something changes). `src/settings.rs` — the Settings pages (`sections`) and a game's panel. `src/gfx.rs` — text, icons, title
  screens (loaded on threads, small copies in `data\cache\`), controls, and the keyboard's focus: `FRONT` says what lies in front, and only controls
  there can have it. A new control uses `press(ui)` as its sense and calls `ring()`; a button that opens a list calls `opens()`. A controller moves the
  same focus (`steer` in `main.rs`). `src/theme.rs`.
- `src/pads.rs` — controllers through SDL2, let go while a game runs. `src/keys.rs` — key capture: a WH_KEYBOARD hook, since
  winit's events through egui do not tell left from right Shift or the keypad's keys. `src/dialogs.rs` — Windows' file dialogs.
  `src/single.rs` — one window only: a second start brings the first to the front.
- `tools/schema.js` — every machine's settings and defaults (from each project's runtime — `runtime/host/` for the NES and arcade
  hosts, `runner/` for the SNES and Genesis ones — and its `input_map.c`); `node tools/make_schema.js` writes
  `assets/schema.json`, which is what is compiled in (without Node: see README). `tools/make_meta.py` — writes `meta/meta.json`.

Rules:
- PC Engine ports are `b\Release\PcePort.exe` (older ones, with only `pce-dragdrop-port.json`, start through
  pcenginerecomp's `dragdrop/pce_dragdrop.py`; see README); their settings differ, so `machines.rs shared_keys` and
  `schema.js MACHINES.pce.shared` must list the same shared keys.
- The ports are not changed to suit PortBox: it only edits their settings.ini (and puts it back).
- A machine's settings (keys, defaults) follow its project's runtime/host: when one changes there, change `tools/schema.js` (then run `make_schema.js`).
- Controller button names are one set, shared with every port's in-game menu (which shows them in capitals):
  `tools/schema.js PAD_BUTTONS`/`PAD_BINDS` (A, B, X, Y, Back, Start, LB, RB, LT, RT, L3, R3, D-pad Up, LS Left...) and the
  ports' `pad_label` (`pm_pad_button_name` in Genesis, `button_name` in the PC Engine's desktop.cpp). `MACHINES[x].padNames`
  swaps in the console's own letters where its pad has them — NES: right A, bottom B, top X, left Y, Select; SNES: also
  shoulders L/R — and the NES/SNES runners' menus use the same. Display only: stored binds never change. A name changed
  here must change in all of them.
- Controller buttons are positions everywhere: PortBox reads SDL2 with
  `SDL_GAMECONTROLLER_USE_BUTTON_LABELS` 0 (by position) and every
  port reports face buttons by position too (SDL2 runners set `SDL_HINT_GAMECONTROLLER_USE_BUTTON_LABELS` 0; the PC
  Engine's SDL3 does it by default). So `button:0` is the bottom face button on any pad — a Switch Pro Controller's B,
  an Xbox pad's A. A new runner must set the same hint, or a Nintendo controller's binds come out swapped.
- Every family gets a Settings tab. One without a `MACHINES` entry uses `GENERIC_MACHINE`, the arcade runner's 18 controls and defaults. A family
  whose runner starts with other values (window scale, deadzone...) needs an entry with `defs`, and its id in `make_schema.js`' `families`: a wrong
  default counts as the port's own value and hides the one in Settings. `real_settings` lists where real ports differ.
- `target\debug\PortBox.exe` uses the repo's own `data\`, the real library. To try a build, copy it to a folder of its own with a copy of `data\`.
- Cargo reaches crates.io from PowerShell outside the sandbox; the Bash tool's sandbox has no network.
- Personal use; never ship ports, ROMs or `data/`.
- Never commit without explicit user instruction.
