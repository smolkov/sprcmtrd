//! The window: toolbar, channel list, plots and status line, and what the
//! keys do.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Button, Key, Layout, Modifiers, RichText, ViewportCommand};
use sprcmtrd_core::Comtrade;
use sprcmtrd_core::analysis::rms::Dc;
use sprcmtrd_core::comtrade::Side;
use sprcmtrd_core::format;
use sprcmtrd_core::theme::Catalog;
use sprcmtrd_core::view::viewer::{Cycle, MAX_SHOWN_ORDER};
use sprcmtrd_core::view::{Notice, PlotView, Recording, Viewer, ViewerError};

use crate::keys::{self, Action};
use crate::load::{Loader, Message};
use crate::picker::PickerWindow;
use crate::plot::Plots;
use crate::sidebar;
use crate::style::Themes;
use crate::windows::{Kind, Windows};

/// How long messages in the status line stay.
const STATUS_TIME: Duration = Duration::from_secs(5);

/// A message in the status line.
struct Status {
    text: String,
    error: bool,
    until: Instant,
}

/// Settings from the command line and the configuration file.
#[derive(Debug, Clone, Default)]
pub struct Settings {
    /// The theme; `auto` without one.
    pub theme: Option<String>,
    /// Directory of the user's themes.
    pub themes: Option<PathBuf>,
    /// Show secondary values.
    pub secondary: bool,
    /// Why the settings couldn't be read.
    pub error: Option<String>,
}

/// The whole state of the window.
pub struct App {
    /// Recording, view and what is shown of it.
    pub viewer: Viewer,
    loader: Loader,
    /// The file being loaded.
    loading: Option<PathBuf>,
    status: Option<Status>,
    themes: Themes,
    picker: PickerWindow,
    windows: Windows,
    plots: Plots,
    sidebar: bool,
    /// Up and down zoom the plots instead of selecting channels.
    plot_focus: bool,
    /// The channel list scrolls to the selected channel.
    follow: bool,
}

impl App {
    /// The window of `ctx`.
    pub fn new(ctx: &egui::Context, settings: &Settings) -> Self {
        let catalog = Catalog::new(settings.themes.clone());
        let (themes, error) = Themes::new(catalog, settings.theme.as_deref());
        let side = if settings.secondary {
            Side::Secondary
        } else {
            Side::Primary
        };
        let mut app = Self {
            viewer: Viewer::new(side),
            loader: Loader::new(ctx.clone()),
            loading: None,
            status: None,
            themes,
            picker: PickerWindow::default(),
            windows: Windows::default(),
            plots: Plots::default(),
            sidebar: true,
            plot_focus: false,
            follow: false,
        };
        if let Some(e) = settings.error.clone().or(error) {
            app.say(e, true);
        }
        app
    }

    /// Opens `path`: a file is loaded, a directory opens the file picker.
    pub fn open(&mut self, path: &Path) {
        if path.is_dir() {
            self.picker.open(path, &mut self.loader);
            return;
        }
        self.picker.close(&mut self.loader);
        self.loading = Some(path.to_path_buf());
        self.loader.load(path);
    }

    /// Shows `data` as the current recording.
    pub fn set_recording(&mut self, data: Comtrade) {
        let result = self.viewer.set_recording(data);
        self.plots.clear();
        self.follow = true;
        self.report(result);
    }

    /// Opens the file picker in the directory of the recording.
    fn open_picker(&mut self) {
        let dir = self
            .viewer
            .recording
            .as_ref()
            .and_then(|r| r.data.path.as_ref())
            .and_then(|p| p.main_file().parent())
            .filter(|p| !p.as_os_str().is_empty())
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
        self.picker.open(&dir, &mut self.loader);
    }

    /// Shows `text` in the status line.
    fn say(&mut self, text: String, error: bool) {
        self.status = Some(Status {
            text,
            error,
            until: Instant::now() + STATUS_TIME,
        });
    }

    /// Says what a change did, or why it can't be done.
    fn report(&mut self, result: Result<Notice, ViewerError>) {
        match result {
            Ok(notice) => self.say(notice_text(&notice), false),
            Err(ViewerError::NoRecording) => {
                let key = keys::label(Action::Open);
                self.say(format!("no recording loaded, open one with {key}"), false);
            }
            Err(e) => self.say(e.to_string(), true),
        }
    }

    /// Draws the window and handles its input.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.themes.update(&ctx);
        self.receive(&ctx);
        self.dropped(&ctx);
        self.keys(&ctx);

        let style = self.themes.style().clone();
        egui::Panel::top("toolbar").show(ui, |ui| self.toolbar(ui));
        egui::Panel::bottom("status").show(ui, |ui| self.status_line(ui));
        if self.sidebar && self.viewer.recording.is_some() {
            let follow = std::mem::take(&mut self.follow);
            egui::Panel::left("channels")
                .default_size(190.0)
                .size_range(120.0..=420.0)
                .show(ui, |ui| {
                    if sidebar::show(ui, &mut self.viewer, &style, follow) {
                        self.plots.scroll.follow = true;
                    }
                });
        }
        let frame = egui::Frame::new().fill(style.background);
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            if self.viewer.recording.is_some() {
                self.plots.show(ui, &mut self.viewer, &style);
            } else {
                let text = match &self.loading {
                    Some(path) => format!("Loading {} …", path.display()),
                    None => "No recording loaded. Open one or drop it here.".to_owned(),
                };
                ui.centered_and_justified(|ui| ui.weak(text));
            }
        });

        let error = self.windows.show(&ctx, &self.viewer, &mut self.themes);
        if let Some(e) = error {
            self.say(e, true);
        }
        let request = self.picker.show(&ctx, &mut self.loader, &style);
        if request.themes {
            self.windows.open(Kind::Themes);
        }
        if let Some(path) = request.open {
            self.open(&path);
        }
        self.drop_hint(&ctx);
        if let Some(s) = &self.status {
            ctx.request_repaint_after(s.until.saturating_duration_since(Instant::now()));
        }
    }

    /// Takes the results of the work in the background.
    fn receive(&mut self, ctx: &egui::Context) {
        for message in self.loader.receive() {
            match message {
                Message::Loaded(path, result) => {
                    self.loading = None;
                    match result {
                        Ok(data) => {
                            self.set_recording(*data);
                            if let Some(rec) = &self.viewer.recording {
                                ctx.send_viewport_cmd(ViewportCommand::Title(title(rec)));
                            }
                        }
                        Err(e) => {
                            tracing::warn!("loading {} failed: {e}", path.display());
                            self.say(e, true);
                        }
                    }
                }
                Message::Entry(number, entry) => self.picker.push(number, entry),
                Message::ScanDone(number, error) => self.picker.done(number, error),
            }
        }
        if self.status.as_ref().is_some_and(|s| Instant::now() >= s.until) {
            self.status = None;
        }
    }

    /// Opens a file dropped on the window; of several the first.
    fn dropped(&mut self, ctx: &egui::Context) {
        let path = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
        if let Some(path) = path {
            self.open(&path);
        }
    }

    /// Says what happens when the file over the window is dropped.
    fn drop_hint(&self, ctx: &egui::Context) {
        if ctx.input(|i| i.raw.hovered_files.is_empty()) {
            return;
        }
        let style = self.themes.style();
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("drop"));
        let (painter, rect) = (ctx.layer_painter(layer), ctx.content_rect());
        painter.rect_filled(rect, 0.0, style.background.gamma_multiply(0.8));
        let font = egui::FontId::proportional(24.0);
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "Drop to open",
            font,
            style.accent,
        );
    }

    /// Handles the keys. While the file picker is open they are its own.
    fn keys(&mut self, ctx: &egui::Context) {
        if self.picker.is_open() || ctx.text_edit_focused() {
            return;
        }
        // Tab and Space are keys of the viewer: no widget has the focus.
        ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
        let action = |key: Key, modifiers: Modifiers| keys::action(key, modifiers);
        for action in keys::take(ctx, action) {
            if action == Action::Quit {
                if !self.windows.close_last() {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                continue;
            }
            self.act(action);
        }
    }

    /// Does what a key or a button says.
    fn act(&mut self, action: Action) {
        match action {
            // Only a key of the whole window.
            Action::Quit => {}
            Action::Open => self.open_picker(),
            Action::Info => {
                if self.viewer.recording.is_some() {
                    self.windows.toggle(Kind::Info);
                } else {
                    self.report(Err(ViewerError::NoRecording));
                }
            }
            Action::Help => self.windows.toggle(Kind::Help),
            Action::Phasors => match self.viewer.phasors_available() {
                Ok(()) => self.windows.toggle(Kind::Phasors),
                Err(e) => self.report(Err(e)),
            },
            Action::Config => self.windows.toggle(Kind::Themes),
            Action::Close => {
                self.windows.close_last();
            }
            Action::Focus => {
                self.plot_focus = !self.plot_focus;
                self.sidebar |= !self.plot_focus;
            }
            Action::Sidebar => {
                self.sidebar = !self.sidebar;
                self.plot_focus |= !self.sidebar;
            }
            Action::NextTheme => {
                let (text, error) = match self.themes.next() {
                    Ok(()) => (format!("theme: {}", self.themes.name()), false),
                    Err(e) => (e, true),
                };
                self.say(text, error);
            }
            Action::Side => {
                let notice = self.viewer.toggle_side();
                self.report(Ok(notice));
            }
            Action::TimeMode => self.viewer.absolute_time = !self.viewer.absolute_time,
            Action::WaveformView => {
                let result = self.viewer.open_view(PlotView::Waveform);
                self.report(result);
            }
            Action::RmsView => self.toggle_view(PlotView::Rms),
            Action::HarmonicsView => self.toggle_view(PlotView::Harmonics),
            Action::ImpedanceView => self.toggle_view(PlotView::Impedance),
            Action::NextView => {
                let result = self.viewer.next_view();
                self.report(result);
            }
            Action::RmsDc => {
                let notice = self.viewer.toggle_rms_dc();
                self.report(Ok(notice));
            }
            Action::Harmonic(order) => {
                if self.viewer.plot_view == PlotView::Harmonics
                    && let Some(result) = self.viewer.toggle_order(usize::from(order)).transpose()
                {
                    self.report(result);
                }
            }
            Action::GroupView => {
                let notice = self.viewer.toggle_grouped();
                self.report(Ok(notice));
            }
            Action::ToggleChannel => self.viewer.toggle_selected(),
            Action::ToggleAll => self.viewer.toggle_all(),
            Action::Scroll(pages) => self.plots.scroll.pages = pages,
            Action::Select(by) if !self.plot_focus => {
                self.viewer.select_by(by);
                self.follow = true;
                self.plots.scroll.follow = true;
            }
            _ => self.move_window(action),
        }
    }

    /// Moves the time window or the cursor.
    fn move_window(&mut self, action: Action) {
        let Some(rec) = &mut self.viewer.recording else {
            self.report(Err(ViewerError::NoRecording));
            return;
        };
        match action {
            // One step in the plots zooms, like + and -.
            Action::ZoomIn | Action::Select(-1) => rec.zoom(0.5),
            Action::ZoomOut | Action::Select(1) => rec.zoom(2.0),
            Action::CursorLeft => rec.move_cursor(-1.0),
            Action::CursorRight => rec.move_cursor(1.0),
            Action::PanLeft => rec.pan(-0.25),
            Action::PanRight => rec.pan(0.25),
            Action::ResetZoom => rec.view = rec.data.time_span(),
            Action::Trigger => rec.set_cursor(0.0),
            _ => {}
        }
    }

    fn toggle_view(&mut self, view: PlotView) {
        let result = self.viewer.toggle_view(view);
        self.report(result);
    }

    /// A button for `action`, highlighted when `on`; off with the reason as
    /// tooltip when `available` is an error.
    fn button(&mut self, ui: &mut egui::Ui, text: &str, action: Action, on: bool, available: Result<(), ViewerError>) {
        let response = ui.add_enabled(available.is_ok(), Button::selectable(on, text));
        let response = match available {
            Ok(()) => response.on_hover_text(keys::label(action)),
            Err(e) => response.on_disabled_hover_text(e.to_string()),
        };
        if response.clicked() {
            self.act(action);
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            let loaded = match &self.viewer.recording {
                Some(_) => Ok(()),
                None => Err(ViewerError::NoRecording),
            };
            self.button(ui, "Open", Action::Open, self.picker.is_open(), Ok(()));
            self.button(ui, "Info", Action::Info, self.windows.is_open(Kind::Info), loaded);
            let phasors = self.viewer.phasors_available();
            let open = self.windows.is_open(Kind::Phasors);
            self.button(ui, "Phasors", Action::Phasors, open, phasors);
            ui.separator();
            for (view, text, action) in [
                (PlotView::Waveform, "Plot", Action::WaveformView),
                (PlotView::Rms, "RMS", Action::RmsView),
                (PlotView::Harmonics, "Harmonics", Action::HarmonicsView),
                (PlotView::Impedance, "Impedance", Action::ImpedanceView),
            ] {
                let available = match &self.viewer.recording {
                    Some(rec) => view.available(rec).map_err(ViewerError::from),
                    None => loaded,
                };
                self.button(ui, text, action, self.viewer.plot_view == view, available);
            }
            ui.separator();
            match self.viewer.plot_view {
                PlotView::Rms => {
                    let with_dc = self.viewer.rms_dc == Dc::Keep;
                    self.button(ui, "DC", Action::RmsDc, with_dc, Ok(()));
                    ui.separator();
                }
                PlotView::Harmonics => {
                    let max = self.viewer.recording.as_ref().map_or(0, Recording::max_order);
                    for order in 1..=MAX_SHOWN_ORDER {
                        let on = self.viewer.shown_orders().contains(&order);
                        let available = if order <= max {
                            Ok(())
                        } else {
                            Err(ViewerError::OrderTooHigh { order, max })
                        };
                        let action = Action::Harmonic(order as u8);
                        self.button(ui, &order.to_string(), action, on, available);
                    }
                    ui.separator();
                }
                PlotView::Waveform | PlotView::Impedance => {}
            }
            self.button(ui, "Group", Action::GroupView, self.viewer.grouped, loaded);
            let side = match self.viewer.side {
                Side::Primary => "Primary",
                Side::Secondary => "Secondary",
            };
            self.button(ui, side, Action::Side, false, Ok(()));
            let clock = self.viewer.absolute_time;
            self.button(ui, "Clock time", Action::TimeMode, clock, loaded);
            ui.separator();
            self.button(ui, "Channels", Action::Sidebar, self.sidebar, loaded);
            let open = self.windows.is_open(Kind::Themes);
            self.button(ui, "Theme", Action::Config, open, Ok(()));
            self.button(ui, "Help", Action::Help, self.windows.is_open(Kind::Help), Ok(()));
        });
        ui.add_space(2.0);
    }

    fn status_line(&self, ui: &mut egui::Ui) {
        let style = self.themes.style();
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(rec) = &self.viewer.recording {
                    ui.label(format!("cursor {}", self.viewer.cursor_label(rec)));
                    let span = rec.view.1 - rec.view.0;
                    ui.weak(format!("window {} ·", format::time(span, span)));
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    if let Some(path) = &self.loading {
                        ui.spinner();
                        let name = path.file_name().unwrap_or_default().to_string_lossy();
                        ui.label(format!("loading {name}"));
                    } else if let Some(s) = &self.status {
                        let color = if s.error { style.error } else { style.text };
                        ui.label(RichText::new(&s.text).color(color));
                    } else if let Some(rec) = &self.viewer.recording {
                        let size = rec.size.map(|s| format!(" · {}", format::bytes(s))).unwrap_or_default();
                        ui.weak(format!("{} · {} samples{size}", rec.name, rec.data.len()));
                    }
                });
            });
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        App::ui(self, ui);
    }
}

/// The title of the window: file, station, revision, sample rate.
fn title(rec: &Recording) -> String {
    let c = &rec.data.config;
    let rate = c.sample_rates.first().filter(|r| r.rate > 0.0);
    let rate = rate.map_or_else(|| "timestamps".to_owned(), |r| format::rate(r.rate));
    format!("{} · {} · {} · {rate}", rec.name, c.station_name, c.revision)
}

/// The status line for `notice`.
fn notice_text(notice: &Notice) -> String {
    let dc_label = |dc: &Dc| match dc {
        Dc::Keep => "with DC",
        Dc::Remove => "without DC",
    };
    let cycle = |window: &Cycle| match window {
        Cycle::Fitted(id) => format!("1 cycle (fitted to {id})"),
        Cycle::Fixed(s) => format!("1 cycle ({})", format::time(*s, *s)),
    };
    let orders_label = |orders: &[usize]| {
        if orders.is_empty() {
            return "no harmonic orders shown".to_owned();
        }
        let orders: Vec<String> = orders.iter().map(ToString::to_string).collect();
        format!("harmonics {}", orders.join(" "))
    };
    match notice {
        Notice::Loaded { name, size } => format!("loaded {name} {}", size.map(format::bytes).unwrap_or_default()),
        Notice::Waveform => "showing the waveform".to_owned(),
        Notice::Rms { dc, window } => format!("RMS {}, {}", dc_label(dc), cycle(window)),
        Notice::Harmonics { orders, window } => format!("{}, {}", orders_label(orders), cycle(window)),
        Notice::Impedance { voltages, currents } => {
            format!(
                "impedance from {} and {}, k0 = 0",
                voltages.join(" "),
                currents.join(" ")
            )
        }
        Notice::Orders(orders) => orders_label(orders),
        Notice::RmsDc(dc) => format!("RMS {}", dc_label(dc)),
        Notice::Grouped { groups: 0 } => "grouped: the recording has no A/B/C groups".to_owned(),
        Notice::Grouped { groups: 1 } => "grouped: 1 group".to_owned(),
        Notice::Grouped { groups } => format!("grouped: {groups} groups"),
        Notice::Ungrouped => "one plot per channel".to_owned(),
        Notice::Side(side) => format!("showing {} values", side.name()),
    }
}

#[cfg(test)]
mod tests;
