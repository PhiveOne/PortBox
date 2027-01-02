# PortBox

![PortBox — the Capcom CPS-1 tab, one tile per game's title screen](docs/screenshot-cps1.png)

One library for the ports of every recompiler project: Neo Geo, Nintendo NES, Capcom CPS-1/2/3 (and any other
`<Platform>Port.exe`). Click a game's title screen to play it. Pure Rust, its window drawn with egui: one `PortBox.exe`, no
WebView2, nothing to install beside it. Personal use, like the ports it starts.

```powershell
.\build-release.ps1            # cargo build --release, copies PortBox.exe here and starts it
.\rebuild.bat                  # quits PortBox, builds everything again and starts it
cargo test                     # settings.ini editing, the global layer, export and import, platform detection, metadata, keys
cargo test real_ports -- --ignored --nocapture      # how many real ports beside PortBox meta.json knows
cargo test real_settings -- --ignored --nocapture   # where the real ports' settings.ini files differ from assets/schema.json
cargo test real_times -- --ignored --nocapture      # how long the real library takes to read
node tools/make_schema.js      # rebuild assets/schema.json after changing a machine's settings in tools/schema.js
python tools/make_meta.py      # rebuild meta/meta.json from ..\ARCADE 0.289.dat
```

Building needs Rust 1.95 or newer, and Visual Studio's C++ tools with CMake (SDL2 is compiled in for the controllers). With CMake 4, a plain
`cargo build` or `cargo test` also needs `$env:CMAKE_POLICY_VERSION_MINIMUM = '3.5'` set first; the build scripts set it.

Without Node, the one inside Visual Studio Code writes the same file: set `$env:ELECTRON_RUN_AS_NODE = '1'` and start
`Code.exe tools\make_schema.js` with the script's full path (then clear the variable, or Code itself will not open).

**From outside:** `PortBox.exe --play "<platform>/<game folder>"` starts a game with PortBox's settings, in the open PortBox if there is one.
*Make a shortcut…* in a game's panel writes such a shortcut, with the title screen as its icon.

## Platforms and ports

- **Categories** (the tabs along the top): All Games, one per kind of port found, your collections, then SETTINGS. Drag a tab along the top to move it; its order (and which
  are shown) is also set in Settings › PortBox › Categories, and is kept as `tab_order` in `data\portbox.json`. The pencil there renames one; *All Games* can be hidden like any other.
- **Platform detection:** a port's program names its platform — NeoGeoPort.exe → Neo Geo, NesPort.exe → Nintendo NES, SnesPort.exe → Super Nintendo,
  CPS1Port.exe / CPS2Port.exe / Cps3Port.exe → Capcom CPS (boards CPS-1, CPS-2, CPS-3), ToaplanPort.exe → Toaplan, AjaxPort.exe → Konami,
  StvPort.exe → Sega ST-V, TypeXPort.exe → Taito Type X. Another `<Name>Port.exe` gets a tab
  called `<Name>`. A port whose program is named after its game (`Metal Slug.exe`) is known by what lies beside it.
- **New ports appear by themselves:** PortBox looks through its folders again when you come back to its window. One that replaces a port under
  another folder name can take over the old one's play times, favorite, details, category and title screen: PortBox offers it in the game's panel, and
  for all the sure ones at once in Settings › PortBox › Ports & Games. Nothing is taken over, or forgotten, unasked.
- **PC Engine** (pcenginerecomp) ports are `b\Release\PcePort.exe` like the others (it reads its arguments from
  `port.args` beside it; no Python). PortBox names one from the ROM file in its `pce-dragdrop-port.json`, and its title
  screen falls back to `work\capture-last-frame.png`. A port made before that layout has only the marker: PortBox starts
  it as its old `Play.bat` did (`pythonw <script> launch <port>`, the script found from `Play.bat`), which repackages it
  into `b\Release` first. Its host keeps other settings, so it has its own controls (5
  players) and display settings, and takes from *Global* only screen mode, window scale, filter, pacing,
  overlay, sound, menu opacity/mouse hiding and Hotkeys & States (its `[controller.states]` is the other runners', with
  Pause and Performance overlay added).
- **Ports folders** (Settings › Ports & Games, or the + button, or drop folders on the window): a recompiler project,
  its `.local\ports`, a folder of ports, or a folder of platform folders of ports. Each game goes to its category on its
  own. On first start PortBox lists the `.local\ports` of every project beside it.
  The lists on that card fold with a click on their heading, and stay as you leave them; one of more than 12 starts folded. What is not found or
  missing is counted beside the heading, and comes first in the list.
- **A single game** can be added the same way. Both layouts work: the recompiler's (`<Title>\b\Release\*Port.exe`,
  `<Title>\Release\*Port.exe`) and the one `Clean-Ports.ps1` leaves (`<Title>\*Port.exe` with board.pack and the DLLs).
- **PortBox and its games copied to another computer, or games moved:** drop them on the window again. A PC game that is no
  longer where PortBox had it is taken from the dropped `.exe` or folder, with its tile, details, favorite and play times; one folder that holds
  many games finds all of them at once. A Type X port keeps the full path of its game folder in `game.path`: when that is wrong, PortBox looks for a folder
  of that name in the port's folder and those above it, and in a `games` folder there, and gives it to the port.
- **PC Ports:** any program, shortcut (`.lnk`), batch file or game address (`steam://…`), added by picking it (the **+** button › *PC game…*, the *+ Add a PC game* tile on
  that tab, Settings › Ports & Games) or dropping it on the window. A port's own `*Port.exe` dropped there adds
  its port instead. PortBox knows only what you give it: title (default: the program's folder, skipping bin/x64/Win64...),
  year, original platform, genre and launch options, all edited in the game's panel and kept in
  `data\portbox.json` (the original platform as `developer`). It starts in its own folder, with the options passed as
  typed; Settings never touch it, nor its files. One that needs administrator rights asks for them. Where the program is a launcher that
  starts the game and ends, PortBox waits for the game. A game whose program is gone is dimmed and marked *Missing*; *Find it…* in its
  panel gives its new place, and the filter beside the search shows them all.
  The original platform is guessed when a PC game is added, and by *Detect original platform* in its panel
  (`src/origin.rs`), from what lies beside the program, up to three folders down: a ROM (.z64, .sfc, .xex...), a disc
  image's header (GameCube, Wii, Xbox, PlayStation), a console's unpacked folders (`exefs` Switch, `sys\boot.bin`
  GameCube/Wii, `code`+`content` Wii U, `sce_sys` PS4), a MAME `.chd` (Arcade) or Triforce saves. Switch and Switch 2
  look alike, so both come out as Nintendo Switch; with nothing to go on the field stays for you. The tile shows the
  original platform beside the year.
- **Removing a game:** its ⚙ panel › *Remove from PortBox* takes it out of the library and deletes nothing. A port of a
  ports folder is then listed in Settings › Ports & Games › *Removed from PortBox*, with *Restore*; a PC game or a
  game added on its own is simply forgotten (add it again to bring it back). Adding a ports folder again also brings
  back the removed games in it. Several at once: pick them with the pencil, then *Remove from PortBox* in the bar below.
- **Deleting a port's files:** its ⚙ panel › *Delete files…* puts the port's whole folder, with the saves and settings in
  it, in Windows' Recycle Bin, after asking. Restore the folder there and *Refresh* (a port added on its own: add it again) to
  have it back, with its play time and favorite. Where the Recycle Bin cannot take it, Windows asks before deleting it for
  good. Not for PC games, whose folder PortBox does not know, nor for a running port, or a folder that holds another game, a
  ports folder or a project (`.git`). A Type X port's separate game folder stays. Several at once: pick them with the pencil,
  then *Delete files…* in the bar below; PC games and running ports among them stay.
- **Moving a game to another category:** its ⚙ panel › *Category…* shows it under another one, PC Ports, or a
  new one you name (*New category…*); *Back to <category>* undoes it. Several at once: pick them with the pencil, *Edit…*, and choose the
  *Category* from its list, or type a new one (*Original Platform* is only what their tiles say). The game keeps its platform's settings, global
  overrides and title screen, and its platform's Global Settings move with it: Settings has one tab per category,
  named as it is, holding the settings of every platform shown there (a port moved to PC Ports has its settings on the
  PC Ports tab; several platforms in one category each have their own cards). Kept as `platform_moves` (game id → tab) and `platform_names` in
  `data\portbox.json`.
- **Title screens** can all be kept in one common folder, or beside the games: see [Title screens](#title-screens).
- **Metadata** (`meta/meta.json`): set, year and maker of every Neo Geo and CPS-1/2/3 set from MAME's dat, genre and series
  from the tables in `tools/make_meta.py`; NES games listed there. Matched by folder name.

## Library

Group by Genre, Year, Decade, Developer, **Original Platform**, A–Z or Favorites (on Capcom CPS: CPS-1 / CPS-2 /
CPS-3), or by Category in All Games and collections; sort by title, year, recently or most played, play time or recently added (and Original Platform on Capcom CPS). Each category keeps its own choice. The group at
the top of the scroll is named in the header line. Keyboard: arrows, Enter plays, `I` details, `F` favorite, Ctrl+Tab next
tab, F11 full screen. Controller: d-pad, A plays, Y details, X favorite, LB/RB tabs, LT/RT the parts of Settings and of a game's panel. In Settings, a
panel, a list or a dialog the d-pad or the arrow keys move from control to control, the one they are on has a frame, A or Enter presses it, and left
and right move a slider. (The letters are an Xbox pad's; the buttons go by their place.)

- **All Games** shows every category's games, the last played on top. **Collections** are lists of your own, such as "To finish", each with its tab; a
  game can be in several: *Collections…* in its panel, or *Collection…* with the pencil. Removing one (Settings › PortBox › Categories) removes no game.
- **Full screen** (F11, or its button) has larger text, no window buttons, and the controller's buttons along the bottom. Otherwise the window opens where
  it was. The text size is in Settings › PortBox › Appearance, the tiles' beside the search.

- **Search** looks at title, year, genre and maker, in any order, and forgives spaces and punctuation: `thunderforce`
  finds Thunder Force, `final 1989` finds Final Fight.
- **The filter** (beside the search) shows only games never played, without a title screen, without details, or with their program missing. **Pick one for me** (the dice) opens the panel of
  a random game among those shown, never-played ones first.
- **Editing details:** a port's panel has *Edit details...* for its title, year, category, original platform, developer and genre; a PC
  game's panel has the same fields. For several games at once, the pencil beside the search (or Ctrl+click), pick tiles (*Select all* or Ctrl+A for
  all shown), then *Edit...*; only the fields you change are changed, and *Undo* puts them back. A port's changes are kept as
  `port_details` in `data\portbox.json`: an emptied field, or *Use PortBox's own*, brings back what PortBox knows by itself. The
  *Original Platform* is only a name; *Category* moves the game to another tab, and neither changes its settings or its files.
- **Close game...** in a running game's panel asks it to quit, and ends it after five seconds if it has not. **Open log** shows
  a port's last console output.
- PortBox opens one window: starting it again brings the open one to the front.

## Title screens

**All title screens can be read from one common folder**, `data\titlescreens\` beside `PortBox.exe`. Put the pictures there, then
press Refresh (↻):

```
data\titlescreens\<platform>\<game folder>.png

data\titlescreens\cps\1941 - Counter Attack (World 900227).png
```

- **`<platform>`** is PortBox's short name, not the category's: `neogeo`, `nes`, `snes`, `cps` (CPS-1, CPS-2 and CPS-3), `genesis`,
  `pce`, `toaplan`, `ajax`, `stv` or `typex`. For another `<Name>Port.exe` it is the name in small letters, without spaces or
  signs. Moving a game to another category, or changing its Original Platform, does not change it.
- **`<game folder>`** is the name of the game's own folder, not the title on its tile.
- Pictures may be `.png`, `.jpg`, `.jpeg` or `.webp`.
- *Title screen…* in a game's panel, a picture dropped on a tile or the panel, or one pasted there (Ctrl+V) copies the picture here, in place of the one it had. For a port with a
  picture in its own `.titlescreen\` folder it goes there, as `portbox-title`, and the others there are kept.
- **PC games** go by a code here (`data\titlescreens\pc\`), so set theirs with *Title screen…*, or use their own `.titlescreen\` folder.

An export takes them all along, wherever they are kept: see [Import / Export](#import--export).

PortBox takes the first picture it finds:

1. Any picture in the game's own `.titlescreen\` folder, the newest if there are several.
2. The common folder above.
3. `.titlescreen\<game folder>.png` beside the game's folder: one folder for all the games of a ports folder.
4. `titlescreen.png` or `title.png` in the game's folder.
5. The common folder again, by the game folder's name with dashes: `Air-Diver-Japan.png` for `Air Diver (Japan)`, whole or cut at 40
   characters, as the Genesis and PC Engine drag-and-drop scripts name their port folders. Two long names that are the same up
   to there share such a picture; give each its own under its exact name.

A PC game has only two: the one chosen with *Title screen…*, then the newest in a `.titlescreen\` folder in its program's folder or
one of the two above it.

## Settings

A setting set here is used by every game that **has not its own**: one changed in a game's ESC menu, or in its panel in the library,
wins there, and so does one that is not the port's default. The panel says which is which and can put a setting back to the one here.
A setting here that some games have their own of says so, "12 games
keep their own": that opens the list, and can have them all use this one. In a game's panel, *Copy to other games…* gives its settings to games you pick
or to all of its platform, and *Use Settings for everything…* gives its own up. Each can be undone at once.
One left on *Game setting* lets each game use its own. *Global*
(display, audio, hotkeys, rewind, menu) reaches every port; each platform's own (its players' keys and buttons, rapid fire,
its options — Neo Geo region and system (AES/MVS), NES overscan, CPS-2/CPS-3 board) reaches only that platform's ports, or one board's.

`data\global.ini` holds them, and may be edited by hand, also while PortBox is open: it reads the file again when you come back
to its window or refresh (↻), and a change in Settings writes that change alone. It has plain sections for every platform,
`[neogeo/input.p1]`, `[cps/rapid_fire]`, `[cps2/board]` for one platform or board. Neo Geo, NES and SNES buttons are spelled as their ports do
(`pad.B1` is A, `pad.Coin` is Select); the old names (`pad.A`) are renamed when the file is read. At launch the values for that game are written into its `settings.ini`, what they replaced is noted
in `settings.launcher-restore.json`, and when the game quits its own values are put back — unless the player changed that
setting in the game's ESC menu meanwhile: that stays the game's own, at its next launches too (noted in
`settings.launcher-own.json`). A crash's restore file is settled at the next start. The ports need no rebuild.

## Import / Export

Settings › PortBox › Import / Export saves all of PortBox's data as one `.zip`: `portbox.json`, `library.json`,
`global.ini`, every title screen (below), and the library's view choices (grouping, sorting, tile size:
`ui-prefs.json`). The WebView2 PortBox writes and reads the same `.zip`. Import replaces all of it with an export's, after copying what was there to
`data\backups\<date>-<time>\`. Only PortBox's own files are taken from a `.zip`, and one that
cannot be read whole changes nothing. Folders are kept as paths. On another PC they are looked for around PortBox as they lay around it before; one
not found there has a magnifying glass in Settings › PortBox › Ports & Games to show where it is, which also finds what lay beside it.

**Saves** are not in an export. *Back up…* and *Put back…* on the same card do it for every port in one `.zip`, and *Saves…* in a game's panel for one. What is put
back replaces saves of the same name; those are first kept in `data\backups\`. PC games keep their saves at places of their own.

**Title screens travel with the export, wherever they are kept.** It holds the whole common folder (`data\titlescreens\`) and a copy
of every other picture the library shows: from a game's own `.titlescreen\` folder, the one beside the games, or the game's folder.
An import puts them all in the common folder, under the names given in [Title screens](#title-screens), so the library looks the same
even where the ports have no pictures of their own.

- Where a game has pictures in both its own `.titlescreen\` folder and the common folder, the export holds the one that shows.
- After an import a port's own `.titlescreen\` picture, where it has one, still comes before the imported one.
- An import replaces the common folder; the pictures that were in it are in the backup.
- A PC game's picture is found again only if its program is at the same path, like the game itself.

**Daily copies:** the first time PortBox reads its library each day it copies the same data, without title screens, to
`data\backups\daily\<date>\`; the last ten are kept. *Go back...* beside a day on that card returns to it.

## Files

- `data\` lies beside `PortBox.exe` (beside `target\` when it runs from there).
- `data\portbox.json` — ports folders, games added on their own, tab order, PC games, `play_button_opacity`
  (0–100, default 60: how strongly the play button shows on a tile; set in Settings › PortBox › Appearance, in steps of 5)
  and `image_fill` (what shows beside a picture narrower than its tile, such as a vertical game's: a colour like
  `"#000000"` (the default) or `"#1a1a1a"`, or `"blur"` for a blurred copy of the picture), both in Appearance; and `theme` (PortBox, Obsidian, Cobalt, Emerald, Amber, Crimson, Gold or Silver), chosen in Settings › PortBox › Appearance; `data\global.ini`; `data\library.json` —
  favorites, play count, last played, play time; `data\ui-prefs.json` — each tab's grouping and sorting, tile size, the window's place;
  `data\cache\` — small copies of the title screens, made again when they are missing;
  `data\titlescreens\` — the common folder for [title screens](#title-screens).
- `<port>\launcher-last-run.log` — the port's console output from its last launch.

## License

PortBox is free software under the GNU General Public License, version 3 or (at your option) any later version: see
[LICENSE](LICENSE). Its toolbar icons (Google's Material Icons, Apache 2.0) and the libraries built into `PortBox.exe` keep
their own licenses: see [THIRD-PARTY-LICENSES.md](THIRD-PARTY-LICENSES.md). Games, ports and title screens are not part of
PortBox and are not covered by its license; the game pictures in the screenshot belong to their owners.
