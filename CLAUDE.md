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
- `ui/schema.js MACHINES[x].padNames` renames a machine's controller buttons to the console's own words (NES/SNES: A the
  east button, B the south one; Genesis: BACK/START/DPAD UP as its menu spells them) so its pages match the games' menus.
  Display only — stored binds never change; machines without padNames (arcade, PC Engine) keep the Xbox names.
- Every machine family except PC has a `MACHINES` entry (neogeo, nes, snes, genesis, cps, pce), so each port gets a
  Global Settings tab and the launch-time precedence covers it. A new family needs one before its ports can be
  overridden globally.
- Cargo reaches crates.io from PowerShell outside the sandbox; the Bash tool's sandbox has no network.
- Personal use; never ship ports, ROMs or `data/`.
- Never commit without explicit user instruction.
