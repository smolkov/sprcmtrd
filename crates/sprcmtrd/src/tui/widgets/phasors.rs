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
use crate::format::time;
use crate::tui::app::App;
use crate::view::phasors::Phasors;

/// Smallest inner overlay size that has room for the diagram above the text.
const DIAGRAM_MIN: (u16, u16) = (60, 16);

/// Draws the overlay.
pub fn render(f: &mut Frame, area: Rect, app: &App, scroll: u16) {
    let Some(rec) = &app.recording else {
        overlay_block(f, centered(area, 85, 85), app, "Phasors");
        return;
    };
    let span = rec.view.1 - rec.view.0;
    let Some(phasors) = rec.phasors(app.side) else {
        let title = format!("Phasors at {}", time(rec.cursor, span));
        overlay_block(f, centered(area, 85, 85), app, &title);
        return;
    };
    let title = format!("Phasors at {}", time(phasors.time, span));
    let inner = overlay_block(f, centered(area, 85, 85), app, &title);

    let sections = text(&phasors, app);
    if inner.width >= DIAGRAM_MIN.0 && inner.height >= DIAGRAM_MIN.1 {
        let [top, rest] = Layout::vertical([Constraint::Length(inner.height / 2), Constraint::Min(0)]).areas(inner);
        // About square: a cell is twice as high as wide, a braille dot square.
        let width = (top.height * 2).min(top.width / 2);
        let [diagram, beside] = Layout::horizontal([Constraint::Length(width + 1), Constraint::Min(0)]).areas(top);
        draw_diagram(f, Rect { width, ..diagram }, app, &phasors);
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

/// The phasor diagram: one line from the origin per channel, each quantity
/// (voltages, currents, others) scaled to its largest, so both are visible.
fn draw_diagram(f: &mut Frame, area: Rect, app: &App, phasors: &Phasors) {
    let theme = &app.theme;
    let tips: Vec<(Complex, Color, String)> = phasors
        .tips()
        .into_iter()
        .map(|t| (t.at, theme.channel(&t.phase, t.index), t.id))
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
fn text(phasors: &Phasors, app: &App) -> [Vec<Line<'static>>; 3] {
    let section = |title: &str, body: String| {
        let mut lines = vec![Line::styled(title.to_owned(), app.theme.accent())];
        lines.extend(body.lines().map(|l| Line::raw(l.to_owned())));
        lines
    };
    let mut first = vec![Line::styled(phasors.heading(), app.theme.muted())];
    if phasors.is_empty() {
        first.push(Line::raw("No analog channel shown."));
        return [first, Vec::new(), Vec::new()];
    }
    first.push(Line::raw(""));
    first.extend(section("Fundamental", phasors.fundamentals()));
    [
        first,
        phasors
            .sequences()
            .map_or_else(Vec::new, |t| section("Symmetrical components", t)),
        section("Harmonics in % of the fundamental", phasors.harmonics()),
    ]
}
