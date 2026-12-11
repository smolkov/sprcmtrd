//! Colors and text modifiers of a theme, independent of what draws them.

use std::fmt;
use std::ops::BitOr;
use std::str::FromStr;

use serde::Deserialize;

/// Whether a theme is made for a dark or a light background.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeKind {
    /// Dark background.
    Dark,
    /// Light background.
    Light,
}

impl ThemeKind {
    /// Name of the built-in ANSI theme for this background.
    pub fn name(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }
}

/// A color as a theme file names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    /// The default of the terminal or window.
    Reset,
    /// One of the 16 colors a terminal's color scheme defines.
    Ansi(Ansi),
    /// An index into the 256-color palette.
    Indexed(u8),
    /// Red, green and blue.
    Rgb(u8, u8, u8),
}

/// The 16 ANSI colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Ansi {
    Black,
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
    Gray,
    DarkGray,
    LightRed,
    LightGreen,
    LightYellow,
    LightBlue,
    LightMagenta,
    LightCyan,
    White,
}

impl Ansi {
    /// All of them, in the order of their numbers, with their names and an
    /// RGB value for interfaces without a terminal's color scheme. The plain
    /// colors are dark enough for a white background, the light ones light
    /// enough for a black one.
    const ALL: [(Self, &str, (u8, u8, u8)); 16] = [
        (Self::Black, "black", (0, 0, 0)),
        (Self::Red, "red", (205, 49, 49)),
        (Self::Green, "green", (0, 140, 70)),
        (Self::Yellow, "yellow", (190, 145, 0)),
        (Self::Blue, "blue", (36, 100, 200)),
        (Self::Magenta, "magenta", (175, 60, 175)),
        (Self::Cyan, "cyan", (0, 145, 170)),
        (Self::Gray, "gray", (204, 204, 204)),
        (Self::DarkGray, "dark-gray", (112, 112, 112)),
        (Self::LightRed, "light-red", (241, 76, 76)),
        (Self::LightGreen, "light-green", (35, 209, 139)),
        (Self::LightYellow, "light-yellow", (245, 245, 67)),
        (Self::LightBlue, "light-blue", (59, 142, 234)),
        (Self::LightMagenta, "light-magenta", (214, 112, 214)),
        (Self::LightCyan, "light-cyan", (41, 184, 219)),
        (Self::White, "white", (255, 255, 255)),
    ];
}

impl Color {
    /// The RGB value, `reset` for [`Color::Reset`].
    pub fn rgb(self, reset: (u8, u8, u8)) -> (u8, u8, u8) {
        match self {
            Self::Reset => reset,
            Self::Rgb(r, g, b) => (r, g, b),
            Self::Ansi(a) => Ansi::ALL[a as usize].2,
            Self::Indexed(i @ 0..=15) => Ansi::ALL[usize::from(i)].2,
            Self::Indexed(i @ 16..=231) => {
                let i = usize::from(i) - 16;
                (LEVELS[i / 36], LEVELS[i / 6 % 6], LEVELS[i % 6])
            }
            Self::Indexed(i) => {
                let v = 8 + 10 * (i - 232);
                (v, v, v)
            }
        }
    }

    /// The color with RGB replaced by the nearest of the 256 colors.
    pub fn to_256(self) -> Self {
        match self {
            Self::Rgb(r, g, b) => Self::Indexed(nearest_256(r, g, b)),
            other => other,
        }
    }
}

/// As theme files write it: `#rrggbb`, an index, a kebab-case name or `reset`.
impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match *self {
            Self::Reset => f.write_str("reset"),
            Self::Rgb(r, g, b) => write!(f, "#{r:02x}{g:02x}{b:02x}"),
            Self::Indexed(i) => write!(f, "{i}"),
            Self::Ansi(a) => f.write_str(Ansi::ALL[a as usize].1),
        }
    }
}

/// The text is not a color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotAColor;

impl FromStr for Color {
    type Err = NotAColor;

    /// Reads `#rrggbb`, an index or a name in any case and with any
    /// separator (`light-red`, `Light Red`, `lightred`), also `bright-red`,
    /// `grey` and `silver`.
    fn from_str(s: &str) -> Result<Self, NotAColor> {
        if let Some(hex) = s.strip_prefix('#') {
            if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(NotAColor);
            }
            let part = |k: usize| u8::from_str_radix(&hex[k..k + 2], 16).map_err(|_| NotAColor);
            return Ok(Self::Rgb(part(0)?, part(2)?, part(4)?));
        }
        if let Ok(i) = s.parse() {
            return Ok(Self::Indexed(i));
        }
        let name = s
            .to_lowercase()
            .replace([' ', '-', '_'], "")
            .replace("bright", "light")
            .replace("grey", "gray")
            .replace("silver", "gray")
            .replace("lightblack", "darkgray")
            .replace("lightwhite", "white")
            .replace("lightgray", "white");
        if name == "reset" {
            return Ok(Self::Reset);
        }
        Ansi::ALL
            .iter()
            .find(|(_, n, _)| n.replace('-', "") == name)
            .map(|&(a, ..)| Self::Ansi(a))
            .ok_or(NotAColor)
    }
}

/// Levels of the 6×6×6 cube of the 256 colors.
const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];

/// Nearest color of the 6×6×6 cube and the gray ramp (16-255); the first 16
/// are left out because the terminal's scheme defines them.
fn nearest_256(r: u8, g: u8, b: u8) -> u8 {
    let dist = |(r2, g2, b2): (u8, u8, u8)| {
        let d = |a: u8, b: u8| (i32::from(a) - i32::from(b)).pow(2);
        d(r, r2) + d(g, g2) + d(b, b2)
    };
    let level = |v: u8| {
        (0..6)
            .min_by_key(|&i| (i32::from(LEVELS[i]) - i32::from(v)).abs())
            .expect("six levels")
    };
    let (ri, gi, bi) = (level(r), level(g), level(b));
    let cube = 16 + 36 * ri + 6 * gi + bi;
    let cube_dist = dist((LEVELS[ri], LEVELS[gi], LEVELS[bi]));
    let (gray, gray_dist) = (0..24)
        .map(|i| {
            let v = 8 + 10 * i as u8;
            (232 + i, dist((v, v, v)))
        })
        .min_by_key(|&(_, d)| d)
        .expect("24 grays");
    if gray_dist < cube_dist { gray as u8 } else { cube as u8 }
}

/// Text modifiers of a role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifier(u8);

#[allow(missing_docs)]
impl Modifier {
    pub const BOLD: Self = Self(1);
    pub const ITALIC: Self = Self(1 << 1);
    pub const DIM: Self = Self(1 << 2);
    pub const UNDERLINED: Self = Self(1 << 3);
    pub const REVERSED: Self = Self(1 << 4);

    /// No modifier.
    pub fn empty() -> Self {
        Self(0)
    }

    /// Whether it has all of `other`.
    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

impl BitOr for Modifier {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_rgb_to_256_colors() {
        assert_eq!(nearest_256(0, 0, 0), 16);
        assert_eq!(nearest_256(255, 255, 255), 231);
        assert_eq!(nearest_256(0x1a, 0x1b, 0x26), 234);
        assert_eq!(nearest_256(0x7a, 0xa2, 0xf7), 111);
    }

    #[test]
    fn writes_and_reads_color_names() {
        for (a, name, _) in Ansi::ALL {
            assert_eq!(Color::Ansi(a).to_string(), name);
            assert_eq!(name.parse(), Ok(Color::Ansi(a)));
        }
        assert_eq!(Color::Indexed(234).to_string(), "234");
        assert_eq!("234".parse(), Ok(Color::Indexed(234)));
        assert_eq!(Color::Rgb(26, 27, 38).to_string(), "#1a1b26");
        assert_eq!("#1A1b26".parse(), Ok(Color::Rgb(26, 27, 38)));
        assert_eq!("Bright Red".parse(), Ok(Color::Ansi(Ansi::LightRed)));
        assert_eq!("silver".parse(), Ok(Color::Ansi(Ansi::Gray)));
        assert_eq!("bright_black".parse(), Ok(Color::Ansi(Ansi::DarkGray)));
        assert_eq!("reset".parse(), Ok(Color::Reset));
        for bad in ["", "#12345", "#12345é", "#+12345", "256", "redd"] {
            assert_eq!(bad.parse::<Color>(), Err(NotAColor), "{bad}");
        }
    }

    #[test]
    fn every_color_has_an_rgb_value() {
        let rgb = |s: &str| s.parse::<Color>().unwrap().rgb((1, 2, 3));
        assert_eq!(rgb("reset"), (1, 2, 3));
        assert_eq!(rgb("black"), (0, 0, 0));
        assert_eq!(rgb("15"), rgb("white"));
        assert_eq!(rgb("16"), (0, 0, 0));
        assert_eq!(rgb("111"), (135, 175, 255));
        assert_eq!(rgb("234"), (28, 28, 28));
        assert_eq!(rgb("255"), (238, 238, 238));
    }
}
