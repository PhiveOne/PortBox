# Improvements still to do

Suggestions for PortBox, not commitments. Each says what is wrong or missing now, and roughly what doing it takes. Remove an
entry when it is done or dropped. Bugs go in `KNOWN_ISSUES.md`.

Gone through on 1 Jan 2027; what is left is what needs something from outside, or has not been asked for.

- **Details for the console games.** `meta/meta.json` knows 917 arcade sets but only 45 NES, 37 SNES, 7 Genesis and 3 PC Engine
  games, so most console tiles have no year, maker or genre, and grouping by genre puts them under Other. Fill the tables in
  `tools/make_meta.py` from a list whose licence allows it. Until then the *No details* filter and the pencil do it by hand.
- **Settings per category.** A moved port keeps its platform's settings. If different ones are ever wanted, a `[tab:pc/...]` scope
  between the platform and the game in `global_for` would do it without breaking old files. *Copy to other games…* covers most of it.
- **Long lists in Ports & Games.** Every game added on its own has a row, which can be hundreds. Fold each list, or give it a search.
