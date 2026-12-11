//! The keys: the same as the defaults of the terminal viewer.

use eframe::egui::{self, Key, Modifiers};

/// Something the user can do with a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Action {
    Quit,
    Open,
    Info,
    Help,
    Focus,
    /// Move the selection, or zoom when the plots have the focus.
    Select(isize),
    /// Scroll the plots by pages.
    Scroll(i8),
    ToggleChannel,
    ToggleAll,
    ZoomIn,
    ZoomOut,
    CursorLeft,
    CursorRight,
    PanLeft,
    PanRight,
    ResetZoom,
    Trigger,
    Side,
    WaveformView,
    NextView,
    RmsView,
    RmsDc,
    HarmonicsView,
    /// Show or hide a harmonic order in the harmonics view.
    Harmonic(u8),
    ImpedanceView,
    Phasors,
    GroupView,
    TimeMode,
    Sidebar,
    NextTheme,
    Config,
    Close,
}

/// A key and the modifiers with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Press {
    ctrl: bool,
    shift: bool,
    key: Key,
}

impl Press {
    fn matches(self, key: Key, modifiers: Modifiers) -> bool {
        // Whether a sign needs Shift depends on the keyboard.
        let any_shift = matches!(self.key, Key::Plus | Key::Equals | Key::Minus | Key::Questionmark);
        self.key == key
            && self.ctrl == (modifiers.ctrl || modifiers.command)
            && !modifiers.alt
            && (any_shift || self.shift == modifiers.shift)
    }

    fn label(self) -> String {
        let ctrl = if self.ctrl { "Ctrl+" } else { "" };
        // The arrows by name: not every font has symbols for them.
        let name = match self.key {
            Key::ArrowUp => "Up",
            Key::ArrowDown => "Down",
            Key::ArrowLeft => "Left",
            Key::ArrowRight => "Right",
            key => key.symbol_or_name(),
        };
        let letter = name.len() == 1 && name.chars().all(|c| c.is_ascii_alphabetic());
        match (letter, self.shift) {
            // As the terminal viewer writes them: `T` is with Shift.
            (true, false) if !self.ctrl => name.to_ascii_lowercase(),
            (false, true) => format!("{ctrl}Shift+{name}"),
            _ => format!("{ctrl}{name}"),
        }
    }
}

const fn plain(key: Key) -> Press {
    Press {
        ctrl: false,
        shift: false,
        key,
    }
}

const fn shift(key: Key) -> Press {
    Press {
        ctrl: false,
        shift: true,
        key,
    }
}

const fn ctrl(key: Key) -> Press {
    Press {
        ctrl: true,
        shift: false,
        key,
    }
}

/// The keys of an action and what it does.
struct Binding {
    action: Action,
    keys: &'static [Press],
    help: &'static str,
}

const fn bind(action: Action, keys: &'static [Press], help: &'static str) -> Binding {
    Binding { action, keys, help }
}

/// Channels moved by one jump.
const JUMP: isize = 10;

/// All keys. The help window and the tooltips are made from this table.
const BINDINGS: &[Binding] = &[
    bind(
        Action::Quit,
        &[plain(Key::Q)],
        "Close the windows, or quit when none is open",
    ),
    bind(
        Action::Open,
        &[plain(Key::O), ctrl(Key::P)],
        "Open a recording (file picker)",
    ),
    bind(Action::Info, &[plain(Key::I)], "Recording info"),
    bind(Action::Help, &[plain(Key::Questionmark)], "Keys and mouse"),
    bind(
        Action::Focus,
        &[plain(Key::Tab)],
        "Up / down select channels or zoom the plots",
    ),
    bind(
        Action::Select(-1),
        &[plain(Key::ArrowUp), plain(Key::K)],
        "Previous channel / zoom in",
    ),
    bind(
        Action::Select(1),
        &[plain(Key::ArrowDown), plain(Key::J)],
        "Next channel / zoom out",
    ),
    bind(
        Action::Select(-JUMP),
        &[ctrl(Key::ArrowUp), shift(Key::K)],
        "10 channels up",
    ),
    bind(
        Action::Select(JUMP),
        &[ctrl(Key::ArrowDown), shift(Key::J)],
        "10 channels down",
    ),
    bind(Action::Select(isize::MIN), &[plain(Key::Home)], "First channel"),
    bind(Action::Select(isize::MAX), &[plain(Key::End)], "Last channel"),
    bind(Action::Scroll(-1), &[plain(Key::PageUp)], "Scroll the plots up"),
    bind(Action::Scroll(1), &[plain(Key::PageDown)], "Scroll the plots down"),
    bind(
        Action::ToggleChannel,
        &[plain(Key::Space)],
        "Show / hide the selected channel",
    ),
    bind(Action::ToggleAll, &[plain(Key::A)], "Show all / hide all channels"),
    bind(
        Action::ZoomIn,
        &[plain(Key::Plus), plain(Key::Equals)],
        "Zoom in (time)",
    ),
    bind(Action::ZoomOut, &[plain(Key::Minus)], "Zoom out (time)"),
    bind(
        Action::CursorLeft,
        &[plain(Key::ArrowLeft), plain(Key::H)],
        "Move the cursor left",
    ),
    bind(
        Action::CursorRight,
        &[plain(Key::ArrowRight), plain(Key::L)],
        "Move the cursor right",
    ),
    bind(
        Action::PanLeft,
        &[shift(Key::ArrowLeft), shift(Key::H)],
        "Pan to the left",
    ),
    bind(
        Action::PanRight,
        &[shift(Key::ArrowRight), shift(Key::L)],
        "Pan to the right",
    ),
    bind(Action::ResetZoom, &[plain(Key::Num0)], "Show the whole recording"),
    bind(Action::Trigger, &[plain(Key::T)], "Cursor to the trigger"),
    bind(Action::Side, &[plain(Key::P)], "Primary / secondary values"),
    bind(Action::WaveformView, &[plain(Key::W)], "Show the waveform"),
    bind(
        Action::NextView,
        &[plain(Key::V)],
        "Next view: waveform, RMS, harmonics, impedance",
    ),
    bind(Action::RmsView, &[plain(Key::R)], "Sliding RMS"),
    bind(Action::RmsDc, &[plain(Key::D)], "RMS with / without DC"),
    bind(Action::HarmonicsView, &[plain(Key::F)], "Harmonics over time"),
    bind(
        Action::Harmonic(1),
        &[plain(Key::Num1)],
        "Harmonics view: the fundamental",
    ),
    bind(Action::Harmonic(2), &[plain(Key::Num2)], "Harmonics view: order 2"),
    bind(Action::Harmonic(3), &[plain(Key::Num3)], "Harmonics view: order 3"),
    bind(Action::Harmonic(4), &[plain(Key::Num4)], "Harmonics view: order 4"),
    bind(Action::Harmonic(5), &[plain(Key::Num5)], "Harmonics view: order 5"),
    bind(Action::Harmonic(6), &[plain(Key::Num6)], "Harmonics view: order 6"),
    bind(Action::Harmonic(7), &[plain(Key::Num7)], "Harmonics view: order 7"),
    bind(Action::Harmonic(8), &[plain(Key::Num8)], "Harmonics view: order 8"),
    bind(Action::Harmonic(9), &[plain(Key::Num9)], "Harmonics view: order 9"),
    bind(Action::ImpedanceView, &[plain(Key::Z)], "Impedance trajectories (R-X)"),
    bind(
        Action::Phasors,
        &[shift(Key::P)],
        "Phasors, symmetrical components and harmonics at the cursor",
    ),
    bind(
        Action::GroupView,
        &[plain(Key::G)],
        "Group the phases of a circuit in one plot",
    ),
    bind(Action::TimeMode, &[plain(Key::M)], "Relative / absolute time"),
    bind(Action::Sidebar, &[plain(Key::S)], "Show / hide the channel list"),
    bind(Action::NextTheme, &[shift(Key::T)], "Next color theme"),
    bind(Action::Config, &[ctrl(Key::Comma), plain(Key::C)], "Color themes"),
    bind(Action::Close, &[plain(Key::Escape)], "Close the window opened last"),
];

/// The keys of `action`, for a tooltip.
pub fn label(action: Action) -> String {
    let binding = BINDINGS.iter().find(|b| b.action == action);
    binding.map_or_else(String::new, keys_of)
}

fn keys_of(binding: &Binding) -> String {
    let keys: Vec<String> = binding.keys.iter().map(|k| k.label()).collect();
    keys.join(", ")
}

/// Every key and what it does, for the help window.
pub fn help() -> impl Iterator<Item = (String, &'static str)> {
    BINDINGS.iter().map(|b| (keys_of(b), b.help))
}

/// Takes the key presses `f` has a use for out of the input, so no widget
/// gets them.
pub fn take<T>(ctx: &egui::Context, mut f: impl FnMut(Key, Modifiers) -> Option<T>) -> Vec<T> {
    let mut taken = Vec::new();
    ctx.input_mut(|i| {
        i.events.retain(|event| {
            let egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                return true;
            };
            match f(*key, *modifiers) {
                Some(t) => {
                    taken.push(t);
                    false
                }
                None => true,
            }
        });
    });
    taken
}

/// The action of a key.
pub fn action(key: Key, modifiers: Modifiers) -> Option<Action> {
    BINDINGS
        .iter()
        .find(|b| b.keys.iter().any(|k| k.matches(key, modifiers)))
        .map(|b| b.action)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_makes_another_key() {
        assert_eq!(action(Key::P, Modifiers::NONE), Some(Action::Side));
        assert_eq!(action(Key::P, Modifiers::SHIFT), Some(Action::Phasors));
        assert_eq!(action(Key::P, Modifiers::CTRL | Modifiers::COMMAND), Some(Action::Open));
        assert_eq!(action(Key::P, Modifiers::ALT), None);
        // `+` and `?` need Shift on some keyboards.
        assert_eq!(action(Key::Plus, Modifiers::SHIFT), Some(Action::ZoomIn));
        assert_eq!(action(Key::Questionmark, Modifiers::SHIFT), Some(Action::Help));
    }

    #[test]
    fn no_key_does_two_things() {
        let keys: Vec<Press> = BINDINGS.iter().flat_map(|b| b.keys).copied().collect();
        for (i, k) in keys.iter().enumerate() {
            assert!(!keys[..i].contains(k), "{}", k.label());
        }
    }

    #[test]
    fn labels_read_like_the_terminal_viewers() {
        assert_eq!(label(Action::Open), "o, Ctrl+P");
        assert_eq!(label(Action::NextTheme), "T");
        assert!(label(Action::PanLeft).starts_with("Shift+"));
        assert_eq!(label(Action::Harmonic(3)), "3");
    }
}
