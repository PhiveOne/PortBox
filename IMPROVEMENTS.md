# Improvements still to do

Suggestions for the egui PortBox (`C:\agent\portbox_r`), not commitments. Each says what is wrong or missing now, and roughly
what doing it takes. Remove an entry when it is done or dropped. Bugs go in `KNOWN_ISSUES.md`.

Already done: everything the WebView2 PortBox did, with no WebView2. "Carried over" marks an idea from its list that still
applies here. Added since (0.3.0, 21 Dec 2026): daily copies of the data, one window only, undo for *Use game settings*, closing a
running game, *Open log*, a forgiving search, the unplayed filter and *Pick one for me*, and editing the details
of PC games and ports, one or several at once.

## Library and window

- **Remember the window's size and place.** It opens at 1440x900 in the middle every time. Keep them in `data\ui-prefs.json`, and
  check that the place is still on a screen.
- **Larger tiles.** The size slider stops at 420, where it is set now. Raising the limit also means raising `PIC_MAX` in
  `gfx.rs` (640), or big tiles look soft on a high-DPI screen.
- **Full title under the mouse.** The old PortBox showed it on a tile; `App::tile` in `library.rs` can with `on_hover_text`.
- **Use Settings and a game's panel with a controller.** A controller moves through the library, tabs and Play, but not the
  rows of Settings or of a panel. It needs a focused row, left/right to change it, and scrolling to follow.
- **Show the keyboard's focus.** Tab moves between controls, but the ones drawn in `gfx.rs` (`W`) do not show which has it.

## Platforms and tabs

- **Rename a tab.** Only tabs made with *New platform...* have a name of their own. Add *Rename...* in Settings > PortBox >
  Platform Tabs, stored like `platform_names` but for any tab id. (Carried over.)
- **Move many games at once.** *Platform...* works on one game; the ST-V ports took seven moves. Add *Move all of this tab to...*,
  or put it beside *Edit...* when games are picked. (Carried over.)

## Settings

- **Controls and options for Toaplan, Konami (Ajax) and ST-V.** They have no entry in `tools/schema.js`, so they get Display,
  Audio, Hotkeys, Rewind and Menu but no player controls, rapid fire or board options, nor Toaplan's Rotate. Add one for
  each from its project's `input_map.c` and `app_config.c`, add it to `families` in `tools/make_schema.js`, and run
  that. (Carried over.)
- **Say when a platform's settings are on more than one tab.** With only some of its ports moved, the same settings show on
  both tabs. A line on those cards would say so. (Carried over.)
- **Settings per tab.** A moved port keeps its platform's settings. If different ones are ever wanted, a `[tab:pc/...]` scope
  between the platform and the game in `global_for` would do it without breaking old files. (Carried over.)
- **Keep cards folded when ports move.** Card ids are `card-<tab>-<category>`, so moving a platform's only ports unfolds its cards and
  sends Settings back to Global. Key them by platform and category. (Carried over.)
- **`image_fill` in Appearance.** It can only be set by editing `data\portbox.json`; a choice of colour or blur would spare
  editing it by hand. (`play_button_opacity` has its slider in Appearance since 2026-12-23.)

## Import / Export

- **Find ports again on another PC.** An export keeps full paths. After an import, offer a folder picker for each ports
  folder that is not found, and change the games' paths to match. (Carried over.)
- **Import in one step.** `read_import` removes the old files, then writes the new ones; if a write fails halfway, the rest must
  be fetched from `data\backups\` by hand. Write to a folder beside it first, then swap.
- **Say when the first start's copy is incomplete.** `adopt_data` passes over a file it cannot copy without a word.

## Speed

Nothing here has been measured on this PC; measure before changing any of it.

- **Group and sort only when something changes.** `App::groups` runs every frame that is drawn, and `App::tile` copies its whole
  `Game`. Keep the result until the library, search, view or sort changes.
- **Do not rebuild the Settings page's data every frame.** `App::sections` copies every platform's rows each time it is drawn.
- **Keep small copies of title screens.** Each picture is decoded and shrunk again at every start, and one PC title screen here is
  12 MB. Small copies in `data\cache\`, named by path and time, would make scrolling fill in sooner.

## Development

- **Regenerate the settings without Node.** `assets/schema.json` is written by `node tools/make_schema.js`, and the old project's
  notes say Node is not installed here. Until it is, a change to `tools/schema.js` cannot take effect. Either install Node, or make
  the JSON (or Rust) the one that is edited.
- **A test that the PC Engine's shared keys match.** `shared_keys` in `machines.rs` and `MACHINES.pce.shared` in `tools/schema.js`
  are kept the same by hand. They match today (31 keys); a `cargo test` can compare the first with `assets/schema.json`.
- **Tests for the window's logic.** The tests cover `core.rs`, `ini.rs`, `machines.rs`, `meta.rs`, `origin.rs` and the key table.
  `sections`, `groups`, `move_focus` and `captured` have none; the first two are nearly plain functions already.
- **Newer egui.** `eframe` is pinned to 0.38.1, and `main.rs` allows deprecated calls to get through. Clear those before moving on.
- **Decide what happens to the old PortBox.** The two keep separate data that is already drifting apart. Once this one is
  trusted, retire the other, which also ends `KNOWN_ISSUES.md` 2.
