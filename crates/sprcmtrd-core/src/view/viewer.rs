//! The state every viewer has: the recording, how its channels are shown,
//! and the rules on changing that. What is drawn where (scroll positions,
//! focus, overlays) and which key does what stays in the interface.

use super::plot::{PlotView, TraceOptions, Unavailable};
use super::recording::Recording;
use crate::analysis::rms::Dc;
use crate::comtrade::{Comtrade, Side};
use crate::format;

/// Highest harmonic order that can be shown in the harmonics view.
pub const MAX_SHOWN_ORDER: usize = 9;

/// What a change did, for the interface to say in its own words.
#[derive(Debug, Clone, PartialEq)]
pub enum Notice {
    /// A recording was loaded.
    Loaded {
        /// Name of the main file.
        name: String,
        /// Size of the data in bytes.
        size: Option<u64>,
    },
    /// The waveform is shown.
    Waveform,
    /// The RMS view is shown.
    Rms {
        /// What it does with the DC part.
        dc: Dc,
        /// Its window.
        window: Cycle,
    },
    /// The harmonics view is shown.
    Harmonics {
        /// The orders in it.
        orders: Vec<usize>,
        /// Its window.
        window: Cycle,
    },
    /// The impedance view is shown.
    Impedance {
        /// Ids of the voltages.
        voltages: Vec<String>,
        /// Ids of the currents.
        currents: Vec<String>,
    },
    /// Other harmonic orders are shown.
    Orders(Vec<usize>),
    /// The RMS view treats the DC part differently.
    RmsDc(Dc),
    /// The analog channels are grouped.
    Grouped {
        /// Number of groups in the recording.
        groups: usize,
    },
    /// Each analog channel has its own plot.
    Ungrouped,
    /// The values are shown on this side.
    Side(Side),
}

/// The length of the RMS and harmonics window: one cycle.
#[derive(Debug, Clone, PartialEq)]
pub enum Cycle {
    /// Of the frequency measured on this channel.
    Fitted(String),
    /// Of the line frequency, in s.
    Fixed(f64),
}

/// Why a change wasn't made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ViewerError {
    /// There is no recording.
    #[error("no recording loaded")]
    NoRecording,
    /// The recording can't be shown in this view.
    #[error(transparent)]
    Unavailable(#[from] Unavailable),
    /// The harmonic order is not below half the sample rate.
    #[error("order {order} is above half the sample rate (highest {max})")]
    OrderTooHigh {
        /// The order.
        order: usize,
        /// The highest that can be shown.
        max: usize,
    },
    /// Phasors need a line frequency.
    #[error("the recording has no line frequency for phasors")]
    NoPhasors,
}

/// One analog row of the plot area.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalogRow {
    /// The channels drawn in it.
    pub members: Vec<usize>,
    /// The harmonic order drawn in it, in the harmonics view.
    pub order: Option<usize>,
}

/// The state of a viewer.
#[derive(Debug)]
pub struct Viewer {
    /// Loaded recording.
    pub recording: Option<Recording>,
    /// Selected channel (analog first, then binary).
    pub selected: usize,
    /// Side analog values are shown on.
    pub side: Side,
    /// What the plot area shows of analog channels.
    pub plot_view: PlotView,
    /// What the RMS view does with the DC part.
    pub rms_dc: Dc,
    /// Orders 1 … 9 shown in the harmonics view.
    pub harmonics: [bool; MAX_SHOWN_ORDER],
    /// The phases of a circuit (and its neutral) share one plot row.
    pub grouped: bool,
    /// Show absolute instead of trigger-relative time.
    pub absolute_time: bool,
}

impl Viewer {
    /// A viewer without a recording, showing values on `side`.
    pub fn new(side: Side) -> Self {
        let mut harmonics = [false; MAX_SHOWN_ORDER];
        harmonics[0] = true;
        Self {
            recording: None,
            selected: 0,
            side,
            plot_view: PlotView::Waveform,
            rms_dc: Dc::Keep,
            harmonics,
            grouped: false,
            absolute_time: false,
        }
    }

    fn rec(&self) -> Result<&Recording, ViewerError> {
        self.recording.as_ref().ok_or(ViewerError::NoRecording)
    }

    /// Shows `data` as the current recording. The view stays when the new
    /// recording can be shown in it; else the error says why, and the
    /// waveform is shown.
    pub fn set_recording(&mut self, data: Comtrade) -> Result<Notice, ViewerError> {
        let rec = self.recording.insert(Recording::new(data));
        self.selected = 0;
        if let Err(e) = self.plot_view.available(rec) {
            self.plot_view = PlotView::Waveform;
            return Err(e.into());
        }
        Ok(Notice::Loaded {
            name: rec.name.clone(),
            size: rec.size,
        })
    }

    /// Opens `view`, if the recording can be shown in it.
    pub fn open_view(&mut self, view: PlotView) -> Result<Notice, ViewerError> {
        let rec = self.rec()?;
        view.available(rec)?;
        let notice = match view {
            PlotView::Waveform => Notice::Waveform,
            PlotView::Rms => Notice::Rms {
                dc: self.rms_dc,
                window: cycle(rec),
            },
            PlotView::Harmonics => Notice::Harmonics {
                orders: self.shown_orders(),
                window: cycle(rec),
            },
            PlotView::Impedance => {
                let (v, i) = rec.loops().expect("available").ids();
                Notice::Impedance {
                    voltages: v.to_vec(),
                    currents: i.to_vec(),
                }
            }
        };
        self.plot_view = view;
        Ok(notice)
    }

    /// Opens `view`, or goes back to the waveform when it is open already.
    pub fn toggle_view(&mut self, view: PlotView) -> Result<Notice, ViewerError> {
        if self.plot_view == view {
            self.open_view(PlotView::Waveform)
        } else {
            self.open_view(view)
        }
    }

    /// Opens the next view that can be shown, wrapping to the waveform.
    pub fn next_view(&mut self) -> Result<Notice, ViewerError> {
        let rec = self.rec()?;
        let at = PlotView::ALL.iter().position(|&v| v == self.plot_view).unwrap_or(0);
        let next = (1..=PlotView::ALL.len())
            .map(|k| PlotView::ALL[(at + k) % PlotView::ALL.len()])
            .find(|v| v.available(rec).is_ok())
            .unwrap_or(PlotView::Waveform);
        self.open_view(next)
    }

    /// Shows or hides harmonic `order` (1 … 9). `None` for another order.
    pub fn toggle_order(&mut self, order: usize) -> Result<Option<Notice>, ViewerError> {
        let max = self.rec()?.max_order();
        let Some(shown) = order.checked_sub(1).and_then(|i| self.harmonics.get_mut(i)) else {
            return Ok(None);
        };
        if !*shown && order > max {
            return Err(ViewerError::OrderTooHigh { order, max });
        }
        *shown = !*shown;
        Ok(Some(Notice::Orders(self.shown_orders())))
    }

    /// The orders shown in the harmonics view, below half the sample rate of
    /// the recording.
    pub fn shown_orders(&self) -> Vec<usize> {
        let max = self.recording.as_ref().map_or(MAX_SHOWN_ORDER, Recording::max_order);
        (1..=MAX_SHOWN_ORDER)
            .filter(|&h| self.harmonics[h - 1] && h <= max)
            .collect()
    }

    /// Switches between RMS with and without DC.
    pub fn toggle_rms_dc(&mut self) -> Notice {
        self.rms_dc = match self.rms_dc {
            Dc::Keep => Dc::Remove,
            Dc::Remove => Dc::Keep,
        };
        Notice::RmsDc(self.rms_dc)
    }

    /// Switches between one plot per channel and per group.
    pub fn toggle_grouped(&mut self) -> Notice {
        self.grouped = !self.grouped;
        if self.grouped {
            Notice::Grouped {
                groups: self.recording.as_ref().map_or(0, |r| r.groups().len()),
            }
        } else {
            Notice::Ungrouped
        }
    }

    /// Switches between primary and secondary values.
    pub fn toggle_side(&mut self) -> Notice {
        self.side = match self.side {
            Side::Primary => Side::Secondary,
            Side::Secondary => Side::Primary,
        };
        Notice::Side(self.side)
    }

    /// Whether the phasors at the cursor can be shown.
    pub fn phasors_available(&self) -> Result<(), ViewerError> {
        match self.rec()?.line_frequency() {
            Some(_) => Ok(()),
            None => Err(ViewerError::NoPhasors),
        }
    }

    /// Moves the selection by `by` channels, stopping at the ends.
    pub fn select_by(&mut self, by: isize) {
        let n = self.recording.as_ref().map_or(0, Recording::n_channels);
        self.selected = moved(self.selected, by, n);
    }

    /// Shows or hides the selected channel.
    pub fn toggle_selected(&mut self) {
        if let Some(v) = self.recording.as_mut().and_then(|r| r.visible_mut(self.selected)) {
            *v = !*v;
        }
    }

    /// Shows all channels when none is shown, else hides all.
    pub fn toggle_all(&mut self) {
        if let Some(rec) = &mut self.recording {
            let any = rec.visible_analog.iter().chain(&rec.visible_binary).any(|&v| v);
            rec.visible_analog
                .iter_mut()
                .chain(&mut rec.visible_binary)
                .for_each(|v| *v = !any);
        }
    }

    /// The analog rows of the plot area: a channel or group, and in the
    /// harmonics view one row per shown order.
    pub fn analog_rows(&self) -> Vec<AnalogRow> {
        let Some(rec) = &self.recording else {
            return Vec::new();
        };
        let orders = match self.plot_view {
            PlotView::Harmonics => self.shown_orders().into_iter().map(Some).collect(),
            _ => vec![None],
        };
        rec.analog_rows(self.grouped)
            .into_iter()
            .flat_map(|members| {
                orders.iter().map(move |&order| AnalogRow {
                    members: members.clone(),
                    order,
                })
            })
            .collect()
    }

    /// How to draw an analog row with `order` on `columns`.
    pub fn trace_options(&self, order: Option<usize>, columns: usize) -> TraceOptions {
        TraceOptions {
            view: self.plot_view,
            rms_dc: self.rms_dc,
            order: order.unwrap_or(1),
            side: self.side,
            columns,
        }
    }

    /// Time `t` of `rec` as shown in a window of `span` s: relative to the
    /// trigger or absolute.
    pub fn time_label(&self, rec: &Recording, t: f64, span: f64) -> String {
        if self.absolute_time {
            rec.data.absolute_time(t).strftime("%H:%M:%S%.6f").to_string()
        } else {
            format::time(t, span)
        }
    }

    /// Cursor time: milliseconds relative to the trigger with sample
    /// resolution, or the absolute time of day.
    pub fn cursor_label(&self, rec: &Recording) -> String {
        if self.absolute_time {
            self.time_label(rec, rec.cursor, 0.0)
        } else {
            format!("{:.d$} ms", rec.cursor * 1e3, d = ms_decimals(rec))
        }
    }
}

/// Position after moving `by` rows, kept within the `n` rows.
pub fn moved(position: usize, by: isize, n: usize) -> usize {
    position.saturating_add_signed(by).min(n.saturating_sub(1))
}

/// The window of the RMS and harmonics views of `rec`.
fn cycle(rec: &Recording) -> Cycle {
    match rec.track().and_then(|t| rec.data.analog(t.reference)) {
        Some(reference) => Cycle::Fitted(reference.info.id.clone()),
        None => Cycle::Fixed(rec.line_frequency().map_or(0.0, |f| 1.0 / f)),
    }
}

/// Number of decimals that show every sample time in ms exactly
/// (1 kHz: 0, 2 kHz: 1, 4 kHz: 2), at most 3 (µs).
fn ms_decimals(rec: &Recording) -> usize {
    let (first, last) = rec.data.time_span();
    let n = rec.data.len();
    if n < 2 || last <= first {
        return 3;
    }
    let period_ms = (last - first) / (n - 1) as f64 * 1e3;
    (0..3)
        .find(|&d| {
            let scaled = period_ms * 10f64.powi(d as i32);
            (scaled - scaled.round()).abs() < 1e-6 * scaled.max(1.0)
        })
        .unwrap_or(3)
}

#[cfg(test)]
mod tests {
    use super::super::recording::tests::recording;
    use super::*;

    fn data() -> Comtrade {
        (*recording().data).clone()
    }

    fn without_frequency() -> Comtrade {
        let mut data = data();
        data.config.line_frequency = 0.0;
        data
    }

    fn viewer() -> Viewer {
        let mut v = Viewer::new(Side::Primary);
        v.set_recording(data()).unwrap();
        v
    }

    #[test]
    fn without_a_recording_there_is_nothing_to_show() {
        let mut v = Viewer::new(Side::Primary);
        assert_eq!(v.open_view(PlotView::Rms), Err(ViewerError::NoRecording));
        assert_eq!(v.next_view(), Err(ViewerError::NoRecording));
        assert_eq!(v.toggle_order(3), Err(ViewerError::NoRecording));
        assert_eq!(v.phasors_available(), Err(ViewerError::NoRecording));
        assert!(v.analog_rows().is_empty());
        v.select_by(1);
        v.toggle_selected();
        v.toggle_all();
        assert_eq!(v.selected, 0);
    }

    #[test]
    fn views_open_and_go_back_to_the_waveform() {
        let mut v = viewer();
        assert!(matches!(
            v.toggle_view(PlotView::Rms),
            Ok(Notice::Rms { dc: Dc::Keep, .. })
        ));
        assert_eq!(v.plot_view, PlotView::Rms);
        assert_eq!(v.toggle_view(PlotView::Rms), Ok(Notice::Waveform));
        let mut seen = Vec::new();
        for _ in 0..4 {
            v.next_view().unwrap();
            seen.push(v.plot_view);
        }
        assert_eq!(
            seen,
            [
                PlotView::Rms,
                PlotView::Harmonics,
                PlotView::Impedance,
                PlotView::Waveform
            ]
        );
    }

    #[test]
    fn next_view_skips_what_cannot_be_shown() {
        let mut v = Viewer::new(Side::Primary);
        v.set_recording(without_frequency()).unwrap();
        assert_eq!(v.next_view(), Ok(Notice::Waveform));
        assert_eq!(v.open_view(PlotView::Rms), Err(Unavailable::Rms.into()));
        assert_eq!(v.phasors_available(), Err(ViewerError::NoPhasors));
    }

    #[test]
    fn a_recording_that_cannot_be_shown_goes_back_to_the_waveform() {
        let mut v = viewer();
        v.open_view(PlotView::Impedance).unwrap();
        v.select_by(3);
        // One without groups has no loops to measure.
        let mut other = data();
        let n = other.len();
        other = other.slice(0..n, &[0], &[]);
        assert_eq!(v.set_recording(other), Err(Unavailable::Loops.into()));
        assert_eq!((v.plot_view, v.selected), (PlotView::Waveform, 0));
        assert!(v.recording.is_some());
    }

    #[test]
    fn harmonic_orders_stay_below_half_the_sample_rate() {
        let mut v = viewer();
        assert_eq!(v.toggle_order(3), Ok(Some(Notice::Orders(vec![1, 3]))));
        assert_eq!(v.toggle_order(0), Ok(None));
        assert_eq!(v.toggle_order(10), Ok(None));
        // 2 kHz at 400 Hz: only orders 1 and 2 remain.
        v.recording = None;
        let mut slow = data();
        slow.config.line_frequency = 400.0;
        v.set_recording(slow).unwrap();
        assert_eq!(v.shown_orders(), [1]);
        assert!(matches!(
            v.toggle_order(9),
            Err(ViewerError::OrderTooHigh { order: 9, .. })
        ));
    }

    #[test]
    fn rows_of_the_harmonics_view_are_per_order() {
        let mut v = viewer();
        let channels = v.analog_rows().len();
        v.open_view(PlotView::Harmonics).unwrap();
        v.toggle_order(3).unwrap();
        let rows = v.analog_rows();
        assert_eq!(rows.len(), 2 * channels);
        assert_eq!((rows[0].order, rows[1].order), (Some(1), Some(3)));
        assert!(matches!(v.toggle_grouped(), Notice::Grouped { groups } if groups > 0));
        assert!(v.analog_rows().len() < 2 * channels);
        assert_eq!(v.toggle_grouped(), Notice::Ungrouped);
    }

    #[test]
    fn channels_are_selected_and_shown() {
        let mut v = viewer();
        v.select_by(isize::MAX);
        assert_eq!(v.selected, v.recording.as_ref().unwrap().n_channels() - 1);
        v.select_by(isize::MIN);
        assert!(v.recording.as_ref().unwrap().visible_analog[0]);
        v.toggle_selected();
        assert!(!v.recording.as_ref().unwrap().visible_analog[0]);
        // Some are shown: hides all, then shows all.
        v.toggle_all();
        assert!(v.analog_rows().is_empty());
        v.toggle_all();
        assert!(v.recording.as_ref().unwrap().visible_analog.iter().all(|&s| s));
    }

    #[test]
    fn moved_stays_within_the_list() {
        assert_eq!(moved(20, -10, 50), 10);
        assert_eq!(moved(45, 10, 50), 49);
        assert_eq!(moved(7, isize::MIN, 50), 0);
        assert_eq!(moved(0, isize::MAX, 0), 0);
    }

    #[test]
    fn cursor_time_shows_every_sample() {
        let mut v = viewer();
        // 2 kHz: one decimal.
        assert_eq!(v.cursor_label(v.recording.as_ref().unwrap()), "0.0 ms");
        v.absolute_time = true;
        let label = v.cursor_label(v.recording.as_ref().unwrap());
        assert_eq!(label.matches(':').count(), 2, "{label}");
    }
}
