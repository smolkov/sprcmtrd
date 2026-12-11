//! The subcommands (`sprcmtrd <command>`): dispatch and the channel and time
//! window selection they share. Formatting lives in [`crate::format`].

mod chart;
pub mod check;
pub mod compare;
pub mod completions;
pub mod convert;
pub mod cut;
pub mod dc_offset;
pub mod events;
pub mod export;
pub mod fault;
pub mod frequency;
pub mod harmonics;
pub mod impedance;
pub mod info;
pub mod list;
pub mod locate;
pub mod phasors;
pub mod power;
pub mod stats;
pub mod themes;
pub mod trend;
pub mod view;

use anyhow::anyhow;

use crate::analysis::impedance::{Pair, Quantity};
use crate::analysis::phasor::{Window, WindowError};
use crate::analysis::sequence::Group;
use crate::analysis::trend::Trend;
use crate::args::{Command, TrendStep};
use crate::comtrade::{AnalogChannel, Comtrade, Side};
use crate::context::Context;
use crate::format::{rate, time};
use crate::select::{self, Phases, VoltageCurrent};

/// Options that can't be combined, found after clap parsed them: exit 2,
/// like clap's own usage errors. Errors that depend on the recording (no
/// line frequency, an unknown channel) are not usage errors.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct UsageError(pub String);

/// A [`UsageError`] as an `anyhow::Error`.
pub fn usage(message: impl Into<String>) -> anyhow::Error {
    UsageError(message.into()).into()
}

impl Command {
    /// Runs the command.
    pub fn run(self, ctx: &Context) -> anyhow::Result<()> {
        match self {
            Self::Info(a) => a.run(ctx),
            Self::List(a) => a.run(ctx),
            Self::View(a) => a.run(ctx),
            Self::Check(a) => a.run(ctx),
            Self::Events(a) => a.run(ctx),
            Self::Fault(a) => a.run(ctx),
            Self::DcOffset(a) => a.run(ctx),
            Self::Phasors(a) => a.run(ctx),
            Self::Impedance(a) => a.run(ctx),
            Self::Locate(a) => a.run(ctx),
            Self::Compare(a) => a.run(ctx),
            Self::Power(a) => a.run(ctx),
            Self::Harmonics(a) => a.run(ctx),
            Self::Trend(a) => a.run(ctx),
            Self::Frequency(a) => a.run(ctx),
            Self::Stats(a) => a.run(ctx),
            Self::Export(a) => a.run(ctx),
            Self::Cut(a) => a.run(ctx),
            Self::Convert(a) => a.run(ctx),
            Self::Completions(a) => a.run(ctx),
            Self::Themes(a) => a.run(ctx),
        }
    }
}

/// The analysis window of `cycles` cycles of `frequency` ending at `at_ms`
/// (ms relative to the trigger), with errors that name the option to change.
pub fn window_at(c: &Comtrade, at_ms: f64, cycles: f64, frequency: f64) -> anyhow::Result<Window> {
    Window::ending_at(c, at_ms / 1e3, cycles, frequency).map_err(|e| window_error(e, cycles, frequency))
}

/// `e` with the option to change.
fn window_error(e: WindowError, cycles: f64, frequency: f64) -> anyhow::Error {
    match e {
        WindowError::TooShort(n) => {
            anyhow!("{cycles} cycles at {frequency} Hz are only {n} samples here; use more --cycles")
        }
        WindowError::BeforeStart { samples, earliest } => anyhow!(
            "the window of {samples} samples starts before the recording; use --at {:.1} or later",
            earliest * 1e3
        ),
        e => anyhow!(e),
    }
}

impl crate::args::TimeWindow {
    /// The window in seconds relative to the trigger, see [`time_window`].
    pub fn range(&self, c: &Comtrade) -> anyhow::Result<(f64, f64)> {
        time_window(c, self.from, self.to)
    }
}

impl crate::args::Selection {
    /// The selected analog and binary positions, see [`select::channels`].
    pub fn channels(&self, c: &Comtrade) -> anyhow::Result<(Vec<usize>, Vec<usize>)> {
        Ok(select::channels(c, &self.channels)?)
    }

    /// The window in seconds relative to the trigger.
    pub fn range(&self, c: &Comtrade) -> anyhow::Result<(f64, f64)> {
        self.window.range(c)
    }
}

/// Time window in seconds relative to the trigger from `--from` / `--to` in
/// ms; the whole recording when they are not given.
pub fn time_window(c: &Comtrade, from_ms: Option<f64>, to_ms: Option<f64>) -> anyhow::Result<(f64, f64)> {
    Ok(select::time_window(c, from_ms.map(seconds), to_ms.map(seconds))?)
}

fn seconds(ms: f64) -> f64 {
    ms / 1e3
}

/// The groups from `--voltage` / `--current` (both or neither), else found
/// by unit.
pub fn voltage_current<'a>(
    c: &'a Comtrade,
    voltage: &[String],
    current: &[String],
) -> anyhow::Result<VoltageCurrent<'a>> {
    match (voltage.is_empty(), current.is_empty()) {
        (true, true) => VoltageCurrent::find(c).map_err(|e| match e {
            select::Error::NoVoltageCurrent => anyhow!("{e}; give them with --voltage and --current"),
            e => e.into(),
        }),
        (false, false) => {
            let pair = Pair {
                voltage: group(c, voltage, "--voltage")?,
                current: group(c, current, "--current")?,
            };
            Ok(VoltageCurrent::new(c, pair)?)
        }
        _ => Err(usage("give both --voltage and --current, or neither")),
    }
}

/// The current group from `option`, else found by unit.
pub fn currents<'a>(c: &'a Comtrade, tokens: &[String], option: &str) -> anyhow::Result<Phases<'a>> {
    let g = if tokens.is_empty() {
        select::find_current(c).map_err(|e| anyhow!("{e}; give it with {option}"))?
    } else {
        group(c, tokens, option)?
    };
    Ok(select::phases(c, &g, Quantity::Current)?)
}

/// Three analog channels from `option`, in phase order A, B, C.
pub fn group(c: &Comtrade, tokens: &[String], option: &str) -> anyhow::Result<Group> {
    select::group(c, tokens).map_err(|e| match e {
        select::Error::NotThreePhases => anyhow!("{option} needs three analog channels (phases A, B, C)"),
        e => e.into(),
    })
}

/// Window line of the header: `t0 .. t1 (1 cycle, 40 samples, 50 Hz)`.
pub fn describe_window(window: &Window, t0: f64, t1: f64, cycles: f64, frequency: f64) -> String {
    let span = (t1 - t0).max(1e-3);
    format!(
        "{} .. {} ({} {}, {} samples, {})",
        time(t0, span),
        time(t1, span),
        cycles,
        if cycles == 1.0 { "cycle" } else { "cycles" },
        window.samples,
        rate(frequency)
    )
}

/// The sample grid of a trend over `--from` / `--to`, see
/// [`select::step_grid`], with errors that name the option to change.
pub fn step_grid(
    c: &Comtrade,
    from_ms: Option<f64>,
    to_ms: Option<f64>,
    step: TrendStep,
    cycles: f64,
    frequency: f64,
) -> anyhow::Result<(Window, std::ops::Range<usize>, usize)> {
    select::step_grid(c, from_ms.map(seconds), to_ms.map(seconds), step, cycles, frequency).map_err(|e| match e {
        select::Error::Window(e) => window_error(e, cycles, frequency),
        e => e.into(),
    })
}

/// Steps of `--trend` (`impedance`, `power`): windows of `cycles` cycles
/// every `step` within `--from` / `--to`, with the window length. An error if
/// no window fits.
#[allow(clippy::too_many_arguments)]
pub fn trend_steps(
    c: &Comtrade,
    channels: &[&AnalogChannel],
    from_ms: Option<f64>,
    to_ms: Option<f64>,
    step: TrendStep,
    cycles: f64,
    frequency: f64,
    side: Side,
) -> anyhow::Result<(Window, Trend)> {
    let (window, range, step) = step_grid(c, from_ms, to_ms, step, cycles, frequency)?;
    let result = crate::analysis::trend::trend(channels, c.time(), range, window.samples, step, frequency, side);
    Ok((window, result))
}
