//! The plot area: a row per analog channel or group, binary strips and the
//! time axis.
//!
//! [`Recording::view`] is the only time window: the mouse and the keys
//! change it, and every row gets its bounds from it. The lines are kept
//! until the window or what is shown changes, so moving the cursor doesn't
//! compute them again.

use std::collections::HashMap;
use std::rc::Rc;

use eframe::egui::{self, Align2, FontId, Pos2, Rangef, Rect, RichText, Sense, Stroke, UiBuilder, pos2, vec2};
use egui_plot::{Line, Plot, PlotBounds, PlotPoint, PlotPoints, Points};
use sprcmtrd_core::analysis::rms::Dc;
use sprcmtrd_core::comtrade::{Cell, Side};
use sprcmtrd_core::format::si;
use sprcmtrd_core::view::plot::{Trajectories, group_name, trace_label};
use sprcmtrd_core::view::viewer::AnalogRow;
use sprcmtrd_core::view::{PlotView, Recording, Viewer};

use crate::impedance;
use crate::style::Style;

/// Width of the labels left of the plots.
const GUTTER: f32 = 130.0;
/// Smallest height of an analog row; below that the rows scroll.
const MIN_ANALOG: f32 = 92.0;
/// Height of a line of text in the gutter.
const TEXT: f32 = 17.0;
/// Height of a binary strip.
const STRIP: f32 = 22.0;
/// Height of the time axis.
const AXIS: f32 = 24.0;
/// Most points of a line that needs a DFT per point.
const MAX_DFT_POINTS: usize = 500;

/// How the rows should scroll next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Scroll {
    /// To the selected channel.
    pub follow: bool,
    /// By this many pages.
    pub pages: i8,
}

/// The plot area and what it keeps between frames.
#[derive(Default)]
pub struct Plots {
    cache: Cache,
    /// How to scroll at the next draw.
    pub scroll: Scroll,
}

/// The lines of a row.
struct RowLines {
    /// Per channel its lines.
    lines: Vec<Vec<Vec<PlotPoint>>>,
    /// Range of the values.
    range: (f64, f64),
}

/// What the kept lines depend on, besides the recording.
#[derive(Debug, Clone, PartialEq)]
struct Stamp {
    view: (f64, f64),
    columns: usize,
    plot_view: PlotView,
    rms_dc: Dc,
    side: Side,
}

/// Lines of the last frames.
#[derive(Default)]
struct Cache {
    stamp: Option<Stamp>,
    rows: HashMap<(Vec<usize>, Option<usize>), Rc<RowLines>>,
    strips: HashMap<usize, Rc<Vec<Cell>>>,
    /// The trajectories and the cursor they have the points for.
    trajectories: Option<(Trajectories, f64)>,
    /// How often lines were computed, for tests.
    computed: usize,
}

impl Cache {
    /// Forgets everything when `stamp` differs from that of the last frame.
    fn check(&mut self, stamp: Stamp) {
        if self.stamp.as_ref() != Some(&stamp) {
            *self = Self {
                stamp: Some(stamp),
                computed: self.computed,
                ..Self::default()
            };
        }
    }

    fn columns(&self) -> usize {
        self.stamp.as_ref().map_or(0, |s| s.columns)
    }

    fn row(&mut self, viewer: &Viewer, rec: &Recording, row: &AnalogRow) -> Rc<RowLines> {
        let key = (row.members.clone(), row.order);
        if let Some(lines) = self.rows.get(&key) {
            return Rc::clone(lines);
        }
        self.computed += 1;
        let columns = match viewer.plot_view {
            PlotView::Harmonics => self.columns().min(MAX_DFT_POINTS),
            _ => self.columns(),
        };
        let options = viewer.trace_options(row.order, columns);
        let segments: Vec<_> = row
            .members
            .iter()
            .map(|&i| rec.trace_lines(i, &options).unwrap_or_default())
            .collect();
        let range = rec.lines_range(&segments, viewer.plot_view);
        let points = |line: Vec<(f64, f64)>| line.into_iter().map(|(t, v)| PlotPoint::new(t, v)).collect();
        let lines = segments
            .into_iter()
            .map(|s| s.into_iter().map(points).collect())
            .collect();
        let lines = Rc::new(RowLines { lines, range });
        self.rows.insert(key, Rc::clone(&lines));
        lines
    }

    fn strip(&mut self, rec: &Recording, i: usize) -> Rc<Vec<Cell>> {
        let columns = self.columns();
        let strip = self.strips.entry(i).or_insert_with(|| {
            let ch = rec.data.binary(i).expect("shown channel exists");
            Rc::new(ch.strip(rec.data.time(), rec.view, columns))
        });
        Rc::clone(strip)
    }

    /// The trajectories, with the points at the cursor; `None` without loops.
    fn trajectories(&mut self, viewer: &Viewer, rec: &Recording) -> Option<&Trajectories> {
        match &mut self.trajectories {
            Some((t, cursor)) => {
                if *cursor != rec.cursor {
                    rec.move_trajectories(t, viewer.side);
                    *cursor = rec.cursor;
                }
            }
            None => {
                self.computed += 1;
                let columns = self.columns().min(MAX_DFT_POINTS);
                self.trajectories = Some((rec.trajectories(columns, viewer.side)?, rec.cursor));
            }
        }
        self.trajectories.as_ref().map(|(t, _)| t)
    }
}

/// Position of time `t` in the window `view` drawn over `x`.
fn x_of(view: (f64, f64), x: Rangef, t: f64) -> f32 {
    let span = (view.1 - view.0).max(f64::MIN_POSITIVE);
    x.min + ((t - view.0) / span) as f32 * x.span()
}

/// Time at position `at`, within the window.
fn time_at(view: (f64, f64), x: Rangef, at: f32) -> f64 {
    let part = f64::from(((at - x.min) / x.span().max(1.0)).clamp(0.0, 1.0));
    view.0 + part * (view.1 - view.0)
}

/// A row of the plot area.
enum Row<'a> {
    /// The k-th analog row.
    Analog(usize, &'a AnalogRow),
    /// Binary channel i.
    Binary(usize),
}

impl Plots {
    /// Forgets the lines, for another recording.
    pub fn clear(&mut self) {
        *self = Self {
            scroll: Scroll { follow: true, pages: 0 },
            ..Self::default()
        };
    }

    /// Draws the plot area and lets the mouse change the time window and the
    /// cursor.
    pub fn show(&mut self, ui: &mut egui::Ui, viewer: &mut Viewer, style: &Style) {
        let scroll = std::mem::take(&mut self.scroll);
        let Some(rec) = &viewer.recording else {
            return;
        };
        let area = ui.available_rect_before_wrap();
        let x = Rangef::new(area.left() + GUTTER, area.right().max(area.left() + GUTTER + 1.0));
        self.cache.check(Stamp {
            view: rec.view,
            columns: (x.span() * ui.ctx().pixels_per_point()).round().max(2.0) as usize,
            plot_view: viewer.plot_view,
            rms_dc: viewer.rms_dc,
            side: viewer.side,
        });

        let mut moves = Vec::new();
        let (rows, axis) = area.split_top_bottom_at_y(area.bottom() - AXIS);
        if viewer.plot_view == PlotView::Impedance {
            match self.cache.trajectories(viewer, rec) {
                Some(t) => impedance::show(ui, rows, t, style),
                None => message(ui, rows, style, "No voltage and current A/B/C groups found."),
            }
        } else {
            moves = self.rows(ui, rows, x, (viewer, rec), style, scroll);
        }
        time_axis(ui, axis, x, viewer, rec, style);
        let response = ui.interact(axis, ui.scope_id().with("time axis"), Sense::click_and_drag());
        moves.extend(mouse(ui, &response, x, rec));
        if let Some(rec) = viewer.recording.as_mut().filter(|_| !moves.is_empty()) {
            moves.into_iter().for_each(|m| m.apply(rec));
            // This frame shows what was before.
            ui.ctx().request_repaint();
        }
    }

    /// Draws the rows; returns what the mouse does over them.
    fn rows(
        &mut self,
        ui: &mut egui::Ui,
        area: Rect,
        x: Rangef,
        (viewer, rec): (&Viewer, &Recording),
        style: &Style,
        scroll: Scroll,
    ) -> Vec<Move> {
        let analog = viewer.analog_rows();
        let binary = (0..rec.visible_binary.len()).filter(|&i| rec.visible_binary[i]);
        let rows: Vec<Row> = analog
            .iter()
            .enumerate()
            .map(|(k, row)| Row::Analog(k, row))
            .chain(binary.map(Row::Binary))
            .collect();
        if rows.is_empty() {
            let hidden = viewer.plot_view == PlotView::Harmonics && rec.visible_analog.contains(&true);
            let text = if hidden {
                "No harmonic orders shown. Choose them in the toolbar."
            } else {
                "No channels shown. Choose them in the list."
            };
            message(ui, area, style, text);
            return Vec::new();
        }
        let heights = heights(&rows, area.height());
        let total: f32 = heights.iter().sum();
        let mut inner = ui.new_child(UiBuilder::new().max_rect(area).id_salt("rows"));
        inner.set_clip_rect(area.intersect(ui.clip_rect()));
        inner.spacing_mut().item_spacing = vec2(0.0, 0.0);
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show_viewport(&mut inner, |ui, viewport| {
                ui.set_height(total);
                let top = ui.max_rect().top();
                let mut y = top;
                for (row, &height) in rows.iter().zip(&heights) {
                    let rect = Rect::from_x_y_ranges(area.x_range(), y..=y + height);
                    y += height;
                    let selected = is_selected(row, viewer.selected, rec);
                    if scroll.follow && selected {
                        ui.scroll_to_rect(rect, None);
                    }
                    // Only what is in view is computed.
                    if rect.bottom() - top < viewport.top() || rect.top() - top > viewport.bottom() {
                        continue;
                    }
                    match row {
                        Row::Analog(k, row) => {
                            let lines = self.cache.row(viewer, rec, row);
                            analog_row(ui, rect, x, (*k, row, &lines), (viewer, rec), style, selected);
                        }
                        Row::Binary(i) => {
                            let cells = self.cache.strip(rec, *i);
                            binary_row(ui, rect, x, (*i, &cells), rec, style, selected);
                        }
                    }
                }
                if scroll.pages != 0 {
                    ui.scroll_with_delta(vec2(0.0, -f32::from(scroll.pages) * viewport.height()));
                }
                let seen = Rect::from_x_y_ranges(x, area.y_range());
                let response = ui.interact(seen, ui.scope_id().with("plots"), Sense::click_and_drag());
                mouse(ui, &response, x, rec)
            })
            .inner
    }

    /// How often lines were computed.
    #[cfg(test)]
    pub fn computed(&self) -> usize {
        self.cache.computed
    }
}

/// The time axis: ticks, the trigger and the cursor with its time.
fn time_axis(ui: &egui::Ui, area: Rect, x: Rangef, viewer: &Viewer, rec: &Recording, style: &Style) {
    let painter = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
    let font = FontId::proportional(12.0);
    painter.rect_filled(area, 0.0, style.background);
    painter.hline(x, area.top(), Stroke::new(1.0, style.border));
    let (t0, t1) = rec.view;
    let y = area.center().y;

    let cursor_x = x_of(rec.view, x, rec.cursor);
    let label = viewer.cursor_label(rec);
    let (pos, anchor, label) = if rec.cursor < t0 {
        (x.min, Align2::LEFT_CENTER, format!("< {label}"))
    } else if rec.cursor > t1 {
        (x.max, Align2::RIGHT_CENTER, format!("{label} >"))
    } else if cursor_x < x.center() {
        (cursor_x + 4.0, Align2::LEFT_CENTER, label)
    } else {
        (cursor_x - 4.0, Align2::RIGHT_CENTER, label)
    };
    let galley = painter.layout_no_wrap(label, font.clone(), style.background);
    let cursor = anchor.anchor_size(pos2(pos, y), galley.size());

    for t in ticks(rec.view, x, viewer.absolute_time) {
        let at = x_of(rec.view, x, t);
        painter.vline(at, area.top()..=area.top() + 4.0, Stroke::new(1.0, style.border));
        let text = painter.layout_no_wrap(viewer.time_label(rec, t, t1 - t0), font.clone(), style.muted);
        let rect = Align2::CENTER_CENTER.anchor_size(pos2(at, y), text.size());
        let inside = rect.left() >= area.left() && rect.right() <= area.right();
        if inside && !rect.expand(6.0).intersects(cursor) {
            painter.galley(rect.min, text, style.muted);
        }
    }
    if (t0..=t1).contains(&0.0) {
        let at = x_of(rec.view, x, 0.0);
        painter.vline(at, area.top()..=area.top() + 8.0, Stroke::new(2.0, style.trigger));
    }
    painter.rect_filled(cursor.expand2(vec2(4.0, 1.0)), 3.0, style.cursor);
    painter.galley(cursor.min, galley, style.background);
}

/// Whether `row` has the selected channel.
fn is_selected(row: &Row, selected: usize, rec: &Recording) -> bool {
    match row {
        Row::Analog(_, row) => row.members.contains(&selected),
        Row::Binary(i) => selected == rec.visible_analog.len() + i,
    }
}

/// Heights of the rows: the analog ones share what the strips leave of
/// `height`, or get their smallest height when that isn't enough.
fn heights(rows: &[Row], height: f32) -> Vec<f32> {
    let smallest = |row: &Row| match row {
        Row::Analog(_, row) if row.members.len() > 1 => MIN_ANALOG.max(TEXT * (3 + row.members.len()) as f32),
        Row::Analog(..) => MIN_ANALOG,
        Row::Binary(_) => STRIP,
    };
    let n_analog = rows.iter().filter(|r| matches!(r, Row::Analog(..))).count();
    let needed: f32 = rows.iter().map(smallest).sum();
    let spare = (height - needed).max(0.0) / n_analog.max(1) as f32;
    rows.iter()
        .map(|row| match row {
            Row::Analog(..) => smallest(row) + spare,
            Row::Binary(_) => STRIP,
        })
        .collect()
}

/// Round times in the window `view`, far enough apart for their labels.
fn ticks(view: (f64, f64), x: Rangef, absolute: bool) -> Vec<f64> {
    let span = view.1 - view.0;
    let room = if absolute { 150.0 } else { 90.0 };
    let most = f64::from((x.span() / room).max(1.0));
    let rough = span / most;
    if rough.is_nan() || rough <= 0.0 {
        return Vec::new();
    }
    let unit = 10f64.powf(rough.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0]
        .map(|k| k * unit)
        .into_iter()
        .find(|&s| s >= rough * 0.999)
        .unwrap_or(10.0 * unit);
    let (first, last) = ((view.0 / step).ceil() as i64, (view.1 / step).floor() as i64);
    (first..=last).map(|k| k as f64 * step).collect()
}

/// A change of the time window or the cursor with the mouse.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Move {
    /// The cursor to a time.
    Cursor(f64),
    /// The window by a part of its length.
    Pan(f64),
    /// The length of the window by a factor, around a time.
    Zoom(f64, f64),
    /// The whole recording.
    Whole,
}

impl Move {
    fn apply(self, rec: &mut Recording) {
        match self {
            Self::Cursor(t) => rec.set_cursor(t),
            Self::Pan(part) => rec.pan(part),
            Self::Zoom(factor, t) => rec.zoom_at(factor, t),
            Self::Whole => rec.view = rec.data.time_span(),
        }
    }
}

/// What the mouse does over the plots or the time axis.
fn mouse(ui: &egui::Ui, response: &egui::Response, x: Rangef, rec: &Recording) -> Vec<Move> {
    let (zoom, scroll, shift) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta().x, i.modifiers.shift));
    let part = |dx: f32| -f64::from(dx / x.span());
    let mut moves = Vec::new();
    if response.double_clicked() {
        moves.push(Move::Whole);
    } else if shift {
        if response.dragged() {
            moves.push(Move::Pan(part(response.drag_delta().x)));
        }
    } else if (response.is_pointer_button_down_on() || response.clicked())
        && let Some(pos) = response.interact_pointer_pos()
    {
        moves.push(Move::Cursor(time_at(rec.view, x, pos.x)));
    }
    if response.contains_pointer()
        && let Some(pos) = response.hover_pos()
    {
        if zoom != 1.0 {
            moves.push(Move::Zoom(1.0 / f64::from(zoom), time_at(rec.view, x, pos.x)));
        }
        if scroll != 0.0 {
            moves.push(Move::Pan(part(scroll)));
        }
    }
    moves.retain(|m| !matches!(m, Move::Pan(p) if *p == 0.0));
    moves
}

/// `text` in the middle of `area`.
fn message(ui: &mut egui::Ui, area: Rect, style: &Style, text: &str) {
    let mut ui = ui.new_child(UiBuilder::new().max_rect(area).id_salt("message"));
    ui.centered_and_justified(|ui| ui.label(RichText::new(text).color(style.muted)));
}

/// The trigger and the cursor over a row.
fn markers(painter: &egui::Painter, rect: Rect, x: Rangef, rec: &Recording, style: &Style) {
    let (t0, t1) = rec.view;
    for (t, color) in [(0.0, style.trigger), (rec.cursor, style.cursor)] {
        if (t0..=t1).contains(&t) {
            painter.vline(x_of(rec.view, x, t), rect.y_range(), Stroke::new(1.0, color));
        }
    }
}

/// The labels left of a plot.
fn gutter(ui: &mut egui::Ui, rect: Rect, salt: (&str, usize)) -> egui::Ui {
    let rect = rect.with_max_x(rect.left() + GUTTER).shrink2(vec2(6.0, 2.0));
    let mut ui = ui.new_child(UiBuilder::new().max_rect(rect).id_salt(salt));
    ui.set_clip_rect(rect.intersect(ui.clip_rect()));
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
    ui
}

fn analog_row(
    ui: &mut egui::Ui,
    rect: Rect,
    x: Rangef,
    (k, row, lines): (usize, &AnalogRow, &RowLines),
    (viewer, rec): (&Viewer, &Recording),
    style: &Style,
    selected: bool,
) {
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    painter.rect_filled(rect, 0.0, style.plot_shades[k % 2]);
    let channel = |i: usize| &rec.data.analog(i).expect("shown channel exists").info;
    let infos: Vec<_> = row.members.iter().map(|&i| channel(i)).collect();
    let colors: Vec<_> = row
        .members
        .iter()
        .zip(&infos)
        .map(|(&i, info)| style.channel(&info.phase, i))
        .collect();
    let (lo, hi) = lines.range;

    // Left: the name, the values at the cursor, the range.
    let (ids, unit) = (group_name(&infos), &infos[0].unit);
    let name = match row.order {
        Some(1) => format!("{ids} h1 [{unit}]"),
        Some(h) => format!("{ids} h{h} [%]"),
        None => format!("{ids} [{unit}]"),
    };
    let options = viewer.trace_options(row.order, 0);
    let value = |i: usize| rec.trace_value(i, &options).map_or_else(|| "-".to_owned(), si);
    let mut labels = gutter(ui, rect, ("analog", k));
    let mut name = RichText::new(name).strong().color(colors[0]);
    if selected {
        name = name.background_color(style.selection);
    }
    labels.label(name);
    if row.members.len() == 1 {
        labels.label(value(row.members[0]));
    } else {
        for ((&i, info), &color) in row.members.iter().zip(&infos).zip(&colors) {
            labels.horizontal(|ui| {
                ui.colored_label(color, trace_label(info));
                ui.add_space(6.0);
                ui.label(value(i));
            });
        }
    }
    let range = format!("{} … {}", si(lo), si(hi));
    let at = rect.left_bottom() + vec2(6.0, -3.0);
    painter.with_clip_rect(rect.with_max_x(x.min)).text(
        at,
        Align2::LEFT_BOTTOM,
        range,
        FontId::proportional(11.0),
        style.muted,
    );

    let plot = Rect::from_x_y_ranges(x, rect.y_range());
    let painter = painter.with_clip_rect(plot.intersect(painter.clip_rect()));
    for t in ticks(rec.view, x, viewer.absolute_time) {
        painter.vline(x_of(rec.view, x, t), plot.y_range(), Stroke::new(1.0, style.grid()));
    }
    if lo < 0.0 && hi > 0.0 {
        let y = plot.top() + ((hi / (hi - lo)) as f32) * plot.height();
        painter.hline(x, y, Stroke::new(1.0, style.muted));
    }
    let mut inner = ui.new_child(UiBuilder::new().max_rect(plot).id_salt(("plot ui", k)));
    let view = rec.view;
    Plot::new(("row", k))
        .width(plot.width())
        .height(plot.height())
        .show_axes(false)
        .show_grid(false)
        .show_background(false)
        .show_x(false)
        .show_y(false)
        .allow_zoom(false)
        .allow_drag(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .allow_double_click_reset(false)
        .sense(Sense::hover())
        .cursor_color(egui::Color32::TRANSPARENT)
        .show(&mut inner, |ui| {
            ui.set_plot_bounds(PlotBounds::from_min_max([view.0, lo], [view.1, hi]));
            for (segments, &color) in lines.lines.iter().zip(&colors) {
                for points in segments {
                    let points_of = PlotPoints::Borrowed(points.as_slice());
                    if points.len() == 1 {
                        ui.points(Points::new("", points_of).color(color).radius(1.5).allow_hover(false));
                    } else {
                        ui.line(Line::new("", points_of).color(color).width(1.3).allow_hover(false));
                    }
                }
            }
        });
    markers(&painter, plot, x, rec, style);

    // The names at the right end, so the traces read without color.
    if row.members.len() > 1 {
        let mut taken: Vec<Rect> = Vec::new();
        for ((segments, info), &color) in lines.lines.iter().zip(&infos).zip(&colors) {
            let Some(end) = segments.iter().flatten().rfind(|p| p.x <= view.1) else {
                continue;
            };
            let y = plot.top() + ((hi - end.y) / (hi - lo)) as f32 * plot.height();
            let galley = painter.layout_no_wrap(trace_label(info), FontId::proportional(12.0), color);
            let y = y.clamp(plot.top() + 8.0, (plot.bottom() - 8.0).max(plot.top() + 8.0));
            let mut at = Align2::RIGHT_CENTER.anchor_size(pos2(plot.right() - 4.0, y), galley.size());
            while let Some(other) = taken.iter().find(|t| t.intersects(at)) {
                at = at.translate(vec2(other.left() - at.right() - 4.0, 0.0));
            }
            painter.rect_filled(at.expand(1.0), 2.0, style.plot_shades[k % 2]);
            painter.galley(at.min, galley, color);
            taken.push(at);
        }
    }
}

fn binary_row(
    ui: &mut egui::Ui,
    rect: Rect,
    x: Rangef,
    (i, cells): (usize, &[Cell]),
    rec: &Recording,
    style: &Style,
    selected: bool,
) {
    let ch = rec.data.binary(i).expect("shown channel exists");
    let normal = ch.info.normal_state;
    let state = rec.data.index_at(rec.cursor).map(|k| ch.get(k));
    let mut labels = gutter(ui, rect, ("binary", i));
    labels.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let color = if state.is_some_and(|s| s != normal) {
            style.warning
        } else {
            style.text
        };
        ui.colored_label(color, state.map_or("-", |s| if s { "1" } else { "0" }));
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            let mut name = RichText::new(&ch.info.id).color(style.binary(i));
            if selected {
                name = name.background_color(style.selection);
            }
            ui.label(name);
        });
    });

    let strip = Rect::from_x_y_ranges(x, rect.y_range());
    let painter = ui.painter().with_clip_rect(strip.intersect(ui.clip_rect()));
    let (top, bottom) = (strip.top() + 4.0, strip.bottom() - 4.0);
    let width = strip.width() / cells.len().max(1) as f32;
    let mut start = 0;
    // One rectangle per run of equal cells.
    for run in cells.chunk_by(|a, b| a == b) {
        let end = start + run.len();
        let xs = Rangef::new(strip.left() + start as f32 * width, strip.left() + end as f32 * width);
        start = end;
        let (height, abnormal) = match run[0] {
            Cell::Empty => continue,
            Cell::Low => (2.0, normal),
            Cell::High => (bottom - top, !normal),
            Cell::Mixed => (bottom - top, true),
        };
        let color = if abnormal { style.warning } else { style.muted };
        let bar = Rect::from_min_max(Pos2::new(xs.min, bottom - height), Pos2::new(xs.max, bottom));
        painter.rect_filled(bar, 0.0, color);
    }
    markers(&painter, strip, x, rec, style);
}

#[cfg(test)]
mod tests {
    use super::*;

    const X: Rangef = Rangef {
        min: 100.0,
        max: 1100.0,
    };

    #[test]
    fn times_and_positions_match() {
        let view = (-0.5, 1.5);
        assert_eq!(x_of(view, X, -0.5), 100.0);
        assert_eq!(x_of(view, X, 0.5), 600.0);
        assert_eq!(time_at(view, X, 600.0), 0.5);
        // Outside the plot: its ends.
        assert_eq!(time_at(view, X, 0.0), -0.5);
        assert_eq!(time_at(view, X, 9e9), 1.5);
    }

    #[test]
    fn ticks_are_round_and_in_the_window() {
        assert_eq!(
            ticks((-0.05, 0.15), X, false),
            [-0.04, -0.02, 0.0, 0.02, 0.04, 0.06, 0.08, 0.1, 0.12, 0.14]
        );
        let few = ticks((-0.05, 0.15), X, true);
        assert!(few.len() < 8 && few.iter().all(|t| (-0.05..=0.15).contains(t)));
        assert!(ticks((1.0, 1.0), X, false).is_empty());
    }

    #[test]
    fn rows_fill_the_height_or_scroll() {
        let row = |n: usize| AnalogRow {
            members: (0..n).collect(),
            order: None,
        };
        let (one, four) = (row(1), row(4));
        let rows = [Row::Analog(0, &one), Row::Analog(1, &four), Row::Binary(0)];
        let fits = heights(&rows, 600.0);
        assert!((fits.iter().sum::<f32>() - 600.0).abs() < 0.01 && fits[1] > fits[0]);
        assert_eq!(heights(&rows, 50.0), [MIN_ANALOG, 7.0 * TEXT, STRIP]);
    }
}
