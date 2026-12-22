# Known issues

A working log of bugs in the egui PortBox (`C:\agent\portbox_r`), kept so another model or session can pick one up where the
last left off. Each entry has the symptom, how to reproduce it, what has been found or ruled out, the current state, and
what to do next. When an issue is fixed and the user has confirmed it in the running program, move it to Resolved with the
date and what changed. Ideas and missing features go in `IMPROVEMENTS.md`.

No ROMs, saves, exports or anything from `data\` go in here; refer to them by where they live on this machine.

"Inherited" means the WebView2 PortBox (`C:\agent\portbox`) does the same, because `src/core.rs` was carried over from it.

## Open

### 1. A mistake in portbox.json lost the library at the next change: fixed, to be confirmed

- **Was:** with a mistake in `data\portbox.json` (a stray comma), PortBox started empty, and the next change saved that emptiness
  over the file. `library.json` (favorites, play times) had the same weakness. The old PortBox still does this.
- **Fixed 21 Dec 2026:** `read_json` in `core.rs` gives an error for a file that is there but cannot be read, and nothing is saved
  over one. A start shows "The library cannot be read" with the line and column, *Open data folder* and *Try again*; with a library
  already on screen, it stays and a message says why a change was not kept. With `library.json` damaged, games still play, but
  favorites and play times are neither shown nor counted. A byte order mark, which some editors add, no longer counts as a mistake.
- **Checked:** the test `damaged_files_are_not_saved_over`, and by breaking and mending the file under Wine, at a start and
  while open.
- **Next:** move to Resolved once seen on Windows. To try it: export first, then add a comma before a `]` in the file.

### 2. A game run from both PortBoxes at once can keep global settings as its own

- **Symptom:** after quitting, a port's own `settings.ini` holds values that came from Settings.
- **Reproduce:** start a port in one PortBox, and while it runs start the old PortBox, or start the same port from the other one.
- **Found:** by reading the code, not seen happen. Both use the same `settings.launcher-restore.json` beside the port. At start
  this PortBox leaves a port alone while its program runs (`in_use`), but the old one does not check, and `launch` in both
  settles a restore file without checking.
- **Next:** check `in_use` in `launch` too, and refuse with "already running". The old PortBox cannot be helped from here.

### 3. Closing PortBox while a game runs delays putting its settings back (inherited)

- **Symptom:** the port's `settings.ini` still holds the global values after it quits, and its play time is not counted.
- **Reproduce:** start a port, close PortBox, quit the port, look at its `settings.ini`.
- **Found:** the thread that waits for the game (`watch`) ends with PortBox. The settings are put back at the next start of
  PortBox or the next launch of that port, so nothing is lost, unless the port is started some other way in between.
- **Next:** ask before closing while a game runs, or hide the window and stay until it quits.

### 4. global.ini edited by hand while PortBox is open is overwritten (inherited)

- **Symptom:** an edit to `data\global.ini` disappears.
- **Reproduce:** with PortBox open, edit the file, then change any setting in Settings.
- **Found:** `App::global` is read at start and after an import only, and saved whole. Refresh does not read it again.
- **Next:** read it again on Refresh, or when the file's time has changed since it was last read or written.

### 5. Small ones

- **An empty section stays in settings.ini.** When a launch adds a section the port did not have (`[controller.states]`),
  its keys are taken out again at exit but the `[section]` line stays. Harmless. `IniDoc::remove` could drop a section it
  leaves empty, if it had no comments. (Inherited.)
- **Ctrl+Tab pressed twice within one frame moves one tab.** `cycle_tab` counts from the tab shown, which changes only at the
  end of the frame. Seen with scripted key presses, not by hand.
- **A long choice is cut short in a game's panel.** "VRR (G-Sync / FreeSync)" ends in "..." there; the box is 180 wide
  (`setting_row` in `settings.rs`), and 230 on the Settings page, where it fits.
- **A tile no longer shows the game's full title under the mouse.** The old one gave the full name, with its region or set.
  It is still in the game's panel.

## Not verified yet

The program was tested under Wine and with stand-in ports before it came here. These have not been confirmed on Windows; move each
to Resolved, or open an entry, once tried.

- Coming back to the front after a game quits, above all when PortBox was minimized (`front` in `main.rs`).
- The file dialogs (add folder, add program, title screen, export, import) and dropping files on the window.
- A Nintendo controller: that the bottom face button counts as A, as in the ports.
- Closing a real port with *Close game...*: that it takes the polite request (`taskkill` without `/F`) and quits by itself, rather
  than being ended after five seconds. (0.3.0)
- Starting PortBox a second time: that Windows lets the open window come to the front, also when minimized (`single.rs`). (0.3.0)
- Daily copies: one folder a day in `data\backups\daily`, named by this PC's own date, and *Go back...*. (0.3.0)
- Key capture with a keyboard layout that has AltGr: it may be taken as left Ctrl, which Windows sends first.
- A PC without working OpenGL (Remote Desktop, some virtual machines): the window may not open at all.

## Seen working on this PC (21 Dec 2026, from `data\`)

- First start: library, settings and play times were copied from `C:\agent\portbox\data`, with no entry missing.
- Two real ports ran and had their play time counted: Gaiares (Genesis) and Blue's Journey (Neo Geo).
- Genesis A, B and C were bound for the platform. Those rows take a controller press only, so a controller was read.
- Tab order, theme, grouping and tile size were changed and kept.
- It builds here with Visual Studio's compiler (Rust 1.100.0).

## Resolved

- **Backup folders and export names were dated in UTC**, a day ahead in the evening (inherited). Fixed 21 Dec 2026: `today` in
  `core.rs` asks Windows for the local date. Not yet confirmed in the running program.
