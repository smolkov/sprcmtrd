# Finish the signal analysis ideas

- RFC: 0001
- Status: accepted
- Spec: [`frequency`](../spec.md#frequency-command),
  [`trend`](../spec.md#trend-command),
  [`harmonics`](../spec.md#harmonics-command),
  [`phasors`](../spec.md#phasors-command),
  [TUI Layout](../spec.md#layout), [Key bindings](../spec.md#key-bindings)

## Summary

Builds the four open items of "Signal analysis ideas" in `todo.md`, so the
block can be closed: the phasor frequency no longer wraps over long windows,
`frequency` measures from the positive sequence by default, `harmonics` fits
its window to the measured frequency, and the TUI shows phasors and
harmonics at the cursor in an overlay.

## Motivation

The first three are wrong results off nominal frequency, the case these
commands exist for:

- `frequency --method phasor --cycles 10` on a 55 Hz recording shows
  49.99 Hz. Between two windows 200 ms apart a 5 Hz offset turns the phasor a
  full turn, which looks like no turn. `trend --cycles 10` has the same limit
  (spec: valid while |f − f₀| · Δt < ½).
- `frequency` measures one channel, so the image of a single phase off
  nominal makes the value ripple; `trend` already uses the positive sequence.
- `harmonics` uses a fixed 50 Hz window: at 55 Hz it shows a 39 % "2nd"
  harmonic that is leakage. The TUI harmonics view already fits its window.

The overlay is the last idea of the block; the rest of it is built.

## Scope

In: the four items, their spec text, tests, `todo.md`.
Out: new frequency methods, interharmonics, a phasor view as a plot tab,
changes to `phasors` (it stays at the given frequency).

## Guide-level explanation

```
$ sprcmtrd frequency 55Hz.cfg --cycles 10
Source     uL+ (uL1E uL2E uL3E)
Method     phasor over 10 cycles (2000 samples), every 1 cycle (412 rows)
Frequency  min 54.998 Hz at …, max 55.002 Hz at …, mean 55.000 Hz

$ sprcmtrd harmonics 55Hz.cfg --at 1500
Window     1481.8 ms .. 1500.0 ms (1 cycle, 72.7 samples, 55.000 Hz measured from uL1E)
…
2nd [%]    0.0          (39.0 with a fixed 50 Hz window)
```

In the TUI, `P` opens the phasor overlay at the cursor: a phasor diagram of
the shown analog channels (braille, one color per channel as in the plots),
a table `channel | magnitude | angle`, the symmetrical components per group,
and per channel the fundamental, THD and the orders 2 … 9 in %. It follows
the cursor while open; `Esc` or `P` closes it.

## Reference-level explanation

### Phasor frequency without wrap

`frequency::tracked` first measures with windows of one cycle (Δt one
period: valid within ±½ f₀, as the tracking range already is), then with
windows of the requested N cycles at the frequency found, then tracks as
now. The N-cycle turn is then a small residue and cannot wrap. Used by
`frequency --method phasor` and `trend` through `at`. With N = 1 nothing
changes. The spec sentence "Valid while |f − f₀| · Δt < ½" becomes "valid
within ½ f₀ of the nominal frequency".

### `frequency`: automatic source

- Without `--channel`: the source per row is chosen as in `trend`
  (`frequency::sources`, `at`): positive sequence of the voltage groups,
  of the current groups, single voltages, single currents. **(proposal)**
  The default method becomes `phasor`, since crossings need one waveform.
- `--channel <CH>`: one channel, as now; `--method crossings` without
  `--channel` uses the strongest voltage, else current (the choice of
  `frequency::Track`) instead of the first voltage.
- Text: header `Source` instead of `Channel` (`uL+ (uL1E uL2E uL3E), else
  A9 uNEcalc`, as `trend`), and a column `f from` when more than one source is
  used. CSV: column `source` after `time_ms`. JSON: `channel` is replaced by
  `sources[]` (`id`, `channels`), each point gets `source`. **(proposal)**
  `channel` stays in JSON when `--channel` is given.

### `harmonics`: fitted window

- The window is `--cycles` periods of the frequency measured at `--at`:
  `Track::period_at` (as the TUI, from the strongest voltage, else current).
  Without a track, the nominal frequency.
- Off nominal the window is not a whole number of samples. It is weighted as
  `harmonics::sliding` does: whole samples count fully, the oldest by the part
  of its slot inside the window. The weighting moves into one helper used by
  `sliding` and a new `harmonics::spectrum_fitted(ch, time, end, seconds,
  max_order, side)`; angles and DC come from the same weighted sums.
- `--frequency <Hz>` keeps the window fixed at that frequency (old behaviour,
  no measurement). **(proposal)**
- The highest order uses the measured frequency.
- Text: `Window` shows the samples with one decimal and `55.000 Hz measured
  from uL1E` or `50 Hz nominal`. JSON: `frequency` is the one used, new
  `frequency_source` (channel id or `null`) and `samples` becomes a number with
  decimals.

### TUI phasor overlay

- Key `P`, binding `phasors_overlay` **(proposal)**; toggles like `i` and `?`.
  Needs a recording with a line frequency; else a footer message.
- Window: one cycle of `Recording::rms_seconds` ending at the cursor (the
  window of the RMS and harmonics views), side from `p`.
- Content, top to bottom, scrolls with the help keys when it does not fit:
  1. Phasor diagram (ratatui `Canvas`, braille, as the impedance view): one
     line from the origin per shown analog channel, scaled per unit (V and A
     each to their largest, so both are visible), angle relative to the first
     shown channel. Square at least 20 × 10 cells; left out below 80 × 24.
  2. Table `channel | unit | magnitude | angle`, `-` for a missing value.
  3. Per three-phase group `+ - 0 -/+ %`, as `phasors`.
  4. Per channel fundamental RMS, THD 2 … max, and orders 2 … 9 in %.
- Library only: `analysis::phasor`, `sequence`, `harmonics`; the widget
  formats. New file `tui/widgets/phasors.rs`.

## Testing

- Unit: `tracked` at 55 Hz and 45 Hz with 1, 10 and 20 cycles within 1 mHz;
  `spectrum_fitted` at 55 Hz: 2nd below 0.1 %, a set 5 % 3rd within 0.1 %;
  equal to `spectrum` at nominal.
- CLI: a synthetic 55 Hz three-phase recording written with `comtrade::write`
  into a temporary directory (no user data in `tests/data`): `frequency
  --cycles 10`, `frequency` source header and CSV column, `harmonics --at`,
  `harmonics --frequency 50` unchanged.
- TUI: render test of the overlay on `fault_1999.cfg` (`TestBackend`), key
  binding test for `P`, too small terminal leaves out the diagram.

## Implementation plan

1. **Phasor frequency without wrap**
   - Status: done
   - Files: `src/analysis/frequency.rs`, `spec.md`
   - Result: `frequency --method phasor --cycles 10` and `trend --cycles 10`
     right at 55 Hz
   - Tests: unit tests above
2. **`frequency` from the positive sequence**
   - Status: todo
   - Files: `src/command/frequency.rs`, `src/args.rs`, `spec.md`,
     `readme.md`, `tests/cli.rs`
   - Result: automatic source, `Source` header, CSV/JSON fields
   - Tests: CLI tests above
3. **`harmonics` with a fitted window**
   - Status: todo
   - Files: `src/analysis/harmonics.rs`, `src/command/harmonics.rs`,
     `spec.md`, `readme.md`, `tests/cli.rs`
   - Result: no false harmonics off nominal
   - Tests: unit and CLI tests above
4. **TUI phasor overlay**
   - Status: todo
   - Files: `src/tui/widgets/phasors.rs`, `src/tui/app.rs`,
     `src/tui/keys.rs`, `spec.md`
   - Result: `P` shows phasors, sequences and harmonics at the cursor
   - Tests: TUI tests above
5. **Close the block**
   - Status: todo
   - Files: `todo.md`, `rfcs/readme.md`
   - Result: all items checked, RFC `done`

## Decisions

Accepted with the proposals (2026-12-03):

1. `frequency`: the default method becomes `phasor`, so the default source
   can be the positive sequence. Changes the 1.0 output; noted in the
   changelog of the release.
2. `harmonics --frequency`: a fixed window at that frequency, no
   measurement.
3. Overlay key `P`.
4. One overlay with phasors and harmonics.
