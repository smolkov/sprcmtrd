# Workspace with `sprcmtrd-core` and `sprcmtrd`

- RFC: 0004
- Status: accepted
- Spec: [Architecture](../spec.md#architecture),
  [Comtrade module](../spec.md#comtrade-module),
  [Dependencies](../spec.md#dependencies)

## Summary

The project becomes a Cargo workspace of two crates. `sprcmtrd-core` holds
everything a user interface needs but doesn't draw: COMTRADE files, signal
analysis, channel and window selection, the state of a viewer. `sprcmtrd`
keeps the command line and the TUI. Users see no change.

## Motivation

More interfaces are planned (egui, Dioxus). They need the same files,
analysis and viewer behaviour, without clap, ratatui and tokio. Today part of
that logic is in the wrong place for them: `command/` finds channel groups
and pairs recordings, `tui/` does zoom, cursor and plot data. A second
interface would have to copy it. A crate boundary also lets the compiler keep
the layers apart, which `tests/layering.rs` does by text search.

## Scope

In: the workspace, moving the code, CI, release, docs.
Out: any GUI (each gets its own RFC), behaviour changes, new analysis,
publishing a stable library API.

Replaces `tasks/comtrade-crate.md` and stage 1 of `tasks/gui-tauri-leptos.md`,
which split the library into two crates (`sprcmtrd-comtrade` and core). One is
enough: no one needs the file format without the analysis yet.

## Guide-level explanation

`cargo install sprcmtrd`, the commands, keys, output and exit codes stay. For
developers:

```
Cargo.toml               workspace only, no package
README.md, docs/, spec.md, rfcs/, ci/, sbx/   as today
crates/
  sprcmtrd/              the program: src/, tests/ (with data/), packaging/
  sprcmtrd-core/         the library
  sprcmtrd-egui/         later
  sprcmtrd-dioxus/       later
```

Every interface depends on core; interfaces never depend on each other.

## Reference-level explanation

### Workspace

- **Virtual root:** `members = ["crates/*"]`, `resolver = "3"`. `src/`,
  `tests/` and `packaging/` move to `crates/sprcmtrd/` with `git mv`.
- `default-members = ["crates/sprcmtrd", "crates/sprcmtrd-core"]`: plain
  `cargo test`, `clippy` and `cargo run` work at the root. A later GUI is a
  member but not a default one, so its system libraries and minimum Rust
  version don't burden the rest. **(proposal)**
- `[workspace.package]`: one version, edition, `rust-version` 1.88, license,
  for both. It comes first in `Cargo.toml`: the tag checks read the first
  `version =` line. `sprcmtrd` depends on core with `=X.Y.Z`. **(proposal)**
- `crates/sprcmtrd/src/lib.rs` re-exports `analysis`, `comtrade`, `error` and `format`, so
  `crate::comtrade::…` and the public paths of `sprcmtrd` stay.

What the move touches:

- `.gitattributes`: `crates/sprcmtrd/tests/data/** -text`. The old pattern only
  matches at the root, and Windows would convert the line endings of samples.
- Core's tests read the same samples: `../sprcmtrd/tests/data`.
- The `include` list moves unchanged, so your own recordings in `tests/data`
  stay out of the package.
- `README.md` stays at the root (`readme = "../../README.md"`, also in the `.deb`
  assets). Each crate gets a copy of the licenses, so packages contain them.
- `cargo deb -p sprcmtrd` in `release.yml` and `ci/build-release.sh`. Binaries
  stay in `target/`.
- Installing from source: `cargo install --path crates/sprcmtrd`, and `cargo
  install --git … sprcmtrd`, which stays unique with more programs.
- `[profile.release]` works only at the root, which isn't published: release
  binaries stay as they are, but `cargo install sprcmtrd` from crates.io builds
  without LTO and stripping (9.4 instead of 6.1 MB).

### What core contains

| Module | From | Content |
|--------|------|---------|
| `comtrade`, `error` | `src/` | unchanged, plus `save` (from `command/convert.rs`) and the list `Filters` |
| `analysis` | `src/` | unchanged, plus the calculations in `command/` (`compare`, `impedance`, `locate`, `power`) |
| `format` | `src/` | unchanged |
| `select` | `command/mod.rs`, `fault.rs`, `compare.rs` | channels, time window, analysis window, trend grid, V/I groups; the two copies of "current group with factor" become one |
| `view` | `tui/recording.rs`, `picker.rs`, `app.rs`, `widgets/plot.rs` | `Recording` (visible channels, zoom, pan, cursor), `PlotView`, plot traces, group names, directory scan and its filter |

Stays in `sprcmtrd`: everything that prints, draws or reads keys, the JSON
output structs, and `config` and `term/themes`. Those two are terminal
specific today (key names, ANSI colors); the first GUI RFC decides what it
shares. **(proposal)**

### Rules for core

These keep every later interface possible:

- **No UI or runtime:** no clap, ratatui, crossterm, tokio or anyhow. Allowed:
  `jiff`, `memmap2`, `regex`, `serde`, `serde_json`, `thiserror`, `tracing`.
- **No terminal:** nothing is printed, and no message names an option
  (`--current`) or key. Errors are typed; `sprcmtrd` adds the hint.
- **Blocking, interruptible:** long work (scan, load) is a plain function
  with a callback that can stop it. The interface picks the thread.
- **Thread-safe:** what an interface holds (`Comtrade`, `view::Recording`) is
  `Send + Sync`; the `OnceCell`s in `Recording` become `OnceLock`s.
- **Own units:** `view` takes times, values and a number of columns, never
  terminal cells.
- **Builds for `wasm32-unknown-unknown`**, for Dioxus on the web. Files come
  in through `Comtrade::from_readers` there. **(proposal)**

### Errors and exit codes

Selection errors are a new `select::Error`, not variants of `sprcmtrd::Error`:
`main.rs` gives the latter exit code 3 or 4, and an unknown channel must stay
1. `UsageError` (exit 2) stays in `command/`; `save` returns a typed error that
`convert` and `cut` turn into it.

### CI and release

- `cargo fmt --all --check`; a job for the wasm check of core; `deny.yml`
  also watches `crates/*/Cargo.toml`.
- `verify` runs `cargo package --workspace --locked` instead of `cargo publish
  --dry-run`: alone, `sprcmtrd` doesn't package until its core is on crates.io.
- `crates-io` publishes core, then `sprcmtrd`, each skipped if it is there.
- **First release only:** Trusted Publishing can't create a crate. Before
  pushing the tag, the owner publishes core by hand from the merged commit
  (`cargo publish -p sprcmtrd-core --locked`, token revoked afterwards) and
  adds the publisher in its settings on crates.io, as for `sprcmtrd`.
- Core's README says: made for sprcmtrd, its API may change in any release.

## Dependencies

No new ones. The existing ones are divided between the crates.

## Testing

- All existing tests pass; those in `tests/cli.rs` unchanged, as proof that
  output and exit codes stay. Tests move with their code.
- `tests/layering.rs` keeps the command/TUI rule. A new one in core checks its
  allowed dependencies and that `comtrade` uses no module above it.
- Tried on a copy (step 1 only): all tests pass except the layering test that
  step 1 changes; builds with 1.88 and for wasm; `cargo package --workspace`
  and `cargo deb` work.

## Implementation plan

Steps 2 to 4 are separate pull requests; the work can stop after any of them.

1. **Workspace, move the library**
   - Status: done
   - Files: `Cargo.toml`, `crates/`, `.gitattributes`, `.github/`,
     `.gitlab-ci.yml`, `ci/`, `spec.md`, `agent.md`, `README.md`, `docs/src/`
   - Result: two crates; `comtrade`, `analysis`, `format`, `error` moved with
     `git mv`; release workflow ready for both
   - Tests: all existing, both layering tests, the wasm build
2. **Selection**
   - Status: todo
   - Files: core `select`; `command/`, `args.rs`
   - Result: channels, windows and V/I groups found in core, typed errors
   - Tests: unit tests for each error; CLI messages unchanged
3. **Calculations of the commands**
   - Status: todo
   - Files: core `analysis`, `comtrade`; `command/`
   - Result: commands only parse options and format results
   - Tests: unit tests for the moved functions
4. **Viewer state**
   - Status: todo
   - Files: core `view`; `tui/`
   - Result: the TUI draws what core's `view` gives it
   - Tests: zoom, pan, cursor and traces without a terminal; TUI render tests

## Decisions

1. Virtual root, the program in `crates/sprcmtrd` (2026-12-11).
2. Viewer state (step 4) moves now, not with the first GUI (2026-12-11).
