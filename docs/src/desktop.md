# Desktop viewer

`sprcmtrd-egui` shows recordings in a window. It has the views of the
[interactive viewer](viewer/index.md) (waveform, RMS, harmonics, impedance,
grouping, phasors), its file picker and its themes, with finer plots and the
mouse. The [installation](installation.md) says how to get it.

```
sprcmtrd-egui                  # file picker in the current directory
sprcmtrd-egui fault_01.cfg     # a recording
sprcmtrd-egui recordings/      # file picker in a directory
```

| Option         | Meaning                                                    |
|----------------|------------------------------------------------------------|
| `--theme NAME` | Color theme: `dark`, `light`, `auto` or the name of a theme |
| `--secondary`  | Secondary values of the analog channels                    |

## The window

- **Toolbar:** opens recordings and windows, and chooses the view. A tooltip
  shows the key of a button, or why the recording can't be shown that way.
  The RMS view has a button for the DC part, the harmonics view one for each
  order.
- **Channel list:** the checkbox shows or hides a channel.
- **Plots:** on the left the name, the value at the cursor and the range. When
  the rows don't fit they scroll; the time axis stays.
- **Info, phasors, themes, help** can stay open. The phasors follow the cursor.

## Mouse

| Mouse                           | Does                      |
|---------------------------------|---------------------------|
| click, drag                     | moves the cursor          |
| `Ctrl` + wheel                  | zooms around the pointer  |
| `Shift` + wheel, `Shift` + drag | pans                      |
| wheel                           | scrolls the channels      |
| double click                    | shows the whole recording |
| drop a file on the window       | opens it                  |

## Keys

The default [keys](viewer/keys.md) of the interactive viewer; `?` lists
them. Keys changed in `config.toml` have no effect here. `q` and `Esc` close
the window opened last; with none open, `q` quits.

## Themes

The [themes](viewer/configuration.md) of the interactive viewer, also your own,
without bold text and border lines. The theme comes from `theme` in
`config.toml`; `auto` follows the system. One chosen in the window lasts until
it closes.

## Limits

- It needs OpenGL, which remote desktops and virtual machines may lack.
- On Linux with Wayland, files can't be dropped on the window.
- Screen readers are not supported.
- Names in scripts other than Latin, Greek and Cyrillic show as boxes.
