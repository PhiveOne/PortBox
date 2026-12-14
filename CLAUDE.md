# CLAUDE.md — PortBox

PortBox is a Tauri 2 launcher for the ports built by the recompiler projects beside it (neogeorecomp, nesrecomp,
capcomcps1/2/3recomp...). README.md says what it does and how.

- `src/main.rs` — commands, scanning, the global settings layer (applied at launch, taken back at exit). `src/machines.rs`
  — which machine a `*Port.exe` is for, where a port's program is (both layouts), finding games under a folder.
  `src/meta.rs` — titles and metadata from `meta/meta.json`. `src/ini.rs` — settings.ini editing that keeps comments.
- `ui/` — `index.html`, `style.css`, `schema.js` (every machine's settings and defaults, from each project's
  `runtime/host/app_config.c` and `input_map.c`), `app.js`.
- `tools/make_meta.py` — writes `meta/meta.json`; genre/series tables live there.

Rules:
- PC Engine ports are started through pcenginerecomp's `dragdrop/pce_dragdrop.py` (see README); their settings differ,
  so `machines.rs shared_keys` and `schema.js MACHINES.pce.shared` must list the same shared keys.
- The ports are not changed to suit PortBox: it only edits their settings.ini (and puts it back).
- A machine's settings (keys, defaults) follow its project's runtime/host: when one changes there, change `ui/schema.js`.
- Cargo reaches crates.io from PowerShell outside the sandbox; the Bash tool's sandbox has no network.
- Personal use; never ship ports, ROMs or `data/`.
- Never commit without explicit user instruction.
