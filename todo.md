# Todo

* [x] Improve command 'list' with option to show only not broken comtrade files can be parsed successfully. 
* [x] Improve file picker to switch between show only working comtrade files and show all files. Use keyboard `ctrl`+ `b` shortcuts for toggling. 
* [x] Improve cargo.toml for release packaging and distribution.
* [ ] Make the README short and accessible. It has 599 lines: hard to scan for new users, slow to navigate with a screen reader, and wide blocks scroll sideways on GitHub and phones.
  * Keep only what a new user needs: what sprcmtrd is, install, a quick start for the viewer and the most used commands, and links to the rest.
  * Move the command reference (~360 lines: example, full output and options for each of the 11 commands) to `docs/commands.md`; the README lists each command in one line and points to `sprcmtrd <command> --help`.
  * Move development, releasing and GitLab (~60 lines) to `CONTRIBUTING.md` / `docs/releasing.md`.
  * No code block wider than 80 columns: 10 example outputs are 84–160 columns wide. Shorten them (fewer `--channels`, short paths) or show an excerpt.
  * Introduce each example output with one sentence saying what it shows, so the text makes sense without reading the ASCII table; keep headings short and meaningful, so screen readers can jump between them.
  * Wrap prose at about 80 columns (10 lines are longer than 100, e.g. the command list in the introduction).
  * Check the result on GitHub at phone width and in a text browser such as `lynx`.

## Command ideas

* [x] `check <FILE|DIR>`: full validation of recordings for scripts and CI. Reads `.cfg` and `.dat` and reports problems: sample count vs `.cfg` end sample, record size, non-monotonic timestamps, missing values (`99999` / `0xFFFF`), clipped values at min/max, unknown units. Exit code 0 when all valid, 4 otherwise; `--json` for machine output.
* [x] `events <FILE>`: timeline of binary channel changes (trip, breaker open/close) with time relative to trigger and absolute time, e.g. `+12.5 ms  TRIP_A  0 → 1`. Options `--channels`, `--from`/`--to`, `--json`.
* [x] `stats <FILE>`: per analog channel min, max, mean, RMS, peak value and its time, in primary or secondary values (`--secondary`); per binary channel number of changes. Options `--channels`, `--from`/`--to`, `--json`.
* [x] `export <FILE>`: write samples as CSV (or JSON) for Excel, Python or gnuplot. Options `--channels`, `--from`/`--to`, `--secondary`, `--every N` (decimation), `--output FILE` (default stdout).
* [ ] `diff <A> <B>`: compare two recordings: header fields, sample rates, channel lists (added, removed, changed scaling or units). Useful when relay settings or a recorder changed.
* [ ] `watch <DIR>`: watch a directory (fault recorder output folder) and print a `list` row for each new recording as it appears; `--exec CMD` runs a command for it (e.g. `sprcmtrd view`).
* [x] `list` filters: `--station REGEX`, `--since DATE`, `--until DATE`, `--min-duration`, so large archives can be searched by recording content, not only by file name.
* [x] `phasors <FILE> --at <ms>`: fundamental phasors (magnitude and angle) of the analog channels at a time, plus symmetrical components (positive, negative, zero sequence) for three-phase groups.

## Signal analysis ideas

These build on `analysis::phasor` (DFT over whole cycles ending at a sample), `analysis::sequence` and `analysis::stats`.

* [x] `trend <FILE>`: cycle-by-cycle values over time instead of at one moment: RMS, fundamental magnitude and angle, symmetrical components and frequency per channel or group, as a table or CSV (`--step` in cycles or ms, `--channels`, `--from`/`--to`). Shows how the fault develops and clears; the base for several commands below.
* [x] `trend`: sequence columns `I+ I- I0 I-/+` (CSV `I_pos_A`, …) instead of `I1 I2 I0 I2/1`, which clashed with phase ids like iL1, iL2 (#1). See `tasks/trend-sequence-names.md`.
* [x] `trend`: the frequency from the positive sequence of the voltages (else currents), with tracking, instead of the first shown channel; `--frequency-from`. See `tasks/trend-frequency.md`.
* [x] `frequency --method phasor --cycles 10` at 55 Hz shows 49.99 Hz: over 200 ms a 5 Hz offset turns the phasor more than half a turn, the turn wraps. Estimate first from a one-cycle window, then track.
* [x] `frequency`: measure from the positive sequence of the voltage group by default too (`analysis::frequency::at`), with `--channel` for one channel.
* [x] `harmonics <FILE> --at <ms>`: harmonic spectrum (2nd … 50th, magnitude in % of the fundamental and angle) and THD per channel, over `--cycles` cycles. Typical uses: transformer inrush (high 2nd harmonic), CT saturation, power quality.
* [x] `impedance <FILE> --at <ms>`: apparent impedance of the six fault loops (A-N, B-N, C-N with residual compensation `--k0`, A-B, B-C, C-A) from the voltage and current phasors, in Ω primary or secondary, as R + jX and |Z| ∠ φ. With `--trend`, the trajectory over time for comparing with distance relay zones.
* [x] `power <FILE>`: active, reactive and apparent power and power factor per three-phase group (from phasors; per phase and total), at `--at` or cycle by cycle. Shows load before the fault and power flow direction.
* [x] `frequency <FILE>`: system frequency over time from the zero crossings or the phasor angle change of a voltage channel, and the rate of change (ROCOF). For recordings of frequency events, not only short faults.
* [x] `fault <FILE>`: fault analysis summary: inception (first sample where current departs from the pre-fault cycle), faulted phases (from currents and sequence components: A-N, B-C, A-B-N, …), fault duration until the current is interrupted, peak current, and the operate times next to the binary events (start → trip → breaker open → current zero).
* [x] `locate <FILE> --z1 Z1 --z0 Z0 --length KM`: single-ended fault location (reactance method and Takagi) from the pre-fault and fault phasors, as distance in km and % of the line. Needs the line data from the user.
* [x] `dc-offset <FILE>`: DC component of the fault current and its decay time constant (fitted over the first cycles after inception), relevant for CT dimensioning and breaker duty.
* [x] `compare <A> <B>`: two recordings of the same event (e.g. both line ends), aligned by absolute time, trigger or fault inception; differences of magnitudes and angles per channel. Differential current for two-ended recordings. See `tasks/compare-command.md`.
* [x] `compare --trend`: the differences and the differential current cycle by cycle over `--from` / `--to`, as `impedance --trend`. See `tasks/compare-trend-plot.md`.
* [x] `compare --plot`: A above B per channel pair, same scale and time axis. See `tasks/compare-trend-plot.md`.
* [x] `compare --plot --difference`: a third plot of B − A per pair (B interpolated onto A's samples). See `tasks/compare-difference-plot.md`.
* [x] `harmonics` command: fit the window to the measured frequency at `--at` (as the TUI harmonics view does): off nominal a fixed 50 Hz window shows false harmonics (`55Hz.cfg --at 1500`: a 39 % "2nd").
* [x] TUI: show phasors and harmonics of the cursor position in an overlay (phasor diagram drawn with braille characters), sharing the library code with the commands.

The `frequency` items, the `harmonics` window and the TUI overlay were built in `rfcs/0001-finish-signal-analysis.md`.

## Commands that write files (non-goal for v1, needs spec decision)

* [x] `cut <FILE> --from <ms> --to <ms> --output <NAME>`: extract a time window (and optionally `--channels`) into a new, smaller recording.
* [x] `convert <FILE>`: convert between data formats (ASCII ↔ BINARY/BINARY32/FLOAT32), revisions (1991/1999 → 2013), and `.cfg`+`.dat` ↔ `.cff`.
* [ ] `rename <DIR>`: rename recordings to a pattern such as `{station}_{start:%Y%m%d_%H%M%S}`, with `--dry-run`.

## TUI ideas

* [x] Grouping of the analog traces (`g`, issue #5): the phases of a circuit and its neutral in one plot. See `tasks/5-tui-analog-groups.md`.
* [ ] Grouping: groups from the configuration file (any channels in one plot), when the automatic three-phase groups are not enough.
* [x] Impedance view (`z`, issue #6): trajectories of the six loops in two R-X diagrams over the visible time window, values at the cursor. See `tasks/6-tui-impedance-view.md`.
* [ ] Impedance view: k0 for the ground loops from the configuration file (`[impedance] k0 = "0.8@-5"`), and relay zones (polygons, circles) drawn into the diagrams.
* [x] Harmonics view (`f`): orders 1 … 9 over time, switched with `1` … `9`, windows fitted to the measured frequency. See `tasks/tui-harmonics-view.md`.

* [ ] Write log to a file in TUI mode (already in spec, not implemented).
* [ ] Two measurement cursors: show Δt and the value difference of each channel between them.
* [x] Scroll the plot area when the shown channels don't fit. Today `widgets/plot.rs` leaves out what doesn't fit and only says `+N hidden` (analog plots need at least 3 rows, binary strips 1, so at 80×24 only a few analog channels fit).
  * Scroll by whole channel rows with keys from `BINDINGS` (e.g. `PageUp` / `PageDown`, also in help, footer and configuration overlay or mouse scroll); Selecting a channel in the sidebar scrolls its plot into view.
  * The time axis stays fixed on the bottom row, outside the scrolled area, and so does the plot title (cursor time, window), so the time context is always visible.
  * Show the position instead of `+N hidden`: a scrollbar at the right edge (ratatui `Scrollbar`) and `channels 4–9 of 18` in the title.
  * Keep analog plots readable: a fixed minimum height per analog plot (now 3 rows, maybe configurable), instead of squeezing all channels into the window.
* [x] Faster movement in the channel list (issue #7): `Ctrl+↑`/`Ctrl+↓` or `K`/`J` move 10 channels, `Home`/`End` go to the first and last. The help and info overlays and the file picker get the same movement. See `tasks/7-channel-list-jump-keys.md`.
* [x] RMS view in the plot area (issue #3): `r` shows the sliding RMS, `d` removes the DC part. See `tasks/3-rms-view.md`.
* [x] The plot views as tabs in the plot title (`w Plot │ r RMS │ f Harmonics │ z Impedance ┃ g Group`), `w` back to the waveform, `v` next view. See `tasks/tui-view-tabs.md`.
* [x] Color themes from TOML files: atom-one-dark, nord, nord-night, solarized-dark, tokyonight and user themes in `~/.config/sprcmtrd/themes/`, text styles and border lines per theme, `sprcmtrd themes`. See `tasks/tui-themes.md`.
* [ ] More light themes (`solarized-light`, `tokyonight-day`).
* [ ] `power` with phase-to-phase voltages only (no neutral): two-wattmeter (Aron) method.
* [ ] Scroll the plot area with the mouse wheel. Needs mouse capture, which stops normal text selection in the terminal, so it should be optional.
* [x] Smart search in the file picker: by station, device, date, circuit and channel. See `rfcs/0005-smart-picker-search.md`.
* [x] Show the scroll position in the long lists too: a scrollbar and the selected position (`12 / 40`) in the sidebar channel list and the file picker. See `tasks/tui-list-scroll-position.md`.
* [ ] Allow more than one key per action in the configuration overlay (rebinding currently replaces all keys).

## Webserver ui ideas

## egui ui ideas

* [x] Desktop viewer `sprcmtrd-egui` with what the TUI does. See `rfcs/0006-egui-interface.md`.
* [ ] Try `sprcmtrd-egui` on Windows, macOS and over RDP; with trouble with OpenGL there, `wgpu` instead of `glow`.
* [ ] `sprcmtrd-egui`: dropping files on Wayland (needs a newer `winit`), names in other scripts (eframe `system_fonts`).
* [ ] `sprcmtrd-egui` on GitLab (MinGW).

## Dioxus ui ideas

* [ ] One responsive app `sprcmtrd-dioxus` for desktop and Android. See `rfcs/0007-dioxus-interface.md` (draft).

## Tauri ui ideas


## Refactoring ideas

* [x] Replace `chrono` with `jiff`: chrono is flagged unmaintained (RUSTSEC-2026-0543, no vulnerability). Used for cfg dates and times, absolute times, `list --since/--until` and export. Remove the ignore in `deny.toml` afterwards. See `rfcs/0002-chrono-to-jiff.md`.

* [x] Separate TUI and CLI logic more cleanly to reduce coupling and improve testability.
* [x] App module is too large separate into smaller modules for better maintainability. Move key handling into its own module.
  `tui/app.rs` has 1500 lines. Natural cuts: `Action`, `Binding`, `BINDINGS`, `KeySpec`, `KeyMap` → `tui/keys.rs`; `Picker`, `PickerEntry`, `Matcher` and `scan` → `tui/picker.rs`; `Recording` (channel visibility, zoom, cursor) → `tui/recording.rs`. `App` keeps state and dispatch.

### Command line

* [ ] Broken pipe: `sprcmtrd trend big.cfg | head` (or quitting `less` early) panics with "failed printing to stdout: Broken pipe". `print!` panics on EPIPE; write through a locked stdout and end quietly (exit 0) on `BrokenPipe`, in every command.
* [ ] Shared clap argument groups: `--channels`, `--from` / `--to` are defined five times (view, stats, events, export, cut). One `#[command(flatten)] Selection` struct with `channels()` and `window()` methods instead of passing `select_channels` / `time_window` results around.
* [x] One `Args` struct per subcommand (`Stats(StatsArgs)`) with its own `run(self, ctx)`, instead of the big `match` in `command/mod.rs` that destructures every variant into separate parameters.
* [ ] Small helpers for repeated code: `GlobalOpts::side()` (the `if secondary { Side::Secondary } else { Side::Primary }` in view, stats, export and the TUI), `Comtrade::name()` (main file name, in view, stats, events), `Comtrade::absolute_time(t)` (trigger time + offset, in export, events, cut and the plot widget), and a serde name for `Side` (`primary` / `secondary`) instead of hand-written matches.
* [ ] Overwrite protection exists twice (`convert::check_outputs`, `export::refuse_source`); move "is this path part of the recording" into the library (`RecordingPath::contains`) and use it in both.
* [ ] Exit code policy: commands mix `bail!` strings (exit 1) with library `Unsupported` errors (exit 4), and `convert` strips the `unsupported:` prefix by hand. Decide which errors are usage errors and give them a type.
* [ ] JSON output: every command has its own structs and naming (`time` vs `time_s`, `from_s`). One documented schema style (units in names, times always in seconds) and a `version` field so scripts can rely on it.
* [x] `list.rs` mixes search, sorting and terminal drawing (spinner, fixed-width live rows). Move the spinner and live table into a small output module that `check` and `watch` could use too.
* [x] Move terminal style and widgets (spinner, live table, colors) into their own module: `src/term/` (`Spinner`, `LiveTable`, `Palette`).

### Library

* [x] Workspace with a library crate `sprcmtrd-core` for every interface, the first step for GUIs. See `rfcs/0004-workspace-core-crate.md`.
* [ ] Large files (spec goal: ≥ 100 MB `.dat`): `Comtrade::open` copies all samples into vectors, `write::encode` builds a `Vec<Option<f64>>` per channel and `export --format json` builds the whole document in memory. Measure with a generated large file first, then stream or work on the memory-mapped data where it matters.
* [ ] `round12` formats and parses a string for every value (`format!("{v:.11e}")`); fine for stats, slow for `export` of large files. Replace with numeric rounding and benchmark.

### Tests

* [ ] `tests/cli.rs` has 700 lines; split per command (`tests/cli/list.rs`, …) with a shared helper module.
* [ ] Tests that list all of `tests/data` break whenever a sample file is added (happened with the `*_uppercase` files). Give them their own temporary directory with the files they need.
* [ ] The scripts that generated the synthetic recordings were lost. Generate them reproducibly instead, e.g. a small `xtask` or test helper that builds them with `comtrade::write`, so they can be changed and recreated.


### Sandbox

* [x] Create podman container for sandboxing claude agent. 



