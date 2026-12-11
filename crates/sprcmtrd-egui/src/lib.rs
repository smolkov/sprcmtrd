//! `sprcmtrd-egui`: desktop viewer for COMTRADE (IEEE C37.111) recordings.
//!
//! It shows what the terminal viewer of `sprcmtrd` shows, in a window and
//! with the mouse. Both draw the viewer state of [`sprcmtrd_core::view`];
//! neither uses the other.

pub mod app;
mod impedance;
mod keys;
mod load;
mod picker;
mod plot;
mod sidebar;
mod style;
mod windows;

pub use app::{App, Settings};
