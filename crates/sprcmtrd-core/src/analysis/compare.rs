//! Comparison of two recordings of the same event: time alignment, channel
//! pairs, phasors of B in A's time frame, and the differential current of two
//! line ends.
//!
//! Times: the alignment gives the offset `d` with t_A = t_B + d, so B's time
//! of A's moment t is t − d. Each recording's phasor angles refer to its own
//! time axis (see [`super::phasor::dft`]), so B's phasor in A's frame is
//! P_B · e^(−jω·d).

use std::f64::consts::TAU;
use std::ops::Range;

use super::Complex;
use super::fault;
use super::impedance::{Phases, unit_factor};
use super::phasor::{self, Polar, Window};
use crate::comtrade::{AnalogChannel, Comtrade, Side};

/// How the time axes of A and B are aligned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    /// By the absolute trigger times (synchronized clocks).
    Time,
    /// Both triggers at 0.
    Trigger,
    /// The fault inception of A on that of B.
    Fault,
}

impl Align {
    /// Name for the output: `time`, `trigger`, `fault`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Time => "time",
            Self::Trigger => "trigger",
            Self::Fault => "fault",
        }
    }
}

/// Why the recordings can't be aligned.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum AlignError {
    /// The time spans have no common part.
    #[error("the recordings don't overlap in time (B is {0:+.3} s from A)")]
    NoOverlap(f64),
    /// No fault found in a recording (`A` or `B`).
    #[error("no fault found in {0}")]
    NoFault(&'static str),
}

/// Seconds from A's trigger to B's trigger in absolute time.
pub fn trigger_difference(a: &Comtrade, b: &Comtrade) -> f64 {
    crate::comtrade::time::seconds_between(a.config.trigger_time, b.config.trigger_time)
}

/// Offset `d` (t_A = t_B + d) from the fault inceptions of the currents of A
/// and B (phases A, B, C).
pub fn fault_offset(
    a: (&Comtrade, [&AnalogChannel; 3]),
    b: (&Comtrade, [&AnalogChannel; 3]),
    frequency: f64,
    side: Side,
) -> Result<f64, AlignError> {
    let inception = |c: &Comtrade, currents, name| {
        fault::analyse(currents, c.time(), 0..c.len(), frequency, side)
            .map(|f| c.time()[f.inception])
            .ok_or(AlignError::NoFault(name))
    };
    Ok(inception(a.0, a.1, "A")? - inception(b.0, b.1, "B")?)
}

/// The offset `d` (t_A = t_B + d) for `align`, plus `shift` (s; moves B
/// later). An error when the aligned time spans don't overlap.
pub fn offset(
    a: &Comtrade,
    b: &Comtrade,
    align: Align,
    fault_offset: Option<f64>,
    shift: f64,
) -> Result<f64, AlignError> {
    let d = match align {
        Align::Time => trigger_difference(a, b),
        Align::Trigger => 0.0,
        Align::Fault => fault_offset.unwrap_or_default(),
    } + shift;
    let (a0, a1) = a.time_span();
    let (b0, b1) = b.time_span();
    if a0.max(b0 + d) > a1.min(b1 + d) {
        return Err(AlignError::NoOverlap(d));
    }
    Ok(d)
}

/// B's phasor `p` in A's time frame, for the offset `d` (s).
pub fn rotate(p: Complex, d: f64, frequency: f64) -> Complex {
    p * Complex::from_polar(1.0, -TAU * frequency * d)
}

/// The window of `cycles` cycles of B that ends at `t_b` (B's time), `None`
/// when B has no samples there or no whole window fits.
pub fn window_b(b: &Comtrade, t_b: f64, cycles: f64, frequency: f64) -> Option<Window> {
    let (b0, b1) = b.time_span();
    let n = b.len();
    let dt = if n > 1 { (b1 - b0) / (n - 1) as f64 } else { 0.0 };
    if t_b < b0 - dt / 2.0 || t_b > b1 + dt / 2.0 {
        return None;
    }
    Window::ending_at(b, t_b, cycles, frequency).ok()
}

/// Times closer than this are the same sample.
const SAME_TIME: f64 = 1e-9;

/// Value of `ch` at time `t` (s, on the channel's own `time` axis),
/// converted to `side`: the sample itself when `t` is on one, else linear
/// between the two samples around `t`. `None` outside the time span or when
/// one of the two samples has no value.
///
/// Linear interpolation of a sine sampled at f_s is off by up to
/// 1 − cos(π·f / f_s) of the peak between two samples (1.2 % at 50 Hz and
/// 1 kHz): enough to see where two recordings part, not a measurement.
pub fn value_at(ch: &AnalogChannel, time: &[f64], t: f64, side: Side) -> Option<f64> {
    let n = time.len();
    if n == 0 || t < time[0] - SAME_TIME || t > time[n - 1] + SAME_TIME {
        return None;
    }
    // First sample at or after t.
    let i = time[..n].partition_point(|&x| x < t - SAME_TIME);
    if i < n && (time[i] - t).abs() <= SAME_TIME {
        return ch.value_on(i, side);
    }
    if i == 0 || i >= n {
        return None;
    }
    let (t0, t1) = (time[i - 1], time[i]);
    let (v0, v1) = (ch.value_on(i - 1, side)?, ch.value_on(i, side)?);
    Some(v0 + (v1 - v0) * (t - t0) / (t1 - t0))
}

/// A channel of A and the channel of B it is compared with; B's values times
/// `scale` are in A's unit.
#[derive(Debug, Clone, Copy)]
pub struct Pair<'a> {
    /// The channel of A.
    pub a: &'a AnalogChannel,
    /// The channel of B.
    pub b: &'a AnalogChannel,
    /// Factor from B's unit to A's.
    pub scale: f64,
}

/// One step of [`trend`].
#[derive(Debug, Clone, PartialEq)]
pub struct TrendStep {
    /// End of A's window, s relative to A's trigger.
    pub time: f64,
    /// Per pair the phasors (peak) of A and of B, B's in A's time frame and
    /// unit; `None` where a value is missing or B has no samples.
    pub phasors: Vec<(Option<Complex>, Option<Complex>)>,
}

/// The recordings and how B lies in A's time, for [`trend`].
#[derive(Debug, Clone, Copy)]
pub struct Aligned<'a> {
    /// Recording A.
    pub a: &'a Comtrade,
    /// Recording B.
    pub b: &'a Comtrade,
    /// The offset `d`: t_A = t_B + d.
    pub offset: f64,
}

impl Aligned<'_> {
    /// B's window that ends when the window `wa` of A does, see [`window_b`].
    pub fn window_b(&self, wa: &Window, cycles: f64) -> Option<Window> {
        window_b(self.b, self.a.time()[wa.end] - self.offset, cycles, wa.frequency)
    }

    /// Phasor (peak) of B's channel `ch` over B's window `wb`, in A's time
    /// frame.
    pub fn phasor_b(&self, ch: &AnalogChannel, wb: Option<&Window>, side: Side) -> Option<Complex> {
        let w = wb?;
        let p = phasor::phasor(ch, self.b.time(), w, side).ok()?;
        Some(rotate(p, self.offset, w.frequency))
    }

    /// Phasors (peak) of A and of B for each pair over the windows `wa` and
    /// `wb`, B's in A's time frame and unit.
    pub fn phasors(
        &self,
        pairs: &[Pair],
        wa: &Window,
        wb: Option<&Window>,
        side: Side,
    ) -> Vec<(Option<Complex>, Option<Complex>)> {
        pairs
            .iter()
            .map(|p| {
                let pa = phasor::phasor(p.a, self.a.time(), wa, side).ok();
                let pb = self.phasor_b(p.b, wb, side).map(|x| x.scale(p.scale));
                (pa, pb)
            })
            .collect()
    }

    /// B − A of a pair at A's sample `i`, B interpolated; `scale` is B's
    /// factor to A's unit.
    pub fn difference(&self, p: &Pair, scale: f64, i: usize, side: Side) -> Option<f64> {
        let va = p.a.value_on(i, side)?;
        let vb = value_at(p.b, self.b.time(), self.a.time()[i] - self.offset, side)?;
        Some(vb * scale - va)
    }
}

/// The `pairs` cycle by cycle: A's windows of `samples` samples end at every
/// `step`-th sample of A within `range` (the first one where a whole window
/// fits), B's windows of `cycles` cycles end at the same instant.
#[allow(clippy::too_many_arguments)]
pub fn trend(
    ab: Aligned,
    pairs: &[Pair],
    range: Range<usize>,
    samples: usize,
    step: usize,
    cycles: f64,
    frequency: f64,
    side: Side,
) -> Vec<TrendStep> {
    let end = range.end.min(ab.a.len());
    let first = range.start.max(samples.saturating_sub(1));
    if samples == 0 || step == 0 {
        return Vec::new();
    }
    (first..end)
        .step_by(step)
        .map(|last| {
            let wa = Window {
                end: last,
                samples,
                frequency,
            };
            let wb = ab.window_b(&wa, cycles);
            TrendStep {
                time: ab.a.time()[last],
                phasors: ab.phasors(pairs, &wa, wb.as_ref(), side),
            }
        })
        .collect()
}

/// Why the channels can't be paired.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PairError {
    /// No analog channel id is in both.
    #[error("A and B have no analog channel with the same id")]
    NoCommon,
    /// A channel to pair doesn't exist.
    #[error("{which} has no analog channel '{id}'")]
    Unknown {
        /// `A` or `B`.
        which: &'static str,
        /// The id.
        id: String,
    },
    /// The channels of a pair measure different things.
    #[error("{} has the unit '{}' in A but {} has '{}' in B", .a.0, .a.1, .b.0, .b.1)]
    Units {
        /// Id and unit of A's channel.
        a: (String, String),
        /// Id and unit of B's channel.
        b: (String, String),
    },
}

impl<'a> Pair<'a> {
    /// `a` and `b`, with the factor between their units.
    pub fn new(a: &'a AnalogChannel, b: &'a AnalogChannel) -> Result<Self, PairError> {
        let scale = unit_scale(&a.info.unit, &b.info.unit).ok_or_else(|| {
            let id_unit = |ch: &AnalogChannel| (ch.info.id.clone(), ch.info.unit.clone());
            PairError::Units {
                a: id_unit(a),
                b: id_unit(b),
            }
        })?;
        Ok(Self { a, b, scale })
    }
}

/// Factor from B's unit to A's: 1 for equal units, else both voltages or
/// both currents.
fn unit_scale(a: &str, b: &str) -> Option<f64> {
    if a.trim() == b.trim() {
        return Some(1.0);
    }
    match (unit_factor(a), unit_factor(b)) {
        (Some((qa, fa)), Some((qb, fb))) if qa == qb => Some(fb / fa),
        _ => None,
    }
}

/// The pairs of the differential current: phases A, B, C of the current
/// groups `a` and `b`, B in A's unit and inverted with `invert`.
pub fn differential_pairs<'a>(a: &Phases<'a>, b: &Phases<'a>, invert: bool) -> [Pair<'a>; 3] {
    let sign = if invert { -1.0 } else { 1.0 };
    [0, 1, 2].map(|p| Pair {
        a: a.channels[p],
        b: b.channels[p],
        scale: b.factor * sign / a.factor,
    })
}

/// How B's phasor of a pair differs from A's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Deviation {
    /// |B| / |A|.
    pub ratio: f64,
    /// Angle of B from A in degrees; `None` when B is below the floor.
    pub angle: Option<f64>,
}

impl Deviation {
    /// Of `b` from `a`; `None` when a value is missing or A is not above
    /// `floor`: values of float residue mean nothing.
    pub fn new(a: Option<Complex>, b: Option<Complex>, floor: f64) -> Option<Self> {
        let (a, b) = (a.filter(|a| a.abs() > floor)?, b?);
        Some(Self {
            ratio: b.abs() / a.abs(),
            angle: (b.abs() > floor).then(|| Polar::new(b, a.arg()).angle),
        })
    }
}

/// Analog channel pairs (positions in A and in B): the `explicit` pairs of
/// ids, else every id of A that B has too (case-insensitive), in A's order.
pub fn pairs(a: &[&str], b: &[&str], explicit: &[(String, String)]) -> Result<Vec<(usize, usize)>, PairError> {
    let find = |ids: &[&str], id: &str| ids.iter().position(|x| x.trim().eq_ignore_ascii_case(id.trim()));
    if !explicit.is_empty() {
        return explicit
            .iter()
            .map(|(ia, ib)| {
                let pa = find(a, ia).ok_or_else(|| PairError::Unknown {
                    which: "A",
                    id: ia.clone(),
                })?;
                let pb = find(b, ib).ok_or_else(|| PairError::Unknown {
                    which: "B",
                    id: ib.clone(),
                })?;
                Ok((pa, pb))
            })
            .collect();
    }
    let found: Vec<(usize, usize)> = a
        .iter()
        .enumerate()
        .filter_map(|(i, id)| Some((i, find(b, id)?)))
        .collect();
    if found.is_empty() {
        return Err(PairError::NoCommon);
    }
    Ok(found)
}

/// Differential and restraint current of one phase (peak phasors, both
/// currents measured into the line).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Differential {
    /// |I_A + I_B|.
    pub diff: f64,
    /// (|I_A| + |I_B|) / 2.
    pub restraint: f64,
}

impl Differential {
    /// From the currents of both ends.
    pub fn new(a: Complex, b: Complex) -> Self {
        Self {
            diff: (a + b).abs(),
            restraint: (a.abs() + b.abs()) / 2.0,
        }
    }

    /// I_diff / I_restraint; `None` without current.
    pub fn ratio(&self) -> Option<f64> {
        (self.restraint > 0.0).then(|| self.diff / self.restraint)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_at_interpolates_between_samples() {
        // 1 kHz, IA = 0, 100, 200, …; a missing value at sample 5.
        let cfg = "S,D,1999\n1,1A,0D\n1,IA,A,LINE,A,1,0,0,-99999,99999,1,1,P\n\
                   50\n1\n1000,10\n01/01/2020,00:00:00.000000\n01/01/2020,00:00:00.000000\nASCII\n1\n";
        let dat: String = (0..10)
            .map(|k| {
                let v = if k == 5 {
                    "99999".to_owned()
                } else {
                    (k * 100).to_string()
                };
                format!("{},{},{v}\n", k + 1, k * 1000)
            })
            .collect();
        let c = Comtrade::from_readers(cfg.as_bytes(), dat.as_bytes()).unwrap();
        let ch = c.analog(0).unwrap();
        let time = c.time();
        let at = |t: f64| value_at(ch, time, t, Side::Primary);
        assert_eq!(at(0.002), Some(200.0));
        assert_eq!(at(0.002 + 1e-12), Some(200.0));
        assert!((at(0.0025).unwrap() - 250.0).abs() < 1e-9);
        assert!((at(0.00125).unwrap() - 125.0).abs() < 1e-9);
        // Outside the span, and next to the missing value.
        assert_eq!(at(-0.0005), None);
        assert_eq!(at(0.0095), None);
        assert_eq!(at(0.0045), None);
        assert_eq!(at(0.0055), None);
        assert_eq!(at(0.009), Some(900.0));
    }

    /// A 50 Hz recording: `rate` samples per s from -0.1 s to +0.2 s around
    /// the trigger at `trigger` (`HH:MM:SS.ffffff` on 01/01/2020). Channel IA
    /// carries `amp`·cos(ωt_abs + `deg`), with t_abs the time since 00:00:00,
    /// from `fault_at` (absolute s) on 10 times as much.
    fn recording(rate: usize, trigger: f64, amp: f64, deg: f64, fault_at: f64) -> Comtrade {
        let n = rate * 3 / 10 + 1;
        let start = trigger - 0.1;
        let stamp = |t: f64| format!("01/01/2020,00:00:{:09.6}", t);
        let mut cfg = String::from("S,D,1999\n3,3A,0D\n");
        for (i, p) in ["A", "B", "C"].iter().enumerate() {
            cfg += &format!("{},I{p},{p},LINE,A,0.01,0,0,-1e9,1e9,1,1,P\n", i + 1);
        }
        cfg += &format!("50\n1\n{rate},{n}\n{}\n{}\nASCII\n1\n", stamp(start), stamp(trigger));
        let mut dat = String::new();
        for k in 0..n {
            let t = start + k as f64 / rate as f64;
            dat += &format!("{},{}", k + 1, k);
            for p in 0..3 {
                let m = if t >= fault_at && p == 0 { amp * 10.0 } else { amp };
                let phase = deg.to_radians() - p as f64 * TAU / 3.0;
                let v = m * (TAU * 50.0 * t + phase).cos();
                dat += &format!(",{}", (v * 100.0).round());
            }
            dat += "\n";
        }
        Comtrade::from_readers(cfg.as_bytes(), dat.as_bytes()).unwrap()
    }

    fn phasor_at(c: &Comtrade, t: f64) -> Complex {
        let w = super::super::phasor::Window::ending_at(c, t, 1.0, 50.0).unwrap();
        super::super::phasor::phasor(c.analog(0).unwrap(), c.time(), &w, Side::Primary).unwrap()
    }

    fn degrees(z: Complex) -> f64 {
        z.arg().to_degrees()
    }

    #[test]
    fn time_alignment_rotates_the_phasor() {
        // The same signal, B triggered 12 ms later and sampled at 1 kHz
        // instead of 2 kHz.
        let a = recording(2000, 1.0, 100.0, 30.0, 9.0);
        let b = recording(1000, 1.012, 100.0, 30.0, 9.0);
        assert!((trigger_difference(&a, &b) - 0.012).abs() < 1e-9);
        let d = offset(&a, &b, Align::Time, None, 0.0).unwrap();
        let pa = phasor_at(&a, 0.04);
        let pb = rotate(phasor_at(&b, 0.04 - d), d, 50.0);
        assert!(
            (degrees(pa) - degrees(pb)).abs() < 0.5,
            "{} {}",
            degrees(pa),
            degrees(pb)
        );
        assert!((pa.abs() - pb.abs()).abs() < 0.5);
        // Trigger alignment: 12 ms are 216° = -144° at 50 Hz.
        let d = offset(&a, &b, Align::Trigger, None, 0.0).unwrap();
        let pb = rotate(phasor_at(&b, 0.04 - d), d, 50.0);
        let diff = (degrees(pb) - degrees(pa) + 540.0) % 360.0 - 180.0;
        assert!((diff + 144.0).abs() < 0.5, "{diff}");
        // --shift adds to the offset.
        let d = offset(&a, &b, Align::Trigger, None, 0.012).unwrap();
        assert!((d - 0.012).abs() < 1e-12);
    }

    #[test]
    fn fault_alignment_and_no_overlap() {
        // Unsynchronized clocks: B's clock runs 5 s behind, the fault is at
        // the same instant, 1.020 s on A's clock.
        let a = recording(2000, 1.0, 100.0, 0.0, 1.020);
        let b = recording(2000, 6.0, 100.0, 0.0, 6.020);
        fn ch(c: &Comtrade) -> [&AnalogChannel; 3] {
            [0, 1, 2].map(|i| c.analog(i).unwrap())
        }
        let f = fault_offset((&a, ch(&a)), (&b, ch(&b)), 50.0, Side::Primary).unwrap();
        assert!(f.abs() < 1e-3, "{f}");
        assert!(matches!(
            offset(&a, &b, Align::Time, None, 0.0),
            Err(AlignError::NoOverlap(_))
        ));
        assert!(offset(&a, &b, Align::Fault, Some(f), 0.0).is_ok());
        let quiet = recording(2000, 1.0, 100.0, 0.0, 99.0);
        assert_eq!(
            fault_offset((&a, ch(&a)), (&quiet, ch(&quiet)), 50.0, Side::Primary),
            Err(AlignError::NoFault("B"))
        );
    }

    #[test]
    fn channel_pairs() {
        let a = ["IA", "IB", "VA", "TEMP"];
        let b = ["va", "ib", "IN"];
        assert_eq!(pairs(&a, &b, &[]).unwrap(), [(1, 1), (2, 0)]);
        assert_eq!(pairs(&a, &["X"], &[]), Err(PairError::NoCommon));
        let explicit = [("IA".to_owned(), "IN".to_owned())];
        assert_eq!(pairs(&a, &b, &explicit).unwrap(), [(0, 2)]);
        let bad = [("IA".to_owned(), "IL1".to_owned())];
        assert!(matches!(
            pairs(&a, &b, &bad),
            Err(PairError::Unknown { which: "B", .. })
        ));
    }

    #[test]
    fn trend_follows_both_recordings() {
        // The same signal, B 12 ms later and at half the rate; the fault on
        // phase A at 1.050 s absolute.
        let a = recording(2000, 1.0, 100.0, 30.0, 1.050);
        let b = recording(1000, 1.012, 100.0, 30.0, 1.050);
        let d = offset(&a, &b, Align::Time, None, 0.0).unwrap();
        let ab = Aligned {
            a: &a,
            b: &b,
            offset: d,
        };
        let pairs: Vec<Pair> = (0..3)
            .map(|i| Pair {
                a: a.analog(i).unwrap(),
                b: b.analog(i).unwrap(),
                scale: 1.0,
            })
            .collect();
        // A runs -0.1 .. 0.2 s, B -0.1 .. 0.2 s in its own time, so
        // -0.088 .. 0.212 s in A's: B has no samples before A's -0.068 s
        // (its first whole cycle).
        let steps = trend(ab, &pairs, 0..a.len(), 40, 40, 1.0, 50.0, Side::Primary);
        assert_eq!(steps.len(), 15);
        for s in &steps {
            let (pa, pb) = s.phasors[0];
            let pa = pa.unwrap();
            if s.time < -0.068 {
                assert_eq!(pb, None, "{}", s.time);
                continue;
            }
            let pb = pb.unwrap();
            // A window over the fault step depends on where B's samples lie.
            if (0.05..0.07).contains(&s.time) {
                continue;
            }
            assert!((pb.abs() / pa.abs() - 1.0).abs() < 0.01, "{} {pa:?} {pb:?}", s.time);
            assert!((degrees(pa) - degrees(pb)).abs() < 0.5, "{}", s.time);
        }
        // The fault (10 times the current) shows in both after 0.050 s.
        let last = steps.last().unwrap();
        assert!(last.phasors[0].0.unwrap().abs() > 900.0);
        assert!(last.phasors[0].1.unwrap().abs() > 900.0);
        assert!(trend(ab, &pairs, 0..a.len(), 0, 40, 1.0, 50.0, Side::Primary).is_empty());
    }

    #[test]
    fn differential_current() {
        let p = |m: f64, deg: f64| Complex::from_polar(m, deg.to_radians());
        // Through current: into the line at A, out at B.
        let through = Differential::new(p(1000.0, -80.0), p(1000.0, 100.0));
        assert!(through.diff < 1e-9);
        assert!((through.restraint - 1000.0).abs() < 1e-9);
        // Internal fault, fed from both ends.
        let internal = Differential::new(p(3000.0, -80.0), p(1000.0, -70.0));
        assert!(internal.diff > 3900.0);
        assert!(internal.ratio().unwrap() > 1.9);
        assert_eq!(Differential::new(Complex::default(), Complex::default()).ratio(), None);
    }

    #[test]
    fn units_of_a_pair() {
        assert_eq!(unit_scale("A", " A "), Some(1.0));
        assert_eq!(unit_scale("A", "kA"), Some(1000.0));
        assert_eq!(unit_scale("kV", "A"), None);
        assert_eq!(unit_scale("bar", "bar"), Some(1.0));
    }

    #[test]
    fn deviation_ignores_residue() {
        let p = |r: f64, degrees: f64| Some(Complex::from_polar(r, degrees.to_radians()));
        let d = Deviation::new(p(2.0, 10.0), p(1.0, 40.0), 1e-3).unwrap();
        assert!((d.ratio - 0.5).abs() < 1e-12);
        assert!((d.angle.unwrap() - 30.0).abs() < 1e-9);
        assert_eq!(Deviation::new(p(2.0, 0.0), p(1e-6, 40.0), 1e-3).unwrap().angle, None);
        assert_eq!(Deviation::new(p(1e-6, 0.0), p(1.0, 0.0), 1e-3), None);
        assert_eq!(Deviation::new(p(1.0, 0.0), None, 1e-3), None);
    }
}
