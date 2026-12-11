//! Picking what to show or analyse in a recording: channels by number or id,
//! time windows, and the voltage and current groups.
//!
//! The errors say what is wrong with the recording or the selection; how to
//! put it right (an option, a dialog) is up to the interface.

use std::ops::{Deref, Range};

use crate::analysis::fault::Role;
use crate::analysis::impedance::{self, Loops, Pair, Quantity, unit_factor};
use crate::analysis::phasor::{self, Window, WindowError};
use crate::analysis::sequence::Group;
use crate::comtrade::{AnalogChannel, AnalogInfo, BinaryChannel, Comtrade, Side};
use crate::format::time;

/// Result alias used by this module.
pub type Result<T> = std::result::Result<T, Error>;

/// Why something can't be selected.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Error {
    /// No analog channel with this number.
    #[error("analog channel {index} does not exist (1..={count})")]
    NoAnalog {
        /// The 1-based number asked for.
        index: usize,
        /// Analog channels of the recording.
        count: usize,
    },
    /// No binary channel with this number.
    #[error("binary channel d{index} does not exist (d1..=d{count})")]
    NoBinary {
        /// The 1-based number asked for.
        index: usize,
        /// Binary channels of the recording.
        count: usize,
    },
    /// No channel with this id.
    #[error("unknown channel '{0}'")]
    UnknownChannel(String),
    /// A group is not made of three analog channels.
    #[error("three analog channels are needed (phases A, B, C)")]
    NotThreePhases,
    /// The channel is not one binary channel.
    #[error("a binary channel is needed (dN or id)")]
    NotBinary,
    /// The unit of a group is not of the quantity needed.
    #[error("unit '{unit}' is not a {}", quantity_text(*.quantity))]
    Unit {
        /// The unit of the channels.
        unit: String,
        /// What the channels should measure.
        quantity: Quantity,
    },
    /// The recording has no three-phase voltage and current groups.
    #[error("no voltage and current A/B/C channel groups found")]
    NoVoltageCurrent,
    /// The recording has no three-phase current group.
    #[error("no current A/B/C channel group found")]
    NoCurrent,
    /// The time window ends before it starts. All times in s.
    #[error(
        "empty time window {} .. {}; the recording runs from {} to {}",
        time(*.from, .last - .first), time(*.to, .last - .first),
        time(*.first, .last - .first), time(*.last, .last - .first)
    )]
    EmptyWindow {
        /// Start of the window.
        from: f64,
        /// End of the window.
        to: f64,
        /// First sample of the recording.
        first: f64,
        /// Last sample of the recording.
        last: f64,
    },
    /// No analysis window fits in the time range. Times in s.
    #[error(
        "no window of {samples} samples fits in the time range; the recording runs from {} to {}",
        time(*.first, .last - .first), time(*.last, .last - .first)
    )]
    NoWindow {
        /// Samples of one analysis window.
        samples: usize,
        /// First sample of the recording.
        first: f64,
        /// Last sample of the recording.
        last: f64,
    },
    /// The analysis window can't be placed.
    #[error(transparent)]
    Window(#[from] WindowError),
}

fn quantity_text(q: Quantity) -> &'static str {
    match q {
        Quantity::Voltage => "voltage (V, kV)",
        Quantity::Current => "current (A, kA)",
    }
}

/// The analog and binary positions (0-based) that `tokens` name: 1-based
/// analog numbers, `dN` binary numbers or channel ids. No tokens: all
/// channels.
pub fn channels(c: &Comtrade, tokens: &[String]) -> Result<(Vec<usize>, Vec<usize>)> {
    let n_analog = c.analog_channels().len();
    let n_binary = c.binary_channels().len();
    if tokens.is_empty() {
        return Ok(((0..n_analog).collect(), (0..n_binary).collect()));
    }
    let (mut analog, mut binary) = (Vec::new(), Vec::new());
    for token in tokens.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
        let digital_index = token.strip_prefix(['d', 'D']).and_then(|n| n.parse::<usize>().ok());
        if let Ok(index) = token.parse::<usize>() {
            if index == 0 || index > n_analog {
                return Err(Error::NoAnalog { index, count: n_analog });
            }
            analog.push(index - 1);
        } else if let Some(index) = digital_index {
            if index == 0 || index > n_binary {
                return Err(Error::NoBinary { index, count: n_binary });
            }
            binary.push(index - 1);
        } else if let Some(i) = c.analog_channels().position(|a| a.info.id.eq_ignore_ascii_case(token)) {
            analog.push(i);
        } else if let Some(i) = c.binary_channels().position(|b| b.info.id.eq_ignore_ascii_case(token)) {
            binary.push(i);
        } else {
            return Err(Error::UnknownChannel(token.to_owned()));
        }
    }
    Ok((analog, binary))
}

/// The binary channels a role of the fault summary is looked for in: the one
/// `token` names, else all whose id matches the role.
pub fn role_channels<'a>(c: &'a Comtrade, role: Role, token: Option<&String>) -> Result<Vec<&'a BinaryChannel>> {
    let Some(token) = token else {
        return Ok(c.binary_channels().filter(|b| role.matches(&b.info.id)).collect());
    };
    let (analog, binary) = channels(c, std::slice::from_ref(token))?;
    if !analog.is_empty() || binary.len() != 1 {
        return Err(Error::NotBinary);
    }
    Ok(vec![c.binary(binary[0]).expect("selected index is valid")])
}

/// The time window `from` .. `to` in s relative to the trigger; where one is
/// missing, the start or end of the recording.
pub fn time_window(c: &Comtrade, from: Option<f64>, to: Option<f64>) -> Result<(f64, f64)> {
    let (first, last) = c.time_span();
    let (from, to) = (from.unwrap_or(first), to.unwrap_or(last));
    if to <= from {
        return Err(Error::EmptyWindow { from, to, first, last });
    }
    Ok((from, to))
}

/// Distance between the steps of a trend.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TrendStep {
    /// In cycles of the fundamental frequency.
    Cycles(f64),
    /// In seconds.
    Seconds(f64),
}

impl TrendStep {
    /// The distance in seconds at `frequency`.
    pub fn seconds(self, frequency: f64) -> f64 {
        match self {
            Self::Cycles(n) => n / frequency,
            Self::Seconds(s) => s,
        }
    }
}

/// The sample grid of a trend over `from` .. `to` (s, see [`time_window`]):
/// the window of `cycles` cycles, the sample range and the step in samples.
/// An error if no window fits.
pub fn step_grid(
    c: &Comtrade,
    from: Option<f64>,
    to: Option<f64>,
    step: TrendStep,
    cycles: f64,
    frequency: f64,
) -> Result<(Window, Range<usize>, usize)> {
    let (first, last) = c.time_span();
    let window = Window::ending_at(c, last, cycles, frequency)?;
    let dt = cycles / frequency / window.samples as f64;
    let (t0, t1) = time_window(c, from, to)?;
    let range = c.index_range(t0, t1);
    let samples = window.samples;
    if range.end <= range.start.max(samples - 1) {
        return Err(Error::NoWindow { samples, first, last });
    }
    let step = ((step.seconds(frequency) / dt).round() as usize).max(1);
    Ok((window, range, step))
}

/// The three analog channels `tokens` name, as a group in phase order A, B, C.
pub fn group(c: &Comtrade, tokens: &[String]) -> Result<Group> {
    let (analog, binary) = channels(c, tokens)?;
    let &[pa, pb, pc] = analog.as_slice() else {
        return Err(Error::NotThreePhases);
    };
    if !binary.is_empty() {
        return Err(Error::NotThreePhases);
    }
    let info = &c.analog(pa).expect("selected index is valid").info;
    Ok(Group {
        circuit: info.circuit.clone(),
        unit: info.unit.clone(),
        phases: [pa, pb, pc],
    })
}

fn infos(c: &Comtrade) -> Vec<&AnalogInfo> {
    c.analog_channels().map(|ch| &ch.info).collect()
}

/// The first current group of the recording, found by unit.
pub fn find_current(c: &Comtrade) -> Result<Group> {
    impedance::find_current(&infos(c)).ok_or(Error::NoCurrent)
}

/// The first voltage group of the recording, found by unit, preferring one
/// of `circuit`.
pub fn find_voltage(c: &Comtrade, circuit: &str) -> Option<Group> {
    impedance::find_voltage(&infos(c), circuit)
}

/// Factor from the unit of `g` to V or A, an error if it doesn't measure
/// `quantity`.
pub fn factor(g: &Group, quantity: Quantity) -> Result<f64> {
    match unit_factor(&g.unit) {
        Some((q, f)) if q == quantity => Ok(f),
        _ => Err(Error::Unit {
            unit: g.unit.clone(),
            quantity,
        }),
    }
}

/// Three channels of a group with the factor from their unit to V or A.
#[derive(Debug, Clone)]
pub struct Phases<'a> {
    /// Phases A, B, C.
    pub channels: [&'a AnalogChannel; 3],
    /// Unit of the channels.
    pub unit: String,
    /// Factor from the unit to V or A.
    pub factor: f64,
}

impl<'a> Phases<'a> {
    /// The channels of `g`, which must be a group of `c` measuring `quantity`.
    pub fn new(c: &'a Comtrade, g: &Group, quantity: Quantity) -> Result<Self> {
        Ok(Self {
            factor: factor(g, quantity)?,
            channels: g.phases.map(|i| c.analog(i).expect("group position is valid")),
            unit: g.unit.clone(),
        })
    }

    /// Channel ids.
    pub fn ids(&self) -> [String; 3] {
        self.channels.map(|ch| ch.info.id.clone())
    }

    /// RMS of the fundamental in V or A over `window`.
    pub fn rms(&self, time: &[f64], window: &Window, side: Side) -> [Option<f64>; 3] {
        self.channels.map(|ch| {
            phasor::phasor(ch, time, window, side)
                .ok()
                .map(|p| phasor::rms(p) * self.factor)
        })
    }
}

/// A voltage and a current A/B/C group: the groups and their six channels
/// with the unit factors ([`Loops`]).
#[derive(Debug, Clone)]
pub struct VoltageCurrent<'a> {
    /// The groups, as positions of analog channels.
    pub pair: Pair,
    /// The channels and their factors to V and A.
    pub loops: Loops<'a>,
}

impl<'a> Deref for VoltageCurrent<'a> {
    type Target = Loops<'a>;

    fn deref(&self) -> &Loops<'a> {
        &self.loops
    }
}

impl<'a> VoltageCurrent<'a> {
    /// The groups of `c` found by unit.
    pub fn find(c: &'a Comtrade) -> Result<Self> {
        let pair = impedance::find_pair(&infos(c)).ok_or(Error::NoVoltageCurrent)?;
        Self::new(c, pair)
    }

    /// The groups of `pair`, which must be groups of `c`.
    pub fn new(c: &'a Comtrade, pair: Pair) -> Result<Self> {
        // The factors first, for the errors that name the unit.
        factor(&pair.voltage, Quantity::Voltage)?;
        factor(&pair.current, Quantity::Current)?;
        let loops = Loops::new(c, &pair).expect("group positions and units are valid");
        Ok(Self { pair, loops })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fault() -> Comtrade {
        Comtrade::open(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../sprcmtrd/tests/data/fault_2013.cfg"
        ))
        .unwrap()
    }

    fn tokens(s: &str) -> Vec<String> {
        s.split(',').map(str::to_owned).collect()
    }

    #[test]
    fn channels_by_number_and_id() {
        let c = fault();
        let first = c.analog(0).unwrap().info.id.to_lowercase();
        assert_eq!(
            channels(&c, &tokens(&format!("{first}, 2 ,d1,"))).unwrap(),
            (vec![0, 1], vec![0])
        );
        let (analog, binary) = channels(&c, &[]).unwrap();
        assert_eq!(analog.len(), c.analog_channels().len());
        assert_eq!(binary.len(), c.binary_channels().len());
    }

    #[test]
    fn missing_channels_are_errors() {
        let c = fault();
        let count = c.analog_channels().len();
        assert_eq!(channels(&c, &tokens("99")), Err(Error::NoAnalog { index: 99, count }));
        let count = c.binary_channels().len();
        assert_eq!(channels(&c, &tokens("d0")), Err(Error::NoBinary { index: 0, count }));
        assert_eq!(channels(&c, &tokens("XX")), Err(Error::UnknownChannel("XX".into())));
    }

    #[test]
    fn time_windows() {
        let c = fault();
        let (first, last) = c.time_span();
        assert_eq!(time_window(&c, None, None), Ok((first, last)));
        assert_eq!(time_window(&c, Some(0.01), None), Ok((0.01, last)));
        let e = time_window(&c, Some(0.01), Some(0.005)).unwrap_err();
        assert!(matches!(e, Error::EmptyWindow { .. }));
        assert!(
            e.to_string().starts_with("empty time window 0.010 s .. 0.005 s;"),
            "{e}"
        );
    }

    #[test]
    fn trend_grids() {
        let c = fault();
        let one = TrendStep::Cycles(1.0);
        let (window, range, step) = step_grid(&c, None, None, one, 1.0, 50.0).unwrap();
        assert_eq!(step, window.samples);
        assert_eq!(range, 0..c.len());
        assert_eq!(TrendStep::Seconds(0.02).seconds(50.0), one.seconds(50.0));

        let first = c.time_span().0;
        let e = step_grid(&c, None, Some(first + 0.001), one, 1.0, 50.0).unwrap_err();
        assert!(matches!(e, Error::NoWindow { .. }));
        let e = step_grid(&c, None, None, one, 1e-6, 50.0).unwrap_err();
        assert!(matches!(e, Error::Window(WindowError::TooShort(_))));
    }

    #[test]
    fn groups_of_three() {
        let c = fault();
        assert_eq!(group(&c, &tokens("1,2,3")).unwrap().phases, [0, 1, 2]);
        assert_eq!(group(&c, &tokens("1,2")), Err(Error::NotThreePhases));
        assert_eq!(group(&c, &tokens("1,2,3,d1")), Err(Error::NotThreePhases));
    }

    #[test]
    fn voltage_and_current_groups() {
        let c = fault();
        let vc = VoltageCurrent::find(&c).unwrap();
        let swapped = Pair {
            voltage: vc.pair.current.clone(),
            current: vc.pair.voltage.clone(),
        };
        let e = VoltageCurrent::new(&c, swapped).unwrap_err();
        assert!(matches!(
            &e,
            Error::Unit {
                quantity: Quantity::Voltage,
                ..
            }
        ));
        assert!(e.to_string().ends_with("is not a voltage (V, kV)"), "{e}");

        let current = Phases::new(&c, &find_current(&c).unwrap(), Quantity::Current).unwrap();
        assert_eq!(current.ids(), vc.ids().1);
    }

    #[test]
    fn recordings_without_groups() {
        let c = fault();
        let c = c.slice(0..c.len(), &[0, 1], &[]);
        assert_eq!(VoltageCurrent::find(&c).unwrap_err(), Error::NoVoltageCurrent);
        assert_eq!(find_current(&c), Err(Error::NoCurrent));
    }

    #[test]
    fn roles_need_a_binary_channel() {
        let c = fault();
        let one = role_channels(&c, Role::Trip, Some(&"d1".to_owned())).unwrap();
        assert_eq!(one.len(), 1);
        let e = role_channels(&c, Role::Trip, Some(&"1".to_owned())).unwrap_err();
        assert_eq!(e, Error::NotBinary);
    }
}
