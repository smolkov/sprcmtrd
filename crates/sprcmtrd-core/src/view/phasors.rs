//! The phasors at the cursor: the fundamental phasors of the shown analog
//! channels, the symmetrical components of their three-phase groups and the
//! harmonics, over one cycle ending at the cursor (the window of the RMS and
//! harmonics views).

use super::Recording;
use crate::analysis::harmonics::{self, Spectrum};
use crate::analysis::impedance::{Quantity, unit_factor};
use crate::analysis::{Complex, sequence};
use crate::comtrade::{AnalogInfo, Side};
use crate::format::{si, table};

/// Highest harmonic order with a column of its own (the harmonics view
/// shows 1 … 9 too); the THD covers all orders below half the sample rate.
const SHOWN_ORDERS: usize = 9;

/// The phasors of the shown analog channels at the cursor.
#[derive(Debug, Clone)]
pub struct Phasors {
    /// Time of the end of the window in s.
    pub time: f64,
    /// Frequency the window is fitted to.
    pub frequency: f64,
    rows: Vec<Row>,
    max_order: usize,
    side: Side,
}

/// A shown analog channel and its spectrum at the cursor.
#[derive(Debug, Clone)]
struct Row {
    /// Position among the analog channels (for its color).
    index: usize,
    info: AnalogInfo,
    spectrum: Option<Spectrum>,
}

/// The tip of a phasor in the diagram; the longest of a quantity has length 1.
#[derive(Debug, Clone, PartialEq)]
pub struct Tip {
    /// Position of the channel among the analog channels.
    pub index: usize,
    /// Id of the channel.
    pub id: String,
    /// Phase of the channel.
    pub phase: String,
    /// Where it points to; the reference points to the right.
    pub at: Complex,
}

impl Recording {
    /// The phasors at the cursor with values on `side`; `None` without a
    /// line frequency.
    pub fn phasors(&self, side: Side) -> Option<Phasors> {
        let end = self.data.index_at(self.cursor)?;
        let length = self.rms_seconds(end);
        if length <= 0.0 {
            return None;
        }
        let (time, frequency, max_order) = (self.data.time(), 1.0 / length, self.max_order());
        let rows = self
            .data
            .analog_channels()
            .enumerate()
            .filter(|(i, _)| self.visible_analog.get(*i).copied().unwrap_or(false))
            .map(|(index, ch)| Row {
                index,
                info: ch.info.clone(),
                spectrum: harmonics::spectrum_fitted(ch, time, end, (frequency, 1.0), max_order, side).ok(),
            })
            .collect();
        Some(Phasors {
            time: time[end],
            frequency,
            rows,
            max_order,
            side,
        })
    }
}

impl Phasors {
    /// The first shown channel with a fundamental: the reference of the
    /// angles.
    fn reference(&self) -> Option<(&Row, f64)> {
        self.rows.iter().find_map(|r| {
            let f = r.spectrum.as_ref()?.fundamental;
            (f.abs() > 0.0).then(|| (r, f.arg()))
        })
    }

    /// No analog channel is shown.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// What the values mean: the window, the reference and the side.
    pub fn heading(&self) -> String {
        format!(
            "1 cycle at {:.3} Hz · angles to {} · {}",
            self.frequency,
            self.reference().map_or("-", |(r, _)| &r.info.id),
            self.side.name()
        )
    }

    /// The tips of the phasors: each quantity (voltages, currents, others)
    /// is scaled to its largest, so both are visible.
    pub fn tips(&self) -> Vec<Tip> {
        let turn = Complex::from_polar(1.0, -self.reference().map_or(0.0, |(_, angle)| angle));
        let kind = |r: &Row| -> Option<Quantity> { unit_factor(&r.info.unit).map(|(q, _)| q) };
        let largest = |q: Option<Quantity>| {
            self.rows
                .iter()
                .filter(|r| kind(r) == q)
                .filter_map(|r| r.spectrum.as_ref().map(|s| s.fundamental.abs()))
                .fold(0.0, f64::max)
        };
        self.rows
            .iter()
            .filter_map(|r| {
                let p = r.spectrum.as_ref()?.fundamental;
                let scale = largest(kind(r));
                (scale > 0.0 && p.abs() > 0.0).then(|| Tip {
                    index: r.index,
                    id: r.info.id.clone(),
                    phase: r.info.phase.clone(),
                    at: (p * turn).scale(1.0 / scale),
                })
            })
            .collect()
    }

    /// The fundamentals as a table.
    pub fn fundamentals(&self) -> String {
        let reference = self.reference().map_or(0.0, |(_, angle)| angle);
        let rows: Vec<Vec<String>> = self
            .rows
            .iter()
            .map(|r| {
                let s = r.spectrum.as_ref();
                vec![
                    r.info.id.clone(),
                    r.info.unit.clone(),
                    s.map_or_else(missing, |s| si(s.fundamental_rms())),
                    s.filter(|s| s.fundamental.abs() > 0.0)
                        .map_or_else(missing, |s| format!("{:.1}°", angle(s.fundamental.arg() - reference))),
                ]
            })
            .collect();
        table(&["channel", "unit", "RMS", "angle"], &rows)
    }

    /// The symmetrical components as a table, `None` without a group.
    pub fn sequences(&self) -> Option<String> {
        let infos: Vec<_> = self.rows.iter().map(|r| &r.info).collect();
        let groups = sequence::groups(&infos);
        if groups.is_empty() {
            return None;
        }
        let rows: Vec<Vec<String>> = groups
            .iter()
            .map(|g| {
                let ids = g.phases.map(|i| infos[i].id.as_str()).join(" ");
                let mut row = vec![ids, g.unit.clone()];
                let phasors = g.phases.map(|i| self.rows[i].spectrum.as_ref().map(|s| s.fundamental));
                let [Some(a), Some(b), Some(c)] = phasors else {
                    row.extend((0..4).map(|_| missing()));
                    return row;
                };
                let s = sequence::symmetrical(a, b, c);
                // Below 1e-6 of the largest: residue of integer samples,
                // shown as 0 (as `trend`).
                let largest = s.positive.abs().max(s.negative.abs()).max(s.zero.abs());
                row.extend([s.positive, s.negative, s.zero].map(|p| {
                    if p.abs() < 1e-6 * largest {
                        "0".to_owned()
                    } else {
                        si(p.abs() * std::f64::consts::FRAC_1_SQRT_2)
                    }
                }));
                row.push(s.unbalance().map_or_else(missing, |u| format!("{u:.1} %")));
                row
            })
            .collect();
        Some(table(&["group", "unit", "+", "-", "0", "-/+"], &rows))
    }

    /// The harmonics in % of the fundamental as a table.
    pub fn harmonics(&self) -> String {
        let orders = self.max_order.min(SHOWN_ORDERS);
        let mut header = vec!["channel".to_owned(), format!("THD 2–{}", self.max_order)];
        header.extend((2..=orders).map(|h| h.to_string()));
        let percent = |p: Option<f64>| p.map_or_else(missing, |p| format!("{p:.1}"));
        let rows: Vec<Vec<String>> = self
            .rows
            .iter()
            .map(|r| {
                let s = r.spectrum.as_ref();
                let mut row = vec![r.info.id.clone(), percent(s.and_then(Spectrum::thd))];
                row.extend((2..=orders).map(|h| percent(s.and_then(|s| s.percent(h)))));
                row
            })
            .collect();
        let names: Vec<&str> = header.iter().map(String::as_str).collect();
        table(&names, &rows)
    }
}

/// A value that isn't there.
fn missing() -> String {
    "-".to_owned()
}

/// `radians` in degrees in (-180, 180], 0 for float residue.
fn angle(radians: f64) -> f64 {
    let mut a = (radians.to_degrees() + 180.0).rem_euclid(360.0) - 180.0;
    if a <= -180.0 {
        a += 360.0;
    }
    if a.abs() < 0.05 { 0.0 } else { a }
}

#[cfg(test)]
mod tests {
    use super::super::recording::tests::recording;
    use super::*;

    #[test]
    fn phasors_of_the_shown_channels() {
        let mut rec = recording();
        rec.visible_analog.fill(true);
        rec.set_cursor(-0.1);
        let p = rec.phasors(Side::Primary).unwrap();
        let tips = p.tips();
        // The reference points to the right, the longest have length 1.
        assert!(tips[0].at.im.abs() < 1e-9 && tips[0].at.re > 0.0);
        let longest = tips.iter().map(|t| t.at.abs()).fold(0.0, f64::max);
        assert!((longest - 1.0).abs() < 1e-9);
        assert!(p.heading().contains(&format!("angles to {}", tips[0].id)));
        assert!(p.fundamentals().contains("0.0°"));
        assert!(p.sequences().unwrap().contains("-/+"));
        assert!(p.harmonics().contains("THD 2–"));

        rec.visible_analog.fill(false);
        let p = rec.phasors(Side::Primary).unwrap();
        assert!(p.is_empty() && p.tips().is_empty() && p.sequences().is_none());
    }

    #[test]
    fn phasors_need_a_line_frequency() {
        let mut data = (*recording().data).clone();
        data.config.line_frequency = 0.0;
        assert!(Recording::new(data).phasors(Side::Primary).is_none());
    }

    #[test]
    fn angles_are_in_half_turns() {
        assert_eq!(angle(0.0001), 0.0);
        assert!((angle(std::f64::consts::PI) - 180.0).abs() < 1e-9);
        assert!((angle(-std::f64::consts::TAU / 3.0) + 120.0).abs() < 1e-9);
    }
}
