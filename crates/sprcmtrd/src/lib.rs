//! `sprcmtrd`: terminal viewer for COMTRADE (IEEE C37.111) recordings.

pub mod args;
pub mod command;
pub mod complete;
pub mod config;
pub mod context;
pub mod logging;
pub mod term;
pub mod tui;

// The library, under the names it had as modules of this crate.
pub use sprcmtrd_core::{Comtrade, Error, analysis, comtrade, error, format, select, theme, view};
