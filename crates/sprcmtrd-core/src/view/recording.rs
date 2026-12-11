//! The loaded recording as a viewer shows it: visible channels, time window
//! (zoom, pan) and cursor.

use std::sync::{Arc, OnceLock};

use crate::analysis::frequency::Track;
use crate::analysis::harmonics;
use crate::analysis::impedance::{Loops, Pair, find_pair};
use crate::analysis::phasor::Window;
use crate::analysis::sequence;
use crate::comtrade::{Comtrade, RecordingPath};

/// A loaded recording and its view state.
#[derive(Debug)]
pub struct Recording {
    /// Recording data.
    pub data: Arc<Comtrade>,
    /// Name of the main file.
    pub name: String,
    /// Size of the data file in bytes.
    pub size: Option<u64>,
    /// Visibility of each analog channel.
    pub visible_analog: Vec<bool>,
    /// Visibility of each binary channel.
    pub visible_binary: Vec<bool>,
    /// Visible time window (seconds relative to trigger).
    pub view: (f64, f64),
    /// Cursor time.
    pub cursor: f64,
    /// Frequency track for the RMS window. It covers all samples, so it is
    /// measured once, when the RMS view first needs it.
    track: OnceLock<Option<Track>>,
    /// Voltage and current groups for the impedance view, found once.
    pair: OnceLock<Option<Pair>>,
    /// Analog channels drawn in one row when grouped, found once.
    groups: OnceLock<Vec<Vec<usize>>>,
}

/// Default number of analog channels shown after loading.
const DEFAULT_ANALOG: usize = 6;
/// Default number of binary channels shown after loading.
const DEFAULT_BINARY: usize = 8;

impl Recording {
    /// Shows `data`: the first channels, the whole time, the cursor at the
    /// trigger.
    pub fn new(data: Comtrade) -> Self {
        let name = data.path.as_ref().map(RecordingPath::name).unwrap_or_default();
        let size = data.path.as_ref().and_then(RecordingPath::data_size);
        let visible_analog = (0..data.analog_channels().len()).map(|i| i < DEFAULT_ANALOG).collect();
        // Binary channels that never change are rarely interesting.
        let mut shown = 0;
        let visible_binary = data
            .binary_channels()
            .map(|b| {
                let show = shown < DEFAULT_BINARY && b.changes();
                shown += usize::from(show);
                show
            })
            .collect();
        let view = data.time_span();
        // Cursor on the sample closest to the trigger.
        let cursor = data.index_at(0.0).map_or(0.0, |i| data.time()[i]);
        Self {
            data: Arc::new(data),
            name,
            size,
            visible_analog,
            visible_binary,
            view,
            cursor,
            track: OnceLock::new(),
            pair: OnceLock::new(),
            groups: OnceLock::new(),
        }
    }

    /// Line frequency from the configuration, if it is usable.
    pub fn line_frequency(&self) -> Option<f64> {
        Some(self.data.config.line_frequency).filter(|&f| f > 0.0)
    }

    /// Frequency track of the recording, if it has a signal to measure.
    pub fn track(&self) -> Option<&Track> {
        self.track
            .get_or_init(|| {
                let channels: Vec<_> = self.data.analog_channels().collect();
                Track::new(&channels, self.data.time(), self.line_frequency()?)
            })
            .as_ref()
    }

    /// The fault loop channels: the voltage and current groups found by unit
    /// (as `sprcmtrd impedance` finds them), `None` without both.
    pub fn loops(&self) -> Option<Loops<'_>> {
        let pair = self
            .pair
            .get_or_init(|| {
                let infos: Vec<_> = self.data.analog_channels().map(|ch| &ch.info).collect();
                find_pair(&infos)
            })
            .as_ref()?;
        Loops::new(&self.data, pair)
    }

    /// Groups of analog channels for one plot row: the three-phase groups
    /// (phases A, B, C of a circuit and unit) and their neutral, in phase order.
    pub fn groups(&self) -> &[Vec<usize>] {
        self.groups.get_or_init(|| {
            let infos: Vec<_> = self.data.analog_channels().map(|ch| &ch.info).collect();
            sequence::groups(&infos)
                .iter()
                .map(|g| {
                    let mut members = g.phases.to_vec();
                    members.extend(sequence::neutral(&infos, g));
                    members
                })
                .collect()
        })
    }

    /// The analog plot rows: each shown channel alone, or with `grouped` the
    /// shown members of a group together, where its first shown member is.
    pub fn analog_rows(&self, grouped: bool) -> Vec<Vec<usize>> {
        let shown = |i: usize| self.visible_analog.get(i).copied().unwrap_or(false);
        let mut done = vec![false; self.visible_analog.len()];
        let mut rows = Vec::new();
        for i in (0..self.visible_analog.len()).filter(|&i| shown(i)) {
            if done[i] {
                continue;
            }
            let group = grouped.then(|| self.groups().iter().find(|g| g.contains(&i))).flatten();
            let members: Vec<usize> = match group {
                Some(g) => g.iter().copied().filter(|&k| shown(k)).collect(),
                None => vec![i],
            };
            for &k in &members {
                done[k] = true;
            }
            rows.push(members);
        }
        rows
    }

    /// Length in s of the sliding RMS window ending at sample `i`: one cycle,
    /// of the measured frequency where there is one.
    pub fn rms_seconds(&self, i: usize) -> f64 {
        match (self.track(), self.line_frequency()) {
            (Some(track), _) => track.period_at(self.data.time()[i]),
            (None, Some(frequency)) => 1.0 / frequency,
            (None, None) => 0.0,
        }
    }

    /// Highest harmonic order below half the sample rate (at the end of the
    /// recording, for the line frequency); 1 without a line frequency.
    pub fn max_order(&self) -> usize {
        let (Some(frequency), Some(end)) = (self.line_frequency(), self.data.len().checked_sub(1)) else {
            return 1;
        };
        let window = Window {
            end,
            samples: 1,
            frequency,
        };
        harmonics::max_order(self.data.time(), &window)
    }

    /// Number of analog and binary channels.
    pub fn n_channels(&self) -> usize {
        self.visible_analog.len() + self.visible_binary.len()
    }

    /// Visibility of channel `i` (analog first, then binary).
    pub fn visible_mut(&mut self, i: usize) -> Option<&mut bool> {
        let na = self.visible_analog.len();
        if i < na {
            self.visible_analog.get_mut(i)
        } else {
            self.visible_binary.get_mut(i - na)
        }
    }

    /// Shortest allowed view span.
    pub fn min_span(&self) -> f64 {
        let t = self.data.time();
        let (a, b) = self.data.time_span();
        if t.len() > 1 {
            ((b - a) / (t.len() - 1) as f64 * 8.0).max(1e-9)
        } else {
            1e-3
        }
    }

    /// Clamps the view to the recording and to the minimum span.
    pub fn clamp_view(&mut self) {
        let (first, last) = self.data.time_span();
        let full = last - first;
        let mut span = (self.view.1 - self.view.0).max(self.min_span().min(full));
        if span >= full {
            self.view = (first, last);
            return;
        }
        span = span.max(f64::EPSILON);
        let mut start = self.view.0.clamp(first, last - span);
        if start + span > last {
            start = last - span;
        }
        self.view = (start, start + span);
    }

    /// Scales the time window by `factor` around the cursor, or around its
    /// middle when the cursor is outside.
    pub fn zoom(&mut self, factor: f64) {
        let (a, b) = self.view;
        let anchor = if (a..=b).contains(&self.cursor) {
            self.cursor
        } else {
            (a + b) / 2.0
        };
        self.zoom_at(factor, anchor);
    }

    /// Scales the time window by `factor` around `time`, which keeps its
    /// place in the window.
    pub fn zoom_at(&mut self, factor: f64, time: f64) {
        let (a, b) = self.view;
        let start = time - (time - a) * factor;
        self.view = (start, start + (b - a) * factor);
        self.clamp_view();
    }

    /// Moves the time window by `fraction` of its length; the cursor stays in
    /// it.
    pub fn pan(&mut self, fraction: f64) {
        let shift = (self.view.1 - self.view.0) * fraction;
        self.view = (self.view.0 + shift, self.view.1 + shift);
        self.clamp_view();
        if !(self.view.0..=self.view.1).contains(&self.cursor) {
            // Keep the cursor on a sample inside the view.
            let range = self.data.index_range(self.view.0, self.view.1);
            let t = self.data.time();
            if !range.is_empty() {
                let i = if self.cursor < self.view.0 {
                    range.start
                } else {
                    range.end - 1
                };
                self.cursor = t[i];
            }
        }
    }

    /// Moves the cursor by `direction` % of the time window, forward or back,
    /// and at least one sample.
    pub fn move_cursor(&mut self, direction: f64) {
        let step = (self.view.1 - self.view.0) / 100.0;
        let t = self.data.time();
        let mut new = self.cursor + direction * step;
        // Always move at least one sample.
        if let (Some(i), Some(j)) = (self.data.index_at(self.cursor), self.data.index_at(new))
            && i == j
        {
            let k = if direction > 0.0 {
                (i + 1).min(t.len() - 1)
            } else {
                i.saturating_sub(1)
            };
            new = t[k];
        }
        self.set_cursor(new);
    }

    /// Moves the cursor to the sample closest to `t`, so the shown time is
    /// exactly the time of the sample whose values are shown.
    pub fn set_cursor(&mut self, t: f64) {
        let (first, last) = self.data.time_span();
        let t = t.clamp(first, last);
        self.cursor = self.data.index_at(t).map_or(t, |i| self.data.time()[i]);
        let span = self.view.1 - self.view.0;
        if self.cursor < self.view.0 {
            self.view = (self.cursor, self.cursor + span);
        } else if self.cursor > self.view.1 {
            self.view = (self.cursor - span, self.cursor);
        }
        self.clamp_view();
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// 2 s at 2 kHz from -0.5 s, 50 Hz.
    pub fn recording() -> Recording {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../sprcmtrd/tests/data/fault_2013.cfg");
        Recording::new(Comtrade::open(path).unwrap())
    }

    fn close(a: (f64, f64), b: (f64, f64)) -> bool {
        (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9
    }

    #[test]
    fn can_be_shared_between_threads() {
        fn shared<T: Send + Sync>() {}
        shared::<Recording>();
        shared::<Comtrade>();
    }

    #[test]
    fn starts_with_everything_and_the_trigger() {
        let mut rec = recording();
        assert_eq!(rec.view, rec.data.time_span());
        assert_eq!(rec.cursor, 0.0);
        let n = rec.n_channels();
        assert!(rec.visible_mut(n - 1).is_some());
        assert!(rec.visible_mut(n).is_none());
    }

    #[test]
    fn zoom_keeps_the_cursor_in_place() {
        let mut rec = recording();
        let (a, b) = rec.view;
        rec.set_cursor(0.5);
        rec.zoom(0.5);
        let c = rec.cursor;
        assert!(
            close(rec.view, (c - (c - a) / 2.0, c + (b - c) / 2.0)),
            "{:?}",
            rec.view
        );
        // Not beyond the recording, not below a few samples.
        rec.zoom(100.0);
        assert!(close(rec.view, (a, b)));
        rec.zoom(1e-12);
        assert!((rec.view.1 - rec.view.0 - rec.min_span()).abs() < 1e-9);
    }

    #[test]
    fn zoom_at_keeps_that_time_in_place() {
        let mut rec = recording();
        let (a, b) = rec.view;
        let t = a + 0.25 * (b - a);
        rec.zoom_at(0.5, t);
        let (c, d) = rec.view;
        assert!(((t - c) / (d - c) - 0.25).abs() < 1e-9);
        assert!((d - c - (b - a) / 2.0).abs() < 1e-9);
        // The cursor doesn't move, also when it is outside.
        assert_eq!(rec.cursor, 0.0);
        rec.zoom_at(1e6, t);
        assert!(close(rec.view, (a, b)));
    }

    #[test]
    fn pan_stops_at_the_ends_and_takes_the_cursor_along() {
        let mut rec = recording();
        let (first, last) = rec.view;
        rec.zoom(0.1);
        let span = rec.view.1 - rec.view.0;
        rec.pan(1.0);
        assert!((rec.view.0..=rec.view.1).contains(&rec.cursor));
        rec.pan(100.0);
        assert!(close(rec.view, (last - span, last)));
        rec.pan(-100.0);
        assert!(close(rec.view, (first, first + span)));
        assert!((rec.view.0..=rec.view.1).contains(&rec.cursor));
    }

    #[test]
    fn cursor_moves_from_sample_to_sample() {
        let mut rec = recording();
        // Zoomed in, 1 % of the window is less than a sample.
        rec.zoom(1e-12);
        let i = rec.data.index_at(rec.cursor).unwrap();
        rec.move_cursor(1.0);
        assert_eq!(rec.cursor, rec.data.time()[i + 1]);
        rec.move_cursor(-1.0);
        assert_eq!(rec.cursor, rec.data.time()[i]);
        // Outside the window, the window follows.
        rec.set_cursor(f64::MAX);
        assert_eq!(rec.cursor, rec.data.time_span().1);
        assert!((rec.view.0..=rec.view.1).contains(&rec.cursor));
    }

    #[test]
    fn grouped_rows_hold_the_shown_phases() {
        let mut rec = recording();
        rec.visible_analog.fill(true);
        let single = rec.analog_rows(false);
        assert!(single.iter().all(|row| row.len() == 1));
        let grouped = rec.analog_rows(true);
        assert!(grouped.len() < single.len());
        assert_eq!(grouped.concat().len(), single.len());
        // A hidden phase leaves its group.
        let hidden = grouped[0][0];
        rec.visible_analog[hidden] = false;
        assert!(!rec.analog_rows(true).concat().contains(&hidden));
    }
}
