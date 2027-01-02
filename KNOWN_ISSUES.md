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

### 2. A port started twice, from two PortBoxes or by hand, could keep global settings as its own: fixed, to be confirmed

- **Symptom:** after quitting, a port's own `settings.ini` holds values that came from Settings.
- **Found:** by reading the code, not seen happen. Every launch uses the same `settings.launcher-restore.json` beside the port, and `launch`
  settled it without checking whether the port was running.
- **Fixed 27 Dec 2026:** `launch` checks `in_use` first and refuses with "is already running, though not from this window". `in_use` now
  knows a running program from a file that may not be written to. The old PortBox (`..\portbox`) still does not check.
- **Checked:** the test `a_port_running_elsewhere_is_left_alone`, and two test copies of PortBox with a stand-in port.
- **Next:** move to Resolved once seen in the running program.

### 5. A PC game moved to another tab showed a "PC" that could not be changed: fixed, to be confirmed

- **Symptom:** a game moved from PC Ports to Coin Op read "PC · Arcade" on its tile. Changing its Platform changed only "Arcade".
- **Reproduce:** move a PC game to a tab grouped by genre (what a new tab starts with).
- **Found:** a PC game's Platform field is kept as `developer`; `Game::platform` was always "PC". Grouped by genre, `library.rs` took
  the moved game for a port and put `platform` before the developer. The game's panel showed both too, as "Platform" and
  "Original platform".
- **Fixed 26 Dec 2026:** `make_pc_game` gives `platform` the Platform field ("PC" only when it is empty), the tile's line
  (`tile_line`) names it once in every tab, and the panel has one "Original Platform".
- **Checked:** the tests `moved_pc_game_keeps_its_platform` and `a_moved_pc_game_names_its_platform_once`; not seen in the window.
- **Next:** move to Resolved once seen in the running program.

### 6. A Platform typed in the pencil edit did not move the games: fixed, to be confirmed

- **Symptom:** games picked with the pencil in Coin Op, "PC Ports" typed as their Platform: they stayed in Coin Op, labelled "PC Ports".
- **Found:** `edit_info` only changed the platform's name; only a game's *Platform...* button (`set_platform`) moved it.
- **First try, not enough:** only an existing tab's name moved the games; "Coin Op", which had just emptied and gone, was taken as a label.
- **Fixed 26 Dec 2026:** the form's *Platform* is the tab the games are in, filled with its name: another name moves them there (`edit_info`'s
  `tab`), making the tab if there is none; empty puts them back under their own platform's; Undo moves them back. What tiles say is a
  field of its own, also in a PC game's panel. The two are named *Category* and *Original Platform* since.
  *Category* also has a list of the library's categories (`W::combo`), kept over the form when opened again (`move_to_top`).
- **Checked:** the test `a_typed_platform_moves_the_games`, and in the window: three games to a new tab, then to "Coin Op", with no such tab before.
- **Next:** move to Resolved once seen in the running program.

### 7. The library stopped answering the mouse once: seen once, not reproduced

- **Symptom:** tiles and the buttons beside the search did nothing, not even light up under the mouse; the tabs along the top and
  Settings still opened. A restart of PortBox cured it.
- **Seen:** 26 Dec 2026, by scripted clicks: *Group by* clicked, then two ST-V games started within a second of each other, both
  then closed through their windows. The window had also been made wider about then.
- **Ruled out:** one game (Ajax) started and closed the same way leaves the library working. PortBox was not hung.
- **Tried 27 Dec 2026, not reproduced:** a test copy given simulated mouse input, about 600 sequences: two games started at once, a game
  started with the *Group by* or *Sort* list open, presses without a release, the window losing focus or changing its width, the game's panel
  and picking games. No list, panel or `Area` stayed over the library. The panel's veil (`drawer_view`) would fit the symptom, but its
  animation always ends at 0. The stand-in games had no window, so real windows and their focus were not covered.
- **Next:** if it is seen again, before restarting: do *Settings* and back, moving the window, and Esc cure it? Is another program's window
  lying over PortBox? A window over the lower part would look the same (a guess, nothing points to it yet).

### 8. A copied Type X port was given its own folder as the game's: fixed, to be confirmed

- **Symptom:** Street Fighter IV, dropped on the window on the new computer, does not start; its log says it cannot open `game.exe`.
- **Found:** `game_folder` in `core.rs` took the first folder with the game folder's name, and this port has that name itself. The game's
  program is `launcher.exe`; the port names `game.exe` when it finds neither. Also Super Street Fighter IV Arcade Edition, Contra -
  Evolution Revolution, Crimzon Clover, Deathsmiles II and Otomedius. Only where `game.path` is wrong, so not on the computer that made them.
- **Fixed 27 Dec 2026:** the folder must hold the program `port.json` names. If there is none, the message says which folder to copy.
- **Checked:** the test `a_copied_type_x_port_finds_its_game`; not on the second computer.
- **Next:** move to Resolved once it starts there.

### 9. Small ones

- **An empty section stays in settings.ini.** When a launch adds a section the port did not have (`[controller.states]`),
  its keys are taken out again at exit but the `[section]` line stays. Harmless. `IniDoc::remove` could drop a section it
  leaves empty, if it had no comments. (Inherited.)
- **Ctrl+Tab pressed twice within one frame moves one tab.** `cycle_tab` counts from the tab shown, which changes only at the
  end of the frame. Seen with scripted key presses, not by hand.
- **A long choice is cut short in a game's panel.** "VRR (G-Sync / FreeSync)" ends in "..." there; the box is 180 wide
  (`setting_row` in `settings.rs`), and 230 on the Settings page, where it fits.

### 10. A NES or SNES port first started from PortBox had rewind off: fixed, to be confirmed

- **Symptom:** rewind is off in the port, and stays off, when its first start ever is from PortBox.
- **Found:** by reading the code. These ports turn rewind on (and take a window scale of 3) only when there is no `settings.ini`
  (`nes_runner.c`, `snes_runner.c`); a launch wrote the global values into a new one first.
- **Fixed 30 Dec 2026:** `first_settings` in `core.rs` puts those two values in the new file before the global ones. A port already
  started that way keeps rewind off: turn it on in its Esc menu.
- **Checked:** the test `a_first_launch_keeps_the_ports_starting_values`; not with a real port.
- **Next:** move to Resolved once seen in the running program.

### 11. Buttons and rewind from Settings went wrong in many ports: fixed, to be confirmed

- **Symptom:** a button set in Settings for Neo Geo, NES or SNES stayed in the port for good; one changed in the port's Esc menu was
  overwritten at the next launch; a game's panel showed the default. *Rewind* in Settings did not reach most ports once started. Nor did
  CPS-3 controller buttons.
- **Found:** by reading the code and the ports' files. The ports' new runner writes `pad.B1`, `pad.Coin`... and only reads `pad.A`, `pad.Select`;
  PortBox wrote the old names, and looked for them to put things back. The schema also had an older runner's rewind defaults (on, 60, 6;
  now off, 10, 60) and CPS-3 pad, and a value that is not the default counts as the port's own (`port_wins`).
- **Fixed 1 Jan 2027:** the schema has the names and defaults of the runners (`ids` and `defs` in `tools/schema.js`). `migrate_global` renames the
  buttons in `global.ini`, at a start, an import, *Go back...* or when it is read, and notes their values as `button_leftovers` in `portbox.json`:
  a port that still has one of them follows Settings (`defaults_of`). A port with only old names keeps them (`name_in`).
- **Checked:** the tests `the_schema_has_the_ports_names_and_defaults`, `old_button_names_in_global_ini_are_renamed`,
  `buttons_left_in_a_port_follow_settings_again` and `a_port_with_old_button_names`; the migration on a copy of the real data; and
  `cargo test real_settings -- --ignored --nocapture`, which lists what the real ports have otherwise than the schema. Not with a game running.
- **Next:** change a Neo Geo button in Settings, play, and see that it applies; change one in the Esc menu, and see that it stays at the next
  launch. Then move to Resolved.

### 12. Window scale and stick deadzone from Settings did not reach some platforms: fixed, to be confirmed

- **Symptom:** the window scale in Settings did nothing for most of the newer platforms' ports; the stick deadzone for the light gun ports.
- **Found:** `assets/schema.json` had a scale of 3 and a deadzone of 25 for all, and those runners start with 2 and 12: the value counted as the
  port's own. Also, a port first started from PortBox could start at another scale than it does by itself.
- **Fixed 1 Jan 2027:** `defs` per family in `tools/schema.js`; `first_settings` takes the scale from the schema.
- **Checked:** the tests `the_schema_has_the_ports_names_and_defaults` and the one of first starts; not with a game running.
- **Next:** set a window scale for such a platform, start a port whose own was never changed, and see that it applies.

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
- New on 1 Jan 2027, written or tried with stand-ins only: a controller in Settings, panels, lists and dialogs; a picture dropped or pasted as a title
  screen; PC games that need administrator rights, `.lnk` and `steam://` ones, and a real launcher; *Find it…* and folders found after an import
  on another PC; *Saves…* with real saves. Tried in a test copy of a library of 733 games and seen to work: everything else in the window.
- Key capture with a keyboard layout that has AltGr: it may be taken as left Ctrl, which Windows sends first.
- A PC without working OpenGL (Remote Desktop, some virtual machines): the window may not open at all.

## Seen working on this PC (21 Dec 2026, from `data\`)

- First start: library, settings and play times were copied from `C:\agent\portbox\data`, with no entry missing.
- Two real ports ran and had their play time counted: Gaiares (Genesis) and Blue's Journey (Neo Geo).
- Genesis A, B and C were bound for the platform. Those rows take a controller press only, so a controller was read.
- Tab order, theme, grouping and tile size were changed and kept.
- It builds here with Visual Studio's compiler (Rust 1.100.0).

## Resolved

- **global.ini edited by hand while PortBox is open was overwritten** at the next change in Settings: it was read at start and after an
  import only, and saved whole. Fixed 27 Dec 2026: `change_global` writes only what changed in Settings and keeps comments; the file is read
  again when the window gets the focus back, on Refresh and after each change. One that is not UTF-8 text or cannot be read is left alone,
  with a message. Confirmed by the user in the running program. A file from before keeps its old first comment line, which states the old rule.
- **Closing PortBox while a game ran delayed putting its settings back**, and its play time was not counted: the thread that waits for the
  game (`watch`) ended with PortBox. Fixed 27 Dec 2026: the window closes at once, and the program stays without one until the game has quit
  (`wait_for_games` in `main`). Started again meanwhile, PortBox opens a new window (`single::leave`), which does not show that game as
  running but does not start it a second time either. If the program is ended by force, the settings are put back at the next start.
  Confirmed by the user in the running program.
- **Settings changed in a game were lost at its next launch**, such as save and load state moved off LB and RB in a game that plays with
  them: Settings won over every game's own, and `apply_overrides` wrote the global value at each launch. Changed 27 Dec 2026, at the
  owner's request: a port's own setting wins (`port_wins`). A port writes all its settings, so its own are those that are not its default,
  and those changed in its menu or panel (`settings.launcher-own.json`). Confirmed by the user in the running program: buttons set in a
  port persist across launches. Watch for a default that `assets/schema.json` has wrong: it counts as the port's own and hides the global
  one. The Type X ports' window scale was one (2, not 3).
- **Games copied to another computer were still looked for at their old path**, also after they were dropped on the window. A PC game's tile
  is its program's full path: dropping the `.exe` added a second tile, and dropping its folder was refused. A Type X port reads its game
  folder's full path from `b\Release\game.path`. Fixed 27 Dec 2026: `add_path` / `add_pc` give a missing PC game its new place
  (`missing_twin`, `move_pc_game`, `find_missing_pc`), and `launch` names the game folder to a Type X port when `game.path` is wrong
  (`game_folder`). Confirmed by the user on the new computer; which of the two they had met was not recorded.
- **Text could not be copied out of the text boxes** to other programs. eframe was built without its `clipboard` feature, so egui kept
  a clipboard of its own. Fixed 27 Dec 2026: the feature is on in `Cargo.toml`. Confirmed by the user in the running program.
- **Backup folders and export names were dated in UTC**, a day ahead in the evening (inherited). Fixed 21 Dec 2026: `today` in
  `core.rs` asks Windows for the local date. Not yet confirmed in the running program.
