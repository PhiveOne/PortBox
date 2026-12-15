# PortBox

![PortBox — the CPS-1 tab, one tile per game's title screen](docs/screenshot.png)

One library for the ports of every recompiler project: Neo Geo, Nintendo NES, Capcom CPS-1/2/3 (and any other
`<Machine>Port.exe`). Click a game's title screen to play it. Tauri 2 (Rust + HTML/CSS/JS in WebView2). Personal use, like
the ports it starts.

```powershell
cargo build --release          # -> target\release\PortBox.exe
cargo test                     # settings.ini editing, the global layer, machine detection, metadata
cargo test -- --ignored --nocapture   # how many real ports beside PortBox meta.json knows
python tools/make_meta.py      # rebuild meta/meta.json from ..\ARCADE 0.289.dat
```

The UI alone can be previewed by serving `C:\agent` over http and opening `/PortBox/ui/index.html` (a dozen games of three
machines, no launching).

## Machines and ports

- **Tabs:** one per machine found, then GLOBAL SETTINGS. Drag a tab along the top to move it; its order (and which
  are shown) is also set in Global Settings › PortBox › Machine Tabs, and is kept as `tab_order` in `data\portbox.json`.
- **Machine detection:** a port's program names its machine — NeoGeoPort.exe → Neo Geo, NesPort.exe → Nintendo NES, SnesPort.exe → Super Nintendo,
  CPS1Port.exe / CPS2Port.exe / Cps3Port.exe → Capcom CPS (boards CPS-1, CPS-2, CPS-3). Another `<Name>Port.exe` gets a tab
  called `<Name>`.
- **PC Engine** (pcenginerecomp) ports have no `*Port.exe`: they run a shared `pce-consumer.exe` through
  `dragdrop\pce_dragdrop.py`, which also rebuilds a port that was moved. PortBox knows one by the
  `pce-dragdrop-port.json` that script leaves in it, names it from its ROM file, and starts it as its `Play.bat` does
  (`pythonw <script> launch <port>`, the script found from `Play.bat`). The game's messages go to `console.log` there. Its
  title screen falls back to `work\capture-last-frame.png`. Its host keeps other settings, so it has its own controls (5
  players), display and hotkey settings, and takes from *All Machines* only screen mode, window scale, filter, pacing,
  overlay, sound and menu opacity/mouse hiding.
- **Ports folders** (Global Settings › Ports & Games, or the + button, or drop folders on the window): a recompiler project,
  its `.local\ports`, a folder of ports, or a folder of machine folders of ports. Each game goes to its machine's tab on its
  own. On first start PortBox lists the `.local\ports` of every project beside it.
- **A single game** can be added the same way. Both layouts work: the recompiler's (`<Title>\b\Release\*Port.exe`,
  `<Title>\Release\*Port.exe`) and the one `Clean-Ports.ps1` leaves (`<Title>\*Port.exe` with board.pack and the DLLs).
- **PC Ports:** any program, added by picking its `.exe` (the **+** button › *PC game…*, the *+ Add a PC game* tile on
  that tab, Global Settings › Ports & Games) or dropping it on the window. A port's own `*Port.exe` dropped there adds
  its port instead. PortBox knows only what you give it: title (default: the program's folder, skipping bin/x64/Win64...),
  year, platform, genre, series and launch options, all edited in the game's panel and kept in
  `data\portbox.json` (the platform as `developer`). It starts in its own folder, with the options passed as
  typed; Global Settings never touch it, nor its files.
  The platform is guessed when a PC game is added, and by *Detect Platform* in its panel
  (`src/origin.rs`), from what lies beside the program, up to three folders down: a ROM (.z64, .sfc, .xex...), a disc
  image's header (GameCube, Wii, Xbox, PlayStation), a console's unpacked folders (`exefs` Switch, `sys\boot.bin`
  GameCube/Wii, `code`+`content` Wii U, `sce_sys` PS4), a MAME `.chd` (Arcade) or Triforce saves. Switch and Switch 2
  look alike, so both come out as Nintendo Switch; with nothing to go on the field stays for you.
- **Removing a game:** its ⚙ panel › *Remove from PortBox* takes it out of the library and deletes nothing. A port of a
  ports folder is then listed in Global Settings › Ports & Games › *Removed from PortBox*, with *Restore*; a PC game or a
  game added on its own is simply forgotten (add it again to bring it back). Adding a ports folder again also brings
  back the removed games in it.
- **Title screens:** `data\titlescreens\<machine>\<Title>.png` (set from a game's panel: *Title screen…*), else
  any picture in the game's own `.titlescreen\` folder (the newest if there are several; for a PC game, in its
  program's folder or the two above it), else `.titlescreen\<Title>.png` beside the game's folder, else `titlescreen.png`
  in it.
- **Metadata** (`meta/meta.json`): set, year and maker of every Neo Geo and CPS-1/2/3 set from MAME's dat, genre and series
  from the tables in `tools/make_meta.py`; NES games listed there. Matched by folder name.

## Library

Group by Genre, Year, Decade, Series, Developer, A–Z, Favorites, and on Capcom CPS also **Machine** (CPS-1 / CPS-2 /
CPS-3); sort by title, year, recently or most played (and Machine on Capcom CPS). Each tab keeps its own choice. The group at
the top of the scroll is named in the header line. Keyboard: arrows, Enter plays, `I` details, `F` favorite, Ctrl+Tab next
tab. Controller: d-pad, A plays, Y details, X favorite, LB/RB tabs.

## Global Settings

A setting set here **wins over every game's own**; one left on *Game setting* lets each game use its own. *All Machines*
(display, audio, hotkeys, rewind, menu) reaches every port; each machine's own (its players' keys and buttons, rapid fire,
its options — Neo Geo region, NES overscan, CPS-2/CPS-3 board) reaches only that machine's ports, or one board's.

`data\global.ini` holds them: plain sections for every machine, `[neogeo/input.p1]`, `[cps/rapid_fire]`, `[cps2/board]` for
one machine or board. At launch the values for that game are written into its `settings.ini`, what they replaced is noted
in `settings.launcher-restore.json`, and when the game quits its own values are put back — unless the player changed that
setting in the game's ESC menu meanwhile. A crash's restore file is settled at the next start. The ports need no rebuild.

## Import / Export

Global Settings › PortBox › Import / Export saves all of PortBox's data as one `.zip`: `portbox.json`, `library.json`,
`global.ini`, the title screens chosen in PortBox, and the library's view choices (grouping, sorting, tile size), which
live in the window's own storage. Import replaces all of it with an export's, after copying what was there to
`data\backups\<date>-<time>\`. Only PortBox's own files are taken from a `.zip`. Folders are kept as paths, so on another
PC an export finds the ports only where they lie at the same places.

## Files

- `data\portbox.json` — ports folders, games added on their own, tab order, PC games, and `play_button_opacity`
  (0–100, default 60: how strongly the green play button shows on a tile) and `image_fill` (what shows beside a picture
  narrower than its tile, such as a vertical game's: a colour like `"#000000"` (the default) or `"#1a1a1a"`, or `"blur"` for a
  blurred copy of the picture). These two are set only here and read at the next start or refresh (↻);
  and `theme` (PortBox, Obsidian, Cobalt, Emerald, Amber or Crimson), chosen in Global Settings › PortBox › Appearance; `data\global.ini`; `data\library.json` —
  favorites, play count, last played, play time; `data\titlescreens\` — pictures chosen in PortBox.
- `<port>\launcher-last-run.log` — the port's console output from its last launch.
