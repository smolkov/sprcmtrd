//! Phasors overlay: the fundamental phasors of the shown analog channels at
//! the cursor as a diagram and a table, the symmetrical components of their
//! three-phase groups and the harmonics, over one cycle ending at the
//! cursor (the window of the RMS and harmonics views).

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style};
use ratatui::symbols::Marker;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::widgets::canvas::{Canvas, Circle, Line as CanvasLine};

use super::{centered, overlay_block, scrolled_text};
use crate::analysis::Complex;
use crate::analysis::harmonics::{self, Spectrum};
use crate::analysis::impedance::{Quantity, unit_factor};
use crate::analysis::sequence;
use crate::comtrade::AnalogChannel;
use crate::format::{si, table, time};
use crate::tui::app::App;
use crate::tui::recording::Recording;

/// Highest harmonic order with a column of its own (the harmonics view
/// shows 1 … 9 too); the THD covers all orders below half the sample rate.
const SHOWN_ORDERS: usize = 9;

/// Smallest inner overlay size that has room for the diagram above the text.
const DIAGRAM_MIN: (u16, u16) = (60, 16);

/// A shown analog channel and its spectrum at the cursor.
struct Row<'a> {
    /// Position among the analog channels (for its color).
    index: usize,
    ch: &'a AnalogChannel,
    spectrum: Option<Spectrum>,
}

/// Draws the overlay.
pub fn render(f: &mut Frame, area: Rect, app: &App, scroll: u16) {
    let Some(rec) = &app.recording else {
        overlay_block(f, centered(area, 85, 85), app, "Phasors");
        return;
    };
    let data = &rec.data;
    let end = data.index_at(rec.cursor).unwrap_or(0);
    let length = rec.rms_seconds(end);
    let span = rec.view.1 - rec.view.0;
    let title = format!("Phasors at {}", time(data.time()[end], span));
    let inner = overlay_block(f, centered(area, 85, 85), app, &title);
    if length <= 0.0 {
        return;
    }
    let frequency = 1.0 / length;
    let rows = spectra(rec, end, frequency, app);

    let sections = text(rec, &rows, frequency, app);
    if inner.width >= DIAGRAM_MIN.0 && inner.height >= DIAGRAM_MIN.1 {
        let [top, rest] = Layout::vertical([Constraint::Length(inner.height / 2), Constraint::Min(0)]).areas(inner);
        // About square: a cell is twice as high as wide, a braille dot square.
        let width = (top.height * 2).min(top.width / 2);
        let [diagram, beside] = Layout::horizontal([Constraint::Length(width + 1), Constraint::Min(0)]).areas(top);
        draw_diagram(f, Rect { width, ..diagram }, app, &rows);
        // The first sections that fit go beside the diagram; the others
        // scroll below it.
        let mut fit = 0;
        while fit < sections.len() && joined(&sections[..=fit]).len() <= usize::from(beside.height) {
            fit += 1;
        }
        f.render_widget(Paragraph::new(joined(&sections[..fit])).style(app.theme.base()), beside);
        scrolled_text(f, rest, app, joined(&sections[fit..]), scroll);
    } else {
        scrolled_text(f, inner, app, joined(&sections), scroll);
    }
}

/// The non-empty `sections` with a blank line between them.
fn joined(sections: &[Vec<Line<'static>>]) -> Vec<Line<'static>> {
    let mut out = Vec::new();
    for s in sections.iter().filter(|s| !s.is_empty()) {
        if !out.is_empty() {
            out.push(Line::raw(""));
        }
        out.extend(s.iter().cloned());
    }
    out
}

/// The spectra of the shown analog channels over one cycle of `frequency`
/// ending at sample `end`.
fn spectra<'a>(rec: &'a Recording, end: usize, frequency: f64, app: &App) -> Vec<Row<'a>> {
    let max_order = rec.max_order();
    rec.data
        .analog_channels()
        .enumerate()
        .filter(|(i, _)| rec.visible_analog.get(*i).copied().unwrap_or(false))
        .map(|(index, ch)| Row {
            index,
            ch,
            spectrum: harmonics::spectrum_fitted(ch, rec.data.time(), end, (frequency, 1.0), max_order, app.side).ok(),
        })
        .collect()
}

/// Angle of the first shown channel with a fundamental: the reference.
fn reference(rows: &[Row]) -> f64 {
    rows.iter()
        .filter_map(|r| r.spectrum.as_ref())
        .find(|s| s.fundamental.abs() > 0.0)
        .map_or(0.0, |s| s.fundamental.arg())
}

/// The color of a channel, as in the plots.
fn color(app: &App, row: &Row) -> Color {
    app.theme.channel(&row.ch.info.phase, row.index)
}

/// The phasor diagram: one line from the origin per channel, each quantity
/// (voltages, currents, others) scaled to its largest, so both are visible.
fn draw_diagram(f: &mut Frame, area: Rect, app: &App, rows: &[Row]) {
    let theme = &app.theme;
    let turn = Complex::from_polar(1.0, -reference(rows));
    let kind = |r: &Row| unit_factor(&r.ch.info.unit).map(|(q, _)| q);
    let largest = |q: Option<Quantity>| {
        rows.iter()
            .filter(|r| kind(r) == q)
            .filter_map(|r| r.spectrum.as_ref().map(|s| s.fundamental.abs()))
            .fold(0.0, f64::max)
    };
    let tips: Vec<(Complex, Color, String)> = rows
        .iter()
        .filter_map(|r| {
            let p = r.spectrum.as_ref()?.fundamental;
            let scale = largest(kind(r));
            (scale > 0.0 && p.abs() > 0.0).then(|| ((p * turn).scale(1.0 / scale), color(app, r), r.ch.info.id.clone()))
        })
        .collect();
    let axes = theme.muted;
    // A little room for the names at the tips.
    let (dots_w, dots_h) = (f64::from(area.width) * 2.0, f64::from(area.height) * 4.0);
    let per_dot = (2.6 / dots_w).max(2.6 / dots_h);
    let (x, y) = (per_dot * dots_w / 2.0, per_dot * dots_h / 2.0);
    let canvas = Canvas::default()
        .marker(Marker::Braille)
        .x_bounds([-x, x])
        .y_bounds([-y, y])
        .paint(|ctx| {
            ctx.draw(&CanvasLine::new(-1.0, 0.0, 1.0, 0.0, axes));
            ctx.draw(&CanvasLine::new(0.0, -1.0, 0.0, 1.0, axes));
            ctx.draw(&Circle {
                x: 0.0,
                y: 0.0,
                radius: 1.0,
                color: axes,
            });
            ctx.layer();
            for (tip, c, _) in &tips {
                ctx.draw(&CanvasLine::new(0.0, 0.0, tip.re, tip.im, *c));
            }
            // Names at the tips, so the phasors read without color.
            for (tip, c, id) in &tips {
                ctx.print(
                    tip.re * 1.1,
                    tip.im * 1.1,
                    Span::styled(id.clone(), Style::new().fg(*c)),
                );
            }
        });
    f.render_widget(canvas, area);
    if tips.is_empty() {
        f.render_widget(Paragraph::new(Span::styled("no phasor", theme.muted())), area);
    }
}

/// The text in sections: header and phasor table, symmetrical components
/// (empty without a group), harmonics.
fn text(rec: &Recording, rows: &[Row], frequency: f64, app: &App) -> [Vec<Line<'static>>; 3] {
    let reference = reference(rows);
    let reference_id = rows
        .iter()
        .find(|r| r.spectrum.as_ref().is_some_and(|s| s.fundamental.abs() > 0.0))
        .map_or("-".to_owned(), |r| r.ch.info.id.clone());
    let mut lines = vec![Line::styled(
        format!(
            "1 cycle at {frequency:.3} Hz · angles to {reference_id} · {}",
            app.side.name()
        ),
        app.theme.muted(),
    )];
    if rows.is_empty() {
        lines.push(Line::raw("No analog channel shown."));
        return [lines, Vec::new(), Vec::new()];
    }
    let section = |lines: &mut Vec<Line<'static>>, title: &str, body: String| {
        if !lines.is_empty() {
            lines.push(Line::raw(""));
        }
        lines.push(Line::styled(title.to_owned(), app.theme.accent()));
        lines.extend(body.lines().map(|l| Line::raw(l.to_owned())));
    };

    let missing = || "-".to_owned();
    let phasor_rows: Vec<Vec<String>> = rows
        .iter()
        .map(|r| {
            let s = r.spectrum.as_ref();
            vec![
                r.ch.info.id.clone(),
                r.ch.info.unit.clone(),
                s.map_or_else(missing, |s| si(s.fundamental_rms())),
                s.filter(|s| s.fundamental.abs() > 0.0)
                    .map_or_else(missing, |s| format!("{:.1}°", angle(s.fundamental.arg() - reference))),
            ]
        })
        .collect();
    section(
        &mut lines,
        "Fundamental",
        table(&["channel", "unit", "RMS", "angle"], &phasor_rows),
    );

    let infos: Vec<_> = rows.iter().map(|r| &r.ch.info).collect();
    let groups = sequence::groups(&infos);
    let mut sequences = Vec::new();
    if !groups.is_empty() {
        let seq_rows: Vec<Vec<String>> = groups
            .iter()
            .map(|g| {
                let ids = g.phases.map(|i| rows[i].ch.info.id.as_str()).join(" ");
                let phasors = g.phases.map(|i| rows[i].spectrum.as_ref().map(|s| s.fundamental));
                match phasors {
                    [Some(a), Some(b), Some(c)] => {
                        let s = sequence::symmetrical(a, b, c);
                        // Below 1e-6 of the largest: residue of integer
                        // samples, shown as 0 (as `trend`).
                        let largest = s.positive.abs().max(s.negative.abs()).max(s.zero.abs());
                        let rms = |p: Complex| {
                            if p.abs() < 1e-6 * largest {
                                "0".to_owned()
                            } else {
                                si(p.abs() * std::f64::consts::FRAC_1_SQRT_2)
                            }
                        };
                        vec![
                            ids,
                            g.unit.clone(),
                            rms(s.positive),
                            rms(s.negative),
                            rms(s.zero),
                            s.unbalance().map_or_else(missing, |u| format!("{u:.1} %")),
                        ]
                    }
                    _ => vec![ids, g.unit.clone(), missing(), missing(), missing(), missing()],
                }
            })
            .collect();
        section(
            &mut sequences,
            "Symmetrical components",
            table(&["group", "unit", "+", "-", "0", "-/+"], &seq_rows),
        );
    }

    let orders = rec.max_order().min(SHOWN_ORDERS);
    let mut header = vec!["channel".to_owned(), format!("THD 2–{}", rec.max_order())];
    header.extend((2..=orders).map(|h| h.to_string()));
    let percent = |p: Option<f64>| p.map_or_else(missing, |p| format!("{p:.1}"));
    let harmonic_rows: Vec<Vec<String>> = rows
        .iter()
        .map(|r| {
            let s = r.spectrum.as_ref();
            let mut row = vec![r.ch.info.id.clone(), percent(s.and_then(Spectrum::thd))];
            row.extend((2..=orders).map(|h| percent(s.and_then(|s| s.percent(h)))));
            row
        })
        .collect();
    let names: Vec<&str> = header.iter().map(String::as_str).collect();
    let mut harmonics = Vec::new();
    section(
        &mut harmonics,
        "Harmonics in % of the fundamental",
        table(&names, &harmonic_rows),
    );
    [lines, sequences, harmonics]
}

/// `radians` in degrees in (-180, 180], 0 for float residue.
fn angle(radians: f64) -> f64 {
    let mut a = (radians.to_degrees() + 180.0).rem_euclid(360.0) - 180.0;
    if a <= -180.0 {
        a += 360.0;
    }
    if a.abs() < 0.05 { 0.0 } else { a }
}
