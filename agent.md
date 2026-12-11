# Agent information file

Guidance for coding agents working on `sprcmtrd`, a terminal viewer for
COMTRADE (IEEE C37.111) recordings: CLI commands plus a ratatui TUI, and a
desktop viewer with egui.

- `spec.md` is the source of truth for behaviour. The user edits it directly;
  re-read it before starting a task ("reload spec"), implement what it says, and
  update it in the same change when behaviour changes or a decision is made.
- `README.md` and the book in `docs/` (mdBook, `docs/src/`) are the user
  documentation. Update both when commands, options, keys, configuration or the
  release process change: a new command gets a page in `docs/src/commands/`
  and a line in `docs/src/SUMMARY.md`. Check with `mdbook build docs`.

## Workflow

- Plan first: before changing files for a task, write a plan (what changes,
  in which files, which decisions the spec leaves open, how it is tested) and
  ask the user to approve it. Build only after the approval, and only what
  the plan says; a change of the plan needs a new approval. Questions and
  read-only investigation need no plan.
- Update `readme.md` when commands, options, keys, configuration or the release
  process change.
- Update `todo.md` when tasks are identified or completed.
- Plans go into `tasks/` (one file per task, format and status values in
  `tasks/README.md`). Keep the status line of the task file and the table in
  `tasks/README.md` up to date in the same commit.

## Commands

Run all of these before declaring work done. CI runs exactly these:

```sh
cargo fmt --all --check                              # rustfmt.toml: max_width = 120
cargo clippy --locked --all-targets -- -D warnings  # no warnings allowed
cargo test --locked                                 # unit, TUI render, CLI tests
cargo +1.88 check --locked --all-targets            # minimum supported Rust
cargo check --locked -p sprcmtrd-core --target wasm32-unknown-unknown
# The desktop viewer is not a default member:
cargo clippy --locked -p sprcmtrd-egui --all-targets -- -D warnings
cargo test --locked -p sprcmtrd-egui
cargo +1.95 check --locked -p sprcmtrd-egui --all-targets
```

- Run `cargo fmt --all` after edits; CI fails on unformatted code.
- `--locked`: a dependency or version change must update `Cargo.lock` in the same
  commit (`cargo check` without `--locked` updates it).
- MSRV is 1.88 (`rust-version` in `Cargo.toml`; let-chains need it). New
  dependencies must build with 1.88; `cargo add` picks compatible versions.
- To reproduce CI failures that pass locally, run the tests in a clean
  environment: `env -i HOME=$HOME PATH=$HOME/.cargo/bin:/usr/bin:/bin CI=true cargo test --locked`.

## Architecture

```
crates/sprcmtrd-core/     library for every interface (TUI, CLI, later GUIs); no UI
src/comtrade/   cfg.rs, dat.rs, cff.rs, check.rs, discover.rs, search.rs, export.rs, write.rs, save.rs, mod.rs
src/analysis/   signal analysis: phasor.rs (Window, DFT), sequence.rs, complex.rs, compare.rs, stats.rs, events.rs, fault.rs, dc_offset.rs, locate.rs, trend.rs, harmonics.rs, impedance.rs, power.rs, rms.rs
src/format/     text formatting: si, time, rate, bytes, table, key_values, summary
src/select.rs   channels, windows, V/I groups by user input; select::Error
src/view/       viewer state, drawn by the interfaces: viewer.rs (Viewer: view, side, orders …),
                recording.rs (channels, zoom, cursor), phasors.rs (at the cursor),
                plot.rs (PlotView, lines to draw), picker.rs (file picker entries, scan),
                query.rs (search text of the file picker)
src/theme/      color themes of all interfaces: *.toml, Catalog, ThemeSpec, Color, ThemeKind
src/error.rs    comtrade::Error
tests/          layering.rs (allowed dependencies and module layers)

crates/sprcmtrd/          the program
src/command/    info, list, check, view, chart (braille charts of view and compare --plot), events, fault, dc_offset, stats, phasors, trend, harmonics, impedance, locate, compare, power, export, cut, convert, completions + shared formatting (si, time, table)
src/tui/        app.rs (state, key and action dispatch), keys.rs (Action, BINDINGS, KeyMap),
                picker.rs (background directory scan), event.rs, theme.rs, widgets/
src/args.rs     clap definitions      src/config.rs   config.toml load/save
src/context.rs  Context (global options, config) for commands and TUI
src/complete.rs dynamic shell completion of recordings (COMPLETE=<shell> sprcmtrd)
src/term/       terminal output: Spinner, LiveTable, Palette colors (only on a terminal, never color
                alone), background, fit, terminal_width
src/logging.rs  tracing setup
tests/cli.rs    CLI integration tests  tests/data/     sample recordings

crates/sprcmtrd-egui/     the desktop viewer (egui; Rust 1.95, not on crates.io)
src/app.rs      App: toolbar, status line, what keys do    src/keys.rs   its keys (BINDINGS)
src/plot.rs     rows, strips, time axis, mouse, line cache src/impedance.rs  R-X diagrams
src/picker.rs   file picker     src/windows.rs  info, phasors, themes, help
src/load.rs     loading and scanning in threads            src/style.rs  colors from the themes
```

- **Layering:** `sprcmtrd-core` has no UI, async or command line dependency,
  prints nothing, and names no option or key in a message; `sprcmtrd` adds
  those. In it, `analysis` and `format` build on `comtrade` only: put signal
  analysis there (with tests) and let commands only format results. In
  `sprcmtrd`, `command` (CLI) and `tui` never use each other; what they share
  goes into the library, `term` or `context`, and `main.rs` picks the side.
  The library is re-exported, so `crate::comtrade::…` works in `sprcmtrd`.
  `sprcmtrd-egui` uses the library only, never `sprcmtrd`.
  `tests/layering.rs` of each crate fails when a layer uses what it must not.
- **Async:** only the TUI event loop uses Tokio. Blocking work (loading a `.dat`,
  directory scans) runs in `spawn_blocking` and reports back through
  `event::Message`.
- **Commands:** each subcommand has an `XxxArgs` struct in `args.rs`
  (`Command::Stats(StatsArgs)`) and its behaviour in `command/xxx.rs` as
  `impl StatsArgs { pub fn run(self, ctx: &Context) }`; `Command::run` only
  dispatches. A new command adds a variant, its `Args` struct and the module.
- **Key bindings:** one table, `BINDINGS` in `tui/keys.rs`. Help overlay, footer
  hints, configuration overlay and `config.toml` names are generated from it.
  Add new actions there; never hard-code key hints elsewhere.
- **Errors and exit codes:** library errors are `comtrade::Error`; commands use
  `anyhow`. `main.rs` maps file errors (including I/O `NotFound`) to exit 3,
  invalid content to 4, everything else to 1; clap uses 2.
- **Large files:** `.dat` is memory mapped; plots use min/max decimation
  (`AnalogChannel::plot_segments`, `BinaryChannel::strip`). Keep rendering
  O(columns) per channel, not O(samples).

## Code style

- Match the surrounding code: naming, comment density, idioms. Doc comments on
  all public items; comments explain *why*, not what.
- Keep functions reasonably short; prefer small helpers over long match arms.
- No `unwrap()` on user input or I/O outside tests; `expect("reason")` only for
  real invariants.
- Theme colors and modifiers come from `tui/theme.rs` roles, filled from the
  theme files (`theme/*.toml` in core); never hard-code a color or a theme
  modifier in a widget, and draw blocks with `theme.block()` /
  `theme.title()`. `dark` and `light` stay on the 16 ANSI colors (only
  `plot_shades` use 256 colors) so the terminal scheme applies. Everything
  must stay readable with `--no-color` (`Theme::plain`, modifiers only).

## Testing

- Add tests with every change: unit tests next to the code, TUI rendering with
  ratatui `TestBackend` (see `tui/widgets/mod.rs` tests), CLI behaviour and exit
  codes in `tests/cli.rs` with `assert_cmd`.
- `crates/sprcmtrd/tests/data/` holds small **synthetic** recordings (1991 ASCII, 1999 BINARY,
  1999 ASCII 4 s at 1 kHz, 2013 BINARY32, 2013 FLOAT32 `.cff`, a broken `.cfg`). They are binary for git
  (`.gitattributes`); never let tools rewrite line endings. Adding a file there
  changes `list` output, so update `list_shows_recordings_and_errors`.
- Tests must never touch the user's real files: TUI test apps use
  `config_path: None` or a temp dir, CLI tests set `SPRCMTRD_CONFIG` to a
  non-existent or temp path.
- Tests run on Linux, macOS and Windows in CI: build expected paths with
  `Path::join(...).display()`, never hard-code `/` in displayed paths.
- The window is tested without a screen with `egui_kittest`
  (`sprcmtrd-egui/src/app/tests.rs`): keys, mouse, widgets by their label.
- For TUI changes, also check a real terminal: run the binary in `tmux`
  (`tmux new-session -d -s t -x 110 -y 30 "./target/debug/sprcmtrd crates/sprcmtrd/tests/data"`,
  `tmux send-keys`, `tmux capture-pane -p`; `-e` shows colors). Send `Esc` and the
  next key in separate `send-keys` calls, otherwise they arrive as `Alt+key`.

## Pitfalls

- **Terminal keys:** many combinations are not distinguishable in the legacy key
  encoding (`Ctrl+Shift+P`, `Ctrl+,`). The TUI enables the kitty keyboard
  protocol when supported; every such binding needs a plain fallback key.
  Character keys match ignoring Shift (`T`, `?` arrive with SHIFT set).
- **textplots** (`view`) panics for width < 32 or height < 3 braille pixels.
- **Cursor** always sits on a sample time (`Recording::set_cursor`); the time
  axis shows it with as many ms decimals as the sample period needs.
- **Files change on disk:** the user's editor may reformat or edit files while
  you work. Re-read a file before editing it, and run `git diff` before every
  commit to make sure only intended changes are included.

## Sandbox

`sbx/start.sh` runs Claude Code in a podman container (spec: `sbx/sandbox.md`,
usage: `sbx/README.md`). Inside it the agent has no permission prompts; only
the repository is mounted, git pushes over HTTPS with the tokens from
`sbx/.env`, and force pushes and deletions are denied in `sbx/settings.json`.
Never commit `sbx/.env`. Changes to `sbx/` should keep the image small: the
host's podman uses `vfs` storage on a nearly full disk.

## Git workflow

- Commit or push only when the user asks. Never amend or force-push.
- Before committing, show/inspect `git status` and `git diff`. Commit the user's
  own unrelated edits (e.g. to `spec.md` or the header banner) as a separate
  commit and say so.
- Commit messages: short imperative subject, body with the why and a bullet
  list for larger changes.
- Remotes: `origin` (GitHub, public) and `gitlab` (company GitLab, `main`
  tracks `gitlab/main`). "Push" means both unless the user says otherwise:
  `git push origin main && git push gitlab main`.
- After pushing to GitHub, check the CI run (public API, no token needed):
  `curl -s "https://api.github.com/repos/smolkov/sprcmtrd/actions/runs?per_page=1"`.
  The GitLab API needs a login; ask the user for pipeline logs.

## Releases

1. On a branch `release-X.Y.Z`: bump `version` in `Cargo.toml` (twice: the
   workspace and its `sprcmtrd-core` dependency) and run
   `cargo check` to update `Cargo.lock`; update the version in the `.deb`
   names of the README and `docs/src/installation.md` and in
   `docs/src/introduction.md`; run all checks and commit as `Release X.Y.Z`;
   push the branch and open a pull request. The user merges it (direct pushes to `main` are not used).
2. After the merge, an annotated tag on `main`, pushed to both remotes, and
   `main` to GitLab:
   `git tag -a vX.Y.Z -m "sprcmtrd X.Y.Z" && git push origin vX.Y.Z && git push gitlab main vX.Y.Z`.
   Usually the user does this.
3. GitHub (`.github/workflows/release.yml`) checks the tag (matches
   `Cargo.toml`, on `main`), tests, `cargo package` of both published crates, `cargo deny`;
   builds Linux x86_64/aarch64, macOS x86_64/aarch64 and Windows MSVC
   (archives of `sprcmtrd` and `sprcmtrd-egui` with binary, README, licenses), Debian packages for both Linux
   targets (`cargo deb`); after the approval of the environment `release` it
   publishes a release with `SHA256SUMS`, then the crates on crates.io,
   `sprcmtrd-core` first (Trusted Publishing, no token; skipped when the version
   is there already; the first version of a new crate is published by hand).
   GitLab (`.gitlab-ci.yml`, `ci/*.sh`) builds Linux x86_64/aarch64 (with
   `.deb`) and Windows MinGW on Linux runners and creates a release from the
   package registry.
4. Verify: download an archive, `sha256sum --check --ignore-missing SHA256SUMS`,
   run `--version`; install the `.deb` in a clean container
   (`podman run --rm -v ./dist:/deb:ro debian:trixie-slim …`).

Packaging settings are in `crates/sprcmtrd/Cargo.toml` (license `MIT OR Apache-2.0`, metadata,
`include`, `[package.metadata.deb]`) and the root `Cargo.toml` (version,
release profile); completion stubs for the
`.deb` are in `crates/sprcmtrd/packaging/completions/`. The release workflow publishes on
crates.io; `cargo publish` by hand only if the workflow can't, from the tagged
commit, after `cargo package -p sprcmtrd-core -p sprcmtrd --locked`, the library first. `cargo deny` fails on yanked
crates (`yanked = "deny"`), so update them before a release.

The tag must match `Cargo.toml` or both release pipelines stop. Test changes to
`ci/*.sh` locally in the CI images with podman before pushing a tag.
