# `frequency`: System frequency and ROCOF

System frequency over time and its rate of change (ROCOF). Measured over --cycles cycles ending at each row: the turn of the phasor (with frequency tracking) or the periods between rising zero crossings. Without --channel the phasor comes from the voltages (positive sequence) if they have a signal, else the currents. The ROCOF compares each measurement with the one of the cycles before it.

```
sprcmtrd frequency [OPTIONS] <FILE>
```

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

See [Analysis methods](../analysis/index.md#frequency) for how both methods
work and where they reach their limits.

## Arguments and options

| Argument / option | Meaning |
|---|---|
| `<FILE>` | Any file of the recording (.cfg, .dat, .cff, ...) |
| `--channel <CHANNEL>` | Analog channel to measure (index or id). Default: the positive sequence of the voltages, else the currents (with --method crossings the strongest voltage, else current) |
| `--method <METHOD>` | How the frequency is measured. Values: `crossings` (periods between rising zero crossings), `phasor` (turn of the fundamental phasor between windows) [default: phasor] |
| `--from <FROM>` | Start of the time range in ms relative to the trigger |
| `--to <TO>` | End of the time range in ms relative to the trigger |
| `--step <STEP>` | Distance between rows: cycles (`1`, `0.5`) or a time (`10ms`, `1s`) [default: 1] |
| `--cycles <CYCLES>` | Measurement length in cycles of the nominal frequency (whole cycles with --method crossings) [default: 1] |
| `--frequency <FREQUENCY>` | Nominal frequency in Hz. Default: the line frequency of the recording |
| `--format <FORMAT>` | Output format. Values: `text` (aligned table), `csv` (comma separated values with a header row), `json` (one JSON object) [default: text] |

The [global options](index.md#global-options) apply too. `sprcmtrd frequency --help`
shows this list with examples. Alias: `freq`.
