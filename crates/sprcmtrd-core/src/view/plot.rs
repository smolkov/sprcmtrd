//! What to draw of a [`Recording`]: the views, and the lines and values of
//! each channel in them.

use std::ops::Range;

use super::Recording;
use crate::analysis::impedance::{self, Loop, LoopPoint};
use crate::analysis::phasor::Window;
use crate::analysis::rms::{self, Dc};
use crate::analysis::{Complex, harmonics};
use crate::comtrade::{AnalogChannel, AnalogInfo, Side, decimated_segments};

/// What a viewer shows of the analog channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlotView {
    /// The samples as recorded.
    Waveform,
    /// The sliding RMS.
    Rms,
    /// The RMS of harmonic orders over time, one row per channel and order.
    Harmonics,
    /// The fault loop impedances as trajectories in the R-X plane.
    Impedance,
}

impl PlotView {
    /// All views in the order of the tabs and of `next_view`.
    pub const ALL: [Self; 4] = [Self::Waveform, Self::Rms, Self::Harmonics, Self::Impedance];

    /// Whether `rec` can be shown in this view, else why not. The waveform
    /// always can.
    pub fn available(self, rec: &Recording) -> Result<(), Unavailable> {
        let no_frequency = match self {
            Self::Waveform => return Ok(()),
            Self::Rms => Unavailable::Rms,
            Self::Harmonics => Unavailable::Harmonics,
            Self::Impedance => Unavailable::Impedance,
        };
        if rec.line_frequency().is_none() {
            return Err(no_frequency);
        }
        if self == Self::Impedance && rec.loops().is_none() {
            return Err(Unavailable::Loops);
        }
        Ok(())
    }
}

/// Why a recording can't be shown in a view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Unavailable {
    /// The RMS view has no window length to use.
    #[error("no RMS view: the recording has no line frequency")]
    Rms,
    /// The harmonics view has no window length to use.
    #[error("no harmonics view: the recording has no line frequency")]
    Harmonics,
    /// The impedance view has no window length to use.
    #[error("no impedance view: the recording has no line frequency")]
    Impedance,
    /// The impedance view has no loops to measure.
    #[error("no impedance view: no voltage and current A/B/C groups found")]
    Loops,
}

/// Lines to draw, each as (time in s, value) points. A gap ends a line.
pub type Segments = Vec<Vec<(f64, f64)>>;

/// How to draw a channel, see [`Recording::trace`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TraceOptions {
    /// The view; a waveform also for [`PlotView::Impedance`].
    pub view: PlotView,
    /// What the RMS view does with the DC part.
    pub rms_dc: Dc,
    /// The order the harmonics view shows: 1 is the fundamental (RMS), the
    /// others are in % of it.
    pub order: usize,
    /// Side the values are shown on.
    pub side: Side,
    /// Columns (pixels, dots) to draw on: more points are not needed.
    pub columns: usize,
}

/// A channel as it is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct Trace {
    /// The lines.
    pub segments: Segments,
    /// The value at the cursor.
    pub value: Option<f64>,
}

/// The impedances of the six loops ([`Loop::ALL`] order) over the time
/// window. A loop point is there only with enough loop current: without
/// current the impedance runs to infinity.
#[derive(Debug, Clone, PartialEq)]
pub struct Trajectories {
    /// Per loop the points in time order; `None` is a gap.
    pub points: [Vec<Option<Complex>>; 6],
    /// Per loop the point at the cursor.
    pub cursor: [Option<Complex>; 6],
    /// Per loop the current below which a point is left out.
    limits: [f64; 6],
}

/// A loop point needs at least this part of the loop's largest current in
/// the time window.
const MIN_CURRENT: f64 = 0.05;

impl Recording {
    /// Analog channel `i` in the time window, drawn with `options`: its
    /// [lines](Self::trace_lines) and its [value](Self::trace_value) at the
    /// cursor.
    pub fn trace(&self, i: usize, options: &TraceOptions) -> Option<Trace> {
        Some(Trace {
            segments: self.trace_lines(i, options)?,
            value: self.trace_value(i, options),
        })
    }

    /// The lines of analog channel `i` in the time window. They don't depend
    /// on the cursor.
    pub fn trace_lines(&self, i: usize, options: &TraceOptions) -> Option<Segments> {
        let ch = self.data.analog(i)?;
        let TraceOptions { view, columns, .. } = *options;
        let (t0, t1) = self.view;
        // One extra sample on each side so lines reach the plot edges.
        let range = self.data.index_range(t0, t1);
        let range = range.start.saturating_sub(1)..(range.end + 1).min(self.data.len());
        let time = self.data.time();
        Some(match view {
            PlotView::Harmonics => {
                // A DFT per point: only the points drawn.
                let points = plot_points(range, columns);
                let values = self.harmonic_at(ch, &points, options);
                point_segments(time, &points, &values)
            }
            PlotView::Rms => {
                let series = self.rms_at(ch, range.clone(), options);
                decimated_segments(time, range.clone(), (t0, t1), columns, |k| series[k - range.start])
            }
            PlotView::Waveform | PlotView::Impedance => ch.plot_segments(time, range, (t0, t1), columns, options.side),
        })
    }

    /// The value of analog channel `i` at the cursor.
    pub fn trace_value(&self, i: usize, options: &TraceOptions) -> Option<f64> {
        let ch = self.data.analog(i)?;
        let k = self.data.index_at(self.cursor)?;
        match options.view {
            PlotView::Harmonics => self.harmonic_at(ch, &[k], options).first().copied().flatten(),
            PlotView::Rms => self.rms_at(ch, k..k + 1, options).first().copied().flatten(),
            PlotView::Waveform | PlotView::Impedance => ch.value_on(k, options.side),
        }
    }

    /// The sliding RMS of `ch` at the samples `range`.
    fn rms_at(&self, ch: &AnalogChannel, range: Range<usize>, options: &TraceOptions) -> Vec<Option<f64>> {
        let window = |k| self.rms_seconds(k);
        rms::sliding(ch, self.data.time(), range, window, options.rms_dc, options.side)
    }

    /// The harmonic of `ch` at the samples `points`: the fundamental (RMS),
    /// another order in % of it.
    fn harmonic_at(&self, ch: &AnalogChannel, points: &[usize], options: &TraceOptions) -> Vec<Option<f64>> {
        let order = options.order;
        let orders: &[usize] = if order == 1 { &[1] } else { &[1, order] };
        let window = |k| self.rms_seconds(k);
        harmonics::sliding(ch, self.data.time(), points, window, orders, options.side)
            .into_iter()
            .map(|v| match (order, v[0], v.get(1).copied().flatten()) {
                (1, x, _) => x,
                (_, Some(f), Some(x)) if f > 0.0 => Some(x / f * 100.0),
                _ => None,
            })
            .collect()
    }

    /// The range of values to draw `traces` in, with a margin. From 0 in a
    /// `view` of magnitudes, so a steady value doesn't look
    /// like a large swing.
    pub fn value_range(&self, traces: &[Trace], view: PlotView) -> (f64, f64) {
        self.lines_range(traces.iter().map(|t| &t.segments), view)
    }

    /// [`Self::value_range`] of lines alone.
    pub fn lines_range<'a>(&self, lines: impl IntoIterator<Item = &'a Segments>, view: PlotView) -> (f64, f64) {
        let (t0, t1) = self.view;
        let (lo, hi) = lines
            .into_iter()
            .flat_map(|segments| segments.iter().flatten())
            .filter(|p| p.0 >= t0 && p.0 <= t1)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
                (lo.min(p.1), hi.max(p.1))
            });
        let from_zero = matches!(view, PlotView::Rms | PlotView::Harmonics);
        match (lo.is_finite(), hi - lo) {
            _ if from_zero => (0.0, if hi > 1e-12 { hi * 1.05 } else { 1.0 }),
            (false, _) => (-1.0, 1.0),
            (true, d) if d < 1e-12 => (lo - 1.0, hi + 1.0),
            (true, d) => (lo - d * 0.05, hi + d * 0.05),
        }
    }

    /// The loop impedances over the time window without residual
    /// compensation, at no more than `columns` points; `None` without loops
    /// or a line frequency.
    pub fn trajectories(&self, columns: usize, side: Side) -> Option<Trajectories> {
        let points = plot_points(self.data.index_range(self.view.0, self.view.1), columns);
        let values = self.loop_points(&points, side)?;
        let limits = Loop::ALL.map(index).map(|l| {
            let currents = values.iter().filter_map(|v| v[l].map(|p| p.current.abs()));
            MIN_CURRENT * currents.fold(0.0, f64::max)
        });
        let mut out = Trajectories {
            points: Loop::ALL
                .map(index)
                .map(|l| values.iter().map(|v| kept(v[l], limits[l])).collect()),
            cursor: [None; 6],
            limits,
        };
        self.move_trajectories(&mut out, side);
        Some(out)
    }

    /// Takes the points at the cursor anew, after it moved: the trajectories
    /// stay the same.
    pub fn move_trajectories(&self, trajectories: &mut Trajectories, side: Side) {
        let at = self.data.index_at(self.cursor);
        let values = at.and_then(|k| self.loop_points(&[k], side));
        let limits = trajectories.limits;
        trajectories.cursor = Loop::ALL.map(index).map(|l| kept(values.as_ref()?[0][l], limits[l]));
    }

    /// The loop impedances at the samples `points`, over one cycle at the
    /// line frequency, as the `impedance` trend measures.
    fn loop_points(&self, points: &[usize], side: Side) -> Option<Vec<[Option<LoopPoint>; 6]>> {
        let (loops, frequency) = (self.loops()?, self.line_frequency()?);
        let time = self.data.time();
        let samples = time
            .last()
            .and_then(|&last| Window::ending_at(&self.data, last, 1.0, frequency).ok())
            .map_or(0, |w| w.samples);
        Some(impedance::trajectory(
            &loops,
            time,
            points,
            samples,
            frequency,
            Complex::default(),
            side,
        ))
    }
}

/// The impedance of `p` when its current is large enough.
fn kept(p: Option<LoopPoint>, limit: f64) -> Option<Complex> {
    p.filter(|p| limit > 0.0 && p.current.abs() >= limit).map(|p| p.z)
}

/// Position of `l` in [`Loop::ALL`] and in [`Trajectories`].
pub fn index(l: Loop) -> usize {
    Loop::ALL.iter().position(|&x| x == l).expect("every loop is in ALL")
}

/// The short name of a trace in a group: its phase (`A`, `L1`, `N`), else
/// its id.
pub fn trace_label(info: &AnalogInfo) -> String {
    let phase = info.phase.trim();
    if phase.is_empty() {
        info.id.clone()
    } else {
        phase.to_owned()
    }
}

/// The name of a plot row: the channel id, or for a group the common start
/// of its ids and the members' phases (`I ABCN` for IA IB IC IN, `iL L1 L2
/// L3` for iL1 iL2 iL3), else the ids.
pub fn group_name(infos: &[&AnalogInfo]) -> String {
    if infos.len() == 1 {
        return infos[0].id.clone();
    }
    let first = &infos[0].id;
    let common: String = first
        .char_indices()
        .map(|(k, _)| &first[..=k])
        .take_while(|prefix| infos.iter().all(|info| info.id.starts_with(*prefix)))
        .last()
        .unwrap_or("")
        .trim_end_matches([' ', '_', '-'])
        .to_owned();
    let labels: Vec<String> = infos.iter().map(|info| trace_label(info)).collect();
    let phases = if labels.iter().all(|l| l.chars().count() == 1) {
        labels.concat()
    } else {
        labels.join(" ")
    };
    if common.is_empty() {
        infos.iter().map(|info| info.id.as_str()).collect::<Vec<_>>().join(" ")
    } else {
        format!("{common} {phases}")
    }
}

/// Samples of `range` to compute and draw: all of them when there are no more
/// than `columns`, else one per column, evenly spread.
pub fn plot_points(range: Range<usize>, columns: usize) -> Vec<usize> {
    let n = range.len();
    let wanted = columns.max(2);
    if n <= wanted {
        return range.collect();
    }
    (0..wanted).map(|k| range.start + k * (n - 1) / (wanted - 1)).collect()
}

/// Line segments of `values` at the samples `points`; a missing value ends a
/// segment.
fn point_segments(time: &[f64], points: &[usize], values: &[Option<f64>]) -> Segments {
    let mut segments = Vec::new();
    let mut current = Vec::new();
    for (&k, v) in points.iter().zip(values) {
        match v {
            Some(v) => current.push((time[k], *v)),
            None if !current.is_empty() => segments.push(std::mem::take(&mut current)),
            None => {}
        }
    }
    if !current.is_empty() {
        segments.push(current);
    }
    segments
}

#[cfg(test)]
mod tests {
    use super::super::recording::tests::recording;
    use super::*;

    fn options(view: PlotView, order: usize) -> TraceOptions {
        TraceOptions {
            view,
            rms_dc: Dc::Keep,
            order,
            side: Side::Primary,
            columns: 200,
        }
    }

    #[test]
    fn waveform_has_the_value_at_the_cursor() {
        let mut rec = recording();
        rec.set_cursor(0.02);
        let k = rec.data.index_at(rec.cursor).unwrap();
        let trace = rec.trace(0, &options(PlotView::Waveform, 1)).unwrap();
        assert_eq!(trace.value, rec.data.analog(0).unwrap().value(k));
        // Reduced to the columns: two points (low, high) and the joins.
        let points = trace.segments.iter().flatten().count();
        assert!(points > 200 && points < rec.data.len(), "{points}");
        assert!(rec.trace(999, &options(PlotView::Waveform, 1)).is_none());
    }

    #[test]
    fn rms_and_fundamental_agree_on_a_sine() {
        let mut rec = recording();
        rec.set_cursor(-0.1);
        let value = |view, order| rec.trace(0, &options(view, order)).unwrap().value.unwrap();
        let (rms, h1) = (value(PlotView::Rms, 1), value(PlotView::Harmonics, 1));
        assert!((rms - h1).abs() < 0.02 * rms, "{rms} {h1}");
        // The others are in % of the fundamental.
        assert!(value(PlotView::Harmonics, 3) < 5.0);
    }

    #[test]
    fn value_ranges() {
        let rec = recording();
        let trace = |values: &[f64]| Trace {
            segments: vec![values.iter().map(|&v| (0.0, v)).collect()],
            value: None,
        };
        let range = |values: &[f64], view| rec.value_range(&[trace(values)], view);
        assert_eq!(range(&[], PlotView::Waveform), (-1.0, 1.0));
        assert_eq!(range(&[5.0], PlotView::Waveform), (4.0, 6.0));
        assert_eq!(range(&[-10.0, 10.0], PlotView::Waveform), (-11.0, 11.0));
        assert_eq!(range(&[10.0], PlotView::Rms), (0.0, 10.5));
        assert_eq!(range(&[], PlotView::Harmonics), (0.0, 1.0));
        // Points outside the time window don't count.
        let outside = Trace {
            segments: vec![vec![(99.0, 1e6)]],
            value: None,
        };
        assert_eq!(
            rec.value_range(&[outside, trace(&[5.0])], PlotView::Waveform),
            (4.0, 6.0)
        );
    }

    #[test]
    fn trajectories_follow_the_time_window() {
        let mut rec = recording();
        rec.view = (0.03, 0.05);
        rec.set_cursor(0.04);
        let t = rec.trajectories(50, Side::Primary).unwrap();
        assert!(t.points.iter().all(|p| p.len() <= 50));
        assert!(t.points.iter().flatten().any(Option::is_some));
        assert!(t.cursor.iter().any(Option::is_some));
    }

    #[test]
    fn lines_and_value_are_the_trace() {
        let mut rec = recording();
        rec.set_cursor(0.04);
        for (view, order) in [(PlotView::Waveform, 1), (PlotView::Rms, 1), (PlotView::Harmonics, 3)] {
            let o = options(view, order);
            let trace = rec.trace(0, &o).unwrap();
            assert_eq!(rec.trace_lines(0, &o).unwrap(), trace.segments);
            assert_eq!(rec.trace_value(0, &o), trace.value);
        }
        let o = options(PlotView::Waveform, 1);
        assert!(rec.trace_lines(999, &o).is_none() && rec.trace_value(999, &o).is_none());
    }

    #[test]
    fn moved_trajectories_equal_new_ones() {
        let mut rec = recording();
        rec.view = (0.03, 0.05);
        rec.set_cursor(0.035);
        let mut t = rec.trajectories(50, Side::Primary).unwrap();
        rec.set_cursor(0.045);
        rec.move_trajectories(&mut t, Side::Primary);
        assert_eq!(t, rec.trajectories(50, Side::Primary).unwrap());
    }

    #[test]
    fn views_need_a_line_frequency() {
        let mut rec = recording();
        for view in PlotView::ALL {
            assert_eq!(view.available(&rec), Ok(()));
        }
        let mut data = (*rec.data).clone();
        data.config.line_frequency = 0.0;
        rec = Recording::new(data);
        assert_eq!(PlotView::Waveform.available(&rec), Ok(()));
        assert_eq!(PlotView::Rms.available(&rec), Err(Unavailable::Rms));
        assert_eq!(PlotView::Impedance.available(&rec), Err(Unavailable::Impedance));
    }

    #[test]
    fn points_are_spread_over_the_range() {
        assert_eq!(plot_points(3..6, 10), [3, 4, 5]);
        let points = plot_points(0..1000, 11);
        assert_eq!(points.len(), 11);
        assert_eq!((points[0], points[10]), (0, 999));
    }

    #[test]
    fn a_missing_value_ends_a_segment() {
        let values = [Some(1.0), None, Some(2.0), Some(3.0)];
        let segments = point_segments(&[0.0, 1.0, 2.0, 3.0], &[0, 1, 2, 3], &values);
        assert_eq!(segments, [vec![(0.0, 1.0)], vec![(2.0, 2.0), (3.0, 3.0)]]);
    }
}
