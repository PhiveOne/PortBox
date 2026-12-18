# CLAUDE.md — PortBox

PortBox is a Tauri 2 launcher for the ports built by the recompiler projects beside it (neogeorecomp, nesrecomp,
capcomcps1/2/3recomp...). README.md says what it does and how.

- `src/main.rs` — commands, scanning, the global settings layer (applied at launch, taken back at exit). `src/machines.rs`
  — which machine a `*Port.exe` is for, where a port's program is (both layouts), finding games under a folder.
  `src/meta.rs` — titles and metadata from `meta/meta.json`. `src/ini.rs` — settings.ini editing that keeps comments.
- `ui/` — `index.html`, `style.css`, `schema.js` (every machine's settings and defaults, from each project's runtime —
  `runtime/host/` for the NES and arcade hosts, `runner/` for the SNES and Genesis ones — and its `input_map.c`), `app.js`.
- `tools/make_meta.py` — writes `meta/meta.json`; genre/series tables live there.

Rules:
- PC Engine ports are `b\Release\PcePort.exe` (older ones, with only `pce-dragdrop-port.json`, start through
  pcenginerecomp's `dragdrop/pce_dragdrop.py`; see README); their settings differ, so `machines.rs shared_keys` and
  `schema.js MACHINES.pce.shared` must list the same shared keys.
- The ports are not changed to suit PortBox: it only edits their settings.ini (and puts it back).
- A machine's settings (keys, defaults) follow its project's runtime/host: when one changes there, change `ui/schema.js`.
- Controller button names are one set, shared with every port's in-game menu (which shows them in capitals):
  `ui/schema.js PAD_BUTTONS`/`PAD_BINDS` (A, B, X, Y, Back, Start, LB, RB, LT, RT, L3, R3, D-pad Up, LS Left...) and the
  ports' `pad_label` (`pm_pad_button_name` in Genesis, `button_name` in the PC Engine's desktop.cpp). `MACHINES[x].padNames`
  swaps in the console's own letters where its pad has them — NES: right A, bottom B, Select; SNES: also top X, left Y,
  shoulders L/R — and the NES/SNES runners' menus use the same. Display only: stored binds never change. A name changed
  here must change in all of them.
- Controller buttons are positions everywhere: PortBox reads the browser's standard gamepad (by position) and every
  port reports face buttons by position too (SDL2 runners set `SDL_HINT_GAMECONTROLLER_USE_BUTTON_LABELS` 0; the PC
  Engine's SDL3 does it by default). So `button:0` is the bottom face button on any pad — a Switch Pro Controller's B,
  an Xbox pad's A. A new runner must set the same hint, or a Nintendo controller's binds come out swapped.
- Every machine family except PC has a `MACHINES` entry (neogeo, nes, snes, genesis, cps, pce), so each port gets a
  Global Settings tab and the launch-time precedence covers it. A new family needs one before its ports can be
  overridden globally.
- Cargo reaches crates.io from PowerShell outside the sandbox; the Bash tool's sandbox has no network.
- Personal use; never ship ports, ROMs or `data/`.
- Never commit without explicit user instruction.
