# One app for desktop and Android with Dioxus

- RFC: 0007
- Status: draft
- Spec: [TUI module](../spec.md#tui-module),
  [Architecture](../spec.md#architecture), [Theme](../spec.md#theme)

## Summary

A new crate `sprcmtrd-dioxus`: one graphical viewer for Linux, macOS, Windows
and Android. It has one user interface whose layout follows the width of the
window, from a phone to a large monitor. It shows what the TUI shows, from
the viewer state in `sprcmtrd-core`.

## Motivation

Recordings are also needed where there is no computer: in a substation, on a
phone or tablet, from a mail or a USB stick. The TUI can't go there. One
interface for all devices is one thing to learn, test and maintain.

## Scope

In: what the TUI does, touch and mouse, the responsive layout, opening files
on Android, an APK and desktop archives on GitHub.
Out: the commands (`fault`, `locate`, …), iOS, the browser, Play Store,
fetching recordings from devices or servers, opening from other apps
("Open with"), changing keys, themes of the user.

## Guide-level explanation

The layout depends only on the width, not on the device: a narrow desktop
window looks like a phone.

| | Compact, below 600 px | Medium, 600 to 1000 px | Wide, from 1000 px |
|---|---|---|---|
| Typical | phone | tablet, phone on its side | desktop |
| Channels | sheet from the bottom | drawer from the left | sidebar, always there |
| Views | tabs at the bottom | tabs at the top | tabs at the top |
| Cursor values | in the row's title | in the row's title | column left of the plot |
| Info, phasors, files | whole screen | panel on the right | panel on the right |
| R-X diagrams | below each other | side by side | side by side |

```
 Compact                    Wide
┌──────────────────────┐   ┌ fault_01.cfg · SUBSTATION A ───────────────────┐
│ ☰ fault_01.cfg     ⋮ │   │ Open  Plot RMS Harmonics Impedance   Group  ⋮  │
│ IA         -812.4 A  │   ├──────────┬─────────────────────────────────────┤
│ ─╮╭╮╭╮╭─┃─────────── │   │ ☑ IA   A │ IA [A]  ─╮╭╮╭╮╭─┃──────────────     │
│ IB          406.1 A  │   │ ☑ IB   A │ -812.4                              │
│ ─╮╭╮╭╮╭─┃─────────── │   │ ☐ IN   A │ IB [A]  ─╮╭╮╭╮╭─┃──────────────     │
│ TRIP  ▁▁▁▁▁███████   │   │ ☑ TRIP   │ TRIP    ▁▁▁▁▁▁▁▁┃██████████████     │
│ -20 ms  0  ┃  20 ms  │   │          │ -20 ms     0    ┃    20 ms          │
├──────────────────────┤   └──────────┴─────────────────────────────────────┘
│ Plot  RMS  Harm   Z  │
└──────────────────────┘
```

| Does | Touch | Mouse |
|------|-------|-------|
| move the cursor | tap, or drag its handle on the time axis | click, drag |
| zoom | two fingers | `Ctrl` + wheel |
| pan | swipe sideways | `Shift` + wheel |
| scroll the channels | swipe up, down | wheel |
| whole recording | double tap | double click |

With a keyboard, the TUI's default keys work on every device.

**Files on Android:** "Import" opens the system's file chooser; `.cfg` and
`.dat` are chosen together, or one `.cff`. The app keeps a copy, listed in the
same searchable file picker as on the desktop, where it can be deleted.

## Reference-level explanation

### Viewer state in core

This RFC needs the `view::Viewer` of
[RFC 0006](0006-egui-interface.md#viewer-state-in-core). Whichever is built
first does that step.

### The crate

- `crates/sprcmtrd-dioxus`, one program with the features `desktop` and
  `mobile`. It depends on `sprcmtrd-core` only; `publish = false`.
- **Outside the workspace** (`exclude` in the root `Cargo.toml`), with its own
  `Cargo.lock` and `deny.toml`. `cargo deny` checks a whole lock file, and
  Dioxus doesn't pass (see Dependencies); this keeps the check strict for the
  programs on crates.io. **(proposal)**
- On all four systems the Rust code runs natively and the system's web view
  shows the page, so core is used directly, also on Android.

### One layout

- **One set of components;** CSS decides by width and height. No component
  asks for the system; only opening files differs, behind one function.
- Controls are at least 48 px high where the pointer is a finger
  (`pointer: coarse`), and nothing needs hovering.
- Below 480 px of height (a phone on its side) the bars hide while the plot is
  used.
- Turning the device or resizing keeps recording, time window and cursor.
- On Android, back closes the sheet or panel that is open, then the app.
- Colors: dark and light with the phase colors, following the system.

### Plots

- Each row is an SVG with one path per trace, from `Recording::trace` with the
  row's pixels as `columns`. Harmonics and impedance, a DFT per point, use at
  most 500 points. **(proposal)**
- The cursor is an element of its own: moving it changes no path.
- While two fingers zoom or one pans, the old path is stretched or moved; it
  is computed again at most once per frame.
- Rows outside the screen aren't computed.
- Goal: 30 frames per second on a mid-range phone with 6 analog rows. Step 1
  measures it; if SVG misses it, the rows become canvases. **(proposal)**

### Files on Android

- Android gives apps no paths, only streams of the chosen files. They are
  copied to the app's private folder, one folder per import; from there
  `Comtrade::open`, the scan and the search work unchanged.
- A `.cfg` without its `.dat`: a message names the missing file and offers to
  choose it. A failed import leaves nothing behind.
- The app asks for **no permissions**, not even for the network, and is left
  out of Android's cloud backup: recordings can be confidential.

### CI and release

- A CI job runs clippy and the tests of the crate for the desktop, and `cargo
  check` for `aarch64-linux-android`.
- `release.yml` adds desktop archives and an APK for `arm64-v8a`. Android
  accepts updates only with the same signing key. It is made once, kept as a
  secret of the environment `release`, and backed up: a lost key means
  everyone reinstalls.
- The version is that of the workspace; the tag check compares both.

## Dependencies

`dioxus` 0.7.10; `dioxus-ssr` for tests; `dioxus-cli` (`dx`) to build the APK.

Tried: `cargo deny check advisories` on a small program. All findings are
"unmaintained", none is a vulnerability:

| Version | Fails because of |
|---------|------------------|
| 0.7.10, stable | `paste` (images), `fxhash` (web view), `proc-macro-error` (GTK 3, Linux) |
| 0.8.0-alpha.4 | `proc-macro-error` |

The crate's own `deny.toml` ignores these three, each with its reason, and
fails on any other.

- `cargo check` for `aarch64-linux-android` works for core and for the small
  Dioxus program.
- **Linux desktop** needs WebKitGTK to build and to run (`libwebkit2gtk-4.1`,
  `libxdo`), which is not installed here.
- **Android** needs the SDK, NDK and `dx`, none installed here.
- **Not tried:** a running app on any system, drawing speed, the file chooser
  on Android.

## Testing

- Components: rendered to HTML with `dioxus-ssr`, for each view and for
  recordings without line frequency or groups.
- Import: pairing, missing and broken files, as plain functions.
- By hand, each step: 360, 800 and 1400 px wide, both orientations, one real
  phone, Linux and Windows.

## Implementation plan

1. **Proof**
   - Status: todo
   - Files: a throwaway crate, not merged
   - Result: an APK on a real phone imports a recording and zooms it with two
     fingers; the same on Linux. Speed, APK size and `dx` noted here
   - Tests: the goal of 30 frames. **Missed: stop, or canvas; asked first**
2. **Viewer state in core**
   - Status: todo
   - Files: as step 1 of RFC 0006
   - Result: the TUI works on `Viewer`
   - Tests: as there
3. **Responsive viewer**
   - Status: todo
   - Files: `crates/sprcmtrd-dioxus/`, `Cargo.toml`, `ci.yml`
   - Result: waveforms, strips, channels, cursor, zoom in all three widths
   - Tests: components; gestures by hand
4. **Files**
   - Status: todo
   - Files: `sprcmtrd-dioxus` `files.rs`, `picker.rs`
   - Result: picker and search everywhere, import on Android
   - Tests: import, search
5. **All views**
   - Status: todo
   - Files: `sprcmtrd-dioxus` `views/`
   - Result: RMS, harmonics, impedance, grouping, phasors, info
   - Tests: each view
6. **Release**
   - Status: todo
   - Files: `release.yml`, `README.md`, `docs/src/`
   - Result: signed APK and desktop archives, a chapter in the book
   - Tests: install and update on a phone; archives on three systems

Each step updates `spec.md`.

## Open questions

1. **egui too?** RFC 0006 and this one both make a desktop viewer. Proposed:
   only one. If step 1 succeeds, this replaces 0006; if not, 0006 is built for
   the desktop. The Tauri plan is dropped either way.
2. **Unmaintained dependencies:** ignore the three findings for this crate?
   Proposed: yes, as it is separate. Otherwise Dioxus is not possible today.
3. **Import by copying:** proposed: yes. It costs space on the phone, but
   large files open fast and the search works.
