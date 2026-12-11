//! `sprcmtrd-core`: what every interface of `sprcmtrd` shares, without any
//! user interface: COMTRADE recordings ([`comtrade`]), signal analysis
//! ([`analysis`]), channel and window selection ([`select`]), the state of a viewer
//! ([`view`]), color themes ([`theme`]) and text formatting ([`format`]).
//!
//! Nothing here prints, starts threads or needs an async runtime; long work
//! is a blocking function, so each interface picks where it runs.

#![doc = include_str!("../README.md")]

pub mod analysis;
pub mod comtrade;
pub mod error;
pub mod format;
pub mod select;
pub mod theme;
pub mod view;

pub use comtrade::Comtrade;
pub use error::Error;
