# sprcmtrd — specification

## Overview

`sprcmtrd` is a terminal viewer for COMTRADE files, written in Rust. It has two
faces:

- **CLI commands** (`info`, `list`, `check`, `view`, `events`, `stats`, `phasors`, `trend`, `harmonics`, `impedance`, `power`, `export`, `cut`, `convert`) that print to stdout and can be used in scripts.
- **Interactive TUI** (built on [ratatui]) for browsing files and inspecting
  analog and binary channels as plots.

COMTRADE (Common Format for Transient Data Exchange for Power Systems, IEEE Std
C37.111 / IEC 60255-24) is the standard format for oscillography and status data
recorded during power system disturbances, faults and simulation tests.

| Item              | Value                                   |
|-------------------|-----------------------------------------|
| Crates            | `sprcmtrd` (program), `sprcmtrd-core` (library) |
| Binary name       | `sprcmtrd`                              |
| Rust edition      | 2024 (matches `Cargo.toml`)             |
| Async runtime     | Tokio (used for TUI event loop only)    |
| Target platforms  | Linux, macOS, Windows terminals         |

### Instructions

- Project language: Rust, English
- Do not use number in markdown headings

### Goals

- Open and display COMTRADE recordings quickly, also large ones (≥ 100 MB `.dat`).
- Give a readable summary of a recording without leaving the terminal.
- Plot analog channels and binary channel states with zoom and pan.
- Analyse recordings: statistics, binary events, phasors and symmetrical
  components, and further signal analysis (harmonics, impedances, …).
- Work over SSH and in plain terminals (no GUI dependencies).

### Non-goals (for v1)

- Editing COMTRADE files. Writing is limited to `convert` and `cut` (a new
  recording in another revision, format or layout, or a part of one).
- Comparing several recordings side by side.
- Mouse-first interaction (keyboard is primary; mouse is optional).

## COMTRADE support

### Standard revisions

| Revision | Support | Notes                                                                 |
|----------|---------|-----------------------------------------------------------------------|
| 1991     | Yes     | No revision year in `.cfg` line 1; shorter analog/digital lines.      |
| 1999     | Yes     | Main target.                                                          |
| 2013     | Yes     | Adds time code / leap second lines, UTF-8, `.cff` single-file format. |

The revision is detected from line 1 of the `.cfg`. If the year is missing, assume 1991.

### File types

| Extension | Content                      | Required | v1 support                     |
|-----------|------------------------------|----------|--------------------------------|
| `.cfg`    | Configuration (text)         | Yes      | Full parse                     |
| `.dat`    | Sample data                  | Yes      | Full parse                     |
| `.hdr`    | Free-text header             | No       | Show as raw text in `info`     |
| `.inf`    | Extra information (INI-like) | No       | Show as raw text in `info`     |
| `.cff`    | 2013 combined file           | No       | Split into sections, then same as above |

File extensions are matched case-insensitively (`.CFG` and `.cfg` both work).
Given any one file of a recording (for example `fault.dat`), the matching
siblings are found by replacing the extension.

### Data file formats

| `ft` in `.cfg` | Analog sample type | Notes                                |
|----------------|--------------------|--------------------------------------|
| `ASCII`        | parsed to `i32`/`f64` | comma separated, one row per sample |
| `BINARY`       | `i16`              | little endian                        |
| `BINARY32`     | `i32`              | little endian (2013)                 |
| `FLOAT32`      | `f32`              | little endian (2013)                 |

Binary record layout: `u32` sample number, `u32` timestamp, analog values,
then binary channels packed in 16-bit words (LSB = first channel).

### Values and time

- **Scaling:** engineering value = `a * raw + b`. Primary/secondary conversion
  uses the `primary`, `secondary` and `PS` fields of each analog channel.
  The user can toggle primary/secondary view.
- **Missing values:** `0x8000` for `BINARY`, `0x80000000` for `BINARY32`, empty
  field for `ASCII`. Missing samples are shown as gaps, not as zero.
- **Timestamps:** when the sample rate in `.cfg` is non-zero, time is computed
  from sample number and rate(s). When it is `0`, the timestamp column
  × `timemult` (µs) is used. A missing timestamp (`0xFFFFFFFF`) falls back to the rate.
- **Multiple sample rates** (`nrates > 1`) must be supported.
- **Time axis** is shown relative to the trigger time (t = 0 at trigger) by
  default, with an option for absolute time.

## Command line interface

Argument parsing uses [clap] (derive API).

```
sprcmtrd                       # start TUI in current directory
sprcmtrd [PATH]                # start TUI with PATH (file or directory) opened
sprcmtrd info <FILE>           # print summary of a recording
sprcmtrd list [DIR]            # list recordings in DIR (default: .)
sprcmtrd view <FILE>           # print summary and terminal plots to stdout
sprcmtrd check <PATH>          # validate recordings (exit code 4 on errors)
sprcmtrd events <FILE>         # timeline of binary channel changes
sprcmtrd fault <FILE>          # fault summary: inception, phases, operate times
sprcmtrd dc-offset <FILE>      # DC offset of the fault current, τ, X/R
sprcmtrd stats <FILE>          # min, max, mean, RMS, peak; binary changes
sprcmtrd phasors <FILE>        # phasors and symmetrical components at a time
sprcmtrd trend <FILE>          # the same over time, cycle by cycle
sprcmtrd harmonics <FILE>      # harmonic spectrum and THD at a time
sprcmtrd impedance <FILE>      # apparent impedance of the fault loops
sprcmtrd locate <FILE> ...     # distance to the fault from line data
sprcmtrd compare <A> <B>       # two recordings of one event, differential current
sprcmtrd power <FILE>          # active, reactive power and power factor
sprcmtrd export <FILE>         # samples as CSV or JSON
sprcmtrd cut <FILE> -o <OUT>   # time window / channels as a new recording
sprcmtrd convert <FILE> -o <OUT> # write as another revision / format / .cff
```

Global options:

| Option              | Meaning                                         |
|---------------------|-------------------------------------------------|
| `--theme <NAME>`    | Color theme: `auto` (default) or a theme name   |
| `--secondary`       | Show values in secondary instead of primary     |
| `--no-color`        | Disable colors (also honors `NO_COLOR` env var) |
| `-v`, `--verbose`   | More log output (to stderr / log file)          |
| `-h`, `--help`, `-V`, `--version` | standard                          |

`<FILE>` may be any file of a recording (`.cfg`, `.dat`, `.cff`, …); see §2.2.

### Exit codes

| Code | Meaning                                  |
|------|------------------------------------------|
| 0    | Success                                  |
| 1    | Generic error                            |
| 2    | Invalid command line arguments (clap), or options that can't be combined (`command::UsageError`) |
| 3    | File not found / not readable            |
| 4    | Invalid or unsupported COMTRADE content  |

Usage errors found after parsing exit 2 too: `--plot` with `--format`,
`--format csv` without `--trend` (`compare`), `--cycles` not above 0 (all
commands with `--cycles`), `--method crossings` with a fractional
`--cycles`, only one of `--voltage` / `--current`, `locate --secondary`,
and a `convert` target that can't hold the data (`.cff` or 32-bit formats
below revision 2013). Errors that depend on the recording (no line
frequency, an unknown channel, an empty window) exit 1.

### `info` command

Prints a summary of one recording:

- Station name, device id, revision, file format (`ft`)
- Start time, trigger time, duration
- Line frequency, sample rate(s), total number of samples
- Number of analog and binary channels
- Table of analog channels: index, id, phase, circuit, unit, a, b, primary/secondary, min/max
- Table of binary channels: index, id, phase, circuit, normal state
- Content of `.hdr` / `.inf` if present (can be skipped with `--no-extra`)

Option `--json` prints the same data as JSON for scripting.

### `list` command

Searches for recordings in a directory and prints one row per recording.

- Arguments: `[DIR]` (default `.`), `--no-recursive`, `--filter <REGEX>` (on file name),
  `--valid`, and the content filters below.
- Content filters, to search large archives by what the recordings contain:
  - `--station <REGEX>`: station name, case-insensitive.
  - `--since <DATE>` / `--until <DATE>`: start time as written in the
    recording (no time zone conversion). `2024-03-15`, `2024-03-15 08:30`,
    `2024-03-15T08:30:00(.fff)`; a date alone means the start of the day for
    `--since` and its end for `--until`, so one date for both is that day.
  - `--min-duration <D>` / `--max-duration <D>`: `500ms`, `2s`, `1.5min`, `1h`;
    a bare number is ms (like `--from` / `--to`).
  - They need the configuration: recordings that fail to parse, and for the
    duration filters recordings without a known duration (timestamps only),
    are left out when such a filter is set.
  - Invalid dates and durations are command line errors (exit 2), an invalid
    `--station` regex exits with 1 (like `--filter`). Nothing found:
    "no COMTRADE recordings matching the filters found in DIR" (exit 0).
- Subdirectories are searched recursively by default; `--no-recursive` limits the
  search to `DIR`. Hidden directories and symbolic links to directories are skipped
  (no endless loops on link cycles). File names are shown relative to `DIR`.
- A recording is identified by its `.cfg` (or `.cff`). A `.cfg` without a `.dat` is
  listed with a warning marker.
- Columns: file name, station, revision, data format (ASCII, BINARY, BINARY32,
  FLOAT32), start time, duration, sample rate, #analog, #binary, `.dat` size.
- Only the `.cfg` is parsed (fast). The `.dat` is not read.
- Search runs in the background (own thread); found recordings are sent to the
  output as they are found.
- In a terminal without `--sort`, rows are printed as they are found (search
  order) with fixed column widths: the file column takes what the terminal width
  leaves (long paths keep their end), errors follow the file name, and lines are
  cut at the terminal width instead of wrapping.
- With `--sort name|time|size`, or when stdout is not a terminal (pipes,
  scripts), the rows are sorted (by start time by default) and printed as one
  aligned table at the end.
- While searching, a spinner with the number of recordings found and the
  directory being searched is shown on stderr (only when stderr is a terminal);
  it is cleared when the search ends.
- Files that fail to parse are listed with an error column instead of being dropped.
- `--valid` shows only recordings that load completely, as the viewer would open
  them: the `.cfg` parses, the `.dat` exists and its samples parse. This reads the
  `.dat` of every recording, so it is slower than the default listing.
- Recursive search in children directories is enabled by default.

### `view` command

Non-interactive view printed to stdout (useful for logs and reports).

- Arguments: `<FILE>`, `--channels <LIST>` (indices or ids, default all),
  `--from <t>` / `--to <t>` (time window in ms relative to trigger),
  `--width <cols>` / `--height <rows>` (default: terminal size).
- Output: short summary (like `info`, without channel tables), then one line plot
  per selected analog channel and one status strip per binary channel.
- Plots are rendered with textplots (no extra plotting crate).


### `check` command

Validates recordings, for scripts and CI.

- Arguments: `<PATH>` (a recording file, or a directory: all recordings in it
  and its subdirectories, same rules as `list`), `--no-recursive`, `--strict`,
  `--json`.
- Findings have a severity:
  - **error**: the recording can't be read (completely or correctly): the
    configuration doesn't parse, the data file is missing, its size doesn't fit
    the record size, the sample count differs from the configuration, …
  - **warning**: readable, but something is wrong: missing values (count and
    first sample), raw values outside the declared min/max or exactly at it
    (clipped?), time not increasing (timestamps out of order), channel numbers
    not 1..n, duplicate or empty channel ids, no unit, multiplier `a` = 0,
    transformer ratio 0 (1999+), min above max, no declared sample count,
    trigger outside the recording, control characters replaced in names, ids
    or units.
  - **note** (doesn't affect the status): unusual unit, line frequency other
    than 50 / 60 / 16.7 Hz.
- Text output: a table `status | file | channel | finding` with one row per
  finding (the file named on its first row only) and one `✓ OK` row for a
  recording without findings; files relative to the directory. For a directory
  a summary line (`9 recordings: 7 ok, 1 with warnings, 1 with errors`).
- Colors, for accessibility only an extra cue: every status has a word and a
  symbol (`✓ OK`, `i NOTE`, `! WARNING`, `✗ ERROR`). OK uses the accent color
  (cyan on dark, blue on light backgrounds) instead of green, so OK and errors
  don't differ by red / green alone; warnings are yellow (dark) or magenta
  (light, yellow is hard to read on white); errors bold red; notes gray; the
  header bold. The 16 ANSI colors follow the terminal's scheme; light or dark
  comes from the `kind` of the theme (`--theme` / the configuration /
  `COLORFGBG`), like the TUI; a theme that doesn't load gives dark. Colors
  only on a terminal, never with `--no-color` or `NO_COLOR`
  (`term::Palette`).
- JSON: an array of `{file, status, issues: [{severity, channel, message}],
  samples}`.
- For a directory, a spinner on stderr shows the search and the recording
  being checked (only when stderr is a terminal).
- Exit code 4 when a recording has an error, or a warning with `--strict`;
  0 otherwise (also for a directory without recordings, with a message). A
  missing path exits with 3.
- Library: `comtrade::check::check(&RecordingPath) -> Report`.

### `events` command

Timeline of binary channel changes (start, trip, breaker open, reclose, ...).

- Arguments: `<FILE>`, `--channels <LIST>` (binary channels: `dN` or id;
  naming an analog channel is an error), `--from` / `--to` as in `view`,
  `--json`.
- A change is reported at the first sample with the new state; the first
  sample of the window is the starting state. Changes at the same sample are
  listed in channel order.
- Text output: one row per change with the time relative to the trigger
  (`+60.0 ms`), `Δ` since the previous row, date and time of day, channel
  (`D5 TRIP_B`) and change (`0 → 1`); the trigger is a row of its own when it
  lies in the window, so operate times (start → trip → breaker open) can be read
  from the `Δ` column. Ends with the number of changes and channels; "No
  changes" when there are none.
- JSON: `file`, `trigger_time`, `from_s`, `to_s`, `events[]` with `sample`
  (1-based), `time` (s), `index`, `id`, `from`, `to` and `absolute`.
- Library: `analysis::events::events`.

### `fault` command

Fault summary of a recording: inception, faulted phases, duration, peak
currents and operate times.

- Arguments: `<FILE>`, `--current <A,B,C>` (default the first current A/B/C
  group by unit; none is an error naming the option, exit 1), `--voltage
  <A,B,C>` (optional; default the first voltage group, preferring the circuit
  of the currents), `--start`, `--trip`, `--breaker <CH>` (binary channels),
  `--from` / `--to` (search range in ms relative to the trigger),
  `--frequency <Hz>`, `--json`; global `--secondary`.
- Inception: superimposed current Δi(n) = i(n) − i(n − N), N samples per
  cycle (from the sample spacing at the start of the range). The first cycle
  of the range is the reference; inception is the first of 3 samples in a row
  where |Δi| of a phase exceeds the threshold: 20 % of the largest pre-fault
  peak of the three phases, at least 2 % of the largest current in the range.
- Windows: pre-fault is the cycle ending one sample before inception; the
  fault cycle starts a quarter cycle after inception (it can contain DC
  offset), moves on a cycle at a time past missing values, and is cut at the
  interruption for short faults.
- Faulted phases from ΔI = I(fault) − I(pre-fault): a phase is faulted when
  |ΔI| ≥ 50 % of the largest |ΔI|, ground (`N`) when 3·|ΔI0| ≥ 20 % of it.
  Names `A-N`, `B-C`, `A-B-N`, `A-B-C`; phases `L1`/`L2`/`L3` and `R`/`S`/`T`
  are shown as A, B, C. Voltages don't take part in the decision.
- Interruption: the first sample after which the faulted phases stay below
  5 % of their fault peak for a whole cycle, or until the end of the range when
  that is at least a quarter cycle. Duration is interruption − inception;
  without one, "current not interrupted within the recording". A return to
  load current is not detected.
- When no current flowed before inception (all pre-fault phasors below 2 % of
  the largest fault phasor), a note says the line was energized: onto a fault
  or onto load, which the currents can't tell apart.
- Only the first fault in the range is reported; a later one (reclose onto
  the fault) is found with `--from`. No fault: "No fault found." (exit 0).
- Operate times: start, trip and breaker open are the first change of the
  channel to its active state from one cycle before inception on. Without an
  option, every binary channel whose id contains `START` / `PICKUP`, `TRIP`,
  `CB` / `BREAKER` (case-insensitive) is a candidate and the earliest change
  counts. The active state is 1, for a breaker whose id contains `CLOSE` 0. A
  role without channel or change gets a note naming the option.
- Text output: header (file, channels, values, inception with date and
  sample, fault type, duration), a table `phase | | pre-fault | fault | ΔI |
  peak | peak at` (RMS of the fundamental in A, instantaneous peak; with
  voltages `pre-fault [V] | fault [V] | drop`) with rows A, B, C and 3I0, and
  the operate table `event | since inception | time | channel` in time order.
- JSON: `file`, `side`, `frequency`, `current`, `voltage`, `from_s`, `to_s`,
  `found`, and when found `inception` (`sample` 1-based, `time_s`,
  `absolute`), `fault_type`, `energized`, `phases[]` (`phase`, `faulted`,
  `pre_fault`, `fault`, `delta`, `peak`, `peak_time_s`, `voltage_pre_fault`,
  `voltage_fault`), `residual` (`pre_fault`, `fault`, `delta`, 3I0),
  `interruption`, `duration_s`, `operate[]` (`role`, `time_s`,
  `since_inception_s`, `index`, `id`). Currents in A, voltages in V.
- Library: `analysis::fault` (`analyse`, `inception`, `classify`,
  `interruption`, `Role`, `operate`), `analysis::impedance::find_current` /
  `find_voltage`.

### `dc-offset` command

The decaying DC offset of the fault current per phase, for CT dimensioning
(transient saturation grows with τ) and breaker duty.

- Arguments: `<FILE>`, `--cycles <N>` (fit window, default 3, at least 1),
  `--current <A,B,C>` (default found by unit, as in `fault`), `--from` /
  `--to` (fault search range), `--frequency <Hz>`, `--json`; global
  `--secondary`.
- The fault is found as in `fault` (inception, faulted phases, interruption).
- Fit: from inception over `--cycles` cycles, cut at the interruption and at
  the end of the range, each phase current is fitted as
  a·sin(ωt) + b·cos(ωt) + D·e^(−t/τ) (t from inception) by least squares: a
  grid of 64 τ values from 1 ms to 1 s (logarithmic), refined by golden
  section; for each τ, a, b and D are solved linearly. Missing values are left
  out. A window shorter than one cycle gives no fit and a note.
- Results per phase: D at inception (A and % of the AC peak, with its sign),
  τ, X/R = ω·τ, the RMS of the AC part, the measured instantaneous peak from
  inception to the interruption and its time, and the fit error (RMS of the
  residual in % of the AC peak).
- τ (and X/R) only when |D| is at least 5 % of the AC peak; at the 1 s limit
  τ shows as "> 1 s". Unfaulted phases are shown too.
- No fault: "No fault found." (exit 0); no current group: error naming
  `--current` (exit 1); `--cycles` below 1: exit 2.
- Text output: key-value header (file, currents, side, fault type with
  inception and interruption, fit window), a table `phase | | DC [A] | DC % |
  τ | X/R | AC RMS [A] | peak [A] | peak at | fit error` and a note on the 5 %
  rule.
- JSON (`--json`): `file`, `side`, `frequency`, `current`, `found`, and when
  found `fault_type`, `inception_s`, `interruption_s`, `window` (`from_s`,
  `to_s`, `samples`), `phases[]` (`phase`, `channel`, `faulted`, `dc`,
  `dc_percent`, `tau_s`, `tau_above_limit`, `x_over_r`, `ac_rms`, `peak`,
  `peak_s`, `fit_error_percent`). Currents in A, times in s.
- Library: `analysis::dc_offset` (`fit`, `analyse`, `Decay`, `TimeConstant`).
- Limits: one exponential; a CT that saturates, or a fault resistance that
  changes (arc), distorts the fit, which shows as a larger fit error.

### `impedance` command

Apparent impedance of the six fault loops, as a distance relay measures it.

- Arguments: `<FILE>`, `--at <ms>` (default 0), `--cycles <N>` (default 1),
  `--voltage <A,B,C>` and `--current <A,B,C>` (both or neither), `--k0
  <MAG[@ANGLE]>` (default 0), `--loops <LIST>` (`AN,BN,CN,AB,BC,CA`, default
  all), `--trend` with `--from` / `--to` / `--step` (as in `trend`),
  `--frequency <Hz>`, `--format text|csv|json`; global `--secondary`.
- Channels: without `--voltage` / `--current`, the first voltage A/B/C group
  (unit V, kV, mV, MV) and a current group (A, kA, mA), preferably of the same
  circuit (`analysis::impedance::find_pair`). Without them it is an error that
  names the options.
- Loops from the fundamental phasors (same window as `phasors`), scaled to V and
  A: phase to ground Z = V / (I + k0·3I0) with 3I0 = I_A + I_B + I_C, phase to
  phase Z = (V₁ − V₂) / (I₁ − I₂). k0 = (Z0 − Z1) / (3·Z1) of the line; 0 means
  no compensation, which the output says. Ω are primary, or secondary with
  `--secondary` (each channel converted with its ratios).
- At one moment: a table `loop | V | I | R | X | |Z| | φ` with the loop voltage
  and current in the channels' units, so it can be judged whether a loop
  carries fault current; no loop current gives a row without values.
- `--trend`: R and X of each loop per step (text, CSV `time_ms,BN_r_ohm,…`,
  JSON), the trajectory to compare with relay zones.
- R or X below 1e-6 of |Z| is shown as 0 (residue of integer samples).
- Library: `analysis::impedance` (`Loop`, `loop_quantities`, `impedance`,
  `find_pair`, `unit_factor`).

### `locate` command

Single-ended fault location: distance to the fault from the recording's line
end.

- Arguments: `<FILE>`, `--z1 <Z>` (required) and `--z0 <Z>` in Ω/km primary
  as `R+jX` / `R+Xj` or `MAG@ANGLE` (degrees), with a reactance above 0;
  `--length <km>` (required, above 0); `--loop <LOOP>`; `--at <ms>` and
  `--cycles <N>` (default 1); `--from` / `--to` (fault search range);
  `--voltage` / `--current` (as in `impedance`); `--frequency <Hz>`;
  `--json`. Invalid line data is a command line error (exit 2).
- Primary values only: the line data is primary, so the global `--secondary`
  is an error (exit 1). No voltage or current group: error naming
  `--voltage` / `--current` (exit 1).
- The fault is found as in `fault` (`analysis::fault::analyse`); none:
  "No fault found." (exit 0).
- Loop: `--loop`, else from the faulted phases: a single phase → its ground
  loop, otherwise the loop of the first two faulted phases (A-B for A-B, A-B-N
  and A-B-C). A ground loop needs `--z0` (error naming it, exit 1); k0 =
  (Z0 − Z1) / (3·Z1), the loop current I + k0·3I0.
- Window: `--cycles` cycles ending at `--at`; by default ending in the middle
  of the fault (inception to interruption or the end of the range), starting
  at least one cycle after inception; for shorter faults the `fault` window.
  The pre-fault window of `fault` gives ΔI.
- Reactance method: d = Im(V / I) / Im(z1). Takagi: d = Im(V·ΔI*) /
  Im(z1·I·ΔI*) with ΔI the superimposed current of the loop (the phase's ΔI
  for ground loops, ΔI₁ − ΔI₂ for phase loops). No loop current or ΔI: no
  result for that method.
- Results are not clamped: d < 0 is noted "behind the relay", d > length
  "beyond the line end (or wrong line data)". Fault resistance is not shown.
- Text output: header (file, channels, line data with k0, fault type and
  inception, window, loop with V, I and Z), then `method | distance | of line
  | note` for `reactance` and `Takagi`. A missing value in the window gives a
  note instead of the table.
- JSON: `file`, `frequency`, `voltage`, `current`, `line` (`z1`, `z0`,
  `length_km`, `k0`, complex values as `{re, im}`), `found`, and when found
  `fault_type`, `inception_s`, `window` (`from_s`, `to_s`, `samples`), `loop`
  (`name`, `v`, `i` as RMS phasors in V and A, `z` in Ω), `results[]`
  (`method`, `distance_km`, `percent`, `note`).
- Library: `analysis::locate` (`k0`, `fault_loop`, `loop_values`,
  `reactance`, `takagi`, `window`).

### `compare` command

Two recordings of the same event side by side: both ends of a line, relay
and fault recorder of one bay, or a test before and after a change.

- Arguments: `<A> <B>` (any file of each recording), `--at <ms>` (window end
  in A's time, default 0), `--cycles <N>` (default 1), `--align
  <time|trigger|fault>` (default `time`), `--shift <ms>` (moves B later, after
  the alignment), `--channels <LIST>` (channels of A), `--pair
  <A_ID=B_ID,...>`, `--reference <CH>` (channel of A, default the first
  pair), `--differential`, `--current-a <A,B,C>` / `--current-b <A,B,C>`
  (default found by unit), `--invert-b`, `--frequency <Hz>`, `--format
  <text|csv|json>` (default text); global `--secondary` for both. Over time:
  `--trend`, `--from <ms>` / `--to <ms>` (A's time), `--step <N|time>`
  (default 1 cycle). Waveforms: `--plot`, `--from` / `--to`, `--width <cols>`,
  `--height <rows>` (default 8), `--difference`. `--trend` with `--plot` or
  `--difference` without `--plot`, `--format csv` without `--trend` or a
  non-text format with `--plot`: a usage error (exit 2).
- Alignment gives the offset d with t_A = t_B + d (B's trigger at d in A's
  time): `time` from the absolute trigger times (synchronized clocks),
  `trigger` d = 0, `fault` the fault inception of A on that of B (inception as
  in `fault`, from the current groups). `--shift` adds to d. With aligned time
  spans that don't overlap: an error suggesting `--align trigger` / `fault` or
  `--shift` (exit 1); no fault for `--align fault`: an error (exit 1).
- Pairs: with `--pair`, exactly those (ids, case-insensitive; an unknown id
  is an error naming A or B); otherwise every analog channel of A whose id B
  has too, in A's order. No common id: an error naming `--pair`.
  `--channels` keeps the pairs of those channels of A.
- Units: equal units, or both voltages / both currents (V, kV, … and A, kA,
  …), B scaled to A's unit; otherwise an error naming both units.
- Frequency: `--frequency`, else A's line frequency; an error when B's
  differs (exit 1).
- Windows: A's window ends at `--at` as in `phasors`; B's window of the same
  cycles ends at the same instant (t − d in B's time, nearest sample). Each
  recording's phasors come from its own samples, so sample rates may differ.
  B outside its recording there: B's values are "-" and a note says so.
- B's phasors are turned into A's time frame, P_B · e^(−jω·d). Angles are
  relative to the reference in A; the difference is B − A in (−180°, 180°].
  The ratio is |B| / |A|. Angles of values below 1e-6 of the largest value of
  that unit are left out (float residue).
- Differential (`--differential`): per phase from the current groups (in A),
  both taken as measured into the line (`--invert-b` turns B):
  I_diff = |I_A + I_B|, I_restraint = (|I_A| + |I_B|) / 2 and their ratio in %.
- Text output: key-value header (A and B with station, alignment, windows,
  values), a table `A | B | unit | A | B | B/A | angle A | angle B | B − A`,
  and with `--differential` a table `phase | I A | I B | I diff |
  I restraint | diff / restraint`.
- JSON (`--format json`): `a`, `b` (`file`, `station`), `side`, `frequency`,
  `alignment` (`mode`, `offset_s`, `shift_s`), `window_a`, `window_b`
  (`from_s`, `to_s`, `samples`; `null` outside B), `reference`, `pairs[]`
  (`a`, `b`, `unit`, `a_rms`, `b_rms`, `ratio`, `a_angle`, `b_angle`,
  `angle_difference`), and with `--differential` `differential` (`a`, `b`,
  `inverted_b`, `phases[]` with `phase`, `a`, `b`, `diff`, `restraint`,
  `percent`; currents in A).
- `--trend`: rows at every step (in A's samples, as `impedance --trend`)
  over `--from` / `--to`, each a window of `--cycles` ending there; B's window
  ends at the aligned instant (`window_b`). Columns per pair `<id> B/A` and
  `<id> B − A`; with `--differential` per phase `<phase> diff [A]` (RMS) and
  `<phase> %` (I_diff / I_restraint). With `--differential` and neither
  `--channels` nor `--pair`, only the differential columns (no pairing, so no
  common id is needed). Values below 1e-6 of the column's largest are 0 or
  left out. Missing values: "-" (text), empty (CSV), `null` (JSON). No window
  in the range: an error. CSV header `time_ms`, `<id>_ratio`,
  `<id>_angle_difference_deg`, `<phase>_diff_A`, `<phase>_diff_percent`.
  JSON: `a`, `b`, `side`, `frequency`, `alignment`, `cycles`, `samples`,
  `step_s`, `differential` (`a`, `b`, `inverted_b`) with `--differential`, and
  `steps[]` (`time_s`, `pairs[]` with `a`, `b`, `ratio`, `angle_difference`,
  and `differential[]` with `phase`, `diff`, `percent`).
- `--plot`: per pair a braille chart of A, then one of B (times shifted by d,
  values scaled to A's unit) over `--from` / `--to` in A's time, both on the
  y range of A and B together; labels `<id> (A) [unit]` and `<id> (B) [unit],
  shifted by <d>` (plus `, from <B's unit>` when scaled, `, inverted` when
  turned). `--invert-b` turns B's currents (by unit) in the plot too. The
  chart is the one of `view` (`command::chart`).
- `--difference` (with `--plot`): a third chart per pair, B − A on its own y
  range. At each of A's samples in the range, B's value at t − d (B's time)
  is interpolated linearly between its two neighbouring samples
  (`analysis::compare::value_at`; the sample itself within 1e-9 s), scaled
  (and turned) as in B's chart; a gap outside B's span or next to a missing
  sample. Label `<id> B − A [unit], max |B − A| <v> (<p> % of A's peak)`, the
  largest |B − A| and A's largest |value| over the range; below 1e-6 of A's
  peak is 0 (float residue); `, B has no samples here` when nothing
  overlaps. Linear interpolation is off by up to 1 − cos(π·f / f_s) of the
  peak between B's samples (1.2 % at 50 Hz and 1 kHz), which shows as a small
  ripple when B samples more slowly than A.
- Library: `analysis::compare` (`Align`, `offset`, `fault_offset`, `rotate`,
  `window_b`, `pairs`, `Pair`, `trend`, `Differential`, `value_at`).

### `power` command

Active, reactive and apparent power and power factor of a three-phase circuit,
per phase and in total.

- Arguments: `<FILE>`, `--at <ms>` (default 0), `--cycles <N>` (default 1),
  `--voltage <A,B,C>` and `--current <A,B,C>` (both or neither), `--trend` with
  `--from` / `--to` / `--step` (as in `trend`) and `--phases`, `--frequency
  <Hz>`, `--format text|csv|json`; global `--secondary`.
- Channels as in `impedance` (`find_pair`); the voltages are phase to neutral.
  Recordings with only phase-to-phase voltages are not supported.
- From the fundamental phasors (same window as `phasors`), scaled to V and A:
  per phase S = V·I* with RMS values, P = Re S, Q = Im S, |S|; the total is the
  sum of the phases. PF = P / |S|, `lag` for Q > 0, `lead` for Q < 0, `-`
  without apparent power. Primary values, or secondary with `--secondary`.
- Sign convention: P > 0 flows in the direction the currents are measured
  (usually busbar to line, "forward"); Q > 0 is inductive. The header says so.
- A part of S below 1e-6 of |S| is shown as 0 (residue of integer samples).
- At one moment: header lines (file, window, channels, values, convention), a
  table `phase | V | I | P [W] | Q [var] | S [VA] | PF` with rows A, B, C and
  total (V and I RMS in the channels' units), and a line `Flow: forward, … W`
  / `reverse, … W` / `no active power`. A missing value in the window gives a
  note instead of the table. CSV: `phase,voltage_v,current_a,p_w,q_var,s_va,pf`
  (rows `A`, `B`, `C`, `total`). JSON: `file`, `side`, `frequency`, `samples`,
  `voltage`, `current`, `from_s`, `at_s`, `phases[]` (`phase`, `voltage`,
  `current`, `p`, `q`, `s`, `pf`), `total`, `flow`.
- `--trend`: text table `time | P | Q | S | PF` (totals; `--phases` adds P and Q
  per phase), CSV `time_ms,A_p_w,A_q_var,…,p_w,q_var,s_va,pf`, JSON `steps[]`
  with `time_s`, `phases[]`, `total`. Missing values as in `trend`.
- Library: `analysis::power` (`power`, `three_phase`, `power_factor`).

### `harmonics` command

Harmonic spectrum and total harmonic distortion per channel at one moment.

- Arguments: `<FILE>`, `--at <ms>` (window end relative to the trigger,
  default 0), `--cycles <N>` (window length, default 1), `--channels <LIST>`
  (analog; naming a binary channel is an error), `--max-order <N>` (default
  50, at least 2), `--frequency <Hz>` (a fixed window at it, see below),
  `--angles`, `--json`; global `--secondary`.
- Frequency: the window is `--cycles` cycles of the frequency measured at the
  window end: the last period between zero crossings of the strongest voltage
  with crossings, else current (`frequency::Track::frequency_at`, as the TUI
  harmonics view), else the line frequency. Off nominal a fixed window shows
  the fundamental as false harmonics (55 Hz with a 50 Hz window: 8 % "2nd").
  `--frequency` gives a fixed window of whole cycles of that frequency, no
  measurement (the behaviour until 1.0).
- Method: DFT at each order of the fundamental over that window; exact over
  whole cycles. Off nominal a cycle isn't a whole number of samples (55 Hz at
  4 kHz: 72.7): the samples inside count fully, the oldest by the part of its
  slot inside the window (`analysis::harmonics::spectrum_fitted`, the same
  weighting as `sliding`). The highest order is limited to below half the
  sample rate (40 samples per cycle → 19th); the output says so when
  `--max-order` is above it.
- Values: the fundamental as RMS; DC (mean over the window) and each harmonic
  in % of the fundamental peak; THD = RMS of the harmonics 2…max / fundamental,
  labelled with the orders it covers (`THD 2–19`). Angles (with `--angles`)
  relative to the channel's fundamental shifted by the order, φₕ − h·φ₁, so they
  describe the waveform's shape wherever the window starts; `-` for a harmonic
  below 0.05 %.
- Text: header lines (window with the samples, one decimal when not whole,
  and `55.000 Hz measured from VA`, `50 Hz` for `--frequency`, or
  `50 Hz, nominal (nothing to measure)`; orders; side) and a table with a row per value
  (fundamental, DC, 2 … max, THD) and a column per channel (unit in the
  header). A channel with a missing value in the window shows `-` and a note.
- JSON: `file`, `side`, `frequency` (the one used), `frequency_source`
  (channel id or `null`), `from_s` (first sample, which may count in part),
  `at_s`, `samples` (with decimals when not whole), `max_order`,
  `channels[]` with `fundamental`, `dc`, `thd`, `harmonics[]` (`order`,
  `magnitude` RMS, `percent`, `angle`) or `error`.
- Library: `analysis::harmonics` (`spectrum`, `spectrum_fitted`,
  `fitted_start`, `max_order`, `Spectrum`).

### `frequency` command

System frequency over time and its rate of change (alias `freq`).

- Arguments: `<FILE>`, `--channel <CH>` (analog; a binary channel is an
  error), `--method crossings|phasor` (default phasor), `--from` / `--to`,
  `--step` (as in `trend`), `--cycles <N>` (measurement length, default 1;
  whole with crossings), `--frequency <Hz>` (nominal, default the line
  frequency), `--format text|csv|json`; global `--secondary`.
- Source: with `--channel`, that channel. Without, the phasor method picks
  the source per row as `trend` does (`analysis::frequency::sources`,
  positive sequence of the voltage groups first), so the image of a single
  phase off nominal drops out; the crossings method needs one waveform and
  measures the strongest voltage with zero crossings, else current
  (`frequency::Track`), else the first voltage, else the first analog
  channel. Until 1.0 the default was crossings on the first voltage.
- Crossings: rising zero crossings, linearly interpolated, with hysteresis
  (armed below −5 % of the channel's peak); f = N / (time from the first to the
  last of the N + 1 crossings up to the row). None across a missing value, or
  when the last crossing or one of the periods is more than 1.5 nominal
  periods long (the signal stopped or paused, e.g. the dead time of a reclose).
- Phasor: f = f₀ + Δφ / (2π Δt) between the windows of N cycles ending at the
  row and N cycles earlier, repeated twice at the frequency found with
  windows of whole cycles of it (frequency tracking). For N > 1 the frequency
  is first found this way with windows of one cycle, and the N-cycle windows
  start at it: their turn is only the rest, so it can't wrap (5 Hz off turns
  a whole turn in 200 ms). Valid within ½ f₀ of the nominal frequency. None
  when a phasor is below 5 % of the channel's peak.
- ROCOF: against the measurement of the N cycles before (of the same
  source), over the time between the middles of both measurements.
- Text: header lines (`Channel` or, with the automatic source, `Source` with
  the sources used as in `trend`, method, nominal, min / max / mean frequency
  with times, largest ROCOF) and a table `time | f | Δf | df/dt`, with a
  column `f from` after `f` when more than one source is used. CSV:
  `time_ms,frequency_hz,deviation_hz,rocof_hz_per_s`, with the automatic
  source `time_ms,source,frequency_hz,…`. JSON: `channel` (`index`, `id`,
  `unit`) or `sources[]` (`id`, `channels`), `method`, `nominal`, `cycles`,
  `samples`, `step_samples`, `summary` (`min`, `max`, `rocof` as `value` /
  `time_s`, `mean`) and `points[]` (`time_s`, `frequency`, `deviation`,
  `rocof`, with the automatic source `source`). Missing values as in `trend`.
- Library: `analysis::frequency` (`series`, `series_from`, `sources`,
  `crossings`, `from_crossings`, `from_turn`, `summary`); `trend` uses `at`.

### `trend` command

Values over time, cycle by cycle: the phasors command for a series of moments.

- Arguments: `<FILE>`, `--channels <LIST>` (analog; naming a binary channel is
  an error), `--from` / `--to` (time range in ms relative to the trigger,
  default the whole recording), `--step <S>` (distance between rows: a bare
  number is cycles, default 1; with a unit a time, `10ms`), `--cycles <N>`
  (window length, default 1), `--reference <CH>` (one of the shown channels;
  angles refer to it; default the first), `--frequency-from <CH>` (any
  analog channel; default automatic, see below), `--frequency <Hz>`,
  `--angles`, `--rms`, `--format text|csv|json`; global `--secondary`.
- Each row is the window of `N` cycles ending at the row's time (same method as
  `phasors`); the first row is the first window that fits in the range. The
  number of samples per window and step comes from the sample spacing.
- Columns: time, frequency, per channel the fundamental magnitude (RMS), with
  `--angles` its angle relative to the reference at the same step, with `--rms`
  the true RMS of all window samples (including harmonics and DC). Per
  three-phase group (as in `phasors`) the positive `+`, negative `-` and zero
  `0` sequence magnitudes and the unbalance `-/+` in %; the column label is the
  common start of the group's channel ids (`I+` for IA, IB, IC, `iL+` for iL1,
  iL2, iL3), else `G1 +`, … (with a space, so `G1 0` isn't read as `G10`).
  `+` / `-` keep them apart from phase ids such as iL1, iL2.
- Frequency: from the turn of a phasor between the window ending at the row
  and the one before it (`samples` earlier), f = f₀ + Δφ / (2π Δt), measured
  again twice with windows of whole cycles of the frequency found (tracking,
  as `frequency --method phasor`, first with windows of one cycle). Valid
  within ½ f₀ of the nominal frequency. The source
  is chosen per row from all analog channels of the recording (not only the
  shown ones): the first with a phasor of at least 5 % of its largest sample
  in both windows, in the order positive sequence of the voltage groups,
  positive sequence of the current groups, single voltages, single currents,
  each by its largest value in V or A (`analysis::frequency::sources`, `at`).
  The positive sequence has no image off nominal (55 Hz with 50 Hz windows:
  55.000 Hz). `--frequency-from <CH>` uses only that channel. No source: the
  row's frequency is missing; the first row has none (no window before it).
- A sequence component below 1e-6 of the group's largest is shown as 0 (residue
  of integer samples). Missing values: `-` (text), empty (CSV), `null` (JSON).
- Text: header lines (window, step, rows, `Reference` for the angles,
  `Frequency` with the sources used, `uL+ (uL1E uL2E uL3E), else A9 uNEcalc`,
  or "no voltage or current with a signal", side) and an aligned table; a
  column `f from` (source names `uL+`, `uL1E`) after `f [Hz]` when more than
  one source is used. CSV: header `time_ms,frequency_hz,frequency_source,IA_A,IA_deg,IA_rms_A,…,I_pos_A,
  I_neg_A,I_zero_A,I_unbalance_pct` (words, as some tools don't allow `+` /
  `-` in column names). Until 0.6 the columns were `I1`, `I2`, `I0`, `I2/1`
  (CSV `I1_A`, …), which clashed with phase ids like iL1. JSON: `channels`, `groups`, `steps[]` with `time_s`,
  `frequency`, `frequency_source`, `phasors`, `rms`, `sequences`.
- Library: `analysis::trend::trend`, `analysis::frequency::{sources, at}`.

### `phasors` command

Phasors of the fundamental frequency and symmetrical components at one moment
(alias `phasor`).

- Arguments: `<FILE>`, `--at <ms>` (window end relative to the trigger, default
  0), `--cycles <N>` (window length, default 1), `--channels <LIST>` (analog;
  naming a binary channel is an error), `--reference <CH>` (angle reference,
  default the first selected channel; may be outside the selection),
  `--frequency <Hz>` (default the line frequency of the `.cfg`; required when
  it is 0), `--json`; the global `--secondary` selects secondary values.
- Method: DFT over the samples of `N` cycles ending at the sample nearest
  `--at`, as a protection relay sees the signals at that moment. The number of
  samples comes from the sample spacing there (at least 4); the DFT uses the
  sample times, so angles are right with any samples per cycle. DC is rejected
  over whole cycles. Magnitudes are RMS (peak / √2), angles in degrees
  relative to the reference, in (-180, 180].
- Symmetrical components for every group of three selected channels with
  phases A, B, C (also L1/L2/L3, R/S/T) of the same circuit and unit:
  zero (A+B+C)/3, positive (A+aB+a²C)/3, negative (A+a²B+aC)/3 with a = 1∠120°,
  and the unbalance negative / positive in %.
- Text output: window, reference and side, a table `channel | unit | magnitude
  | angle` (angle `-` for a signal that is zero), and a table of symmetrical
  components (a component that is zero shows `0` without angle).
- A channel with a missing value in the window shows the reason instead of a
  value, and its group gets no symmetrical components. A window that starts
  before the recording, too few samples, or a reference that can't be computed
  are errors (exit 1).
- JSON: `file`, `side`, `frequency`, `at_s`, `from_s`, `samples`, `reference`,
  `phasors[]` (`index`, `id`, `unit`, `magnitude`, `angle` or `error`) and
  `sequences[]` (`circuit`, `unit`, `channels`, `zero`, `positive`, `negative`,
  `unbalance`).
- Library: `analysis::phasor` (`Window::ending_at`, `phasor`, `Polar`) and
  `analysis::sequence` (`symmetrical`, `groups`, `sequences`).

### `stats` command

Statistics per channel over a time window (alias `stat`).

- Arguments: `<FILE>`, `--channels <LIST>` and `--from` / `--to` as in `view`,
  `--json`; the global `--secondary` selects secondary values.
- Analog channels: min and max with the time of their first occurrence, mean
  (DC part), RMS over the window (true RMS of all samples, not of the
  fundamental), peak (value with the largest magnitude, with sign) and its time,
  number of missing samples (left out of all other values).
- Binary channels: state at the first and last sample, number of changes, time
  of the first change, time spent in state 1 (each sample counts until the next).
- Text output: window and side, then one table for analog and one for binary
  channels; values with 4 significant digits and SI prefix, times relative to
  the trigger. JSON: `file`, `side`, `from_s`, `to_s`, `samples`, `analog[]`,
  `binary[]` with full values (times in s).
- Results are rounded to 12 significant digits, and a mean below 1e-12 of the
  peak counts as 0, so float noise doesn't show.
- Library: `analysis::stats` (`analog`, `binary`).

### `export` command

Writes samples as CSV or JSON for spreadsheets and scripts (Excel, Python,
gnuplot).

- Arguments: `<FILE>`, `--format csv|json` (default: `json` when `--output`
  ends in `.json`, otherwise `csv`), `--channels <LIST>` and `--from` / `--to`
  (as in `view`), `--every N` (every Nth sample, plain picking without
  filtering), `--absolute`, `-o, --output <FILE>` (default stdout). The global
  `--secondary` selects secondary values.
- Library: `comtrade::export` (`Export` with the selected channels, sample
  range, `every`, side and time column; `Export::write` with `Format::Csv` /
  `Format::Json`). The command resolves the options and handles the output file.
- Values are scaled (`a * raw + b`, converted to the selected side) and rounded
  to 12 significant digits, so scaling noise doesn't show. Binary channels are
  `0` / `1`.
- CSV: header row `sample,time_ms,<id> [<unit>]…,<binary id>…`; one row per
  sample; `sample` is the 1-based sample number, `time_ms` the time relative to
  the trigger. With `--absolute` the column is `time` with date and time of day
  (`2024-03-15T08:30:00.060000`). Missing values are empty fields; fields with
  commas or quotes are quoted. A header field starting with `=`, `+`, `@`, tab
  or CR gets a leading `'`, so a spreadsheet doesn't read the channel id as a
  formula (`-` is kept). The same applies to channel names in the CSV of
  `trend` and `compare`.
- JSON: one object with `station`, `device`, `revision`, `start_time`,
  `trigger_time`, `side`, then one array per column: `time_ms` (or `time`),
  `sample`, `analog[]` (`index`, `id`, `phase`, `circuit`, `unit`, `values` with
  `null` for missing) and `binary[]` (`values` of 0/1).
- `--output` replaces an existing file but never a file of the source recording.
  A summary (`wrote N samples × M channels to FILE`) goes to stderr. Writing to
  a closed pipe (`| head`) ends quietly.

### `cut` command

Writes a time window and/or some channels of a recording as a new, smaller
recording.

- Arguments: `<FILE>`, `-o, --output <OUT>`, `--from` / `--to` (ms relative to
  the trigger) and `--channels <LIST>` as in `view`, `--force`.
- The output keeps the source's revision and data format and is written like
  `convert` writes: `.cfg` (+ `.dat`, `.hdr`, `.inf`) or `.cff` (which chooses
  revision 2013), `--force` for existing files, never over the source, read
  back before success. Channels are numbered from 1 again in the given order.
- Times: the start time moves to the first kept sample, the trigger time stays,
  so times relative to the trigger are the same as in the source (the trigger
  may be outside the window; this is reported). Sample rate segments are
  counted again for the kept samples.
- A window without samples is an error that names the recording's time range.
- Library: `Comtrade::slice(samples, analog, binary)` builds the new recording
  in memory; the command writes it with the `convert` code.

### `convert` command

Writes a recording as another revision, data format or file layout.

- Arguments: `<FILE>`, `-o, --output <OUT>`, `--format ascii|binary|binary32|float32`,
  `--rev 1991|1999|2013`, `--force`.
- The output extension selects the layout: `NAME.cfg` writes `NAME.cfg` +
  `NAME.dat` (plus `.hdr` / `.inf` when the source has them; sibling extensions
  follow the case of the given one), `NAME.cff` writes one combined file.
- Defaults: the source format and revision. Revision 2013 is chosen when the
  format (BINARY32, FLOAT32) or the `.cff` layout needs it; an explicit `--rev`
  that can't hold them is an error (exit 1).
- Values: raw values are copied when the target format holds them exactly
  (integers that fit). Otherwise integer targets are rescaled: the raw values
  are multiplied so the channel's peak uses the full range (±32767 / ±2147483647;
  the minimum is the missing value marker), `a` is divided by the same factor
  and min/max are set to the range, so the scaled values stay the same within
  the new resolution. FLOAT32 rounds to 32-bit floats. Missing values stay
  missing (2013 ASCII: empty field, older: `99999`).
- Timestamps are written from the sample times (in `timemult` µs; 1991 has no
  `timemult`, so µs). Sample rates, start and trigger time are kept.
- Revision 1991 has no transformer ratios, primary/secondary flag, binary
  channel phase and circuit, `timemult` or time codes, and two-digit years
  (1970–2069). 1999 has no time codes. Fields that are left out are reported.
  Upgrading to 2013 writes `0,0` for time codes the source doesn't have.
- Every change that loses information (rescaled channels with their new
  resolution, float rounding, dropped fields) is printed as a `note:` line.
- Safety: existing output files are only replaced with `--force`; files of the
  source recording are never overwritten. The result is read back with the
  parser before the command reports success.
- Library: `comtrade::write` (`encode`, `cfg_text`, `Encoded::cff`) builds the
  file contents; the command writes them to disk.

### `completions` command

Tab completion for your shell, computed by `sprcmtrd` itself (dynamic
completion of `clap_complete`, feature `unstable-dynamic`).

- On Tab the shell script runs `COMPLETE=<shell> sprcmtrd -- <words>`; `main`
  answers with `CompleteEnv` before anything else runs and exits.
- Subcommands, options and option values (`--theme`, `--sort`, `--format`,
  `--rev`, …) come from the clap definitions, so they are always in sync.
- Recording arguments (`FILE` of `info`, `view`, `events`, `stats`, `export`,
  `cut`, `convert`, `check`, `phasors`, `trend`, `harmonics`, `impedance`, `power`, and the TUI `PATH`) use `complete::recordings`:
  - the typed text up to the last `/` is the directory to search (relative,
    absolute or `~/`), the rest the start of a name in it;
  - offered: subdirectories whose name continues the typed text (ending with
    `/`, so the shell steps into them), then the recordings (`.cfg` / `.cff`,
    the main file of each recording) directly in the directory, then those in
    the matching subdirectories and below, all whose path starts with the typed
    text. `.dat`, `.hdr` and other files are not offered;
  - same rules as `list`: hidden directories are skipped unless a name starting
    with `.` is typed, symbolic links to directories are not followed;
  - at most 500 recordings and 200 ms per Tab, so completion in a large tree
    (`~`) stays responsive.
- Output files (`-o`) and `list DIR` keep the plain file / directory completion.
- Shells: bash, zsh, fish, PowerShell, elvish. Recommended setup loads the script
  on shell start (`source <(COMPLETE=bash sprcmtrd)` in `~/.bashrc`,
  `source <(COMPLETE=zsh sprcmtrd)` in `~/.zshrc`,
  `COMPLETE=fish sprcmtrd | source` in fish), so it matches the installed
  binary.
- `completions <SHELL> [--output <FILE>]` prints the same script (calling
  `sprcmtrd` from `PATH`, or the absolute path when started by path), for
  installing it as a file; it has to be written again after an update.
- `--output` errors name the path; a missing directory exits with code 3 (file
  not found), other write errors with 1. On success a confirmation is printed to
  stderr and stdout stays empty.
 


### `themes` command

- `sprcmtrd themes` lists every theme (`theme::Catalog::entries`):
  `NAME  KIND  SOURCE` (`built-in` or the user file). A file that doesn't load
  shows `invalid` as kind and its error on stderr; the exit code stays 0.
- `sprcmtrd themes --print <name>` writes the theme with every entry
  (`extends` applied) as TOML, a template for a user theme. An unknown name
  exits 1.
- `--theme` and `--print` complete the theme names (`complete::theme_names`).
## Architecture

```
crates/sprcmtrd-core/  the library: no user interface
  src/
    lib.rs           library root
    error.rs           error types (thiserror)
    comtrade/
      mod.rs           Comtrade, AnalogChannel, BinaryChannel, public API
      cfg.rs           .cfg parser (all revisions)
      dat.rs           .dat reader (ASCII, BINARY, BINARY32, FLOAT32)
      cff.rs           .cff splitter (2013)
      write.rs         .cfg / .dat / .cff writer (convert)
      export.rs        samples as CSV / JSON (export)
      check.rs         validation of recordings (check)
      discover.rs      find sibling files / recordings in a directory
      search.rs        recordings in directories by name and content (list, file picker)
      save.rs          writes a recording to disk and reads it back (convert, cut)
    analysis/          signal analysis of loaded recordings (uses comtrade)
      mod.rs           overview, re-exports
      complex.rs       complex numbers for phasors
      phasor.rs        Window, DFT phasor, Polar (phasors)
      sequence.rs      symmetrical components, three-phase groups (phasors)
      stats.rs         channel statistics (stats)
      events.rs        binary channel changes (events)
      fault.rs         inception, faulted phases, operate times (fault)
      dc_offset.rs     DC offset fit of the fault current: D, τ (dc-offset)
      trend.rs         values over time, step by step (trend)
      harmonics.rs     harmonic spectrum, THD (harmonics)
      impedance.rs     fault loop impedances (impedance)
      compare.rs       alignment, channel pairs, trend, differential current (compare)
      locate.rs        fault location: reactance, Takagi (locate)
      power.rs         active, reactive, apparent power (power)
    format/            text formatting shared by the commands and the TUI
      mod.rs           si, time, rate, bytes, table, key_values
      summary.rs       recording summary (info, view, TUI info overlay)
    select.rs        channels, time windows, voltage and current groups; typed errors
    view/              state of a viewer, without drawing it
      recording.rs     loaded recording: visible channels, zoom, pan, cursor
      plot.rs          the views (PlotView), lines and values to draw in them
      picker.rs        file picker entries, their filter and directory scan
      query.rs         search text of the file picker: words, fields, comparing
      viewer.rs        Viewer: recording, view, side, orders, grouping, and the rules on them
      phasors.rs       phasors, symmetrical components and harmonics at the cursor
    theme/             color themes of the interfaces
      mod.rs           theme files: built-in *.toml, user themes, Catalog, ThemeSpec
      color.rs         Color (ANSI, indexed, RGB), Modifier, ThemeKind
crates/sprcmtrd/       the program: command line and TUI
  src/
    main.rs            entry point: parse args, set up logging, dispatch
    lib.rs             re-exports sprcmtrd-core
    args.rs            clap definitions (Cli, Command, one XxxArgs per subcommand,
                       global options); each XxxArgs::run lives in command/xxx.rs
    config.rs          application configuration (parsing, loading, defaults)
    logging.rs          logging setup (env_logger, log levels)
    context.rs         Context: global options and configuration (commands, TUI)
    term/              terminal output shared by the commands and the TUI
      mod.rs           terminal_width, fit, background (light / dark), truecolor
      spinner.rs       progress line on stderr (list, check)
      table.rs         table printed row by row (list)
      style.rs         colors (Palette: check)
    command/
      mod.rs           Command::run dispatch
      info.rs
      list.rs
      view.rs
      chart.rs        Braille line charts (view, compare --plot)
      check.rs        Validate recordings
      events.rs       Timeline of binary channel changes
      fault.rs        Fault summary
      dc_offset.rs    DC offset of the fault current
      stats.rs        Channel statistics
      phasors.rs      Phasors and symmetrical components
      trend.rs        Values over time, cycle by cycle
      harmonics.rs    Harmonic spectrum and THD
      impedance.rs    Apparent impedance of the fault loops
      compare.rs      Two recordings side by side
      locate.rs       Fault location
      power.rs        Active, reactive power and power factor
      export.rs       Samples as CSV / JSON
      cut.rs          Time window / channels as a new recording
      convert.rs      Write a recording as another revision / format
      completions.rs  Generate tab-completion scripts for your shell
    tui/
      mod.rs           run(): terminal setup/teardown, event loop
      app.rs           App state, key and action dispatch
      keys.rs          Action, BINDINGS table, KeySpec, KeyMap (configured keys)
      picker.rs        background directory scan of the file picker
      event.rs         event stream (keys, resize, tick, background load results)
      theme.rs         Theme: colors and styles by role, from a ThemeSpec
      widgets/
        header.rs
        channels.rs    channel list sidebar
        plot.rs        analog line plot + binary status strip
        impedance.rs   R-X diagrams of the impedance view
        footer.rs
        filepicker.rs  overlay
        info.rs        recording info overlay
        help.rs        key help overlay
  tests/
    data/              sample COMTRADE files (each revision and format)
    cli.rs             integration tests for commands
crates/sprcmtrd-egui/  the desktop viewer
  src/
    main.rs            options, configuration, opens the window
    app.rs             App: toolbar, status line, what the keys do
    keys.rs            the keys (help and tooltips are made from them)
    load.rs            loading and directory scans in threads
    sidebar.rs         channel list
    plot.rs            rows, binary strips, time axis, mouse
    impedance.rs       R-X diagrams
    picker.rs          file picker
    windows.rs         info, phasors, themes, help
    style.rs           colors from the themes
```

The project is a Cargo workspace. `sprcmtrd-core` is the library of every
interface: the command line and TUI in `sprcmtrd`, the window in
`sprcmtrd-egui` (each its own crate that depends on the library and never on
another interface). It is plain and
synchronous: no user interface, async runtime or command line parsing, and it
prints nothing. It builds for `wasm32-unknown-unknown`. It is published with
`sprcmtrd` in the same version; its API may change in any release.

Layering rule: in the library, `comtrade` knows nothing about the other
modules. `analysis` and `format` build on `comtrade` only; signal analysis
logic lives there and the interfaces only show its results. `select` (channels,
windows, groups) builds on these, and so does `view`, the state of a viewer:
the interfaces draw what it gives, reduced to as many columns as they have.
`theme` stands alone. Errors of
the library don't name options or keys: each
interface adds how to put it right.

In the program, the commands (`command`) and the TUI (`tui`) never use each
other: both build on the library and the shared modules (`term`, `context`),
and `main.rs` chooses between them. `tests/layering.rs` of each crate checks
these rules.

## Comtrade module

### Data model

```rust
pub struct Comtrade {
    pub config: Config,              // parsed .cfg
    pub header: Option<String>,      // .hdr text
    pub info: Option<String>,        // .inf text
    analog: Vec<AnalogChannel>,
    binary: Vec<BinaryChannel>,
    time: Vec<f64>,                  // seconds relative to trigger
}

pub struct Config {
    pub station_name: String,
    pub device_id: String,
    pub revision: Revision,          // Rev1991 | Rev1999 | Rev2013
    pub line_frequency: f64,
    pub sample_rates: Vec<SampleRate>,  // (rate_hz, last_sample)
    pub start_time: NaiveDateTime,
    pub trigger_time: NaiveDateTime,
    pub data_format: DataFormat,     // Ascii | Binary | Binary32 | Float32
    pub time_mult: f64,
    pub time_code: Option<String>,   // 2013
    pub local_code: Option<String>,  // 2013
    pub analog: Vec<AnalogInfo>,
    pub binary: Vec<BinaryInfo>,
}

pub struct AnalogChannel {
    pub info: AnalogInfo,            // id, phase, circuit, unit, a, b, skew, min, max, primary, secondary, ps
    samples: Samples,                // raw values in file type
}

pub enum Samples { I16(Vec<i16>), I32(Vec<i32>), F32(Vec<f32>) }

pub struct BinaryChannel {
    pub info: BinaryInfo,            // id, phase, circuit, normal_state
    samples: BitVec,                 // one bit per sample
}
```

Raw values are kept in their native type to save memory; scaled values are
computed on demand (`AnalogChannel::value(i) -> Option<f64>`,
`AnalogChannel::values() -> impl Iterator<Item = Option<f64>>`).

### Public API

- `Comtrade::from_cfg(path)` — parse configuration only (used by `list`).
- `Comtrade::open(path)` — find sibling files, parse `.cfg`, read `.dat`, read
  `.hdr`/`.inf` if present. Accepts `.cfg`, `.dat` or `.cff`.
- `Comtrade::from_readers(cfg, dat)` — parse from any `Read` sources (for tests).
- `analog_channels()` / `binary_channels()` — iterators.
- `time()` — slice of time values.
- `discover::find_recordings(dir, recursive) -> Vec<RecordingPath>`.

### Parsing rules

- Be tolerant where the standard is often broken in practice: trailing spaces,
  missing trailing fields, `\r\n` or `\n` line endings, Latin-1 text in old files.
- Be strict on structure: wrong channel counts or a `.dat` whose size does not
  match `#samples × record size` produce an error with file name and line number.
- `.dat` files are read with a buffered reader or memory map (`memmap2`) to
  handle large files.
- Files are untrusted input. A count from the `.cfg` (channels, sample rates,
  samples) never decides on its own how much memory is reserved: the parser
  reserves at most what the remaining cfg lines or the `.dat` can hold, so a
  huge count is reported as an error, not an aborted process.
- Control characters (C0 including tab, DEL, C1) in cfg text fields (station,
  device, ids, phase, circuit, unit, time codes) are replaced with U+FFFD, so
  a file can't send escape sequences to the terminal; `check` warns about it.
  `info` prints `.hdr` / `.inf` text with the same replacement (newlines and
  tabs kept); JSON output escapes them anyway.

### Errors

One error type `comtrade::Error` (via `thiserror`) with variants such as
`Io`, `MissingFile`, `Cfg { line, message }`, `Dat { sample, message }`,
`Unsupported`. Commands use `anyhow` for context.


## TUI module

`tui::run(initial_path)` sets up the terminal (raw mode, alternate screen),
runs the event loop and always restores the terminal, also on panic
(install a panic hook).

### Event loop

- `tokio::select!` over crossterm `EventStream`, a tick interval (for status
  messages / spinners) and a channel for background task results.
- Loading a `.dat` runs in `tokio::task::spawn_blocking` so the UI stays
  responsive; the footer shows a loading indicator.
- Redraw only when state changed or the terminal was resized.

### Layout

```
┌ sprcmtrd v0.1.0 ─────────────────── fault_01.cfg · SUBSTATION A · 1999 · 4.8 kHz ┐
│ Channels        │ IA [A]  ╭─╮   ╭─╮   ╭─╮                                         │
│ ▶ IA       A    │        ─╯ ╰─╮ │ ╰─╮ │ ╰──                                       │
│   IB       A    │ IB [A]  ...                                                     │
│   IC       A    │ VA [kV] ...                                                     │
│   VA       kV   │                                                                 │
│ ─ binary ─      │ TRIP    ▁▁▁▁▁▁▁▁████████████▁▁▁▁▁                               │
│   TRIP          │ CB_OPEN ▁▁▁▁▁▁▁▁▁▁▁▁▁████████████                               │
│   CB_OPEN       │        -20ms     0      20ms     40ms    cursor: 12.4 ms        │
├─────────────────┴─────────────────────────────────────────────────────────────────┤
│ o open  i info  +/- zoom  ←/→ pan  space toggle  ? help  q quit     loaded 2.1 MB │
└───────────────────────────────────────────────────────────────────────────────────┘
```

- **Header:** left: app name and version (big text only if terminal is ≥ 100 columns,
  otherwise one line); right: current file, station, revision, sample rate.
- **Sidebar:** channel list (analog, then binary) with unit; selected channels
  are drawn in the plot area. Can be hidden. When the channels don't fit, a
  scrollbar on the right border (as in the plot area) and the selected
  channel's position on the bottom border (` 12 / 40 `, channels only, the
  ` binary ` separator not counted).
- **Plot area:** analog line plots stacked vertically, binary status strips below,
  one shared time axis with a vertical cursor and trigger marker. Scrolls when
  the shown channels don't fit (see Plots).
- **Footer:** key hints for the current mode and status (loading, errors, cursor values).
- **Overlays:** file picker, info, help, configuration, phasors. Drawn on top
  of the main layout with a cleared background.
- **Phasors overlay** (`P`, binding `phasors`; toggles like `i`): the
  fundamental phasors of the shown analog channels over one cycle of
  `Recording::rms_seconds` ending at the cursor (the window of the RMS and
  harmonics views), on the side from `p`, from
  `analysis::harmonics::spectrum_fitted`. Title `Phasors at <cursor time>`.
  Top half: a phasor diagram (ratatui `Canvas`, braille, about square; axes and
  unit circle muted), one line from the origin per channel in its plot color
  with its id at the tip, each quantity (V, A, others) scaled to its largest,
  angles relative to the first channel with a fundamental. Beside it, as many
  of these sections as fit, the others scroll below (`↑` / `↓`, `Home` /
  `End`): a header line (`1 cycle at 50.000 Hz · angles to IA · primary`);
  `Fundamental` (`channel | unit | RMS | angle`, `-` without a value); per
  A/B/C group of the shown channels `Symmetrical components` (`+ - 0 -/+`, a
  component below 1e-6 of the largest as `0`); `Harmonics in % of the
  fundamental` (`channel | THD 2–max | 2 … 9`). Below an inner size of 60 × 16
  there is no diagram. `←` / `→`, `H` / `L` and `t` move the cursor with the
  overlay open, so it follows. Without a recording or a line frequency a footer
  message instead.
- **Small terminals:** minimum supported size 80×24. Below that, show a
  "terminal too small" message instead of a broken layout.

### Plots

- Analog: ratatui `Chart` with Braille markers. Each channel has its own Y axis
  scaled to its visible min/max; the unit is shown in the label.
- Binary: one-row status strip per channel (`▁` = 0, `█` = 1); states different
  from the normal state are highlighted.
- Downsampling: when there are more samples than horizontal cells, keep
  min and max per column (min/max decimation) so peaks are not lost.
- Zoom and pan act on the shared time axis for all channels at once.
- Height: analog plots share the rows the binary strips leave, at least 5 rows
  each. When the shown channels don't fit with that minimum, the channel rows
  scroll by whole channels (`PgUp` / `PgDn` one page; selecting a channel in the
  sidebar, also with the jump keys and `Home` / `End`, scrolls its plot into
  view). Rows too few for the next channel go to
  the analog plots on the page.
- View tabs: the left title of the plot block is a tab bar,
  ` w Plot │ r RMS │ f Harmonics │ z Impedance ┃ g Group `, then the current
  view's details after ` · ` (harmonic orders, scroll position, impedance
  window). Keys come from the keymap (bindings `waveform_view` `w`, `rms_view`,
  `harmonics_view`, `impedance_view`, `group_view`), muted. The current view is
  accent and reversed when the plot is focused, bold otherwise, in brackets with
  `--no-color` (`[RMS]`; `RMS-DC` without DC). Views the recording can't show
  (`PlotView::available`: no line frequency, no voltage and current groups) are
  muted and crossed out; their key still gives the footer message. The group
  toggle is muted when off, `[g Group]` in the accent when on, crossed out in
  the impedance view (`g` still switches it). Narrow title, dropped in this
  order until it fits beside the right title: the keys; the inactive names
  (only their keys, `w r [Harmonics] z ┃ g`); the harmonic orders not shown;
  the inactive tabs; the group toggle. The current view's name always stays,
  without brackets when alone. Without a recording the tabs are all muted,
  without details.
- `w` (`waveform_view`) shows the waveform from any view; `v` (`next_view`)
  opens the next view that can be shown (order of the tabs), wrapping to the
  waveform. `r` / `f` / `z` still toggle between their view and the waveform.
- While scrolling, the time axis (bottom row) and the block title (cursor time,
  window) stay fixed; a scrollbar on the right border and
  `channels 4–9 of 18` in the title show the position.
- Cursor: shows time and value of every visible channel at the cursor position.
- Impedance view (`z`, binding `impedance_view`): the plot area shows two R-X
  diagrams instead of the channel rows, `L-N (k0 = 0)` with A-N, B-N, C-N and
  `L-L` with A-B, B-C, C-A, side by side from 100 columns of plot area, else
  stacked; each with a title line (its R and X range in Ω) and a table of R, X,
  |Z| and φ of its loops at the cursor. Block title
  ` Impedance · <from> … <to> · primary Ω ` (the visible time window, which zoom
  and pan set); the time axis stays on the bottom row. The loops come from the
  voltage and current groups found by unit (`impedance::find_pair`, as the
  `impedance` command) and are computed as `impedance --trend` does: 1-cycle
  DFT at the line frequency ending at each point, k0 = 0
  (`impedance::trajectory`, `impedance::Loops` shared with the commands), so
  the cursor values equal `impedance --at`. Points: at most two per column of
  the wider diagram. A point is left out where the loop current is below 5 %
  of the loop's largest in the window (the table shows `-`). Both axes have
  the same Ω per dot; the range covers the points and the origin, with 5 %
  margin; R and X axes through the origin. Each trajectory has its loop name
  at its end (lower case) and at the cursor (reversed), and phase colors.
  Without a line frequency or the groups, the view can't be opened (footer);
  opening another recording without them goes back to the waveform.
- Grouping (`g`, binding `group_view`; off after start, kept when another file
  is opened): the analog rows become groups. A group is a three-phase group
  (`sequence::groups`: phases A, B, C of one circuit and unit) and its neutral
  (`sequence::neutral`: phase `N`, `E` or `G` of that circuit and unit), in that
  order; each other channel keeps its own row. A group row holds the group's
  shown channels (one shown: a normal row) and sits where its first shown
  member would be. All traces share the plot and its y range, each in its
  phase color and named (its phase, else its id) at its right end and at the
  cursor (reversed), moved sideways where names would share a cell. Gutter:
  the name (the common start of the ids and the phases, `I ABCN [A]`; ids when
  there is no common start), one line per trace with its value at the cursor
  (`B ▸ -3.226k`), and the range. A group row is at least 3 + members rows high
  (5 at least). Works in the waveform, RMS and harmonics views (`I ABCN h3
  [%]`); the group toggle in the title shows `[g Group]`. Footer: `grouped: 2 groups`, `one
  plot per channel`.
- The channel selected in the sidebar is marked in the plot area: its gutter
  name starts with `▶` and has the selection style (all its rows in the
  harmonics view; binary strips too).
- RMS view (`r`): analog plots show the sliding RMS instead of the samples, the
  block title says `RMS`, or `RMS-DC` with the DC part removed (`d`). The window is
  one cycle and ends at the sample, like `phasors` and `trend`, so a step shows up
  over the following cycle. The cycle is fitted to the signal: the last period
  between rising zero crossings of the strongest voltage with a signal, otherwise of
  the strongest current; the line frequency where no period can be measured or it
  is above 1.5 times the line frequency. No value (a gap) until a
  whole window fits, around a missing sample, or with fewer than 4 samples per
  window. With DC it is the true RMS, equal to `trend --rms` for the same window at
  the line frequency;
  without DC it is `sqrt(mean(v²) − mean(v)²)` over the window. The y axis starts at
  0, the gutter shows the RMS at the cursor. The view and the DC setting apply to
  all analog channels and stay when another file is opened. Binary strips, cursor,
  zoom, pan and the time axis don't change. Without a line frequency in the
  configuration the view stays on the waveform and the footer says why.
- Harmonics view (`f`, binding `harmonics_view`): one row per shown analog
  channel and harmonic order, title `Harmonics`. Orders 1 … 9 are switched with
  `1` … `9` (bindings `harmonic_1` … `harmonic_9`, only in this view; the help
  shows them on one line); at first only order 1. Order 1 is the RMS in the
  channel's unit (`IA h1 [A]`), orders 2 … 9 in % of the fundamental at the same
  point (`IA h3 [%]`). Each point is a DFT at h / T over the window of one cycle
  T ending at that sample, T as in the RMS view (fitted to the measured
  frequency); when T isn't a whole number of samples, the oldest sample counts
  by the part of its slot inside the window (`analysis::harmonics::sliding`).
  Only the drawn points are computed: one per braille dot column, every sample
  when fewer. Orders at or above half the sample rate (`harmonics::max_order`
  at the line frequency) are not shown and can't be switched on (footer note).
  No orders shown: a hint in the plot area. The block title lists the orders
  up to 9 below half the sample rate, the shown ones in brackets
  (`┃ g Group · [1] 2 [3] 4 5 6 7 8 9`); when that doesn't fit beside the
  cursor / window title, only the shown ones (`· 1 3`, see the view tabs). The y axis
  starts at 0. `r` and `f`
  each toggle between their view and the waveform; the order choice applies to
  all channels and stays when another file is opened. Without a line frequency
  the view can't be opened.
- Always show cursor time in milliseconds on the plot time axis
- Analog plots alternate background shades so neighbouring channels are easy to
  tell apart: 1st, 3rd, ... lighter, 2nd, 4th, ... darker (whole row, gutter
  included). One shade is the theme background, the other a subtle gray from the
  256-color palette (234 on dark, 254 on light). No shading with `--no-color`.

### Key bindings

| Key                 | Action                                   |
|---------------------|------------------------------------------|
| `q`, `Ctrl+c`       | Quit (closes overlay first if one is open) |
| `o`, `Ctrl+p`       | Open file picker                         |
| `i`                 | Toggle info overlay                      |
| `?`                 | Toggle help overlay                      |
| `Tab`               | Switch focus sidebar ↔ plot              |
| `↑`/`↓`, `k`/`j`    | Move selection in sidebar                |
| `Ctrl+↑`/`Ctrl+↓`, `K`/`J` | Move 10 channels in sidebar, scroll 10 lines in help and info |
| `Home`/`End`        | First / last channel in sidebar, top / bottom in help and info |
| `PgUp`/`PgDn`       | Scroll plots one page up / down          |
| `Space`             | Show / hide selected channel             |
| `a`                 | Show all / hide all channels             |
| `+`/`-`             | Zoom in / out (time)                     |
| `←`/`→`, `h`/`l`    | Move cursor; with `Shift` pan the view   |
| `0`                 | Reset zoom (show whole recording)        |
| `t`                 | Jump cursor to trigger                   |
| `p`                 | Toggle primary / secondary values        |
| `w`                 | Waveform (from any view)                 |
| `v`                 | Next view that can be shown              |
| `r`                 | Toggle waveform / sliding RMS            |
| `d`                 | RMS with / without DC                    |
| `f`                 | Toggle waveform / harmonics over time    |
| `1` … `9`           | Harmonics view: show / hide order 1 … 9  |
| `z`                 | Toggle waveform / impedance trajectories |
| `P`                 | Phasors overlay at the cursor            |
| `g`                 | Group phases / one plot per channel      |
| `T`                 | Next color theme (not saved)             |
| `Ctrl+,`, `c`       | Open configuration overlay               |
| `Esc`               | Close overlay                            |

Note: `Ctrl+Shift+P` is not used because most terminals cannot tell it apart from
`Ctrl+P`. Key bindings are defined in one table in `keys.rs` so footer hints and
help overlay are generated from it.

### File picker overlay

- Opens with `o` / `Ctrl+p`; starts in the directory of the current file (or `.`).
- Text input at top; list below: immediate subdirectories first (for navigation),
  then recordings from the directory **and all its subdirectories** (recursive by
  default, same rules as `list`: hidden directories and directory symlinks are
  skipped). Recordings are shown with their path relative to the picker directory.
- `Ctrl+r` toggles between recursive search and this directory only; the choice is
  kept when changing directories.
- `Ctrl+b` toggles between all recordings (default) and valid recordings only, the
  same check as `list --valid` (configuration and data load completely). The
  choice is kept when changing directories; the title shows `valid only` while it
  is on. Toggling restarts the scan, which then reads every `.dat` and is slower.
- Search: words separated by spaces; all must match, each in any field: `name`
  (relative path), `station`, `device`, `date` (start time as shown), `circuit`
  and `channel` (ids) of the analog and binary channels. Directories and
  unreadable recordings have only `name`. `"…"` makes one word of several (a
  missing closing quote is fine); a field's name and `:` before a word searches
  only there, any other prefix is text, a prefix without a word is ignored.
  Query and fields are compared in the same form: lower case, `ä ö ü ß` as
  `ae oe ue ss`, `_ - . / \ :` and spaces as one space, a space between a letter
  and a digit; a word matches if the field contains it. No file is read while
  typing. An empty query shows all entries in scan order.
- Order: directories first, then recordings by the rank of their worst word, the
  same rank in scan order: 1. at the start of a word in `name`, `station` or
  `device`; 2. elsewhere in these, or in `date`; 3. in `circuit` or `channel`.
  Results of a running scan are sorted in. The selection stays on its entry;
  until the user moves it, it stays on the first row. Changing the query goes
  back to the first row.
- Matched text is highlighted in the path, station and start time: accent and
  bold (`Theme::matched`), in directories underlined too, as they are in the
  accent already. Text that matches only in the converted form is highlighted as
  a whole column. The bottom line adds `· device: …`, `· circuit: …` or
  `· channel: …` for the selected entry when a word matched only there.
- Similar names, only when no entry matches: words of 5 letters or more may
  differ by one letter (wrong, missing, extra, or two swapped) from a word of
  `name`, `station`, `device` or `circuit`; other words must match as usual. The
  bottom line then says `no exact match · 3 similar`. The first exact match of
  a running scan replaces them.
- A query starting with `/` is a regex on the relative path (invalid regex shows
  an error in the overlay, list stays unchanged).
- Each row: file name, station, start time, #channels (from `.cfg` only).
- `↑`/`↓` select, `Ctrl+↑`/`Ctrl+↓` or `PgUp`/`PgDn` move 10 entries, `Home`/`End`
  go to the first and last entry, `Enter` open, `Backspace` on empty input goes to
  parent directory, `Esc` close. `J`/`K` type into the filter here.
- Bottom line: the selected entry's position, `12 / 512 entries`, or
  `12 / 340 · 512 entries` when the filter hides some (`none of 512 entries
  match` when it hides all). When the entries don't fit, a scrollbar in the
  table's rightmost column. Scrollbars (plot area, sidebar, picker) share
  `widgets::scrollbar`: track `│` in the border style, thumb `█` in the
  accent.
- Directory scan runs in the background; results appear as they arrive. Changing
  directory, toggling `Ctrl+r` / `Ctrl+b` or closing the picker cancels a running scan.
- Recursive search in subdirectories.

### Configuration overlay

- Opens with `c` or `Ctrl+,`, in the file picker (where `c` is text) with
  `Ctrl+e` or `Ctrl+,`; closing it then returns to the picker. Shows current configuration for theme and key bindings.
- `Esc` closes the overlay.
- Changes take effect immediately and are saved to the configuration file.
- Configuration file is located at `~/.config/sprcmtrd/config.toml`.
- If configuration file does not exist, it will be created with default values.

Layout (centered, 75 % × 85 %, title shows the configuration file path):

```
┌ Configuration · ~/.config/sprcmtrd/config.toml ─────────────────────────┐
│Appearance                                                               │
│  Theme           ◀ tokyonight ▶      own themes: ~/.config/sprcmtrd/them│
│                                                                         │
│Key bindings                                                             │
│  quit            q, Ctrl+c           Quit (closes an open overlay first)│
│▌ zoom_in         press a key…        Zoom in (time)                    ▐│
│  ...                                                                    │
│                                                                         │
│saved to ~/.config/sprcmtrd/config.toml                                  │
└─────────────────────────────────────────────────────────────────────────┘
```

- `↑`/`↓` (`k`/`j`) select a row; the list scrolls with the selection.
- Theme row: `←` previous, `→` / `Enter` / `Space` next theme; a broken theme
  file is skipped and its error shown in the bottom line.
- Binding row: `Enter` waits for the new key (`Esc` cancels) and replaces the
  action's keys with it; a key already used by another action is refused with a
  message. `Backspace` / `Delete` restores the default keys.
- The bottom line shows the result of the last change (saved, conflict, error) or
  a hint for the selected row.
- The file is rewritten with all settings (theme and every binding); comments in
  it are not kept. `--theme` and `--no-color` still override the saved theme.
- Without a configuration directory, changes apply for the session and the
  overlay says they are not saved.
- `Ctrl+,` cannot be sent by most terminals with the legacy key encoding. The TUI
  enables the kitty keyboard protocol (disambiguate escape codes) when the
  terminal supports it (kitty, WezTerm, foot, Ghostty, recent Alacritty) and
  turns it off again on exit and on panic. `c` opens the overlay in all terminals.

### Theme

- A theme is a TOML file. The built-in ones are compiled in from
  `src/theme/*.toml` of `sprcmtrd-core`: `dark`, `light` (the 16 ANSI colors, so they follow
  the terminal's color scheme; `plot_shades` use the 256-color palette),
  `atom-one-dark`, `nord`, `nord-night` (Nord on `#1b1e25`), `solarized-dark`
  and `tokyonight` (night variant), the latter with RGB colors, rounded borders
  and italic muted text. `sprcmtrd_core::theme` (shared with the desktop viewer, the `themes` command, the
  command output colors and completion) reads them; `tui::theme::Theme` holds
  the roles.
- User themes: `<name>.toml` in `themes/` next to the configuration file
  (`~/.config/sprcmtrd/themes/`, or next to `$SPRCMTRD_CONFIG`). A user file
  with a built-in name replaces that theme. Order (for `T`, the overlay and
  `themes`): the built-in ones as listed, then the other user themes by name.
- Format: `kind = "dark" | "light"`, optional `extends = "<theme>"`,
  `[colors]` with the roles (background, text, muted, border, accent,
  selection, `plot_shades[2]`, warning, error, trigger, cursor, `phase[4]`
  for A/B/C/N, `palette[8]` for channels without a phase) and `[style]` with
  `border = plain | rounded | thick | double` and the modifiers (`bold`,
  `italic`, `dim`, `underlined`, `reversed`) of title, accent, selection,
  warning, error, muted. A color is `"#rrggbb"`, an ANSI name (`light-red`), an
  index 0-255 or `reset`. Missing entries come from `extends` (naming the theme
  itself means the built-in one), else from the built-in theme of the `kind`.
  Unknown keys, bad colors and `extends` cycles are errors with the file.
- `--theme <name>` / `theme = "<name>"`; `auto` (default) picks `dark` unless
  `COLORFGBG` reports a light background. An unknown name is an error that
  lists the names. Only the chosen theme is read: a broken one is an error at
  start; `T` and the overlay skip it with a message.
- RGB colors are sent as they are when `COLORTERM` is `truecolor` / `24bit`,
  otherwise mapped to the nearest of the colors 16-255.
- `T` goes to the next theme (not saved). `--no-color` / `NO_COLOR` uses no
  colors, only modifiers (bold, reverse), with any theme.
- The font itself is the terminal's; themes set only modifiers and borders.
- Channel colors follow standard phase colors where the phase field is known
  (A/B/C/N), otherwise the palette in order.

## Desktop viewer

`sprcmtrd-egui [PATH]` shows in a window what the TUI shows, with the mouse
(egui). `PATH` is a recording or a directory, which opens the file picker;
without it the current directory. `--theme` and `--secondary` as in
`sprcmtrd`. A path that can't be opened shows in the status line; the window
still opens.

- **Layout:** toolbar, channel list with checkboxes, plots, status line. A button
  that can't be used is off and its tooltip says why. Info, phasors, themes
  and help are windows that can stay open; the phasors follow the cursor.
- **Plots:** a row per analog channel or group, then the binary strips; the
  time axis stays at the bottom. Rows share the height, or scroll when they
  don't fit. Rows out of view are not computed, and lines only again when the
  time window or what is shown changes.
- **Mouse** over the plots and the time axis: click and drag move the cursor,
  `Ctrl` + wheel zooms around the pointer, `Shift` + wheel or drag pans,
  a double click shows the whole recording, the wheel scrolls. A file dropped
  on the window opens.
- **Keys:** the defaults of the TUI (see [Key bindings](#key-bindings)); `[keys]`
  of `config.toml` is not used. `q` and `Esc` close the window opened last, `q`
  quits when none is open. `Tab` chooses whether up and down select channels or
  zoom.
- **File picker:** the search, order and highlights of the TUI's.
- **Themes:** the same, also the user's, without modifiers and border lines.
  Terminal colors (ANSI names, indexes) have fixed RGB values, `reset` is the
  default of the `kind`. `auto` follows the system. `theme` is read from
  `config.toml`, which the window never writes: a theme chosen there
  lasts for the session.
- **Loading and scanning** run in threads; a newer request replaces a running
  one. Messages stay in the status line for 5 s.
- Needs Rust 1.95 and OpenGL. No screen reader support (the libraries for it
  are unmaintained). Not on crates.io.

## Command module

`command::Command` (from `args.rs`) has an `async fn run(self) -> anyhow::Result<()>`
that dispatches to `info::run`, `list::run`, `view::run`, or `tui::run` when no
subcommand is given. CLI commands do synchronous work; only the TUI needs the
async runtime.

### Completions

* Supports bash, zsh, fish, PowerShell and elvish; see the `completions`
  command for the dynamic completion of recordings.


## Configuration

Use configuration file at `~/.config/sprcmtrd/config.toml` for theme and key bindings;
user themes are in `~/.config/sprcmtrd/themes/`.

## Logging

* Write log in files if running in TUI mode.


## Dependencies

| Crate                 | Use                          |
|-----------------------|------------------------------|
| `ratatui`, `crossterm` (with `event-stream`) | TUI       |
| `tokio`               | runtime, `select!`, `spawn_blocking` |
| `futures`             | `StreamExt` for `EventStream` |
| `clap` (derive)       | argument parsing             |
| `jiff` (no default features; `std`, `serde`) | dates and times of a recording (civil, no time zone); `chrono` until 1.0, unmaintained |
| `thiserror`, `anyhow` | errors                       |
| `regex`               | file picker / list filter    |
| `serde`, `serde_json` | `info --json`                |
| `memmap2`             | large `.dat` files (optional)|
| `tracing`, `tracing-subscriber` | logging to file (never to the TUI screen) |
| `textplots`              | plotting in the terminal       |
| `toml`                | themes (library), configuration |
| `eframe` (no default features), `egui_plot` | desktop viewer: window, plots; without `accesskit`, its dependencies are unmaintained |
| `egui_kittest`        | tests of the desktop viewer    |

## Testing

- Unit tests for the `.cfg` parser for each revision, including malformed lines.
- Unit tests for the `.dat` reader for each data format, missing values and
  multiple sample rates.
- Sample files in `tests/data/` (small, generated or public examples with a known license).
- Integration tests for `info`, `list`, `view` with `assert_cmd` and snapshot
  tests (`insta`) of the output.
- TUI rendering tests with ratatui `TestBackend` and snapshot tests of the buffer.
- The desktop viewer is driven with keys and the mouse without a screen
  (`egui_kittest`).
- Performance check: open a 100 MB `BINARY` file and show the first frame in < 2 s.

## Milestones

1. **Parser:** `.cfg` + `.dat` (1999, ASCII + BINARY), `info` command.
2. **Discovery:** `list` command, sibling file detection.
3. **Plots:** `view` command with off-screen ratatui rendering.
4. **TUI:** layout, channel list, plots, zoom/pan/cursor, help.
5. **TUI extras:** file picker, info overlay, themes.
6. **Full standard:** 1991 and 2013 revisions, BINARY32, FLOAT32, `.cff`.

## Open questions

- Should `view` support exporting plots (SVG/PNG) or stay text-only?
- Should time windows accept sample numbers in addition to milliseconds?

[ratatui]: https://ratatui.rs
[clap]: https://docs.rs/clap
