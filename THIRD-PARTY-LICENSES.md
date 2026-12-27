# Third-party components and licenses

PortBox as a whole is under the GNU General Public License, version 3 or later (`LICENSE`). These parts keep their own licenses.

| Component | Where | License | Notice |
|---|---|---|---|
| **Material Icons** (Google), some redrawn with shorter paths | the icon paths in `src/gfx.rs` | Apache-2.0 | `licenses/Apache-2.0.txt`, <https://github.com/google/material-design-icons> |
| **The Rust libraries** built into `PortBox.exe`, with egui's fonts and SDL2 among them | `Cargo.toml`, `Cargo.lock` | MIT, Apache-2.0, BSD, Zlib, ISC, Unicode-3.0, OFL-1.1, Ubuntu-font-1.0 and others, per library | `licenses/crates.txt` |

`meta/meta.json` holds facts about the games (set names, titles, years, makers) read from a MAME dat file.

Anyone handing on a built `PortBox.exe` must include `LICENSE`, this file and `licenses/`, and offer the source.
`tools/make_notices.py` writes `licenses/crates.txt` again after a change to `Cargo.lock`.
