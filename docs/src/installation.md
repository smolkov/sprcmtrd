# Installation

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

**Desktop viewer:** `sprcmtrd-egui` shows recordings in a window (see [Desktop viewer](desktop.md)). It is in its
own archive, `sprcmtrd-egui-vX.Y.Z-…`, or with Cargo (Rust 1.95 or newer):

```sh
cargo install --git https://github.com/smolkov/sprcmtrd --locked sprcmtrd-egui
```

## Shell completion

Tab completion offers subcommands, options and the COMTRADE recordings in the
typed directory and its subdirectories. The Debian package installs it; for
other installations see [Shell completion](commands/completions.md).
