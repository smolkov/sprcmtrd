# sprcmtrd

[![CI](https://github.com/smolkov/sprcmtrd/actions/workflows/ci.yml/badge.svg)](https://github.com/smolkov/sprcmtrd/actions/workflows/ci.yml)

A terminal viewer for COMTRADE recordings (IEEE C37.111 / IEC 60255-24), the
standard format for oscillography and status data recorded by protection relays
and disturbance recorders during power system faults.

`sprcmtrd` has two faces:

- **An interactive TUI** to browse recordings and inspect analog channels as
  line plots and binary channels as status strips, with zoom, pan and a cursor.
- **CLI commands** (`info`, `list`, `check`, `view`, `events`, `fault`, `dc-offset`, `stats`, `phasors`, `trend`, `frequency`, `harmonics`, `impedance`, `locate`, `compare`, `power`, `export`, `cut`, `convert`) that print to stdout and can be used
  in scripts and over SSH.

The full documentation is the book at (source in [`docs/`](docs/), mdBook; locally `mdbook serve docs --open`).

## Features

- COMTRADE revisions **1991, 1999 and 2013**
- Data formats **ASCII, BINARY, BINARY32 and FLOAT32**, and the 2013 single-file
  **`.cff`** format
- `.hdr` and `.inf` content shown with the recording
- Scaling (`a * raw + b`) with primary / secondary conversion
- Multiple sample rates, timestamp based recordings, missing samples shown as gaps
- Time relative to the trigger (or absolute time of day)
- Large files: a 100 MB `.dat` opens in well under a second (memory mapped,
  min/max decimation for plotting so peaks are never lost)
- Color themes (dark, light, Atom One Dark, Nord, Solarized Dark, Tokyo Night, your own TOML files) and no-color; configurable key bindings

## Installation

Each [GitHub release](https://github.com/smolkov/sprcmtrd/releases) has
prebuilt binaries for Linux (x86_64, aarch64), macOS (Intel, Apple Silicon) and
Windows (x86_64), Debian packages for Linux, and a `SHA256SUMS` file to verify
them (`sha256sum --check --ignore-missing SHA256SUMS`).

The checksums only show that a download is complete. To check that a file
was built by this repository's release workflow, verify its build
provenance with the GitHub CLI (releases from 1.0.1 on):

```sh
gh attestation verify sprcmtrd_1.1.1-1_amd64.deb --repo smolkov/sprcmtrd
```

**Debian / Ubuntu:** the package installs the binary, the documentation and
tab completion for bash, zsh and fish:

```sh
sudo apt install ./sprcmtrd_1.1.1-1_amd64.deb     # arm64 for aarch64
```

**With Cargo** (Rust 1.88 or newer), from the repository or a checkout:

```sh
cargo install --git https://github.com/smolkov/sprcmtrd --locked sprcmtrd
cargo install --path crates/sprcmtrd --locked
```

or build and run from the repository:

```sh
cargo build --release
./target/release/sprcmtrd
```

**Desktop viewer:** `sprcmtrd-egui` shows recordings in a window. It is in its
own archive, `sprcmtrd-egui-vX.Y.Z-…`, or with Cargo (Rust 1.95 or newer):

```sh
cargo install --git https://github.com/smolkov/sprcmtrd --locked sprcmtrd-egui
```

## Usage

```
sprcmtrd                    # TUI, file picker in the current directory
sprcmtrd PATH               # TUI with PATH opened (recording file or directory)
sprcmtrd info FILE          # summary of a recording
sprcmtrd list [DIR]         # recordings in DIR and its subdirectories
sprcmtrd view FILE          # summary and plots printed to stdout
sprcmtrd check PATH         # validate recordings (exit code 4 on errors)
sprcmtrd events FILE        # timeline of binary channel changes
sprcmtrd fault FILE         # fault summary: inception, phases, operate times
sprcmtrd dc-offset FILE     # DC offset of the fault current, τ, X/R
sprcmtrd stats FILE         # min, max, mean, RMS, peak; binary changes
sprcmtrd phasors FILE       # phasors and symmetrical components at a time
sprcmtrd trend FILE         # the same over time, cycle by cycle
sprcmtrd frequency FILE     # system frequency and its rate of change
sprcmtrd harmonics FILE     # harmonic spectrum and THD at a time
sprcmtrd impedance FILE     # apparent impedance of the fault loops
sprcmtrd locate FILE ...    # distance to the fault (line data needed)
sprcmtrd compare A B        # two recordings of one event side by side
sprcmtrd power FILE         # active, reactive power and power factor
sprcmtrd export FILE        # samples as CSV or JSON
sprcmtrd cut FILE -o OUT    # time window / channels as a new recording
sprcmtrd convert FILE -o OUT  # other revision, data format or .cff
sprcmtrd completions SHELL  # tab-completion script for your shell
sprcmtrd themes             # color themes of the viewer
```

`FILE` can be any file of a recording: `fault.cfg`, `fault.dat`, `fault.cff`, …
The other files of the recording are found by name.

Global options:

| Option                        | Meaning                                              |
|-------------------------------|------------------------------------------------------|
| `--theme NAME`                | Color theme: `auto` (default, dark or light from `COLORFGBG`) or a name from `sprcmtrd themes` |
| `--secondary`                 | Show analog values on the secondary side             |
| `--no-color`                  | No colors (also set by the `NO_COLOR` variable)      |
| `-v`, `-vv`, `-vvv`           | More log output                                      |

### `info`

```sh
sprcmtrd info tests/data/fault_2013.dat
sprcmtrd info --json tests/data/combined_2013.cff | jq .config.analog
```

Prints station, device, revision, data format, start and trigger time, duration,
sample rates, the analog and binary channel tables, and the `.hdr` / `.inf`
content (`--no-extra` skips it). `--json` prints the same data as JSON. Only the
configuration is read, so `info` is fast even for large recordings.

### `list`

```sh
sprcmtrd list tests/data --sort name
```

```
file                    station       rev   format    start                duration  rate   #A  #D  size      error
broken.cfg (!no data)   -             -     -         -                    -         -      -   -   -         cfg line 2: channel count 5 does not match 2A + 1D
combined_2013.cff       SUBSTATION A  2013  FLOAT32   2024-03-15 09:00:00  199.8 ms  4 kHz  4   4   21.4 kB
fault_1999.cfg          SUBSTATION A  1999  BINARY    2024-03-15 08:30:00  199.5 ms  2 kHz  4   4   7.2 kB
fault_2013.cfg          SUBSTATION B  2013  BINARY32  2026-10-20 14:00:00  2.000 s   2 kHz  8   10  168.0 kB
old_1991.cfg            SUBSTATION A  1991  ASCII     1994-03-15 08:30:00  99.00 ms  1 kHz  4   4   3.4 kB
reclose_1999_ascii.cfg  SUBSTATION C  1999  ASCII     2026-10-20 15:30:00  4.000 s   1 kHz  6   6   173.0 kB
```

- Subdirectories are searched by default; `--no-recursive` searches only `DIR`.
  Hidden directories and symbolic links to directories are skipped.
- `--filter REGEX` keeps recordings whose file name matches.
- Search by content:
  - `--station REGEX`: station name, ignoring case.
  - `--since DATE` / `--until DATE`: start time, e.g. `2024-03-15` or
    `2024-03-15 08:30`; a date alone is the whole day.
  - `--min-duration` / `--max-duration`: e.g. `500ms`, `2s`, `1min`.

  ```sh
  sprcmtrd list /data/recorder --station "line 4" --since 2026-10-01 --min-duration 1s
  ```

  Recordings that can't be parsed are left out when one of these is set.
- In a terminal, recordings are printed as they are found, with a spinner
  showing the progress of the search. `--sort time|name|size` prints a sorted
  table when the search is done instead. Piped output is always a table sorted
  by start time (or `--sort`), without spinner.
- Recordings that cannot be parsed are listed with the error instead of being
  dropped; a configuration without data file is marked `(!no data)`.
- `--valid` shows only recordings that load completely (configuration and data),
  hiding broken ones. It reads every data file, so it is slower.

### `view`

```sh
sprcmtrd view tests/data/fault_2013.cfg --channels IB,TRIP_B,CB_CLOSED \
    --from -20 --to 120 --width 72 --height 4
```

```
A2 IB [A]
        ⢈   ⡰⠋⠳⡀     ⡠⠲⡄      ⡠⢄      ⢀⢤⡀      ⢀⣀             7.244k
        ⠠  ⢠⠃  ⢣    ⡰⠁ ⠘⡄    ⡜  ⢣    ⢠⠊ ⠸⡀    ⢰⠁⠈⢣
⠤⠤⠤⠴⠲⠒⠶⠤⢴⠄⡠⠃⠄⠠ ⠄⢧ ⠄⡰⠁⠄⠠ ⠵⡠ ⠄⡸ ⠄⠠ ⡇⠠ ⢄⠮ ⠄⠠⢱⠄⠠ ⢤⠣ ⠄⠨⢆⡤⠤⠤⠤⠤⠤⠤⠤⠤⠄
        ⢈⠑⠁     ⠈⠢⠴⠃     ⠣⣀⡔⠁    ⠘⢆⢀⠎     ⠣⡀⣠⠃    ⠈⡇
                                   ⠁       ⠉⠁                 -4.602k
-20.0 ms                                            120.0 ms

▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▌████████████████████████▌ D5 TRIP_B
███████████████████████████████████████████████████▌▁▁▁▁▁▁▁▁ D7 CB_CLOSED
```

| Option                | Meaning                                                              |
|-----------------------|----------------------------------------------------------------------|
| `--channels LIST`     | Comma separated: analog index or id (`3`, `IA`), binary `d2` or id (`TRIP`). Default: all |
| `--from MS`, `--to MS`| Time window in ms relative to the trigger                            |
| `--width COLS`        | Plot width (default: terminal width, 100 when not a terminal)        |
| `--height ROWS`       | Height of each analog plot (default 10)                              |

### `check`

```sh
sprcmtrd check tests/data
```

```
status     file                      channel  finding
✗ ERROR    broken.cfg                         cfg line 2: channel count 5 does not match 2A + 1D
✓ OK       combined_2013.cff
✓ OK       fault_1999.cfg
✓ OK       fault_2013.cfg
✓ OK       fault_2013_uppercase.cfg
! WARNING  old_1991.cfg              A1 IA    1 missing value (first at sample 51)
✓ OK       reclose_1999_ascii.cfg
✓ OK       test_ascii.cff
✓ OK       test_ascii_uppercase.CFF

9 recordings: 7 ok, 1 with warnings, 1 with errors
```

- A recording file, or a directory (all recordings in it and below,
  `--no-recursive` for the directory only).
- **error**: can't be read correctly (configuration, missing or wrong-sized
  data file, sample count). **warning**: missing values, values at or beyond
  the declared min/max (clipped?), times out of order, missing units, unusable
  ratios, channel numbering, duplicate ids, trigger outside the recording,
  control characters in names (replaced with `�`).
  **note**: unusual unit or line frequency.
- Exit code **4** when a recording has an error (`--strict`: also a warning),
  otherwise 0, so it can guard scripts and CI jobs. `--json` for details.
- In a terminal the status is colored: OK cyan (blue on light backgrounds),
  warnings yellow (magenta), errors bold red. Color is only an extra: the
  symbols and words carry the meaning, so it reads in black and white and for
  color blind readers. `--no-color` / `NO_COLOR` turn it off, `--theme light`
  (or any theme for light backgrounds) picks colors for light backgrounds.

### `events`

```sh
sprcmtrd events tests/data/fault_2013.cfg
```

```
File     tests/data/fault_2013.cfg
Window   -0.500 s .. +1.500 s (4001 samples)
Trigger  2026-10-20 14:00:00.500000

time      Δ         absolute                    channel       change
0.000 s             2026-10-20 14:00:00.500000  trigger
+0.010 s  +0.010 s  2026-10-20 14:00:00.510000  D2 START_B    0 → 1
+0.060 s  +0.050 s  2026-10-20 14:00:00.560000  D5 TRIP_B     0 → 1
+0.100 s  +0.040 s  2026-10-20 14:00:00.600000  D2 START_B    1 → 0
+0.100 s  +0.000 s  2026-10-20 14:00:00.600000  D7 CB_CLOSED  1 → 0
+0.120 s  +0.020 s  2026-10-20 14:00:00.620000  D5 TRIP_B     1 → 0
+0.850 s  +0.730 s  2026-10-20 14:00:01.350000  D8 RECLOSE    0 → 1
+0.900 s  +0.050 s  2026-10-20 14:00:01.400000  D7 CB_CLOSED  0 → 1
+0.950 s  +0.050 s  2026-10-20 14:00:01.450000  D8 RECLOSE    1 → 0

8 changes in 10 binary channels
```

- One row per change of a binary channel: time relative to the trigger, `Δ`
  since the previous row (operate times), time of day, channel and change. The
  trigger is a row of its own.
- `--channels` (binary channels), `--from` / `--to` as in `view`; `--json` for
  scripts.

### `fault`

```sh
sprcmtrd fault tests/data/fault_1999.cfg
```

A phase A to ground fault: inception, faulted phases, how long the current
flowed, and the operate times of the protection and the breaker from the
inception.

```
File       tests/data/fault_1999.cfg
Currents   IA IB IC [A]
Values     primary, RMS of the fundamental at 50 Hz
Inception  +0.5 ms (2024-03-15 08:30:00.060500), sample 122
Fault      A-N
Duration   59.5 ms, current interrupted at +60.0 ms

phase           pre-fault [A]  fault [A]  ΔI [A]  peak [A]  peak at
A      faulted  282.8          2.828k     2.546k  4.000k    +5.0 ms
B               282.8          282.8      0.000   399.4     +1.5 ms
C               282.8          282.8      0.000   399.4     +8.5 ms
3I0    ground   27.94m         2.546k     2.546k

Operate times from inception
event                since inception  time      channel
start                -0.5 ms          0.0 ms    D1 START
inception            +0.0 ms          +0.5 ms
trip                 +19.5 ms         +20.0 ms  D2 TRIP
breaker open         +59.5 ms         +60.0 ms  D3 CB_OPEN
current interrupted  +59.5 ms         +60.0 ms
```

- Inception is where a current departs from the cycle before it; the faulted
  phases come from the change of the phasors against the pre-fault cycle, so
  load current doesn't count. Only the first fault is analysed (`--from` for
  a later one).
- Currents (and voltages, if any) are found by unit, start, trip and breaker
  channels by name; `--current`, `--voltage`, `--start`, `--trip` and
  `--breaker` choose them. `--json` for scripts.

### `dc-offset`

```sh
sprcmtrd dc-offset tests/data/fault_2013.cfg
```

```
File      tests/data/fault_2013.cfg
Currents  IA IB IC [A]
Values    primary
Fault     B-N at 0.000 s, interrupted at +0.100 s
Fit       0.00 ms .. 59.50 ms (3 cycles, 120 samples, 50 Hz)

phase           DC [A]  DC %    τ        X/R   AC RMS [A]  peak [A]  peak at   fit error
A               0.000   0.0 %   -        -     318.2       450.0     +0.005 s  0.0 %
B      faulted  3.000k  60.0 %  40.0 ms  12.6  3.536k      7.244k    +0.011 s  0.0 %
C               0.000   0.0 %   -        -     318.2       449.4     +0.008 s  0.0 %

DC at inception in % of the AC peak; τ only for a DC part of at least 5 %.
```

- Each phase current is fitted from inception over 3 cycles (`--cycles`,
  cut at the interruption) as a sine plus D·e^(−t/τ): the DC part at
  inception, its time constant τ and X/R = ω·τ, for CT dimensioning and
  breaker duty.
- τ only for a DC part of at least 5 % of the AC peak; a large fit error
  means the model doesn't fit (CT saturation, arc).
- The fault is found as in `fault`; `--current`, `--from` / `--to`,
  `--json` as there.

### `impedance`

```sh
sprcmtrd impedance tests/data/fault_2013.cfg --at 40
```

During the phase B to ground fault, the B-N loop drops from the load
impedance (about 200 Ω) to about 5 Ω; the healthy loops stay at the load.

```
File          tests/data/fault_2013.cfg
Window        20.50 ms .. 40.00 ms (1 cycle, 40 samples, 50 Hz)
Channels      VA VB VC [kV] · IA IB IC [A]
Compensation  none (k0 = 0; give the line's k0 with --k0)
Values        primary Ω

loop  V [kV]  I [A]   R [Ω]  X [Ω]    |Z| [Ω]  φ
A-N   63.50   318.2   199.6  0.000    199.6    0.0°
B-N   17.68   3.458k  5.108  -204.5m  5.112    -2.3°
C-N   63.50   318.2   199.6  0.000    199.6    0.0°
A-B   73.94   3.617k  14.23  -14.67   20.44    -45.9°
B-C   73.94   3.638k  15.22  13.47    20.32    41.5°
C-A   110.0   551.1   199.6  0.000    199.6    0.0°
```

- The six loops a distance relay measures: A-N, B-N, C-N as V / (I + k0·3I0)
  and A-B, B-C, C-A as (V₁ − V₂) / (I₁ − I₂), in Ω primary (`--secondary` for
  secondary). Give the line's residual compensation with `--k0 0.8@-5`.
- Voltage and current channels are found by unit; `--voltage VA,VB,VC
  --current IA,IB,IC` chooses them. `--loops BN,BC` limits the loops.
- `--trend` gives R and X per loop over time (`--from`, `--to`, `--step`), to
  compare with the relay's zones; `--format csv` or `json` for other tools.

### `locate`

```sh
sprcmtrd locate tests/data/reclose_1999_ascii.cfg --z1 0.03+j0.4 --length 40
```

The distance to the fault from this line end, from the faulted loop and the
line data (Ω/km primary, as `R+jX` or `MAG@ANGLE`; `--z0` for ground faults).

```
File      tests/data/reclose_1999_ascii.cfg
Channels  VA VB VC [kV] · IA IB IC [A]
Line      z1 0.0300+j0.4000 Ω/km, 40 km, primary
Fault     A-B at 0.000 s
Window    20.00 ms .. 39.00 ms (1 cycle, 20 samples, 50 Hz)
Loop      A-B: V 70.17kV, I 5.977kA, Z -1.234+j11.67 Ω

method     distance  of line  note
reactance  29.19 km  73.0 %
Takagi     28.81 km  72.0 %
```

- The reactance method is exact for a bolted fault; Takagi uses the change of
  the current against the pre-fault cycle, so fault resistance under load
  doesn't shift the result. Results off the line are noted, not clamped.
- `--loop`, `--at` and `--cycles` choose the loop and window; `--json` for
  scripts.

### `compare`

```sh
sprcmtrd compare end_a.cfg end_b.cfg --at 40 --differential
```

Both ends of a line during a phase A fault on it: B's relay triggered 12 ms
later and records in kA at 2 kHz. Phase A is fed from both ends, so its
differential current is large; B and C carry load through the line.

```
A          end_a.cfg (end_a)
B          end_b.cfg (end_b)
Alignment  absolute time: B's trigger at +12.00 ms in A's time
Window     21.00 ms .. 40.00 ms in A (1 cycle, 20 samples, 50 Hz); 8.50 ms .. 28.00 ms in B (40 samples)
Values     primary; RMS, angles relative to A IA

A   B   unit  A       B       B/A    angle A  angle B  B − A
IA  IA  A     2.828k  1.414k  0.500  0.0°     5.0°     5.0°
IB  IB  A     353.6   353.6   1.000  -60.0°   120.0°   180.0°
IC  IC  A     353.6   353.6   1.000  180.0°   0.0°     180.0°

Differential: A IA IB IC · B IA IB IC, both measured into the line
phase  I A [A]  I B [A]  I diff [A]  I restraint [A]  diff / restraint
A      2.828k   1.414k   4.239k      2.121k           199.8 %
B      353.6    353.6    0.000       353.6            0.0 %
C      353.6    353.6    0.000       353.6            0.0 %
```

- Channels with the same id are paired (`--pair IA=IL1,…` for other
  names, `--channels` to limit); V/kV and A/kA are scaled to A's unit.
- `--align time` (default) uses the absolute trigger times, `trigger` puts
  both triggers at 0, `fault` aligns the fault inceptions (unsynchronized
  clocks); `--shift` adds an offset. B's angles are turned into A's time.
- `--differential` with both currents into the line (`--invert-b` otherwise).
- `--trend` shows the ratios, angle differences and the differential current
  cycle by cycle over `--from` / `--to`; `--plot` draws A above B per pair on
  the same scale, B shifted into A's time, and `--difference` adds B − A on
  its own scale. `--format csv` (with `--trend`) or
  `json` for other tools.

### `power`

```sh
sprcmtrd power tests/data/fault_2013.cfg --at 40
```

Active, reactive and apparent power and power factor per phase and in total.
Before the fault the line carries 60.6 MW; during the phase B to ground fault
phase B carries the fault current. `--trend` shows the power over time.

```
File        tests/data/fault_2013.cfg
Window      20.50 ms .. 40.00 ms (1 cycle, 40 samples, 50 Hz)
Channels    VA VB VC [kV] · IA IB IC [A]
Values      primary W, var, VA
Convention  P > 0 flows as the currents are measured, Q > 0 inductive

phase  V [kV]  I [A]   P [W]   Q [var]  S [VA]  PF
A      63.50   318.2   20.21M  0.000    20.21M  1.000
B      17.68   3.458k  61.09M  -2.445M  61.13M  0.999 lead
C      63.50   318.2   20.20M  0.000    20.20M  1.000
total                  101.5M  -2.445M  101.5M  1.000 lead

Flow: forward, 101.5M W as the currents are measured
```

### `harmonics`

```sh
sprcmtrd harmonics tests/data/fault_2013.cfg --at 40 \
    --channels IA,IB,IC --max-order 7
```

During the fault, phase B carries a decaying DC offset (29 % of the
fundamental), which also shows as small harmonics; phases A and C are pure
sines.

```
File    tests/data/fault_2013.cfg
Window  20.50 ms .. 40.00 ms (1 cycle, 40 samples, 50.000 Hz measured from VA)
Orders  up to 7
Values  primary; DC and harmonics in % of the fundamental

order        IA [A]  IB [A]  IC [A]
fundamental  318.2   3.458k  318.2
DC           0.0 %   29.1 %  0.0 %
2            0.0 %   2.3 %   0.0 %
3            0.0 %   1.6 %   0.0 %
4            0.0 %   1.2 %   0.0 %
5            0.0 %   1.0 %   0.0 %
6            0.0 %   0.8 %   0.0 %
7            0.0 %   0.7 %   0.0 %
THD 2–7      0.0 %   3.4 %   0.0 %
```

- The spectrum of the window of `--cycles` cycles (default 1) ending at `--at`
  ms after the trigger, like `phasors`: the fundamental (RMS), DC and each
  harmonic in % of the fundamental, and the THD over the orders shown.
- The window is fitted to the frequency measured at `--at` on the strongest
  voltage (else current), as in the TUI harmonics view: at 55 Hz a fixed 50 Hz
  window shows the fundamental as a false 2nd harmonic of several %.
  `--frequency` gives a fixed window of whole cycles of that frequency.
- Orders up to `--max-order` (default 50), at most below half the sample rate.
  `--angles` adds the harmonic angles, `--json` full values.

### `trend`

```sh
sprcmtrd trend tests/data/fault_2013.cfg --from -20 --to 60 --channels IA,IB,IC
```

The table shows the currents cycle by cycle: balanced before the trigger, then
phase B rising to 3.4 kA, with equal negative and zero sequence current.

```
File       tests/data/fault_2013.cfg
Window     1 cycle (40 samples) at 50 Hz, every 1 cycle (5 rows)
Reference  A1 IA (angles)
Frequency  V+ (VA VB VC)
Values     primary, RMS of the fundamental

time       f [Hz]  IA [A]  IB [A]  IC [A]  I+ [A]  I- [A]  I0 [A]  I-/+
-20.00 ms  50.000  318.2   318.2   318.2   318.2   0.000   0.000   0.0 %
0.00 ms    49.958  318.2   347.4   318.2   327.8   11.08   11.08   3.4 %
20.00 ms   50.041  318.2   3.411k  318.2   1.349k  1.031k  1.031k  76.5 %
40.00 ms   50.000  318.2   3.458k  318.2   1.365k  1.047k  1.047k  76.7 %
60.00 ms   50.000  318.2   3.488k  318.2   1.375k  1.057k  1.057k  76.9 %
```

- One row per `--step` (default 1 cycle; `10ms` for a time), each the window
  of `--cycles` cycles ending there, like `phasors` at one moment.
- The frequency comes from the whole recording, not only the shown channels:
  the positive sequence of the strongest voltage group, where it has a signal,
  else of the strongest current group, else the strongest single voltage or
  current. The `Frequency` line names the sources used; when it changes
  within the table, a column `f from` shows it per row. `--frequency-from`
  measures one channel instead. Short excursions around the fault inception
  and the breaker opening are real: the phase jumps there.
- Columns: frequency, the fundamental (RMS) of each channel (`--angles` adds
  angles, `--rms` the true RMS with harmonics and DC), and for each A/B/C group
  the positive `+`, negative `-` and zero `0` sequence and the unbalance `-/+`
  (negative / positive in %), named after the common start of the group's ids
  (`iL1 iL2 iL3` → `iL+ iL- iL0 iL-/+`). In CSV: `iL_pos_A`, `iL_neg_A`,
  `iL_zero_A`, `iL_unbalance_pct`.
- `--format csv` or `json` for spreadsheets and scripts.

### `frequency`

```sh
sprcmtrd frequency tests/data/reclose_1999_ascii.cfg --from -60 --to 120
```

The positive sequence of the voltages through the fault: it stays within a few
mHz of 50 Hz, where the zero crossings of phase A alone (`--method crossings`)
show the phase jump at the inception as an excursion to 52.3 Hz. After the
breaker opens there is no signal left to measure.

```
File       tests/data/reclose_1999_ascii.cfg
Source     V+ (VA VB VC)
Method     phasor over 1 cycle (20 samples), every 1 cycle (10 rows)
Nominal    50 Hz
Frequency  min 49.987 Hz at 0.0 ms, max 50.021 Hz at 80.0 ms, mean 50.003 Hz
ROCOF      largest +1.300 Hz/s at 20.0 ms

time      f [Hz]  Δf [Hz]  df/dt [Hz/s]
-60.0 ms  50.000  0.000    0.000
-40.0 ms  50.000  0.000    0.000
-20.0 ms  50.000  0.000    0.000
0.0 ms    49.987  -0.013   -0.656
20.0 ms   50.013  +0.013   +1.300
40.0 ms   50.000  0.000    -0.644
60.0 ms   50.000  0.000    0.000
80.0 ms   50.021  +0.021   +1.027
100.0 ms  -       -        -
120.0 ms  -       -        -
```

- `--method phasor` (default): the turn of the fundamental phasor between two
  windows of `--cycles` cycles, as a relay measures it. Without `--channel` it
  measures, per row, the positive sequence of the voltages, else of the
  currents, else single channels, as `trend` does; `Source` lists the ones
  used and a column `f from` shows them per row when there is more than one.
- `--method crossings`: the frequency of the last `--cycles` periods between
  rising zero crossings of one channel, by default the strongest voltage.
- `--channel` measures one channel with either method. Until 1.0 the default
  was the zero crossings of the first voltage channel.
- `Δf` is the deviation from the nominal frequency, `df/dt` the rate of change
  (ROCOF) against the measurement of the cycles before.
- For frequency events (generator trips, islanding) measure over more cycles,
  e.g. `--cycles 5 --step 100ms`: the ROCOF of one cycle is noisy.
- `--format csv` or `json` for spreadsheets and scripts.

### `phasors`

```sh
sprcmtrd phasors tests/data/fault_2013.cfg --at 40 --channels IA,IB,IC,VA,VB,VC --reference VA
```

```
File       tests/data/fault_2013.cfg
Window     20.50 ms .. 40.00 ms (1 cycle, 40 samples, 50 Hz)
Reference  A5 VA
Values     primary, RMS

channel  unit  magnitude  angle
A1 IA    A     318.2      0.0°
A2 IB    A     3.458k     -117.7°
A3 IC    A     318.2      120.0°
A5 VA    kV    63.50      0.0°
A6 VB    kV    17.68      -120.0°
A7 VC    kV    63.50      120.0°

Symmetrical components
phases    circuit  unit  zero              positive       negative         unbalance
IA IB IC  LINE 4   A     1.047k ∠ -117.5°  1.365k ∠ 1.9°  1.047k ∠ 122.5°  76.7 %
VA VB VC  LINE 4   kV    15.27 ∠ 60.0°     48.22 ∠ 0.0°   15.27 ∠ -60.0°   31.7 %
```

- Phasors of the fundamental (line frequency of the recording, `--frequency`
  to override) over `--cycles` cycles (default 1) ending at `--at` ms after the
  trigger, as a relay sees them. RMS magnitudes, angles relative to
  `--reference` (default: the first channel).
- Symmetrical components (zero, positive, negative sequence and unbalance) for
  each A/B/C set of one circuit and unit. In the example the phase B to ground
  fault shows as equal zero and negative sequence currents.
- `--secondary` for secondary values, `--json` for full values. `phasor`
  works too.

### `stats`

```sh
sprcmtrd stats tests/data/fault_2013.cfg --channels IA,IB,VA,TRIP_B,CB_CLOSED
```

```
File    tests/data/fault_2013.cfg
Window  -0.500 s .. 1.500 s (4001 samples)
Values  primary

Analog channels
channel  unit  min      at        max     at        mean   rms    peak    at        missing
A1 IA    A     -450.0   -0.485 s  450.0   -0.495 s  0.000  246.4  450.0   -0.495 s  0
A2 IB    A     -4.602k  0.082 s   7.244k  0.011 s   55.31  862.2  7.244k  0.011 s   0
A5 VA    kV    -89.80   -0.485 s  89.80   -0.495 s  0.000  49.18  89.80   -0.495 s  0

Binary channels
channel       first  last  changes  first change  time set
D5 TRIP_B     0      0     2        0.060 s       0.060 s
D7 CB_CLOSED  1      1     2        0.100 s       1.200 s
```

- Analog: min and max with their time, mean, RMS over the window, peak (largest
  magnitude, with sign) and its time, missing samples (left out of the rest).
- Binary: first and last state, number of changes, first change, time set.
- `--channels`, `--from` / `--to` as in `view`; `--secondary` for secondary
  values; `--json` for full values. `stat` works too.

### `export`

```sh
sprcmtrd export tests/data/fault_1999.cfg --channels IA,IB,TRIP --from -1 --to 1
```

```
sample,time_ms,IA [A],IB [A],TRIP
119,-1,-123.6,-267.6,0
120,-0.5,-62.6,-310.8,0
121,0,0,-346.4,0
122,0.5,625.8,-373.4,0
123,1,1236,-391.2,0
```

| Option                 | Meaning                                                          |
|------------------------|------------------------------------------------------------------|
| `--format csv\|json`   | Default: `json` for an output file ending in `.json`, else `csv` |
| `--channels LIST`      | As in `view`. Default: all                                       |
| `--from MS`, `--to MS` | Time window in ms relative to the trigger                        |
| `--every N`            | Every Nth sample only (no filtering)                             |
| `--absolute`           | Date and time of day instead of ms relative to the trigger       |
| `-o`, `--output FILE`  | Write to FILE instead of stdout                                  |

Values are scaled (primary side, `--secondary` for secondary), binary channels
0/1, missing values empty (CSV) or `null` (JSON). JSON has one array per column
(`time_ms`, `sample`, and `values` of each channel), which loads directly into
pandas or numpy.

### `cut`

```sh
sprcmtrd cut tests/data/fault_2013.cfg --from -20 --to 100 --channels IA,IB,IC,TRIP_A,CB_CLOSED -o short.cfg
```

```
tests/data/fault_2013.cfg -> short.cfg (2013 BINARY32)
  kept samples 961..=1201 of 4001 (-20.0 ms .. 100.0 ms), 3 of 8 analog and 2 of 10 binary channels
  wrote short.cfg  362 B
  wrote short.dat  5.3 kB
  read back: 241 samples, 3 analog, 2 binary channels
```

- `--from` / `--to` (ms relative to the trigger) and `--channels` work as in
  `view`; without them everything is kept.
- The new recording has the source's revision and data format; times relative
  to the trigger stay the same. `NAME.cff` writes a combined 2013 file.
- Existing files are only replaced with `--force`, and never the source
  recording. To change revision or format too, run `convert` on the result.

### `convert`

```sh
sprcmtrd convert tests/data/combined_2013.cff -o fault.cfg --rev 1999 --format binary
```

```
tests/data/combined_2013.cff (2013 FLOAT32) -> fault.cfg (1999 BINARY)
  wrote fault.cfg  440 B
  wrote fault.dat  14.4 kB
  wrote fault.hdr  31 B
  wrote fault.inf  47 B
  note: revision 1999 has no time codes or leap second field; they are left out
  note: IA: rescaled to 16-bit integers, resolution 1.2207e-1 A
  ...
  read back: 800 samples, 4 analog, 4 binary channels
```

- The output name selects the layout: `NAME.cfg` writes `.cfg` + `.dat` (and
  `.hdr` / `.inf`), `NAME.cff` one combined file.
- `--format ascii|binary|binary32|float32` and `--rev 1991|1999|2013` default
  to the source's. BINARY32, FLOAT32 and `.cff` need revision 2013, which is
  then chosen automatically.
- Anything that loses information is printed as a `note:`: channels rescaled to
  fit 16- or 32-bit integers (with the new resolution), values rounded to
  32-bit floats, and fields an older revision cannot store.
- Existing files are only replaced with `--force`, and never the source
  recording. The result is read back before the command reports success.

### `completions`

Tab completion for **bash, zsh, fish, PowerShell** and elvish. On Tab the
shell asks `sprcmtrd`, which completes subcommands, options and option values,
and for the recording argument of `info`, `view`, `events`, `stats`, `export`,
`cut`, `convert` and the viewer: **COMTRADE recordings** (`.cfg` / `.cff`) in
the typed directory **and its subdirectories**, plus the subdirectories to step
into.

```
$ sprcmtrd view sta<Tab><Tab>
station_a/                     station_a/2024/fault_1999.cfg
station_b/                     station_b/combined_2013.cff
```

Load it on shell start (recommended, it then always matches the installed
version):

```sh
# bash: ~/.bashrc
source <(COMPLETE=bash sprcmtrd)
# zsh: ~/.zshrc, after compinit
source <(COMPLETE=zsh sprcmtrd)
# fish: ~/.config/fish/config.fish
COMPLETE=fish sprcmtrd | source
# PowerShell: $PROFILE
$env:COMPLETE = "powershell"; sprcmtrd | Out-String | Invoke-Expression; Remove-Item Env:\COMPLETE
```

Or write the script to a file with `sprcmtrd completions SHELL --output FILE`
(for example `~/.local/share/bash-completion/completions/sprcmtrd`); write it
again after updating `sprcmtrd`. Hidden directories are skipped (type `.` to
see them), and a Tab offers at most 500 recordings, so it stays quick in large
trees.

### `themes`

Lists the color themes of the viewer (built-in, then your files in
`~/.config/sprcmtrd/themes/`), with a broken file shown as `invalid` and its
error on stderr. `sprcmtrd themes --print NAME` writes a theme as a complete
file, a template for your own; see [Color themes](#color-themes).

### Exit codes

| Code | Meaning                                                 |
|------|---------------------------------------------------------|
| 0    | Success                                                 |
| 1    | Other error (bad filter, unknown channel…)              |
| 2    | Invalid command line arguments or options that can't be combined |
| 3    | File not found or not readable                          |
| 4    | Invalid or unsupported COMTRADE content, `check` failed |

## Interactive viewer

```
┌ Channels ──────┐┌ Plot ──────────────────────── cursor 2.0 ms · window 2.000 s ┐
│● IA           A││IA [A]         ...analog line plots...                       │
│● IB           A││▸ 2.828k                                                     │
│  ...           ││...                                                          │
│──── binary ────││TRIP_B        1 ▁▁▁▁▁▁▌██▌▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁ │
│● TRIP_B        ││CB_CLOSED     0 ██████▌▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▌██████████████████████ │
│● CB_CLOSED     ││               -0.500 s      T ▲ 2.0 ms     0.500 s   1.500 s│
└────────────────┘└─────────────────────────────────────────────────────────────┘
q quit  o open  i info  ? help  Space toggle  + zoom  ← cursor  Shift+← pan  c config
```

- **Header** (above the panels, not shown): program name and version, the
  file, station and device, revision, data format, sample rate and number of
  samples.
- **Sidebar:** channel list; `●` shown, `○` hidden. The first six analog channels
  and up to eight binary channels that change state are shown after loading.
  A long list shows a scrollbar and the selected channel's position
  (`12 / 40`) on the bottom border.
- **Plots:** one shared time axis for all channels. The gutter shows the channel,
  its value at the cursor and the visible value range. The channel selected in
  the sidebar is marked with `▶` in its plots. Binary states that differ from the
  channel's normal state are highlighted.
- **View tabs:** the plot's title lists the views as tabs with their keys,
  `w Plot │ r RMS │ f Harmonics │ z Impedance`, then the group toggle
  (`┃ g Group`, `[g Group]` when on) and the current view's details. The
  current view is highlighted (in brackets with `--no-color`); views the
  recording can't show are crossed out. `w` shows the waveform from any view,
  `v` goes to the next view that can be shown. When the title is narrow the
  keys go first, then the names of the other tabs (only their keys), then the
  harmonic orders that aren't shown, then the other tabs.
- **Grouping:** `g` draws the phases of a circuit and its neutral in one plot,
  for example IA, IB, IC and IN as `I ABCN [A]`, with one value line per trace in
  the gutter (`B ▸ -3.226k`). The traces share the y range; besides their phase
  color they are named at their right end and at the cursor. Only shown channels
  are grouped; the sidebar still shows and hides them one by one. Grouping works
  in the RMS and harmonics views too; `g` again gives one plot per channel.
- **RMS view:** `r` shows the sliding RMS instead of the samples, over one cycle
  ending at each sample, so a step shows up over the following cycle. The cycle is
  fitted to the measured frequency of the strongest voltage or current. `d` removes
  the DC part (title `RMS-DC`). There is a gap until a whole window fits.
- **Harmonics view:** `f` shows the harmonics over time: one row per channel and
  order, at first only the fundamental (`IA h1 [A]`, RMS). In this view `1` … `9`
  show and hide the orders 1 … 9; orders 2 and up are in % of the fundamental at
  the same moment (`IA h3 [%]`). The window is one cycle of the measured
  frequency, as in the RMS view, so the harmonics stay at whole multiples when
  the system runs off nominal (with a fixed 50 Hz window, a 55 Hz signal shows a
  false 2nd harmonic). The title lists the orders, the shown ones in brackets
  (`Harmonics [1] 2 [3] 4 …`; on a narrow terminal only the shown ones,
  `Harmonics 1 3`). Orders at or above half the sample rate can't be shown.
- **Impedance view:** `z` draws the apparent impedance of the fault loops as
  trajectories in the R-X plane: the phase-to-ground loops A-N, B-N, C-N
  (`L-N`, without residual compensation, k0 = 0) and the phase-to-phase loops
  A-B, B-C, C-A (`L-L`), side by side or, on a narrow terminal, stacked. The
  trajectories cover the visible time window, so zoom and pan (`+` / `-`,
  `H` / `L`, `0`) set the range. The cursor (`←` / `→`, `t`) marks each loop's
  point with its name (`A`, `BC`, …; lower case at the end of the trajectory),
  and the tables show R, X, |Z| and φ at the cursor, the same values as
  `sprcmtrd impedance --at`. Points with less than 5 % of the loop's largest
  current in the window (breaker open) are left out. Both axes have the same
  Ω per dot, so angles look right. It needs a voltage and a current A/B/C
  group (found by unit).
- **Phasors at the cursor:** `P` opens an overlay with the phasors of the
  shown analog channels over one cycle ending at the cursor (the window of the
  RMS and harmonics views, fitted to the measured frequency): a phasor diagram
  (voltages and currents each scaled to their largest, angles relative to the
  first channel), a table of RMS and angle, the symmetrical components of each
  A/B/C group, and per channel the THD and the orders 2 … 9 in % of the
  fundamental. It follows the cursor (`←` / `→`, `t`), `↑` / `↓` scroll it,
  `P` or `Esc` close it. It needs a line frequency.
- **Scrolling:** analog plots are at least 5 rows high. When the shown channels
  don't fit, the plots scroll (`PgUp` / `PgDn`, or select a channel in the
  sidebar); a scrollbar on the right border and `channels 4–9 of 18` in the
  title show the position. The time axis and the title always stay visible.
- **Time axis:** tick labels, the trigger `T` and the cursor `▲` with its exact
  time. The cursor always sits on a sample.
- Minimum terminal size is 80×24.

### Keys

| Key                 | Action                                        |
|---------------------|-----------------------------------------------|
| `q`, `Ctrl+c`       | Quit (closes an open overlay first)           |
| `o`, `Ctrl+p`       | Open file picker                              |
| `i`                 | Recording info overlay                        |
| `?`                 | Help overlay                                  |
| `c`, `Ctrl+,`       | Configuration overlay                         |
| `Tab`               | Switch focus sidebar / plot                   |
| `↑`/`↓`, `k`/`j`    | Select channel (sidebar), zoom (plot)         |
| `Ctrl+↑`/`Ctrl+↓`, `K`/`J` | Move 10 channels (sidebar), scroll 10 lines (help, info) |
| `Home`/`End`        | First / last channel (sidebar), top / bottom (help, info) |
| `PgUp`/`PgDn`       | Scroll plots one page up / down               |
| `Space`             | Show / hide selected channel                  |
| `a`                 | Show all / hide all channels                  |
| `+`/`=`, `-`        | Zoom in / out (time, around the cursor)       |
| `←`/`→`, `h`/`l`    | Move cursor                                   |
| `Shift+←`/`→`, `H`/`L` | Pan the view                               |
| `0`                 | Reset zoom (whole recording)                  |
| `t`                 | Jump cursor to trigger                        |
| `p`                 | Primary / secondary values                    |
| `w`                 | Waveform (from any view)                      |
| `v`                 | Next view: waveform, RMS, harmonics, impedance |
| `r`                 | Waveform / sliding RMS                        |
| `d`                 | RMS with / without DC                         |
| `f`                 | Waveform / harmonics over time                |
| `1` … `9`           | Harmonics view: show / hide order 1 … 9       |
| `z`                 | Waveform / impedance trajectories (R-X)       |
| `P`                 | Phasors and harmonics at the cursor           |
| `g`                 | Group phases in one plot / one plot per channel |
| `m`                 | Relative / absolute time                      |
| `s`                 | Show / hide sidebar                           |
| `T`                 | Next color theme (not saved)                  |
| `Esc`               | Close overlay                                 |

`Ctrl+,` works in terminals with the kitty keyboard protocol (kitty, WezTerm,
foot, Ghostty, recent Alacritty); `c` works everywhere.

### File picker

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

### Configuration overlay

`c` (or `Ctrl+,`) shows the theme and every key binding. Changes take effect
immediately and are saved to the configuration file:

- Theme row: `←`/`→` go to the previous / next theme, `Enter` to the next.
- Binding row: `Enter`, then press the new key (`Esc` cancels). Keys already
  used by another action are refused. `Backspace` restores the default.

## Desktop viewer

`sprcmtrd-egui [PATH]` shows recordings in a window, with the views, the file
picker, the themes and the default keys of the terminal viewer, and the mouse:

| Mouse                             | Does                         |
|-----------------------------------|------------------------------|
| click, drag                       | moves the cursor             |
| `Ctrl` + wheel                    | zooms around the pointer     |
| `Shift` + wheel, `Shift` + drag   | pans                         |
| wheel                             | scrolls the channels         |
| double click                      | shows the whole recording    |
| drop a file on the window         | opens it (not on Wayland)    |

`?` lists the keys. Options: `--theme NAME`, `--secondary`.

## Configuration file

`~/.config/sprcmtrd/config.toml` (Linux; the platform config directory
elsewhere, or the path in `SPRCMTRD_CONFIG`). It is created by the
configuration overlay when missing and can also be edited by hand:

```toml
theme = "nord"                 # dark | light | auto | a theme name

[keys]                         # action = list of keys, replaces the defaults
zoom_in = ["+", "="]
open = ["o", "ctrl+p"]
pan_left = ["shift+left", "H"]
```

Key names: single characters (`q`, `T`, `?`, `,`), `space`, `tab`, `enter`,
`esc`, `backspace`, `up`, `down`, `left`, `right`, `home`, `end`, `pageup`,
`pagedown`, with `ctrl+`, `alt+` or `shift+` prefixes. Action names are the
ones in the configuration overlay (`quit`, `open`, `zoom_in`, …). An invalid
file is reported at start. Saving from the overlay rewrites the whole file, so
comments are not kept. `--theme` and `--no-color` override the file.

## Color themes

Built-in themes: `dark` and `light` use the 16 ANSI colors, so they follow
your terminal's color scheme; `atom-one-dark`, `nord`, `nord-night` (Nord's
colors on a darker background), `solarized-dark` and `tokyonight` (the night
variant) use their own RGB colors, rounded borders and italic secondary text.
Choose one with `--theme NAME`, `theme = "NAME"` in the configuration file,
the theme row of the configuration overlay, or `T` (next theme, not saved).
`sprcmtrd themes` lists them.

RGB colors need a terminal with truecolor (`COLORTERM=truecolor` or `24bit`);
otherwise they are shown as the nearest of the 256 colors. A terminal program
can't change the font or its size; a theme sets the text styles (bold,
italic, …) and the border lines instead.

Your own themes are `<name>.toml` files in the `themes` directory next to the
configuration file (`~/.config/sprcmtrd/themes/`). A file with a built-in name
replaces that theme. Missing entries come from `extends`, or else from the
built-in `dark` or `light` theme of the same `kind`:

```toml
# ~/.config/sprcmtrd/themes/my-nord.toml
kind = "dark"                  # dark | light
extends = "nord"               # optional

[colors]
accent = "#ebcb8b"             # "#rrggbb", ANSI name ("light-red"), 0-255, "reset"
background = "reset"           # keep the terminal's background

[style]
border = "thick"               # plain | rounded | thick | double
muted = ["dim"]                # bold | italic | dim | underlined | reversed
```

`sprcmtrd themes --print NAME` writes a complete theme with every entry, a
good start for your own:

| `[colors]` | Used for |
|---|---|
| `background`, `text` | Every area |
| `muted` | Secondary text, hints |
| `border`, `accent` | Borders; the focused border, titles and highlights |
| `selection` | Background of the selected row |
| `plot_shades` | Two backgrounds that alternate between the analog plots |
| `warning`, `error` | Messages, abnormal binary states |
| `trigger`, `cursor` | Trigger marker, plot cursor |
| `phase` | Phases A, B, C, N (also L1–L3, R/S/T) |
| `palette` | 8 colors for channels without a known phase |

`[style]` has `border` and the modifiers of `title` (focused block title),
`accent`, `selection`, `warning`, `error` and `muted`.

Only the chosen theme is read: a broken file is an error at start (with the
file and position), and skipped with a message when `T` or the overlay reach
it. `--no-color` / `NO_COLOR` show no colors whatever the theme.

## Logging

CLI commands log warnings to stderr. The TUI never logs to the screen: with
`-v` (or `RUST_LOG`) it writes to `~/.local/state/sprcmtrd/sprcmtrd.log`
(the platform state or cache directory elsewhere).

## Development

```sh
cargo test            # unit, TUI render and CLI integration tests
cargo clippy --all-targets -- -D warnings
cargo fmt --all --check     # rustfmt.toml: max_width = 120

# The desktop viewer isn't built by default and needs Rust 1.95:
cargo test -p sprcmtrd-egui
cargo run -p sprcmtrd-egui -- crates/sprcmtrd/tests/data
```

GitHub Actions run these on every push to `main` and every pull request
(`.github/workflows/ci.yml`): format and clippy, tests on Linux, macOS and
Windows, and a build with the minimum Rust version.

### Releasing

1. Set the new version in `Cargo.toml` (twice: the workspace and its
   `sprcmtrd-core` dependency) on a branch (`release-0.2.0`), open a
   pull request and merge it.
2. Tag `main` and push: `git tag -a v0.2.0 -m "sprcmtrd 0.2.0" && git push origin v0.2.0`
3. Approve the deployment: the `Publish release` job of the run waits in
   GitHub Actions ("Review deployments", environment `release`). The
   approval covers the GitHub release and crates.io.

`.github/workflows/release.yml` checks that the tag matches the `Cargo.toml`
version and is on `main`, runs the tests, `cargo package` and
`cargo deny`, builds the binaries for all platforms and publishes a GitHub
release with the archives of `sprcmtrd` and `sprcmtrd-egui` (binary, README,
licenses), Debian packages for the
Linux targets, `SHA256SUMS`, build provenance attestations and generated
release notes. Then it publishes both crates of the same commit on crates.io,
`sprcmtrd-core` first. A version already on crates.io is left as it is,
so a failed run can be re-run.

crates.io uses Trusted Publishing: the job gets a short-lived token from
crates.io for this run, and no crates.io token is stored anywhere. One-time
setup by the crate owner on crates.io, for each crate: Settings → Trusted
Publishing → GitHub, repository `smolkov/sprcmtrd`, workflow `release.yml`,
environment `release`. This can't create a new crate: its first version is
published by hand from the merged release commit, before the tag is pushed
(`cargo publish --locked -p sprcmtrd-core`).

Supply chain of a release:

- A pushed tag alone can't publish: the environment `release` needs your
  approval, and accepts only `v*` tags. A ruleset keeps published `v*` tags
  from being moved or deleted; `main` can't be force-pushed or deleted.
- Release builds use no CI caches, and tools are fixed versions: actions by
  commit SHA, `cargo-deb` 3.8.0, GitLab images by digest.
- Dependabot proposes dependency and action updates weekly, after a 7-day
  cooldown. `.github/workflows/deny.yml` runs `cargo deny` (advisories, bans,
  sources; settings in `deny.toml`) on dependency changes, weekly and in every
  release; an unmaintained, vulnerable or yanked crate fails it.

Packaging settings: the root `Cargo.toml` has the version and the release
profile (LTO, one codegen unit, stripped symbols; a build from crates.io doesn't
get it). `crates/sprcmtrd/Cargo.toml` has the metadata for crates.io (`include`
keeps CI, sandbox, notes and your own recordings in `tests/data` out of the package: it
lists the sample recordings by name, so add a new sample there; check with
`cargo package --list -p sprcmtrd`), and
`[package.metadata.deb]` for `cargo deb` (binary, README, licenses and the
completion stubs from `packaging/completions/`). The release workflow
publishes on crates.io; by hand (if the workflow can't): `cargo package
-p sprcmtrd-core -p sprcmtrd --locked`, then `cargo publish --locked -p sprcmtrd-core` and
`-p sprcmtrd` with a crates.io token.

### GitLab

`.gitlab-ci.yml` runs the same checks on Linux Docker runners for merge
requests and the default branch: rustfmt, clippy, tests and the minimum Rust
version. For a version tag pushed to GitLab (`git push gitlab v0.2.0`) it also
checks the tag against `Cargo.toml` and builds release binaries with
`ci/build-release.sh`. `ci/gitlab-release.sh` uploads the binaries and
`SHA256SUMS` to the project's generic package registry and creates a GitLab
release linking to them. `v*` tags are protected: only Maintainers can create
them.

| Platform        | GitHub                    | GitLab                           |
|-----------------|---------------------------|----------------------------------|
| Linux x86_64    | tests + binary            | tests + binary                   |
| Linux aarch64   | binary                    | binary (cross-compiled)          |
| Windows x86_64  | tests + binary (MSVC)     | binary (MinGW, cross-compiled)   |
| macOS           | tests + binaries          | — (needs a macOS runner)         |

The GitLab release needs the package registry enabled for the project
(Settings → General → Visibility → Package registry).

| Path                        | Content                                                              |
|-----------------------------|----------------------------------------------------------------------|
| `crates/sprcmtrd-core/src/` | The library, for every interface                                     |
| `… comtrade/`               | COMTRADE files: reading, writing, export, validation, discovery      |
| `… analysis/`               | Signal analysis: statistics, events, phasors, symmetrical components |
| `… format/`                 | Text formatting: numbers, times, tables                              |
| `… view/`                   | State of a viewer: zoom, cursor, lines to draw, file picker          |
| `crates/sprcmtrd/src/`      | The program: command line and TUI                                    |
| `… command/`                | The commands (`info`, `list`, `view`, `stats`, …)                    |
| `… tui/`                    | TUI: state (`app.rs`), keys, widgets                                 |
| `… term/`                   | Terminal output shared by commands and TUI                           |
| `crates/sprcmtrd/tests/data/` | Synthetic sample recordings (all revisions and formats)            |
| `spec.md`                   | Specification                                                        |

The project is a Cargo workspace of three crates. `sprcmtrd-core` has no user
interface and knows nothing about the program, so other interfaces can use it.

The recordings in `crates/sprcmtrd/tests/data/` are synthetic and generated for
testing; they
are not real disturbance records.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option. Unless you state otherwise, any contribution you submit for
inclusion in this project, as defined in the Apache-2.0 license, is licensed
as above, without any additional terms.
