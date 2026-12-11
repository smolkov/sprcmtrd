# Development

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

## Code layout

| Path                        | Content                                                              |
|-----------------------------|----------------------------------------------------------------------|
| `crates/sprcmtrd-core/src/` | The library, for every interface                                     |
| `… comtrade/`               | COMTRADE files: reading, writing, export, validation, discovery      |
| `… analysis/`               | Signal analysis: statistics, events, phasors, symmetrical components |
| `… format/`                 | Text formatting: numbers, times, tables                              |
| `… view/`                   | State of a viewer: zoom, cursor, lines to draw, file picker          |
| `… theme/`                  | Color themes                                                         |
| `crates/sprcmtrd/src/`      | The program: command line and TUI                                    |
| `… command/`                | The commands (`info`, `list`, `view`, `stats`, …)                    |
| `… tui/`                    | TUI: state (`app.rs`), keys, widgets                                 |
| `… term/`                   | Terminal output shared by commands and TUI                           |
| `crates/sprcmtrd-egui/src/` | The desktop viewer                                                   |
| `crates/sprcmtrd/tests/data/` | Synthetic sample recordings (all revisions and formats)            |
| `spec.md`                   | Specification                                                        |

The commands and the viewer never use each other; both build on the library and
the shared modules `term` and `context`. `tests/layering.rs` of each crate
checks the layers.

The specification is `spec.md`, guidance for coding agents `agent.md` in the
repository root. `sbx/` holds a podman sandbox for running Claude Code on the
project (`sbx/README.md`).

## Releasing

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

## GitLab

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

## Documentation

This book lives in `docs/` (mdBook). Build and view it with:

```sh
mdbook serve docs --open
```

`.github/workflows/docs.yml` builds it on every push to `main` that changes
`docs/` and publishes it at <https://smolkov.github.io/sprcmtrd/>; pull
requests only build it. The repository needs Settings → Pages → Source:
"GitHub Actions".
