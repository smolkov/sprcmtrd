//! The windows beside the plots: info, phasors, themes and help. They can
//! stay open; the phasors follow the cursor.

use eframe::egui::{self, RichText, Sense, vec2};
use egui_plot::{Line, Plot, PlotBounds, PlotPoint, PlotPoints, Text};
use sprcmtrd_core::format::{sections, time};
use sprcmtrd_core::view::Viewer;

use crate::keys;
use crate::style::{Style, Themes};

/// A window beside the plots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Kind {
    Info,
    Phasors,
    Themes,
    Help,
}

/// Which windows are open, the one opened last at the end.
#[derive(Debug, Default)]
pub struct Windows {
    open: Vec<Kind>,
}

impl Windows {
    /// Whether `kind` is open.
    pub fn is_open(&self, kind: Kind) -> bool {
        self.open.contains(&kind)
    }

    /// Opens `kind`, or closes it when it is open.
    pub fn toggle(&mut self, kind: Kind) {
        if self.is_open(kind) {
            self.close(kind);
        } else {
            self.open.push(kind);
        }
    }

    /// Opens `kind`.
    pub fn open(&mut self, kind: Kind) {
        if !self.is_open(kind) {
            self.open.push(kind);
        }
    }

    /// Closes `kind`.
    pub fn close(&mut self, kind: Kind) {
        self.open.retain(|&k| k != kind);
    }

    /// Closes the one opened last; `false` when none is open.
    pub fn close_last(&mut self) -> bool {
        self.open.pop().is_some()
    }

    /// Draws the open ones. Returns the error of a theme that doesn't load.
    pub fn show(&mut self, ctx: &egui::Context, viewer: &Viewer, themes: &mut Themes) -> Option<String> {
        let mut error = None;
        let style = themes.style().clone();
        let size = ctx.content_rect().size();
        for kind in self.open.clone() {
            let (title, width, height): (_, f32, f32) = match kind {
                Kind::Info => ("Recording info", 640.0, 480.0),
                Kind::Phasors => ("Phasors", 560.0, 620.0),
                Kind::Themes => ("Themes", 220.0, 300.0),
                Kind::Help => ("Help", 560.0, 520.0),
            };
            let mut shown = true;
            egui::Window::new(title)
                .open(&mut shown)
                .default_size(vec2(width.min(size.x * 0.8), height.min(size.y * 0.75)))
                .show(ctx, |ui| match kind {
                    Kind::Info => info(ui, viewer, &style),
                    Kind::Phasors => phasors(ui, viewer, &style),
                    Kind::Themes => error = theme_list(ui, themes),
                    Kind::Help => help(ui, &style),
                });
            if !shown {
                self.close(kind);
            }
        }
        error
    }
}

/// Text in columns, as it is.
fn text(ui: &mut egui::Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text.trim_end()).monospace()).wrap_mode(egui::TextWrapMode::Extend));
}

fn info(ui: &mut egui::Ui, viewer: &Viewer, style: &Style) {
    egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
        let Some(rec) = &viewer.recording else {
            ui.weak("No recording loaded.");
            return;
        };
        for (title, body) in sections(&rec.data) {
            if let Some(title) = title {
                ui.add_space(8.0);
                ui.label(RichText::new(title).strong().color(style.accent));
            }
            text(ui, &body);
        }
    });
}

fn phasors(ui: &mut egui::Ui, viewer: &Viewer, style: &Style) {
    let found = viewer
        .recording
        .as_ref()
        .and_then(|rec| Some((rec, rec.phasors(viewer.side)?)));
    let Some((rec, phasors)) = found else {
        ui.weak("No recording with a line frequency.");
        return;
    };
    let span = rec.view.1 - rec.view.0;
    ui.label(format!("At {}", time(phasors.time, span)));
    ui.weak(phasors.heading());
    if phasors.is_empty() {
        ui.label("No analog channel shown.");
        return;
    }
    egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
        ui.horizontal_top(|ui| {
            diagram(ui, &phasors.tips(), style);
            ui.vertical(|ui| {
                ui.label(RichText::new("Fundamental").strong().color(style.accent));
                text(ui, &phasors.fundamentals());
            });
        });
        let below = [
            ("Symmetrical components", phasors.sequences()),
            ("Harmonics in % of the fundamental", Some(phasors.harmonics())),
        ];
        for (title, body) in below {
            if let Some(body) = body {
                ui.add_space(8.0);
                ui.label(RichText::new(title).strong().color(style.accent));
                text(ui, &body);
            }
        }
    });
}

/// The phasor diagram: a line from the origin per channel, named at its tip.
fn diagram(ui: &mut egui::Ui, tips: &[sprcmtrd_core::view::phasors::Tip], style: &Style) {
    const SIZE: f32 = 260.0;
    const LIMIT: f64 = 1.3;
    Plot::new("phasors")
        .width(SIZE)
        .height(SIZE)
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
        .data_aspect(1.0)
        .sense(Sense::hover())
        .show(ui, |ui| {
            ui.set_plot_bounds(PlotBounds::from_min_max([-LIMIT; 2], [LIMIT; 2]));
            let circle: PlotPoints = (0..=72)
                .map(|k| f64::from(k) * std::f64::consts::TAU / 72.0)
                .map(|a| [a.cos(), a.sin()])
                .collect();
            let axes = [
                circle,
                vec![[-1.0, 0.0], [1.0, 0.0]].into(),
                vec![[0.0, -1.0], [0.0, 1.0]].into(),
            ];
            for line in axes {
                ui.line(Line::new("", line).color(style.grid()).allow_hover(false));
            }
            for tip in tips {
                let color = style.channel(&tip.phase, tip.index);
                let line = vec![[0.0, 0.0], [tip.at.re, tip.at.im]];
                ui.line(Line::new("", line).color(color).width(2.0).allow_hover(false));
                let at = PlotPoint::new(tip.at.re * 1.12, tip.at.im * 1.12);
                ui.text(Text::new("", at, RichText::new(&tip.id).size(12.0).color(color)));
            }
        });
}

/// The themes to choose from; returns the error of one that doesn't load.
fn theme_list(ui: &mut egui::Ui, themes: &mut Themes) -> Option<String> {
    let mut error = None;
    ui.weak("For this session; the default is theme in config.toml.");
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        if ui.radio(themes.is_auto(), "auto").clicked() {
            themes.choose_auto();
        }
        for name in themes.names() {
            let current = !themes.is_auto() && themes.name() == name;
            if ui.radio(current, &name).clicked() {
                error = themes.choose(&name).err();
            }
        }
    });
    error
}

fn help(ui: &mut egui::Ui, style: &Style) {
    const MOUSE: &[(&str, &str)] = &[
        ("click, drag", "Move the cursor"),
        ("Ctrl + wheel", "Zoom around the pointer"),
        ("Shift + wheel or drag", "Pan"),
        ("wheel", "Scroll the channels"),
        ("double click", "Show the whole recording"),
        ("drop a file", "Open it"),
    ];
    const PICKER: &[(&str, &str)] = &[
        ("words", "Search the path, station, device, time, circuits, channels"),
        ("\"line 4\"", "Keeps words together"),
        ("station:north", "Searches one field"),
        ("/ first", "Regular expression on the path"),
        ("Enter", "Open the selected entry"),
        ("Backspace", "To the parent directory when the search is empty"),
        ("Ctrl+R, Ctrl+B", "Subdirectories, valid recordings only"),
    ];
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        let mut table = |title: &str, rows: Vec<(String, &str)>| {
            ui.label(RichText::new(title).strong().color(style.accent));
            egui::Grid::new(title)
                .num_columns(2)
                .spacing([16.0, 3.0])
                .show(ui, |ui| {
                    for (key, what) in rows {
                        ui.colored_label(style.accent, key);
                        ui.label(what);
                        ui.end_row();
                    }
                });
            ui.add_space(8.0);
        };
        let owned = |rows: &[(&str, &'static str)]| rows.iter().map(|&(k, w)| (k.to_owned(), w)).collect();
        table("Mouse, over the plots", owned(MOUSE));
        table("Keys", keys::help().collect());
        table("File picker", owned(PICKER));
    });
}
