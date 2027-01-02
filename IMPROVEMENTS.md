# Improvements still to do

Suggestions for PortBox, not commitments. Each says what is wrong or missing now, and roughly what doing it takes. Remove an
entry when it is done or dropped. Bugs go in `KNOWN_ISSUES.md`.

Checked against the code, and against one library of about 700 ports and 44 PC games, on 1 Jan 2027; the numbers below are from there.

## Settings

- **Window scale defaults.** Four platforms' ports start at 2 where the schema says 3 (only Type X is told apart, in `game_cats`), so their
  window counts as chosen and the one in Settings does not reach them. Their platforms need an entry in `tools/schema.js`. Also, a port
  other than NES and SNES whose first start is from PortBox finds a `settings.ini` and starts at 2, not 3 (`first_settings`).
- **Controls for the platforms without any.** Toaplan, Konami, ST-V, Type X and every newer `<Name>Port.exe` get only Display, Audio,
  Hotkeys, Rewind and Menu (`_generic`). They share one runner with the same 18 controls (B1-B6, Start, Coin, directions, Test,
  Service, X1-X4), so one generic set of player and rapid fire cards would serve them all. Defaults may differ per platform.
- **Shader and Rotate for every platform.** The ports keep `shader`, its seven strengths (`shader_scanline`, `shader_mask`...), `softness`
  and `persistence`, but only the PC Engine has a Shader row; `rotate` is offered for CPS-1 and CPS-2 only. Put them in `COMMON`, except
  where a platform has none.
- **Show which games keep their own setting.** A port's own value wins over Settings, so a change there may reach few games without a
  word. Show "12 games keep their own" on a row, with the list, and *Use this for all of them*.
- **Copy a game's settings to others.** From its panel to the games picked with the pencil, or as its platform's settings. Also one
  *Use Settings for everything* in the panel; now each row is reset by itself.
- **Say when a platform's settings are on more than one tab.** With only some of its ports moved, the same settings show on
  both tabs. A line on those cards would say so.
- **Keep cards folded when ports move.** Card ids are `card-<tab>-<category>`, so moving a platform's only ports unfolds its cards and
  sends Settings back to Global, and old ids stay in `folded_sections`. Key them by platform and category.
- **Settings per category.** A moved port keeps its platform's settings. If different ones are ever wanted, a `[tab:pc/...]` scope
  between the platform and the game in `global_for` would do it without breaking old files.
- **`image_fill` in Appearance.** It can only be set by editing `data\portbox.json`; offer a colour or blur there.

## Library and window

- **Details for the console games.** `meta/meta.json` knows 917 arcade sets but only 45 NES, 37 SNES, 7 Genesis and 3 PC Engine
  games, so most console tiles have no year, maker or genre, and grouping by genre puts them under Other (about 380 here). Fill the
  tables in `tools/make_meta.py` from a list whose licence allows it.
- **An All Games category**, with a row of the last played on top. Now every category must be opened by itself, or searched.
- **More to sort and filter by:** play time (already kept), recently added (needs the date a game was first seen), no title screen
  (28 ports here), no details.
- **Collections.** A game is in one category; Favorites is the only other list. Named lists a game can be in several of, set with the
  pencil, would allow "Two players" or "To finish".
- **Drop a picture on a tile** to make it the title screen, or paste one in the panel. A dropped picture is refused now ("is not a folder
  or a program").
- **Remember the window's size and place.** It opens at 1440x900 in the middle every time. Keep them in `data\ui-prefs.json`, and
  check that the place is still on a screen.
- **A wider range of tile sizes.** The slider goes from 200 to 420. Smaller suits a big library; larger also means raising `PIC_MAX`
  in `gfx.rs` (640), or big tiles look soft on a high-DPI screen.
- **Text size.** Everything is drawn at fixed sizes, 12 to 14 mostly, and egui's own zoom is off. A scale in Appearance would help on
  a television or a 4K screen.
- **Full title under the mouse.** The old PortBox showed it on a tile; `App::tile` in `library.rs` can with `on_hover_text`.
- **Rename a category.** Add *Rename...* in Settings > PortBox > Categories, stored like `platform_names` but for any category's id;
  `library` in `core.rs` lets a platform's own name win now.

## Controller and keyboard

- **Use Settings and a game's panel with a controller.** A controller moves through the library, tabs and Play, but not the
  rows of Settings or of a panel. It needs a focused row, left/right to change it, and scrolling to follow.
- **A full screen mode** (F11), for a television: no window buttons, larger tiles and text, and the controller's buttons named along the bottom.
- **Show the keyboard's focus.** Tab moves between controls, but the buttons, switches and lists drawn in `gfx.rs` (`W`) do not show
  which has it; only text boxes do.

## Adding and starting games

- **Find new ports without Refresh.** Look through the ports folders when the window gets the focus back, as `global.ini` already is, or
  watch them. A port just made by a recompiler then appears by itself. Time a scan of a big library first.
- **Ports whose program has the game's name.** The recompiler apps can name it `Metal Slug.exe` instead of `NeoGeoPort.exe`; PortBox does
  not see such a port. Its platform would have to be read from what lies beside it (`board.pack`) or from the program itself.
- **Names for the newer platforms.** One that `KNOWN` in `machines.rs` lacks shows the bare name of its program. Keep the id that
  name gives now (small letters), or moves, settings and title screens lose their keys.
- **Start a game from outside.** `PortBox.exe --play <id>`, handed to the open window if there is one (`single.rs` only brings it to
  the front now), and *Make a shortcut...* in the panel. Games then start from the desktop or Steam with PortBox's settings.
- **PC games started by a launcher.** `watch` waits for the program PortBox started. Where that one only starts the game and ends,
  play time stops and PortBox comes to the front over the game. A Windows job object can wait for all it started.
- **PC games that ask for administrator rights, and shortcuts.** `Command` cannot start the first (error 740); `ShellExecuteEx` with
  `runas` can. Only an `.exe` can be added: a `.lnk`, a `.bat` or a `steam://` address is refused.
- **Mark games whose program is missing.** A PC game that is gone looks like any other until it is clicked (20 of 44 here). Dim the tile, and
  offer *Find it...* or a filter to remove them all.

## Saves and data

- **Back up saves.** Saves and save states lie in each port's own folder, and no export or daily copy holds them. Offer them as a
  choice in Export, and as a `.zip` for one game in its panel, with *Open saves folder*.
- **Keep a port's history when its folder is renamed.** Play times, favorites, details and category go by `<platform>/<folder name>`. Here
  301 of 763 play records, 83 of 132 edited details and 82 of 100 moves belong to no port found now. When a port
  comes in under another name, offer to take over an old record with a like title; never delete them unasked, since a folder may come back.
- **Find ports folders again on another PC.** An export keeps full paths. Dropping the folders on the window already finds PC games and Type X
  game folders, but the old ports folders stay listed as *Not found*. After an import, offer a folder picker for each.
- **Import in one step.** `read_import` removes the old files, then writes the new ones; if a write fails halfway, the rest must
  be fetched from `data\backups\` by hand. Write to a folder beside it first, then swap.

## Speed

Nothing here has been measured; measure before changing any of it.

- **Group and sort only when something changes.** `App::groups` runs every frame that is drawn, and `App::tile` copies its whole
  `Game`. Keep the result until the library, search, view or sort changes.
- **Do not ask the disk about every picture in every frame.** `Pics::get` reads the file's date and size each time a tile is drawn
  (`stamp_of`), on the window's own thread; a disk that sleeps would hold it up. Once a second, or on Refresh, is enough.
- **Keep small copies of title screens.** Each picture is decoded and shrunk again at every start (about 690 files, 128 MB, in the common
  folder here; the largest is 12 MB). Small copies in `data\cache\`, named by path and time, would make scrolling fill in sooner.
- **Do not rebuild the Settings page's data every frame.** `App::sections` copies every platform's rows each time it is drawn.

## Development

- **Say how to write the settings without Node.** `tools/make_schema.js` also runs with the Node inside Visual Studio Code: set
  `ELECTRON_RUN_AS_NODE=1` and start `Code.exe tools\make_schema.js` (tried: the same file, byte for byte). Put it in README, or in a small script.
- **A test that the PC Engine's shared keys match.** `shared_keys` in `machines.rs` and `MACHINES.pce.shared` in `tools/schema.js`
  are kept the same by hand. They match today (30 keys); a `cargo test` can compare the first with `assets/schema.json`.
- **Tests for the window's logic.** `sections`, `groups`, `move_focus` and `captured` have none; the first two are nearly plain
  functions already.
- **Clear the deprecated egui calls.** `main.rs` allows them (`#![allow(deprecated)]`). `eframe` 0.38.1 is the newest today; the next one may drop them.
- **Take out what served the WebView2 PortBox.** Its folder is no longer beside this one here, so `adopt_data`, its first-start message and
  the README's *First start* have nothing left to copy from. Exports it made should still import.
