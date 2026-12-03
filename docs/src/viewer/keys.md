# Keys

| Key                 | Action                                        |
|---------------------|-----------------------------------------------|
| `q`, `Ctrl+c`       | Quit (closes an open overlay first)           |
| `o`, `Ctrl+p`       | Open file picker                              |
| `i`                 | Recording info overlay                        |
| `?`                 | Help overlay                                  |
| `c`, `Ctrl+,`       | Configuration overlay                         |
| `Tab`               | Switch focus sidebar / plot                   |
| `↑`/`↓`, `k`/`j`    | Select channel (sidebar), zoom (plot)         |
| `Ctrl+↑`/`Ctrl+↓`, `K`/`J` | Move 10 channels (sidebar), scroll 10 lines (help, info) |
| `Home`/`End`        | First / last channel (sidebar), top / bottom (help, info) |
| `PgUp`/`PgDn`       | Scroll plots one page up / down               |
| `Space`             | Show / hide selected channel                  |
| `a`                 | Show all / hide all channels                  |
| `+`/`=`, `-`        | Zoom in / out (time, around the cursor)       |
| `←`/`→`, `h`/`l`    | Move cursor                                   |
| `Shift+←`/`→`, `H`/`L` | Pan the view                               |
| `0`                 | Reset zoom (whole recording)                  |
| `t`                 | Jump cursor to trigger                        |
| `p`                 | Primary / secondary values                    |
| `w`                 | Waveform (from any view)                      |
| `v`                 | Next view: waveform, RMS, harmonics, impedance |
| `r`                 | Waveform / sliding RMS                        |
| `d`                 | RMS with / without DC                         |
| `f`                 | Waveform / harmonics over time                |
| `1` … `9`           | Harmonics view: show / hide order 1 … 9       |
| `z`                 | Waveform / impedance trajectories (R-X)       |
| `P`                 | Phasors and harmonics at the cursor           |
| `g`                 | Group phases in one plot / one plot per channel |
| `m`                 | Relative / absolute time                      |
| `s`                 | Show / hide sidebar                           |
| `T`                 | Next color theme (not saved)                  |
| `Esc`               | Close overlay                                 |

`Ctrl+,` works in terminals with the kitty keyboard protocol (kitty, WezTerm,
foot, Ghostty, recent Alacritty); `c` works everywhere.

All bindings can be changed, see [Configuration](configuration.md).
