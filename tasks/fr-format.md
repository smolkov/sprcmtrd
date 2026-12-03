# Read the device's `.fr` disturbance records

- **Issue:** none, from the `distrec` sources in `tasks/distrec/`
- **Status:** planned, waiting for approval; open questions: the sizes of
  `STU_SYSTEMTD` and `struct cmd_tags`, sample files, whether the format may
  be described in the public repository

## Goal

The protection device (`protcore/distrec`) stores each disturbance record as
one binary `.fr` file. COMTRADE is made from it only on request, by the
device's export (EAW). The goal: `sprcmtrd` opens a `.fr` file directly, the
same way as a `.cfg`/`.dat` pair or a `.cff`. The TUI plots it and every
command that reads a recording (`info`, `stats`, `events`, `phasors`,
`export`, `convert`, `cut`, `chart` …) works on it. `convert` turns a `.fr`
into COMTRADE on a PC, without the device.

The reader builds an ordinary `Comtrade` value in memory. So the TUI and the
commands don't change; only opening and finding recordings learn the new
format.

## What was checked: the `.fr` format

Sources: `distrec_pipe.c` (writer, `distrec_pipe_flush`,
`distrec_pipe_put_compressed_slice`), `distrec_iter.c` (reader,
`distrec_iter_open`, `distrec_iter_next`), `distrec_data.h` (structs),
`distrec_comtrade.c` (how the device turns a record into COMTRADE) and
`cttxt.c` (channel texts).

### File name and location

- `"<dir>/.fr<id>"`, for example `/mnt/protection/.fr12` (SD card) or
  `/var/lib/protection/.fr12` (flash). The name starts with a dot and has
  **no extension**: `Path::extension()` is `None` for it. Copies on a PC may
  be renamed (`rec12.fr`).
- So a `.fr` file is recognised by its **magic**, not by its name.
- There is no `.cfg` next to it. `distrec_cfg_write` (`.fr<id>.cfg` with
  generic `a1…`/`B1…` rows) exists but its call is commented out in
  `distrec_pipe_flush`.

### Byte order and struct layout

The device is ARM Cortex-A9 (hard float, little endian, ARM EABI). All numbers
are little endian and `float` is IEEE 754 `f32`. The structs are written with
`write(fd, &struct, sizeof struct)`, so their in-memory layout is the file
format, padding included.

`N` = `DISTREC_DATA_CNT_MEAS_MAX` is a build option: **26** analog slots, or
**10** for `DEVICETYPE_ER6` / `DEVICETYPE_RX6`. It changes the header size, and
the header doesn't store it.

### Two versions

| First 4 bytes (LE `u32`) | Version |
|---|---|
| `0x44524601` (bytes `01 46 52 44`, "\x01FRD") | 1: self-contained header (analog config, metadata, TagNos) |
| anything else | legacy (0): no magic, no metadata |

### Version 1 header

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | magic `0x44524601` |
| 4 | `A` | `struct distrec_fr_analogs` (below) |
| 4 + `A` | `M` | `struct distrec_meta` (packed, below) |
| 4 + `A` + `M` | 2 | `bin_count: u16` (≤ `CNT_TAGS_MAX`) |
| … | 4 × `bin_count` | `ident_adr[]: u32`, the TagNo of each recorded binary channel |
| … | `T` | `tags_cond: struct cmd_tags`, bit mask of the recorded tags |

The first sample slice follows directly (`distrec_fr_header_size()`).

`struct distrec_fr_analogs` (not packed, natural alignment):

| Field | Type | Note |
|---|---|---|
| `active_channels` | `i32` | 1..=N, the width of every slice |
| `positions[N]` | `u8` | slot → index into `cfg[]`; `0xFF` = not exported |
| padding | | to a multiple of 4 |
| `cfg[N]` | `struct analog_channels_cfg`, 24 bytes each | |

`struct analog_channels_cfg` (24 bytes): `on: bool` (1), pad (1),
`name_idx: u16`, `ph_id_idx: u16`, `unit_idx: u16`, `def_idx_for_com: u8`, pad
(3), `fact_digit: f32`, `rated_sec: f32`, `rated_prim: f32`.

So `A` = 4 + 26 + 2 + 26 × 24 = **656** for N = 26, and 4 + 10 + 2 + 10 × 24 =
**256** for N = 10. To be confirmed with a sample file.

`struct distrec_meta` (packed): `device_type: [u8; 32]` (text, NUL padded),
`netzfehler_nr: u16` (grid fault number), `stoerfall_nr: u16` (fault number),
`stoerfall_status: u32`, `sample_count: u32` (samples per channel),
`sample_interval_us: u16` (250 / 500 / 1000 = 4 / 2 / 1 kHz),
`grid_freq_x10: u16` (500 = 50.0 Hz), `t0: STU_SYSTEMTD` (first sample),
`t_trigger: STU_SYSTEMTD` (trigger). `M` = 48 + 2 × `sizeof(STU_SYSTEMTD)`.

**Unknown here:** `STU_SYSTEMTD` (from `cpipc/record.h`; the code uses only
`.tv.sec` and `.tv.usec`), `struct cmd_tags` (`protcore/cmd.h`; an array
`cmds[CNT_TAGS_16]` of `u16` words), `CNT_TAGS_16` and `CNT_TAGS_MAX`
(= 16 × `CNT_TAGS_16`, tags as bits). Neither header is in `tasks/distrec/`
or in the SDK under `/opt/sprecon`. They are needed before the reader can be
built (see "Decisions to confirm").

### Sample slices (both versions)

Each slice is one sample of all channels. The binary part is delta-encoded
against the previous slice:

1. `active_channels` × `f32`: the analog values of slot 0, 1, … (raw, see
   scaling below).
2. `master: u8`: bit `i` set = control word `i` follows.
3. `popcount(master)` × `u16` control words (at most `W` =
   `(CNT_TAGS_16 + 15) / 16`), packed: the k-th word read belongs to the k-th
   set bit of `master`. Bit `j` of control word `i` set = tag word
   `16 × i + j` changed.
4. One `u16` per set control bit (at most `CNT_TAGS_16`), in order of the
   word index: the new value of each changed tag word.

Tag words that did not change keep their value from the previous slice. The
first slice of a file has `master = 0xFF`, all `W` control words `0xFFFF` and
all `CNT_TAGS_16` tag words, so decoding starts from a full state. The number
of slices must equal `meta.sample_count`; the device's export rejects a
record that decodes to another count (truncated after a power loss).

### Legacy version (no magic)

Header: `DIST_DATA_CNT_MEAS_COND_FLAGS_16_MAX` × `u16` (= `(N + 15) / 16`)
condition flags, then `tags_cond`. Slices are always N analogs wide. There is
no sample rate, no time, no scaling, no channel number and no TagNo in the
file.

### How the device turns a record into COMTRADE

`sprcmtrd` should show the same values as the device's own COMTRADE export
(`distrec_comtrade.c`), so the mapping is taken from it:

- **Station / device:** `device_type`, plus "GridFaultNr: n  FaultNr: m" in
  the first cfg row; revision 1999.
- **Analog channel k:** the k-th slot whose `positions[slot] != 0xFF`;
  `cfg = cfg[positions[slot]]`. Text: the `[CHANNELS]` row of
  `def_idx_for_com` from `cttxtcfg` (`"name,phase,,unit"`), or
  `"<def_idx>,,,"` when it is missing. `a = fact_digit`, `b = 0`,
  `primary = rated_prim`, `secondary = rated_sec`, side `S`, min/max
  ±32767. The FLOAT32 export writes the raw `f32`; the value is
  `a × raw`.
- **Binary channel k:** the k-th set bit `i` of `tags_cond` ↔
  `ident_adr[k]` (TagNo). The value is bit `i` of the decoded tag words.
  Name: `"%05u <name>"`, the name from the `[TAGS]` section of `cttxtcfg`
  (`"kat,ix:  TagNo  name"`), empty when missing. Surplus mask bits without a
  TagNo are dropped.
- **Rate:** 1 000 000 / `sample_interval_us` Hz, `sample_count` samples.
- **Line frequency:** `grid_freq_x10 / 10`.
- **Start / trigger time:** `t0` / `t_trigger` (`tv.sec` + `tv.usec`). The
  device converts them with `localtime_r`, so the export is in the device's
  local time; year 1970 becomes 1980.

### Channel texts: `cttxtcfg`

The `.fr` file has no channel names, only `def_idx_for_com` and TagNos. The
names are in `/sprecon/cttxtcfg.<lang>` on the device (`.dew` German, `.en`
otherwise). Sections `[CHANNELS]` (`N:name,phase,,unit`), `[TAGS]`
(`kat,ix: TagNo name`) and `[COMTRADE_HDR]` (`N:label:`); lines starting with
`/` or `#` are comments. Without this file the record is still readable, the
channels are only numbered.

## Decisions to confirm

| Decision | Proposed | Alternative |
|---|---|---|
| Missing type sizes | Get `cpipc/record.h` (`STU_SYSTEMTD`) and `protcore/cmd.h` (`cmd_tags`, `CNT_TAGS_16`, `CNT_TAGS_MAX`) from the firmware sources, and hard-code the sizes as constants in `fr.rs`, with a comment naming the source | Derive them from a sample file (offsets of the text `device_type` and plausible `sample_interval_us`): works, but a guess |
| Sample files | At least one real `.fr` per variant (26 and 10 slots, 1 and 4 kHz), with the device's COMTRADE export of the same record and the `cttxtcfg`, as the reference for the tests | Synthetic files only, written by a test helper: no proof that the layout matches the device |
| Public repository | `tasks/distrec/` (company code, "all rights reserved") is **not** committed; it stays local. This file describes the format in its own words. Ask whether the format description and the reader may be public on GitHub at all | Keep the `.fr` reader in a private fork or behind a feature that is only built for the GitLab releases |
| Where the reader lives | `src/comtrade/fr.rs` in the library: a `.fr` decodes to a `Comtrade` (`Comtrade::from_fr`), so `comtrade-crate.md` moves it along unchanged | A separate module `src/fr/` that depends on `comtrade`: cleaner name, but then `Comtrade::open` cannot dispatch to it without a dependency cycle |
| Detection | By the magic `01 46 52 44`, whatever the name. `RecordingPath` gets a field `fr`; `from_file` takes a file without `.cfg`/`.cff` siblings if it starts with the magic | By name (`.fr<digits>` or `*.fr`): fails for renamed copies, and legacy files have no magic anyway |
| N = 26 or 10 | Try N = 26, then N = 10. A layout is accepted when `active_channels` is 1..=N, `sample_interval_us` is 250/500/1000, `bin_count` ≤ `CNT_TAGS_MAX` and the header plus the slices end exactly at the end of the file. `--fr-slots 10\|26` forces it | Only 26, ER6/RX6 records rejected |
| Legacy files | Not supported in this task: "legacy .fr record (no header): not supported" (exit code 4). They have no rate, time or scaling, so a plot would be guesswork | Read them with numbered channels, 1 kHz and a = 1 |
| Channel texts | Option `--cttxt <FILE>` (global, like `--config`) and the config key `fr.cttxt`. Without it, look for `cttxtcfg.en` / `cttxtcfg.dew` next to the record. Without a file the channels are named like the device's export (`"<def_idx>"`, `"00123"`) and a warning says so | Only the option; or language selection `--lang de\|en` as on the device |
| Time zone | `t0` / `t_trigger` as UTC (Unix time), shown without a zone like any COMTRADE time; `info` says "UTC". Option `--fr-tz <+HH:MM>` to shift into the device's zone, so the times match the device export | Local time of the PC: matches the device only when both are in the same zone |
| Truncated record | Read what decodes, warn "record decodes to X slices, header declares Y". `check` reports it as an error | Refuse like the device export |
| Values | Raw `f32` stored as `Samples::F32`, `a = fact_digit`, `b = 0`, side S, primary/secondary from the header: the same numbers as the device export, `--side primary` works | Store scaled values with `a = 1`: loses the link to the device's own scaling |
| Writing `.fr` | No. Only reading; `convert` writes COMTRADE | A writer for tests only (`#[cfg(test)]`) to build synthetic files: yes, in the tests |

## Output

```
$ sprcmtrd info rec12.fr
File:        rec12.fr  (.fr version 1, 26 slots)
Station:     SPRECON-E-P DD6, GridFaultNr: 41  FaultNr: 112
Revision:    1999 (from .fr)
Start:       2026-10-02 08:14:31.402000 UTC
Trigger:     2026-10-02 08:14:31.502000 UTC   (+100.000 ms)
Frequency:   50 Hz
Rate:        4000 Hz, 2400 samples, 600.000 ms
Channels:    8 analog, 14 binary
Texts:       cttxtcfg.en (next to the record)
```

```
$ sprcmtrd convert /mnt/protection/.fr12 -o rec12 --format binary32
wrote rec12.cfg, rec12.dat (8 analog, 14 binary, 2400 samples)
```

```
$ sprcmtrd view .fr12          # the TUI, same as for a .cfg
$ sprcmtrd list /mnt/protection # .fr files appear with "fr" in the format column
```

Without `cttxtcfg`:

```
warning: no cttxtcfg for rec12.fr, channels are numbered (use --cttxt FILE)
```

## Implementation plan

1. **Format constants and header parser** (`src/comtrade/fr.rs`)
   - Constants: magic, `N` variants, `CNT_TAGS_16`, `CNT_TAGS_MAX`,
     `STU_SYSTEMTD` size, with a comment naming the C source.
   - `FrHeader { slots, analogs: Vec<FrAnalog>, meta: FrMeta, tag_nos: Vec<u32>, tag_mask: Vec<u16> }`,
     parsed with explicit little-endian reads at fixed offsets (no
     `transmute`, no `#[repr(C)]` casts).
   - Layout detection for N = 26 / 10 as decided above.
   - Errors as `Error::Format` with offset and field ("bin_count 4000 >
     2048 at offset 712").
2. **Slice decoder**
   - An iterator over slices: analog values and the current tag words;
     bounds checked like `distrec_iter_check_cursor`, the same caps (`W`,
     `CNT_TAGS_16`).
   - Fills `Samples::F32` per exported slot and `Bits` per recorded tag,
     in one pass over the memory-mapped file.
3. **`Comtrade` from `.fr`**
   - `Comtrade::from_fr(data: &[u8], texts: Option<&CtTxt>) -> Result<Self>`
     builds `Config` (revision 1999, `FLOAT32`, one rate, times, channels as
     in "How the device turns a record into COMTRADE") and the samples, then
     uses the existing time axis (`build_time`).
   - `header` gets a short text with the `.fr` metadata (fault numbers,
     status bits as hex, device type), so `info` and the TUI header show it.
4. **`cttxtcfg` parser** (`src/comtrade/cttxt.rs`)
   - Sections `[CHANNELS]`, `[TAGS]`, `[COMTRADE_HDR]`, comments, trimming,
     as in `cttxt.c`; Latin-1 fallback via `decode_text`.
5. **Opening and discovery** (`discover.rs`, `mod.rs`)
   - `RecordingPath.fr`; `from_file` checks the magic when there is no
     `.cfg`/`.cff`; `open_recording` dispatches to `from_fr`.
   - `find_recordings` / `walk` (file picker, `list`) also list files that
     start with the magic. Only files named `.fr*` or `*.fr` are opened to
     check it, so a directory walk doesn't read every file.
   - The file picker hides dot files today (`src/tui/picker.rs:164`), and
     the recursive walk skips hidden directories (`discover.rs:190`):
     `.fr<id>` files must still show up.
6. **Command line and config**
   - Global `--cttxt <FILE>`, `--fr-slots`, `--fr-tz`; config keys
     `fr.cttxt`, `fr.tz`. Completions regenerated.
   - `info` shows the `.fr` lines from the example; `check` validates the
     header, the slice count and unknown `positions`.
7. **Tests**
   - Unit tests in `fr.rs` with synthetic files from a test-only writer:
     both N, 1/2/4 kHz, 0 and many binary channels, tag changes in
     different control words, `master` with several bits, truncated file,
     wrong magic, `active_channels` 0 and > N.
   - With real sample files (when available, and allowed in the repo): the
     values, names and times equal the device's COMTRADE export of the same
     record (`compare` with tolerance 0).
   - CLI tests in `tests/cli.rs`: `info`, `convert`, `list` on a `.fr`.
   - `tests/layering.rs` stays green (`fr` and `cttxt` use only the library).
8. **Docs**: README (supported formats, `--cttxt`, `.fr` names), the book
   (`docs/src`), `spec.md` (input formats), `todo.md`, this file and
   `tasks/README.md`.
9. **Checks**: `cargo fmt --check`, `clippy -D warnings`, `cargo test`,
   `cargo +1.88 check`.

## Questions to the user

1. Where are `cpipc/record.h` and `protcore/cmd.h` (or the values of
   `sizeof(STU_SYSTEMTD)`, `CNT_TAGS_16`)?
2. Can you provide sample `.fr` files with the device export and the
   `cttxtcfg`? May they go into `tests/data/` (public on GitHub)?
3. May the `.fr` format and its reader be public (GitHub), or only on
   GitLab?
4. Are ER6/RX6 records (10 slots) and legacy records needed?
