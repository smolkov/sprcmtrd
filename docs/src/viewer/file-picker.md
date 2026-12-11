# File picker

Opens at start when no file is given, and with `o`.

- Lists the subdirectories of the current directory, then all recordings in it
  **and its subdirectories**, with paths relative to it. `Ctrl+r` switches to
  this directory only.
- `Ctrl+b` shows only valid recordings, hiding those whose configuration or data
  fails to load (like `list --valid`); press it again to show all.
- Type what you know, in any order: words from the path, station, device, start
  time, circuits or channels, e.g. `line4 2026-10`. All words must match;
  `line4`, `LINE_4` and `Line 4` are the same, and `ä ö ü ß` are `ae oe ue ss`.
- Quotes keep words together: `"line 4"`. `name:`, `station:`, `device:`,
  `date:`, `circuit:` or `channel:` before a word searches only there, e.g.
  `station:north`.
- The best matches come first: at the start of a word in the path, station or
  device, then elsewhere in these or the start time, then circuits and channels.
  Matched text is highlighted; the bottom line names a matching device, circuit
  or channel of the selected entry (`circuit: LINE 4`).
- When nothing matches, names one letter off are shown (`sustation` finds
  `SUBSTATION B`; words of 5 letters or more), and the bottom line says
  `no exact match · 3 similar`.
- Start with `/` for a regular expression on the path, e.g.
  `/^station_b/.*2026`.
- `↑`/`↓` select, `Ctrl+↑`/`Ctrl+↓` or `PgUp`/`PgDn` move 10 entries, `Home`/`End`
  go to the first and last entry.
- The bottom line shows the selected entry's position (`12 / 512 entries`;
  `12 / 340 · 512 entries` when the filter hides some); a long list has a
  scrollbar.
- `Enter` opens a recording or directory, `Backspace` on an empty filter goes to
  the parent directory, `Esc` closes.
- `Ctrl+e` opens the settings; closing them returns to the file picker.
- The search runs in the background and results appear as they are found.
