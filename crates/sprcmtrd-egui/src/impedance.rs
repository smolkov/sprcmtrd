//! The impedance view: the fault loop impedances as trajectories in the R-X
//! plane, phase-to-ground loops (L-N) and phase-to-phase loops (L-L) in two
//! diagrams, with the values at the cursor.

use eframe::egui::{self, Color32, Rect, RichText, Sense, UiBuilder};
use egui_plot::{HLine, Line, MarkerShape, Plot, PlotBounds, PlotPoint, PlotPoints, Points, Text, VLine};
use sprcmtrd_core::analysis::Complex;
use sprcmtrd_core::analysis::impedance::Loop;
use sprcmtrd_core::format::si;
use sprcmtrd_core::view::plot::{Trajectories, index};

use crate::style::Style;

/// Width from which the two diagrams are side by side.
const SIDE_BY_SIDE: f32 = 720.0;
/// Height of a diagram's table.
const TABLE: f32 = 100.0;

/// Draws both diagrams into `area`.
pub fn show(ui: &mut egui::Ui, area: Rect, trajectories: &Trajectories, style: &Style) {
    let (first, second) = if area.width() >= SIDE_BY_SIDE {
        area.split_left_right_at_fraction(0.5)
    } else {
        area.split_top_bottom_at_fraction(0.5)
    };
    let ground = [Loop::AN, Loop::BN, Loop::CN];
    let phases = [Loop::AB, Loop::BC, Loop::CA];
    for (rect, title, group) in [(first, "L-N (k0 = 0)", ground), (second, "L-L", phases)] {
        let rect = rect.shrink(6.0);
        let mut ui = ui.new_child(UiBuilder::new().max_rect(rect).id_salt(title));
        ui.set_clip_rect(rect.intersect(ui.clip_rect()));
        diagram(&mut ui, title, group, trajectories, style);
    }
}

fn diagram(ui: &mut egui::Ui, title: &str, group: [Loop; 3], trajectories: &Trajectories, style: &Style) {
    ui.label(RichText::new(title).strong().color(style.accent));
    let loops = group.map(|l| {
        let color = style.channel(&l.name()[..1], index(l));
        (l, color, &trajectories.points[index(l)], trajectories.cursor[index(l)])
    });
    let points = loops
        .iter()
        .flat_map(|(_, _, points, cursor)| points.iter().chain([cursor]).flatten());
    let bounds = bounds(points);
    Plot::new(("R-X", title))
        .height((ui.available_height() - TABLE).max(60.0))
        .data_aspect(1.0)
        .x_axis_label("R [Ω]")
        .y_axis_label("X [Ω]")
        .show_x(false)
        .show_y(false)
        .allow_zoom(false)
        .allow_drag(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .allow_double_click_reset(false)
        .allow_axis_zoom_drag(false)
        .sense(Sense::hover())
        .show(ui, |ui| {
            ui.set_plot_bounds(bounds);
            ui.hline(HLine::new("", 0.0).color(style.muted).allow_hover(false));
            ui.vline(VLine::new("", 0.0).color(style.muted).allow_hover(false));
            for (l, color, points, cursor) in loops {
                for part in points.split(Option::is_none).filter(|p| !p.is_empty()) {
                    let line: PlotPoints = part.iter().flatten().map(|z| [z.re, z.im]).collect();
                    ui.line(Line::new("", line).color(color).width(1.5).allow_hover(false));
                }
                // Named, so the loops read without color.
                if let Some(end) = points.iter().rev().flatten().next() {
                    let name = RichText::new(short(l)).size(13.0).color(color);
                    ui.text(Text::new("", PlotPoint::new(end.re, end.im), name).anchor(egui::Align2::LEFT_BOTTOM));
                }
                if let Some(z) = cursor {
                    let at = Points::new("", [z.re, z.im]).color(color).radius(5.0);
                    ui.points(at.shape(MarkerShape::Diamond).allow_hover(false));
                }
            }
        });
    egui::Grid::new(("loops", title))
        .num_columns(5)
        .spacing([24.0, 2.0])
        .show(ui, |ui| {
            for head in ["loop", "R [Ω]", "X [Ω]", "|Z| [Ω]", "φ"] {
                ui.weak(head);
            }
            ui.end_row();
            for (l, color, _, cursor) in loops {
                row(ui, l, color, cursor);
            }
        });
}

/// A row of the table: the values of a loop at the cursor.
fn row(ui: &mut egui::Ui, l: Loop, color: Color32, cursor: Option<Complex>) {
    ui.colored_label(color, l.name());
    match cursor {
        Some(z) => {
            for v in [z.re, z.im, z.abs()] {
                ui.monospace(si(v));
            }
            ui.monospace(format!("{:.1}°", z.arg().to_degrees()));
        }
        None => (0..4).for_each(|_| {
            ui.monospace("-");
        }),
    }
    ui.end_row();
}

/// The range of `points` and the origin with 5 % margin.
fn bounds<'a>(points: impl Iterator<Item = &'a Complex>) -> PlotBounds {
    let (mut min, mut max) = ([0.0f64; 2], [0.0f64; 2]);
    for z in points {
        for (k, v) in [z.re, z.im].into_iter().enumerate() {
            min[k] = min[k].min(v);
            max[k] = max[k].max(v);
        }
    }
    for k in 0..2 {
        let margin = ((max[k] - min[k]) * 0.05).max(1e-9);
        min[k] -= margin;
        max[k] += margin;
    }
    PlotBounds::from_min_max(min, max)
}

/// The name of a loop in a diagram: `A` for A-N, `AB` for A-B.
fn short(l: Loop) -> &'static str {
    match l {
        Loop::AN => "A",
        Loop::BN => "B",
        Loop::CN => "C",
        Loop::AB => "AB",
        Loop::BC => "BC",
        Loop::CA => "CA",
    }
}
