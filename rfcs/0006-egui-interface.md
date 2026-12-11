# Desktop viewer with egui

- RFC: 0006
- Status: accepted
- Spec: [TUI module](../spec.md#tui-module),
  [Architecture](../spec.md#architecture), [Theme](../spec.md#theme)

## Summary

A new crate `sprcmtrd-egui`: a desktop program that shows recordings as the
TUI does, with the same views, file picker and keys, in a window and with the
mouse. It draws the viewer state of `sprcmtrd-core`; what the TUI still keeps
to itself moves there first.

## Motivation

A terminal limits the plots: braille dots, few rows, no mouse. Comparing
curves of a disturbance needs resolution. RFC 0004 prepared the library for
more interfaces; this is the first one, and shows whether that split holds.

## Scope

In: what the TUI does (table below), mouse, drag and drop, CI, release
archives.
Out: the commands (`fault`, `locate`, …) in the window, several recordings at
once, changing keys, the browser, export of images, installers, crates.io.

## Guide-level explanation

`sprcmtrd-egui [PATH]` opens a recording, or the file picker for a directory.
Without a path it browses the current directory. `--theme` and `--secondary`
work as in `sprcmtrd`.

```
┌─ fault_01.cfg · SUBSTATION A · 1999 · 4.8 kHz ─────────────────────── □ × ┐
│ Open  Info  Phasors │ Plot RMS Harmonics Impedance │ Group  Primary  Theme│
├────────────┬──────────────────────────────────────────────────────────────┤
│ Analog     │ IA [A]    ╭╮  ╭╮  ╭╮ ┃                                       │
│ ☑ IA    A  │  812.4   ─╯╰──╯╰──╯╰─┃──                                     │
│ ☑ IB    A  │ IB [A]               ┃                                       │
│ ☐ IN    A  │ -406.1   ────────────┃──                                     │
│ Binary     │ TRIP     ▁▁▁▁▁▁▁▁▁▁██┃██                                     │
│ ☑ TRIP     │       -20 ms    0    ┃ 20 ms                                │
├────────────┴──────────────────────────────────────────────────────────────┤
│ loaded fault_01.cfg 2.1 MB                              cursor 12.4 ms    │
└───────────────────────────────────────────────────────────────────────────┘
```

| TUI | Window |
|-----|--------|
| Sidebar, `Space`, `a` | list with checkboxes; "all" / "none" |
| Plots, binary strips, time axis | the same rows, scrolled when they don't fit |
| RMS, harmonics, impedance, grouping | buttons; off with the reason as tooltip when not available |
| Phasors, info, help | windows that can stay open and follow the cursor |
| File picker and its search | a window with the same search, order and highlights |
| Configuration | theme only |

The TUI's default keys do the same here. With the mouse, over the plots:

| Mouse | Does |
|-------|------|
| click, drag | moves the cursor |
| `Ctrl` + wheel | zooms around the pointer |
| `Shift` + wheel, `Shift` + drag | pans |
| wheel | scrolls the channels |
| double click | shows the whole recording |
| drop a file on the window | opens it |

## Reference-level explanation

### Viewer state in core

`tui::app::App` mixes the state of a viewer with overlays, keys and colors.
Core gets `view::Viewer` with the first part **(proposal)**: the recording,
side, view, RMS DC setting, harmonic orders, grouping, time mode and selected
channel, and the rules on them (next available view, orders below half the
sample rate, back to the waveform for a recording without groups).

- Its changes return a typed notice or error. Each interface writes the text,
  because messages of core name no keys.
- Scroll positions, focus, overlays, key tables and threads stay in the
  interfaces.
- `Recording::zoom_at(factor, time)` for the wheel; `zoom` uses it.
- `Recording::trace` is split: the lines and the value at the cursor can be
  had separately, so moving the cursor doesn't compute the lines again.

### The crate

`crates/sprcmtrd-egui` depends on `sprcmtrd-core`, never on `sprcmtrd`; a
layering test checks it. A workspace member, but not a default one, so plain
`cargo build` and `test` stay as they are. It has `publish = false`
**(proposal)**: install with `cargo install --git … sprcmtrd-egui` or an
archive.

- **Drawing:** one `egui_plot` per analog row, its own zoom and drag switched
  off. `Recording::view` is the only time window; input changes it and every
  plot gets its bounds from it. Strips and time axis are painted directly, the
  phasor and R-X diagrams are plots with equal axes.
- **Speed:** egui redraws on each mouse move, so lines are kept until the time
  window, width, view or side changes. Columns are pixels; harmonics and
  impedance, which need a DFT per point, use at most 500 **(proposal)**.
- **Background work:** loading and scanning run in `std` threads with a
  channel, and wake the window with `request_repaint`. No tokio. A newer
  request replaces a running one, as in the TUI.
- **Errors:** in the status line for 5 s, as in the TUI. A path on the command
  line that can't be opened shows there too; the window still opens.
- **No console window** on Windows (`windows_subsystem`) in release builds.

### Themes and configuration

The window uses the same themes, also the user's. `term::themes` moves to
core as `theme`, with its own color type instead of ratatui's; text modifiers
and border lines are ignored in the window. ANSI names and indexes get fixed
RGB values, `reset` the default of the `kind`. `auto` follows the system.
**(proposal)**

`theme` is read from `config.toml`; the window never writes that file,
because it would have to keep the TUI's keys. A theme chosen there lasts for
the session. `[keys]` is ignored.

### Rust version, CI and release

- The crate needs **Rust 1.95**; the others stay at 1.88. `rust-version` is
  set in the crate, and the 1.88 job checks only the default members.
- A CI job runs clippy and the tests with `-p sprcmtrd-egui` on Linux, macOS
  and Windows, and `cargo +1.95 check` on Linux.
- `release.yml` builds an archive `sprcmtrd-egui-vX.Y.Z-<target>` for each
  target it has. GitLab stays without it until MinGW is tried.

## Dependencies

| Crate | For |
|-------|-----|
| `eframe` 0.38 (no default features; `glow`, `wayland`, `x11`, `default_fonts`) | window and drawing |
| `egui_plot` 0.39 | plots |
| `egui_kittest` 0.38 (tests only) | finds and clicks widgets without a screen |
| `clap`, `dirs`, `tracing-subscriber` | options, config path, log; used already |
| `toml` in core | theme files; used already |

Tried in a small program and a copy of the workspace:

| eframe | Rust | `cargo deny check advisories` |
|--------|------|------|
| 0.33, the newest for Rust 1.88 | 1.88 | **fails**: `ttf-parser` unmaintained |
| 0.38 with `accesskit` | 1.95 | **fails**: `zbus_names`, `zvariant` unmaintained |
| 0.38 without `accesskit` | 1.95 | passes |

- So there is **no screen reader support** for now.
- A window with one plot is a 7.4 MB binary and links only the C library on
  Linux: no GTK or WebKit packages to build it. Graphics libraries are loaded
  when it starts.
- `Cargo.lock` grows from 265 to 479 packages; the 1.88 check of the other
  crates still passes.
- Not tried: a real window, Rust 1.95 itself (built with 1.99), macOS, Windows.
- `glow` needs OpenGL, which **remote desktops and virtual machines** may
  lack. `wgpu` is the alternative; step 2 tries it.

## Testing

- Core: `Viewer` without an interface. The TUI tests pass unchanged, as proof
  that its behaviour stays.
- `egui_kittest`: views, checkboxes, picker, keys and mouse on the sample
  recordings. No image comparisons; they differ between systems.
- By hand: each step in a real window; a recording of 100 MB stays smooth.

## Implementation plan

1. **Viewer state in core**
   - Status: done
   - Files: core `view/viewer.rs`, `recording.rs`, `plot.rs`; `tui/`
   - Result: the TUI works on `Viewer`; no change for users
   - Tests: rules of `Viewer`; TUI tests unchanged
2. **Window with waveforms**
   - Status: done
   - Files: `crates/sprcmtrd-egui/`, `Cargo.toml`, `.github/workflows/ci.yml`
   - Result: opens a recording; channels, strips, cursor, zoom, pan, keys
   - Tests: channels, keys, mouse; layering; a try on Windows and over RDP
3. **File picker**
   - Status: done
   - Files: `sprcmtrd-egui` `picker.rs`, `load.rs`
   - Result: browse and search; drop a file
   - Tests: search, navigation, a replaced scan
4. **All views**
   - Status: done
   - Files: `sprcmtrd-egui` `plot.rs`, `impedance.rs`, `phasors.rs`
   - Result: RMS, harmonics, impedance, grouping, phasors, info, help
   - Tests: each view; a recording without line frequency or groups
5. **Themes**
   - Status: done
   - Files: core `theme`; `term/themes/`, `sprcmtrd-egui`
   - Result: the same themes in both; the TUI's look unchanged
   - Tests: every built-in theme; user themes; existing theme tests
6. **Release**
   - Status: built; done with the first release that has the archives
   - Files: `release.yml`, `README.md`, `docs/src/`
   - Result: archives on GitHub, a chapter in the book
   - Tests: the archives start on Linux, macOS and Windows

Each step updates `spec.md`.

## What was built differently

- Core also got `format::sections` (the text of the info overlay) and
  `theme::phase_index` (phase to color), so both interfaces share them.
- A missing glyph shows as a box: egui's own fonts have Latin, Greek and
  Cyrillic letters. eframe's `system_fonts` would find others, but adds 19
  packages.
- Ctrl+C does not quit, unlike in the terminal.
- `theme::Style` of the window softens a selection color that is one of the
  16 terminal colors, which are too strong behind colored text.

Checked on Linux in a Wayland compositor without a screen, with software
OpenGL: all views, the picker, themes. A recording of 105 MB (16 channels, 2.5
million samples): moving the cursor takes less than 8 ms per frame, a zoom step
70 to 100 ms, the change to RMS over the whole recording 0.9 s.

Open: a try on Windows, macOS and over RDP (and with it `wgpu`); dropping
files on Wayland, which `winit` 0.30 doesn't support.

## Decisions

The user's order to build it accepted the proposals:

1. **Rust 1.95 for this crate only.** 1.88 would mean ignoring an advisory.
2. **Tauri:** this replaces `tasks/gui-tauri-leptos.md`. One desktop viewer is
   enough to maintain, and this one needs no web view.
3. **Themes** are shared with the TUI.
