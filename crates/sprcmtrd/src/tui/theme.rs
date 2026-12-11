//! The TUI's colors and text styles by role, from a theme file
//! ([`crate::theme`]): the built-in `dark` and `light` use the 16 ANSI
//! colors, so they follow the terminal's color scheme; the others use RGB.

use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Block, BorderType};

use crate::theme::{self, Ansi, Border, Catalog, ThemeKind, ThemeSpec};

/// Text modifiers of the roles.
#[derive(Debug, Clone, Copy)]
pub struct Styles {
    /// Title of the focused block.
    pub title: Modifier,
    /// Highlights.
    pub accent: Modifier,
    /// Selected item.
    pub selection: Modifier,
    /// Warnings.
    pub warning: Modifier,
    /// Errors.
    pub error: Modifier,
    /// Less important text.
    pub muted: Modifier,
}

/// Named colors for all TUI elements.
#[derive(Debug, Clone)]
pub struct Theme {
    /// Dark or light background.
    pub kind: ThemeKind,
    /// Background.
    pub background: Color,
    /// Normal text.
    pub text: Color,
    /// Less important text.
    pub muted: Color,
    /// Borders of unfocused blocks.
    pub border: Color,
    /// Focused borders, titles, highlights.
    pub accent: Color,
    /// Background of the selected item.
    pub selection: Color,
    /// Alternating backgrounds of the analog plots: lighter (1st, 3rd, ...)
    /// and darker (2nd, 4th, ...). One of them is the theme background, the
    /// other a subtle shade of it.
    pub plot_shades: [Color; 2],
    /// Warnings and abnormal binary states.
    pub warning: Color,
    /// Errors.
    pub error: Color,
    /// Trigger marker.
    pub trigger: Color,
    /// Plot cursor.
    pub cursor: Color,
    /// Colors for phases A, B, C and N.
    pub phase: [Color; 4],
    /// Colors for channels without a known phase.
    pub palette: [Color; 8],
    /// Text modifiers of the roles.
    pub styles: Styles,
    /// Border lines of the blocks.
    pub border_type: BorderType,
    /// No colors at all, only modifiers.
    pub plain: bool,
}

impl Theme {
    /// Theme from a theme file. Without `truecolor` the RGB colors are
    /// mapped to the 256-color palette.
    pub fn from_spec(spec: ThemeSpec, truecolor: bool) -> Self {
        let spec = if truecolor { spec } else { spec.to_256_colors() };
        let c = spec.colors;
        Self {
            kind: spec.kind,
            background: color(c.background),
            text: color(c.text),
            muted: color(c.muted),
            border: color(c.border),
            accent: color(c.accent),
            selection: color(c.selection),
            plot_shades: c.plot_shades.map(color),
            warning: color(c.warning),
            error: color(c.error),
            trigger: color(c.trigger),
            cursor: color(c.cursor),
            phase: c.phase.map(color),
            palette: c.palette.map(color),
            styles: Styles {
                title: modifier(spec.styles.title),
                accent: modifier(spec.styles.accent),
                selection: modifier(spec.styles.selection),
                warning: modifier(spec.styles.warning),
                error: modifier(spec.styles.error),
                muted: modifier(spec.styles.muted),
            },
            border_type: match spec.border {
                Border::Plain => BorderType::Plain,
                Border::Rounded => BorderType::Rounded,
                Border::Thick => BorderType::Thick,
                Border::Double => BorderType::Double,
            },
            plain: false,
        }
    }

    /// Theme for dark backgrounds (built-in `dark`).
    pub fn dark() -> Self {
        Self::from_spec(Catalog::builtin("dark"), true)
    }

    /// Theme for light backgrounds (built-in `light`).
    pub fn light() -> Self {
        Self::from_spec(Catalog::builtin("light"), true)
    }

    /// Theme without colors (`--no-color` / `NO_COLOR`): the modifiers of
    /// `dark`, plain borders.
    pub fn plain() -> Self {
        let r = Color::Reset;
        Self {
            background: r,
            text: r,
            muted: r,
            border: r,
            accent: r,
            selection: r,
            plot_shades: [r; 2],
            warning: r,
            error: r,
            trigger: r,
            cursor: r,
            phase: [r; 4],
            palette: [r; 8],
            border_type: BorderType::Plain,
            plain: true,
            ..Self::dark()
        }
    }

    /// A bordered block with the theme's border lines.
    pub fn block(&self) -> Block<'static> {
        Block::bordered().border_type(self.border_type)
    }

    /// Style of a block title: accented when focused.
    pub fn title(&self, focused: bool) -> Style {
        if focused {
            Style::new().fg(self.accent).add_modifier(self.styles.title)
        } else {
            self.base()
        }
    }

    /// Base style for all areas.
    pub fn base(&self) -> Style {
        Style::new().fg(self.text).bg(self.background)
    }

    /// Style for secondary text.
    pub fn muted(&self) -> Style {
        if self.plain {
            Style::new().add_modifier(Modifier::DIM)
        } else {
            Style::new().fg(self.muted).add_modifier(self.styles.muted)
        }
    }

    /// Style for a border, accented when focused.
    pub fn border(&self, focused: bool) -> Style {
        match (focused, self.plain) {
            (true, true) => Style::new().add_modifier(Modifier::BOLD),
            (true, false) => Style::new().fg(self.accent),
            (false, _) => Style::new().fg(self.border),
        }
    }

    /// Style for the selected item.
    pub fn selection(&self) -> Style {
        if self.plain {
            Style::new().add_modifier(Modifier::REVERSED)
        } else {
            Style::new().bg(self.selection).add_modifier(self.styles.selection)
        }
    }

    /// Style for titles and highlights.
    pub fn accent(&self) -> Style {
        Style::new().fg(self.accent).add_modifier(self.styles.accent)
    }

    /// Style for text that matches a search: bold in any theme, so it shows
    /// without colors.
    pub fn matched(&self) -> Style {
        self.accent().add_modifier(Modifier::BOLD)
    }

    /// Style for warnings.
    pub fn warning(&self) -> Style {
        Style::new().fg(self.warning).add_modifier(self.styles.warning)
    }

    /// Style for errors.
    pub fn error(&self) -> Style {
        Style::new().fg(self.error).add_modifier(self.styles.error)
    }

    /// Background of the analog plot at visible position `k` (0-based):
    /// lighter for even positions, darker for odd ones.
    pub fn plot_background(&self, k: usize) -> Color {
        self.plot_shades[k % 2]
    }

    /// Color of a channel: by phase when known, else from the palette.
    pub fn channel(&self, phase: &str, position: usize) -> Color {
        match theme::phase_index(phase) {
            Some(p) => self.phase[p],
            None => self.palette[position % self.palette.len()],
        }
    }
}

/// The terminal color of a theme color.
fn color(c: theme::Color) -> Color {
    match c {
        theme::Color::Reset => Color::Reset,
        theme::Color::Indexed(i) => Color::Indexed(i),
        theme::Color::Rgb(r, g, b) => Color::Rgb(r, g, b),
        theme::Color::Ansi(a) => match a {
            Ansi::Black => Color::Black,
            Ansi::Red => Color::Red,
            Ansi::Green => Color::Green,
            Ansi::Yellow => Color::Yellow,
            Ansi::Blue => Color::Blue,
            Ansi::Magenta => Color::Magenta,
            Ansi::Cyan => Color::Cyan,
            Ansi::Gray => Color::Gray,
            Ansi::DarkGray => Color::DarkGray,
            Ansi::LightRed => Color::LightRed,
            Ansi::LightGreen => Color::LightGreen,
            Ansi::LightYellow => Color::LightYellow,
            Ansi::LightBlue => Color::LightBlue,
            Ansi::LightMagenta => Color::LightMagenta,
            Ansi::LightCyan => Color::LightCyan,
            Ansi::White => Color::White,
        },
    }
}

/// The terminal's text modifiers for those of a theme.
fn modifier(m: theme::Modifier) -> Modifier {
    [
        (theme::Modifier::BOLD, Modifier::BOLD),
        (theme::Modifier::ITALIC, Modifier::ITALIC),
        (theme::Modifier::DIM, Modifier::DIM),
        (theme::Modifier::UNDERLINED, Modifier::UNDERLINED),
        (theme::Modifier::REVERSED, Modifier::REVERSED),
    ]
    .into_iter()
    .filter(|(theirs, _)| m.contains(*theirs))
    .fold(Modifier::empty(), |all, (_, ours)| all | ours)
}
