//! Terminal output shared by the commands: widgets (a spinner on stderr for
//! long-running work, a table whose rows are printed as they arrive), colors,
//! and small helpers for fitting text to the terminal.

mod spinner;
mod style;
mod table;

use std::io::{IsTerminal, Write};

use crate::theme::ThemeKind;

pub use spinner::Spinner;
pub use style::{Palette, Role};
pub use table::LiveTable;

/// Writes to stdout and flushes, returning the I/O error instead of
/// panicking like `print!`: when the reader has gone (`| head`) it is a
/// `BrokenPipe`, which `main` takes as a quiet end.
pub fn write_stdout(args: std::fmt::Arguments) -> std::io::Result<()> {
    let mut out = std::io::stdout().lock();
    out.write_fmt(args)?;
    out.flush()
}

/// `print!` that returns an `io::Result` (see [`write_stdout`]).
macro_rules! out {
    ($($arg:tt)*) => {
        $crate::term::write_stdout(format_args!($($arg)*))
    };
}

/// `println!` that returns an `io::Result` (see [`write_stdout`]).
macro_rules! outln {
    () => {
        $crate::term::write_stdout(format_args!("\n"))
    };
    ($($arg:tt)*) => {
        $crate::term::write_stdout(format_args!("{}\n", format_args!($($arg)*)))
    };
}

pub(crate) use {out, outln};

/// Width of the terminal stdout is connected to, `None` when it is not a
/// terminal.
pub fn terminal_width() -> Option<usize> {
    if !std::io::stdout().is_terminal() {
        return None;
    }
    crossterm::terminal::size().ok().map(|(w, _)| w as usize)
}

/// The background reported by the `COLORFGBG` variable many terminals set
/// (`"15;0"` = light text on dark background), dark when unknown.
pub fn background() -> ThemeKind {
    let bg = std::env::var("COLORFGBG")
        .ok()
        .and_then(|v| v.rsplit(';').next().and_then(|b| b.parse::<u8>().ok()));
    match bg {
        Some(7 | 15) => ThemeKind::Light,
        _ => ThemeKind::Dark,
    }
}

/// `true` when the terminal says it shows 24-bit colors (`COLORTERM`).
pub fn truecolor() -> bool {
    std::env::var("COLORTERM").is_ok_and(|v| matches!(v.to_ascii_lowercase().as_str(), "truecolor" | "24bit"))
}

/// Shortens `s` to `width` characters with `…`, cutting its start when
/// `keep_end` (for paths, whose end is the file name).
pub fn fit(s: &str, width: usize, keep_end: bool) -> String {
    let n = s.chars().count();
    if n <= width {
        return s.to_owned();
    }
    let keep = width.saturating_sub(1);
    if keep_end {
        format!("…{}", s.chars().skip(n - keep).collect::<String>())
    } else {
        format!("{}…", s.chars().take(keep).collect::<String>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_text_keeping_start_or_end() {
        assert_eq!(fit("abc", 3, true), "abc");
        assert_eq!(fit("station/2024/fault.cfg", 10, true), "…fault.cfg");
        assert_eq!(fit("SUBSTATION NORTH 1", 10, false), "SUBSTATIO…");
    }
}
