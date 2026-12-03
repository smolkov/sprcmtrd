# Replace `chrono` with `jiff`

- RFC: 0002
- Status: done
- Spec: [Dependencies](../spec.md#dependencies),
  [Data model](../spec.md#data-model)

## Summary

Dates and times move from `chrono` 0.4 to `jiff` 1.1: the `.cfg` start and
trigger times, absolute sample times, `list --since/--until`, and the dates
in `export`, `events`, `fault`, `info`, the file picker and the TUI time axis.
The output stays byte for byte the same. The ignore of RUSTSEC-2026-0543 in
`deny.toml` is removed.

## Motivation

`chrono` is flagged unmaintained (RUSTSEC-2026-0543, no vulnerability), and
`cargo deny` passes only through an ignore. `jiff` is maintained, has no
dependencies of its own with default features off, and builds with Rust 1.88.

## Scope

In: every use of `chrono` (10 files), `Cargo.toml`, `Cargo.lock`,
`deny.toml`, the spec's dependency table, `todo.md`.
Out: time zones (the `.cfg` times stay civil times, as now), new date
formats, a change of any output.

## Guide-level explanation

Nothing changes for the user: the same options, the same text, CSV and JSON
output.

## Reference-level explanation

| `chrono` | `jiff` |
|---|---|
| `NaiveDateTime`, `NaiveDate`, `NaiveTime` | `jiff::civil::{DateTime, Date, Time}` |
| `date.and_time(time)` | `date.to_datetime(time)` |
| `NaiveDate::from_ymd_opt` | `Date::new` (`Err` instead of `None`) |
| `NaiveTime::from_hms_nano_opt` | `Time::new` |
| `t + TimeDelta::nanoseconds(n)` | `t.saturating_add(SignedDuration::from_nanos(n))` |
| `t.format("…")`, `parse_from_str` | `t.strftime("…")`, `DateTime::strptime` |
| `Datelike`, `Timelike` | `t.year()`, `t.subsec_nanosecond()`, … |

- `Cargo.toml`: `jiff = { version = "1.1", default-features = false,
  features = ["std", "serde"] }` **(proposal)**: no time zone database is
  needed for civil times.
- Adding a time offset saturates at the ends of `jiff`'s range (years −9999
  to 9999) instead of panicking. COMTRADE years have four digits, so this
  only matters for broken files. **(proposal)**
- JSON: `chrono` writes fractions in groups of 3, 6 or 9 digits
  (`00:00:00.500`, `00:00:00.012500`), `jiff` the shortest
  (`00:00:00.5`, `00:00:00.0125`). A small `serialize_with` helper in
  `comtrade` keeps the `chrono` form for `start_time` / `trigger_time` in
  `export` and `events`, so scripts see no change. **(proposal)**
- Formats used by `strftime`: `%Y-%m-%d %H:%M:%S`, `%Y-%m-%d %H:%M:%S%.6f`,
  `%H:%M:%S%.6f`, `%Y-%m-%dT%H:%M:%S%.6f`, `%m/%d/%y`, `%d/%m/%Y`; all give
  the same text in `jiff` (checked in a test crate).
- `--since` / `--until`: `Date::strptime("%Y-%m-%d")`, then
  `DateTime::strptime` with `%Y-%m-%d %H:%M:%S%.f` and `%Y-%m-%d %H:%M`;
  the error text stays.
- `.cfg` dates: the parser is our own; only the final `Date::new` /
  `Time::new` change. An invalid date (31/02) is still `invalid date '…'`.
  **(changed)** A year beyond four digits (`01/01/99999`) was read by
  `chrono` (shown as `+99999-01-01`) and is now `invalid date '…'`, as
  `jiff` covers years −9999 to 9999; COMTRADE years have four digits.
- The helpers live in `comtrade::time` (`DateTime`, `add_seconds`,
  `seconds_between`, `iso`, `serialize`).

## Dependencies

`jiff` 1.1 replaces `chrono` 0.4. `chrono` is only a direct dependency (no
other crate pulls it in), so it leaves `Cargo.lock` completely.

## Testing

- The existing unit, CLI and TUI tests run unchanged; they cover cfg dates
  (1991 two-digit years, swapped day and month, nanoseconds), absolute times,
  `list --since/--until`, `export --absolute`, writing `.cfg` dates in
  `convert` / `cut`, and the JSON times.
- New: a unit test for the JSON helper (`.500`, `.012500`, `.000000001`, no
  fraction), one for saturation at the end of the range, one for invalid
  `.cfg` dates and times.
- Compared with the 1.0 binary: `info`, `events`, `fault` (text and JSON) and
  `export` (CSV and JSON, relative and absolute) on every file in
  `tests/data`, `list` with `--since` / `--until` and their errors, and the
  files `cut` and `convert` write: identical.
- `cargo deny check advisories` without the ignore; `cargo +1.88 check`.

## Implementation plan

1. **Move to `jiff`**
   - Status: done (24bb3b6)
   - Files: `Cargo.toml`, `Cargo.lock`, `src/comtrade/{cfg,mod,write,export}.rs`,
     `src/args.rs`, `src/command/{list,events,fault}.rs`,
     `src/format/summary.rs`, `src/tui/{picker.rs,widgets/time_axis.rs}`
   - Result: builds without `chrono`, output unchanged
   - Tests: all existing tests, the two new unit tests
2. **Remove the advisory ignore**
   - Status: done
   - Files: `deny.toml`, `spec.md` (dependency table), `todo.md`,
     `rfcs/readme.md`, the planned `tasks/comtrade-crate.md` and
     `tasks/gui-tauri-leptos.md` (named `chrono`)
   - Result: `cargo deny check advisories` passes without an ignore
   - Tests: `cargo deny` locally and in CI (`deny.yml`)

## Decisions

Accepted with the proposals (2026-12-03):

1. JSON keeps the `chrono` form of the fractions (3, 6 or 9 digits).
2. `jiff` without default features: `std` and `serde` only.
