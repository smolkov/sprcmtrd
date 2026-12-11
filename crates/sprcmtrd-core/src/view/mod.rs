//! The state of a viewer, for every interface that shows recordings: the
//! [`Viewer`] with its views and settings, the loaded [`Recording`] with its visible channels, time window and cursor,
//! what to draw of it ([`plot`]), and the file [`Picker`].
//!
//! Nothing here knows how it is drawn: plots are lines in seconds and values,
//! reduced to a number of columns the interface has room for.

pub mod phasors;
pub mod picker;
pub mod plot;
pub mod query;
pub mod recording;
pub mod viewer;

pub use picker::{Picker, PickerEntry};
pub use plot::{PlotView, Trace, TraceOptions};
pub use recording::Recording;
pub use viewer::{Notice, Viewer, ViewerError};
