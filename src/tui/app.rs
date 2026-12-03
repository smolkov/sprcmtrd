//! TUI state, actions and key handling.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tokio::sync::mpsc::UnboundedSender;

use super::event::Message;
use super::keys::{Action, BINDINGS, Binding, KeyMap, KeySpec};
use super::picker::{Picker, PickerEntry, scan};
use super::recording::Recording;
use super::theme::Theme;
use crate::analysis::rms::Dc;
use crate::args::ThemeChoice;
use crate::comtrade::{Comtrade, Side};
use crate::config::AppConfig;
use crate::context::Context;
use crate::format;
use crate::term::themes::{self, Catalog};

/// Which pane has the keyboard focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    /// Channel list.
    Sidebar,
    /// Plot area.
    Plot,
}

/// What the plot area shows of analog channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlotView {
    /// The samples as recorded.
    Waveform,
    /// The sliding RMS.
    Rms,
    /// The RMS of harmonic orders over time, one row per channel and order.
    Harmonics,
    /// The fault loop impedances as trajectories in the R-X plane.
    Impedance,
}

impl PlotView {
    /// All views in the order of the tabs and of `next_view`.
    pub const ALL: [Self; 4] = [Self::Waveform, Self::Rms, Self::Harmonics, Self::Impedance];

    /// Whether `rec` can be shown in this view, else why not (the footer
    /// message). The waveform always can.
    pub fn available(self, rec: &Recording) -> Result<(), &'static str> {
        let no_frequency = match self {
            Self::Waveform => return Ok(()),
            Self::Rms => NO_LINE_FREQUENCY,
            Self::Harmonics => NO_HARMONICS,
            Self::Impedance => NO_IMPEDANCE_FREQUENCY,
        };
        if rec.line_frequency().is_none() {
            return Err(no_frequency);
        }
        if self == Self::Impedance && rec.loops().is_none() {
            return Err(NO_LOOPS);
        }
        Ok(())
    }

    /// The key action that opens this view.
    pub fn action(self) -> Action {
        match self {
            Self::Waveform => Action::WaveformView,
            Self::Rms => Action::RmsView,
            Self::Harmonics => Action::HarmonicsView,
            Self::Impedance => Action::ImpedanceView,
        }
    }
}

/// Kind of a footer status message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusKind {
    /// Information.
    Info,
    /// Error.
    Error,
}

/// A temporary footer message.
#[derive(Debug, Clone)]
pub struct Status {
    /// Message text.
    pub text: String,
    /// Kind of message.
    pub kind: StatusKind,
    /// When the message disappears.
    pub until: Instant,
}

/// Overlay drawn on top of the main layout.
#[derive(Debug, Clone)]
pub enum Overlay {
    /// Key help.
    Help {
        /// Scroll offset.
        scroll: u16,
    },
    /// Recording information.
    Info {
        /// Scroll offset.
        scroll: u16,
    },
    /// Phasors, symmetrical components and harmonics at the cursor; follows
    /// the cursor while open.
    Phasors {
        /// Scroll offset.
        scroll: u16,
    },
    /// File picker.
    Picker(Picker),
    /// Configuration (theme and key bindings).
    Config(ConfigState),
}

/// Configuration overlay state.
///
/// Rows: 0 is the theme, row `i + 1` is `BINDINGS[i]`.
#[derive(Debug, Clone, Default)]
pub struct ConfigState {
    /// Selected row.
    pub selected: usize,
    /// Waiting for the new key of the selected binding.
    pub capturing: bool,
    /// Result of the last change (saved, conflict, error).
    pub message: Option<(String, StatusKind)>,
}

impl ConfigState {
    /// Number of rows.
    pub const ROWS: usize = BINDINGS.len() + 1;

    /// Binding of the selected row, `None` on the theme row.
    pub fn binding(&self) -> Option<&'static Binding> {
        self.selected.checked_sub(1).and_then(|i| BINDINGS.get(i))
    }
}

/// The whole TUI state.
pub struct App {
    /// Key bindings.
    pub keymap: KeyMap,
    /// Current theme colors.
    pub theme: Theme,
    /// Name of the current theme (`auto` already resolved).
    pub theme_name: String,
    /// The available themes.
    pub themes: Catalog,
    /// The terminal shows RGB colors (`COLORTERM`); else they are mapped.
    pub truecolor: bool,
    /// Where configuration changes are saved.
    pub config_path: Option<PathBuf>,
    /// Loaded recording.
    pub recording: Option<Recording>,
    /// File currently loading in the background.
    pub loading: Option<PathBuf>,
    /// Footer message.
    pub status: Option<Status>,
    /// Focused pane.
    pub focus: Focus,
    /// Sidebar shown.
    pub sidebar: bool,
    /// Selected channel (analog first, then binary).
    pub selected: usize,
    /// Side analog values are shown on.
    pub side: Side,
    /// What the plot area shows of analog channels.
    pub plot_view: PlotView,
    /// What the RMS view does with the DC part.
    pub rms_dc: Dc,
    /// Orders 1 … 9 shown in the harmonics view.
    pub harmonics: [bool; 9],
    /// The phases of a circuit (and its neutral) share one plot row.
    pub grouped: bool,
    /// First channel row drawn in the plot area (index into the shown
    /// channels). The plot widget clamps it to the area when drawing.
    pub plot_scroll: Cell<usize>,
    /// Number of channel rows drawn at the last draw: the page size.
    pub plot_page: Cell<usize>,
    /// The plot area scrolls the selected channel into view; cleared by
    /// scrolling with the keys, so the view stays where the user put it.
    pub plot_follow: Cell<bool>,
    /// Largest scroll offset of the open text overlay at the last draw.
    pub overlay_scroll_max: Cell<u16>,
    /// Show absolute instead of trigger-relative time.
    pub absolute_time: bool,
    /// Open overlay.
    pub overlay: Option<Overlay>,
    /// Animation frame counter.
    pub frame: usize,
    /// Set when the app should exit.
    pub quit: bool,
    tx: UnboundedSender<Message>,
    /// Picker searches subdirectories (kept when changing directories).
    picker_recursive: bool,
    /// Picker lists only valid recordings (kept when changing directories).
    picker_valid_only: bool,
    /// Generation of the current directory scan; older scans stop early.
    scan_generation: Arc<AtomicU64>,
}

/// Shown when the RMS view has no window length to use.
const NO_LINE_FREQUENCY: &str = "no RMS view: the recording has no line frequency";

/// Shown when the harmonics view has no window length to use.
const NO_HARMONICS: &str = "no harmonics view: the recording has no line frequency";

/// Shown when the impedance view has no window length to use.
const NO_IMPEDANCE_FREQUENCY: &str = "no impedance view: the recording has no line frequency";

/// Shown when the impedance view has no loops to measure.
const NO_LOOPS: &str = "no impedance view: no voltage and current A/B/C groups found";

/// How long footer messages stay.
const STATUS_TIME: Duration = Duration::from_secs(5);

/// Rows moved by one jump.
const JUMP: isize = 10;

/// How far `action` moves a selection or scroll position, if it does.
/// `First` and `Last` use the largest steps, which stop at the ends of the list.
fn step(action: Action) -> Option<isize> {
    match action {
        Action::Up => Some(-1),
        Action::Down => Some(1),
        Action::JumpUp => Some(-JUMP),
        Action::JumpDown => Some(JUMP),
        Action::First => Some(isize::MIN),
        Action::Last => Some(isize::MAX),
        _ => None,
    }
}

/// Position after moving `by` rows, kept within the `n` rows.
fn moved(position: usize, by: isize, n: usize) -> usize {
    position.saturating_add_signed(by).min(n.saturating_sub(1))
}

impl App {
    /// Creates the app from command line and configuration settings.
    pub fn new(ctx: &Context, tx: UnboundedSender<Message>) -> anyhow::Result<Self> {
        let keymap = KeyMap::new(&ctx.config.keys)?;
        let themes = ctx.themes();
        let theme_name = ctx.theme_name();
        let spec = themes.load(&theme_name)?;
        let truecolor = themes::truecolor();
        Ok(Self {
            keymap,
            theme: if ctx.global.colors_disabled() {
                Theme::plain()
            } else {
                Theme::from_spec(spec, truecolor)
            },
            theme_name,
            themes,
            truecolor,
            config_path: ctx.config_path.clone(),
            recording: None,
            loading: None,
            status: None,
            focus: Focus::Sidebar,
            sidebar: true,
            selected: 0,
            side: ctx.global.side(),
            plot_view: PlotView::Waveform,
            rms_dc: Dc::Keep,
            harmonics: [true, false, false, false, false, false, false, false, false],
            grouped: false,
            plot_scroll: Cell::new(0),
            plot_page: Cell::new(0),
            plot_follow: Cell::new(true),
            overlay_scroll_max: Cell::new(0),
            absolute_time: false,
            overlay: None,
            frame: 0,
            quit: false,
            tx,
            picker_recursive: true,
            picker_valid_only: false,
            scan_generation: Arc::new(AtomicU64::new(0)),
        })
    }

    /// Opens `path`: a file is loaded, a directory opens the file picker.
    pub fn open(&mut self, path: &Path) {
        if path.is_dir() {
            self.open_picker(path.to_path_buf());
            return;
        }
        self.loading = Some(path.to_path_buf());
        let tx = self.tx.clone();
        let path = path.to_path_buf();
        tokio::task::spawn_blocking(move || {
            let result = Comtrade::open(&path).map(Box::new).map_err(|e| e.to_string());
            let _ = tx.send(Message::Loaded { path, result });
        });
    }

    /// Opens the file picker in `dir` and starts scanning it.
    pub fn open_picker(&mut self, dir: PathBuf) {
        let dir = std::path::absolute(&dir).unwrap_or(dir);
        let generation = self.scan_generation.fetch_add(1, Ordering::Relaxed) + 1;
        let query = match &self.overlay {
            Some(Overlay::Picker(p)) if p.dir == dir => p.query.clone(),
            _ => String::new(),
        };
        let (recursive, valid_only) = (self.picker_recursive, self.picker_valid_only);
        self.overlay = Some(Overlay::Picker(Picker::new(
            dir.clone(),
            query,
            recursive,
            valid_only,
            generation,
        )));
        let tx = self.tx.clone();
        let current = Arc::clone(&self.scan_generation);
        tokio::task::spawn_blocking(move || scan(&dir, recursive, valid_only, generation, &current, &tx));
    }

    fn picker_dir(&self) -> PathBuf {
        self.recording
            .as_ref()
            .and_then(|r| r.data.path.as_ref())
            .and_then(|p| p.main_file().parent().map(Path::to_path_buf))
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| PathBuf::from("."))
    }

    /// Shows `data` as the current recording.
    pub fn set_recording(&mut self, data: Comtrade) {
        let rec = Recording::new(data);
        let size = rec.size.map(format::bytes).unwrap_or_default();
        self.set_status(format!("loaded {} {size}", rec.name), StatusKind::Info);
        self.recording = Some(rec);
        self.selected = 0;
        self.plot_scroll.set(0);
        self.plot_follow.set(true);
        let check = self.recording.as_ref().map_or(Ok(()), |r| self.plot_view.available(r));
        if let Err(text) = check {
            self.plot_view = PlotView::Waveform;
            self.set_status(text, StatusKind::Error);
        }
    }

    /// Shows a footer message.
    pub fn set_status(&mut self, text: impl Into<String>, kind: StatusKind) {
        self.status = Some(Status {
            text: text.into(),
            kind,
            until: Instant::now() + STATUS_TIME,
        });
    }

    /// Handles a background task message.
    pub fn on_message(&mut self, msg: Message) {
        match msg {
            Message::Loaded { path, result } => {
                if self.loading.as_ref() != Some(&path) {
                    return; // superseded by a newer request
                }
                self.loading = None;
                match result {
                    Ok(data) => self.set_recording(*data),
                    Err(e) => {
                        tracing::warn!("loading {} failed: {e}", path.display());
                        self.set_status(e, StatusKind::Error);
                    }
                }
            }
            Message::ScanEntry { generation, entry } => {
                if let Some(Overlay::Picker(p)) = &mut self.overlay
                    && p.generation == generation
                {
                    p.push(entry);
                }
            }
            Message::ScanDone { generation, error } => {
                if let Some(Overlay::Picker(p)) = &mut self.overlay
                    && p.generation == generation
                {
                    p.scanning = false;
                    if error.is_some() {
                        p.error = error;
                    }
                }
            }
        }
    }

    /// Called on every tick. Returns `true` when a redraw is needed.
    pub fn on_tick(&mut self) -> bool {
        let mut redraw = false;
        if self.status.as_ref().is_some_and(|s| Instant::now() >= s.until) {
            self.status = None;
            redraw = true;
        }
        let scanning = matches!(&self.overlay, Some(Overlay::Picker(p)) if p.scanning);
        if self.loading.is_some() || scanning {
            self.frame = self.frame.wrapping_add(1);
            redraw = true;
        }
        redraw
    }

    /// Handles a key press.
    pub fn on_key(&mut self, key: KeyEvent) {
        let ctrl_c = key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl_c {
            self.quit = true;
            return;
        }
        if matches!(self.overlay, Some(Overlay::Picker(_))) {
            self.picker_key(key);
            return;
        }
        if matches!(self.overlay, Some(Overlay::Config(_))) {
            self.config_key(key);
            return;
        }
        let Some(action) = self.keymap.action(&key) else {
            return;
        };
        if self.overlay.is_some() {
            self.overlay_action(action);
        } else {
            self.action(action);
        }
    }

    fn overlay_action(&mut self, action: Action) {
        let phasors = matches!(self.overlay, Some(Overlay::Phasors { .. }));
        // The phasors follow the cursor: it moves as without the overlay.
        if phasors
            && matches!(
                action,
                Action::CursorLeft | Action::CursorRight | Action::PanLeft | Action::PanRight | Action::Trigger
            )
        {
            self.recording_action(action);
            return;
        }
        let scroll = match &mut self.overlay {
            Some(Overlay::Help { scroll } | Overlay::Info { scroll } | Overlay::Phasors { scroll }) => scroll,
            _ => return,
        };
        if let Some(by) = step(action) {
            // Clamped here too: an offset past the end would make the next
            // key seem to do nothing until it is back in range.
            let rows = usize::from(self.overlay_scroll_max.get()) + 1;
            *scroll = moved(usize::from(*scroll), by, rows) as u16;
            return;
        }
        match action {
            Action::Quit | Action::Close => self.overlay = None,
            Action::Help if matches!(self.overlay, Some(Overlay::Help { .. })) => self.overlay = None,
            Action::Info if matches!(self.overlay, Some(Overlay::Info { .. })) => self.overlay = None,
            Action::Phasors if phasors => self.overlay = None,
            Action::Phasors => self.open_phasors(),
            Action::Help => self.overlay = Some(Overlay::Help { scroll: 0 }),
            Action::Info => self.overlay = Some(Overlay::Info { scroll: 0 }),
            Action::Open => self.open_picker(self.picker_dir()),
            Action::Config => self.open_config(),
            _ => {}
        }
    }

    fn action(&mut self, action: Action) {
        match action {
            Action::Quit => self.quit = true,
            Action::Open => self.open_picker(self.picker_dir()),
            Action::Help => self.overlay = Some(Overlay::Help { scroll: 0 }),
            Action::Info => {
                if self.recording.is_some() {
                    self.overlay = Some(Overlay::Info { scroll: 0 });
                } else {
                    self.no_recording();
                }
            }
            Action::Close => {}
            Action::Config => self.open_config(),
            Action::Phasors => self.open_phasors(),
            Action::Focus => {
                self.focus = match self.focus {
                    Focus::Sidebar => Focus::Plot,
                    Focus::Plot => Focus::Sidebar,
                };
                if self.focus == Focus::Sidebar {
                    self.sidebar = true;
                }
            }
            Action::Sidebar => {
                self.sidebar = !self.sidebar;
                if !self.sidebar {
                    self.focus = Focus::Plot;
                }
            }
            Action::Theme => {
                if self.theme.plain {
                    self.set_status("colors are disabled", StatusKind::Info);
                } else {
                    let message = self.next_theme(true);
                    self.set_status(message.0, message.1);
                }
            }
            Action::Side => {
                self.side = match self.side {
                    Side::Primary => Side::Secondary,
                    Side::Secondary => Side::Primary,
                };
                let name = format!("{:?}", self.side).to_lowercase();
                self.set_status(format!("showing {name} values"), StatusKind::Info);
            }
            Action::TimeMode => self.absolute_time = !self.absolute_time,
            Action::RmsView => self.toggle_rms_view(),
            Action::HarmonicsView => self.toggle_harmonics_view(),
            Action::ImpedanceView => self.toggle_impedance_view(),
            Action::WaveformView => self.show_waveform(),
            Action::NextView => self.next_view(),
            Action::GroupView => {
                self.grouped = !self.grouped;
                let n = self.recording.as_ref().map_or(0, |r| r.groups().len());
                let text = match (self.grouped, n) {
                    (false, _) => "one plot per channel".to_owned(),
                    (true, 0) => "grouped: the recording has no A/B/C groups".to_owned(),
                    (true, 1) => "grouped: 1 group".to_owned(),
                    (true, n) => format!("grouped: {n} groups"),
                };
                self.set_status(text, StatusKind::Info);
            }
            Action::Harmonic(order) => {
                if self.plot_view == PlotView::Harmonics {
                    self.toggle_order(usize::from(order));
                }
            }
            Action::RmsDc => {
                self.rms_dc = match self.rms_dc {
                    Dc::Keep => Dc::Remove,
                    Dc::Remove => Dc::Keep,
                };
                self.set_status(format!("RMS {}", self.dc_label()), StatusKind::Info);
            }
            _ => self.recording_action(action),
        }
    }

    /// Opens the phasors overlay; it needs a recording with a line frequency.
    fn open_phasors(&mut self) {
        match &self.recording {
            None => self.no_recording(),
            Some(rec) if rec.line_frequency().is_none() => {
                self.set_status("the recording has no line frequency for phasors", StatusKind::Info);
            }
            Some(_) => self.overlay = Some(Overlay::Phasors { scroll: 0 }),
        }
    }

    fn dc_label(&self) -> &'static str {
        match self.rms_dc {
            Dc::Keep => "with DC",
            Dc::Remove => "without DC",
        }
    }

    fn toggle_rms_view(&mut self) {
        self.toggle_view(PlotView::Rms);
    }

    fn toggle_harmonics_view(&mut self) {
        self.toggle_view(PlotView::Harmonics);
    }

    fn toggle_impedance_view(&mut self) {
        self.toggle_view(PlotView::Impedance);
    }

    /// Opens `view`, or goes back to the waveform when it is open already.
    fn toggle_view(&mut self, view: PlotView) {
        if self.plot_view == view {
            self.show_waveform();
        } else {
            self.open_view(view);
        }
    }

    /// Shows the waveform from any view.
    fn show_waveform(&mut self) {
        if self.recording.is_none() {
            self.no_recording();
            return;
        }
        self.plot_view = PlotView::Waveform;
        self.set_status("showing the waveform", StatusKind::Info);
    }

    /// Opens `view`, or says in the footer why it can't be opened.
    fn open_view(&mut self, view: PlotView) {
        let Some(rec) = &self.recording else {
            self.no_recording();
            return;
        };
        if let Err(text) = view.available(rec) {
            self.set_status(text, StatusKind::Error);
            return;
        }
        let text = match view {
            PlotView::Waveform => "showing the waveform".to_owned(),
            // The DC setting first: a long message is cut off on the right.
            PlotView::Rms => format!("RMS {}, 1 cycle ({})", self.dc_label(), self.window_label()),
            PlotView::Harmonics => format!("{}, 1 cycle ({})", self.orders_label(), self.window_label()),
            PlotView::Impedance => {
                let (v, i) = rec.loops().expect("available").ids();
                format!("impedance from {} and {}, k0 = 0", v.join(" "), i.join(" "))
            }
        };
        self.plot_view = view;
        self.set_status(text, StatusKind::Info);
    }

    /// Opens the next view that can be shown, wrapping to the waveform.
    fn next_view(&mut self) {
        let Some(rec) = &self.recording else {
            self.no_recording();
            return;
        };
        let at = PlotView::ALL.iter().position(|&v| v == self.plot_view).unwrap_or(0);
        let next = (1..=PlotView::ALL.len())
            .map(|k| PlotView::ALL[(at + k) % PlotView::ALL.len()])
            .find(|v| v.available(rec).is_ok())
            .unwrap_or(PlotView::Waveform);
        self.open_view(next);
    }

    /// Shows or hides harmonic `order` (1 … 9) in the harmonics view.
    fn toggle_order(&mut self, order: usize) {
        let Some(max) = self.recording.as_ref().map(Recording::max_order) else {
            self.no_recording();
            return;
        };
        let Some(shown) = order.checked_sub(1).and_then(|i| self.harmonics.get_mut(i)) else {
            return;
        };
        if !*shown && order > max {
            self.set_status(
                format!("order {order} is above half the sample rate (highest {max})"),
                StatusKind::Error,
            );
            return;
        }
        *shown = !*shown;
        let text = self.orders_label();
        self.set_status(text, StatusKind::Info);
    }

    /// The shown orders for the footer: `harmonics 1 3 5`.
    fn orders_label(&self) -> String {
        let orders: Vec<String> = self.shown_orders().iter().map(ToString::to_string).collect();
        if orders.is_empty() {
            "no harmonic orders shown (keys 1 … 9)".to_owned()
        } else {
            format!("harmonics {}", orders.join(" "))
        }
    }

    /// The orders shown in the harmonics view, below half the sample rate of
    /// the recording.
    pub fn shown_orders(&self) -> Vec<usize> {
        let max = self.recording.as_ref().map_or(9, Recording::max_order);
        (1..=9).filter(|&h| self.harmonics[h - 1] && h <= max).collect()
    }

    /// The cycle of the RMS and harmonics windows for the footer.
    fn window_label(&self) -> String {
        let Some(rec) = &self.recording else {
            return String::new();
        };
        let cycle = rec.line_frequency().map_or(0.0, |f| 1.0 / f);
        match rec.track().and_then(|t| rec.data.analog(t.reference)) {
            Some(reference) => format!("fitted to {}", reference.info.id),
            None => format::time(cycle, cycle),
        }
    }

    fn recording_action(&mut self, action: Action) {
        let focus = self.focus;
        let Some(rec) = &mut self.recording else {
            self.no_recording();
            return;
        };
        let n = rec.n_channels();
        if focus == Focus::Sidebar
            && let Some(by) = step(action)
        {
            self.selected = moved(self.selected, by, n);
            self.plot_follow.set(true);
            return;
        }
        match action {
            Action::ScrollUp | Action::ScrollDown => {
                // A page is what the last draw showed; the widget clamps the end.
                let page = self.plot_page.get().max(1);
                let scroll = self.plot_scroll.get();
                self.plot_scroll.set(if action == Action::ScrollUp {
                    scroll.saturating_sub(page)
                } else {
                    scroll + page
                });
                self.plot_follow.set(false);
            }
            // In the plot, up/down zoom like +/-.
            Action::Up => rec.zoom(0.5),
            Action::Down => rec.zoom(2.0),
            Action::ToggleChannel => {
                if let Some(v) = rec.visible_mut(self.selected) {
                    *v = !*v;
                }
            }
            Action::ToggleAll => {
                let any = rec.visible_analog.iter().chain(&rec.visible_binary).any(|&v| v);
                rec.visible_analog
                    .iter_mut()
                    .chain(&mut rec.visible_binary)
                    .for_each(|v| *v = !any);
            }
            Action::ZoomIn => rec.zoom(0.5),
            Action::ZoomOut => rec.zoom(2.0),
            Action::CursorLeft => rec.move_cursor(-1.0),
            Action::CursorRight => rec.move_cursor(1.0),
            Action::PanLeft => rec.pan(-0.25),
            Action::PanRight => rec.pan(0.25),
            Action::ResetZoom => {
                rec.view = rec.data.time_span();
            }
            Action::Trigger => rec.set_cursor(0.0),
            _ => {}
        }
    }

    fn no_recording(&mut self) {
        let key = self.keymap.label(Action::Open);
        self.set_status(
            format!("no recording loaded, press {key} to open one"),
            StatusKind::Info,
        );
    }

    /// Opens the configuration overlay. A missing configuration file is
    /// created with the current (default) settings.
    pub fn open_config(&mut self) {
        let mut state = ConfigState::default();
        if let Some(path) = self.config_path.as_ref().filter(|p| !p.exists()) {
            state.message = Some(match self.save_config() {
                Ok(()) => (format!("created {}", path.display()), StatusKind::Info),
                Err(e) => (e, StatusKind::Error),
            });
        }
        self.overlay = Some(Overlay::Config(state));
    }

    /// Switches to the next (or previous) theme that loads, skipping broken
    /// user files, and returns the footer message. With colors disabled only
    /// the name changes, so it can still be saved.
    fn next_theme(&mut self, forward: bool) -> (String, StatusKind) {
        let mut skipped = Vec::new();
        for name in self.themes.cycle(&self.theme_name, forward) {
            match self.themes.load(&name) {
                Ok(spec) => {
                    if !self.theme.plain {
                        self.theme = Theme::from_spec(spec, self.truecolor);
                    }
                    self.theme_name = name;
                    return match skipped.first() {
                        None => (format!("theme: {}", self.theme_name), StatusKind::Info),
                        Some(e) => (format!("theme: {} · skipped {e}", self.theme_name), StatusKind::Error),
                    };
                }
                Err(e) => skipped.push(format!("{e:#}")),
            }
        }
        ("no other theme loads".into(), StatusKind::Error)
    }

    /// Writes theme and key bindings to the configuration file.
    fn save_config(&self) -> Result<(), String> {
        let path = self
            .config_path
            .as_ref()
            .ok_or("no configuration directory, changes are not saved")?;
        let config = AppConfig {
            theme: Some(ThemeChoice::Named(self.theme_name.clone())),
            keys: self.keymap.to_config(),
        };
        config.save_to(path).map_err(|e| format!("{e:#}"))
    }

    fn config_key(&mut self, key: KeyEvent) {
        let Some(Overlay::Config(state)) = &mut self.overlay else {
            return;
        };
        let mut state = std::mem::take(state);
        let mut changed = false;

        if state.capturing {
            state.capturing = false;
            let binding = state.binding().expect("capturing only on binding rows");
            state.message = if key.code == KeyCode::Esc {
                None
            } else if let Some(spec) = KeySpec::from_event(&key) {
                match self.keymap.action(&key).filter(|&a| a != binding.action) {
                    Some(other) => {
                        let name = BINDINGS.iter().find(|b| b.action == other).map_or("?", |b| b.name);
                        Some((format!("{spec} is already used by '{name}'"), StatusKind::Error))
                    }
                    None => {
                        self.keymap.set(binding.action, vec![spec]);
                        changed = true;
                        None
                    }
                }
            } else {
                Some(("this key cannot be used".into(), StatusKind::Error))
            };
        } else {
            match key.code {
                KeyCode::Esc => {
                    self.overlay = None;
                    return;
                }
                KeyCode::Up | KeyCode::Char('k') => state.selected = state.selected.saturating_sub(1),
                KeyCode::Down | KeyCode::Char('j') => {
                    state.selected = (state.selected + 1).min(ConfigState::ROWS - 1);
                }
                KeyCode::Home => state.selected = 0,
                KeyCode::End => state.selected = ConfigState::ROWS - 1,
                KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Left | KeyCode::Right if state.selected == 0 => {
                    let before = self.theme_name.clone();
                    let (text, kind) = self.next_theme(key.code != KeyCode::Left);
                    if kind == StatusKind::Error {
                        // A skipped broken theme matters more than "saved",
                        // so the file is saved here and the error shown.
                        state.message = Some(match self.save_config() {
                            Ok(()) => (text, kind),
                            Err(e) => (e, StatusKind::Error),
                        });
                    } else {
                        changed = self.theme_name != before;
                    }
                }
                KeyCode::Enter => {
                    state.capturing = true;
                    state.message = None;
                }
                KeyCode::Backspace | KeyCode::Delete => {
                    if let Some(b) = state.binding() {
                        self.keymap.reset(b.action);
                        changed = true;
                    }
                }
                _ => {
                    if self.keymap.action(&key) == Some(Action::Config) {
                        self.overlay = None;
                        return;
                    }
                }
            }
        }

        if changed {
            state.message = Some(match self.save_config() {
                Ok(()) if self.theme.plain && state.selected == 0 => (
                    "saved; colors are disabled (--no-color / NO_COLOR)".into(),
                    StatusKind::Info,
                ),
                Ok(()) => (
                    format!("saved to {}", self.config_path.as_ref().expect("saved").display()),
                    StatusKind::Info,
                ),
                Err(e) => (e, StatusKind::Error),
            });
        }
        self.overlay = Some(Overlay::Config(state));
    }

    fn picker_key(&mut self, key: KeyEvent) {
        let Some(Overlay::Picker(p)) = &mut self.overlay else {
            return;
        };
        let typing = !key.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
        match key.code {
            KeyCode::Esc => {
                self.overlay = None;
                // Stop a running scan.
                self.scan_generation.fetch_add(1, Ordering::Relaxed);
            }
            // Before the plain arrows, which match any modifier.
            KeyCode::Up if key.modifiers.contains(KeyModifiers::CONTROL) => {
                p.selected = moved(p.selected, -JUMP, p.filtered.len());
            }
            KeyCode::Down if key.modifiers.contains(KeyModifiers::CONTROL) => {
                p.selected = moved(p.selected, JUMP, p.filtered.len());
            }
            KeyCode::Up => p.selected = p.selected.saturating_sub(1),
            KeyCode::Down => p.selected = (p.selected + 1).min(p.filtered.len().saturating_sub(1)),
            KeyCode::PageUp => p.selected = moved(p.selected, -JUMP, p.filtered.len()),
            KeyCode::PageDown => p.selected = moved(p.selected, JUMP, p.filtered.len()),
            KeyCode::Home => p.selected = 0,
            KeyCode::End => p.selected = p.filtered.len().saturating_sub(1),
            KeyCode::Enter => match p.current().cloned() {
                Some(PickerEntry::Dir { path, .. }) => {
                    p.query.clear();
                    self.open_picker(path);
                }
                Some(PickerEntry::Recording { path, .. }) => {
                    self.overlay = None;
                    self.scan_generation.fetch_add(1, Ordering::Relaxed);
                    self.open(&path);
                }
                None => {}
            },
            KeyCode::Char('r') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.picker_recursive = !p.recursive;
                let dir = p.dir.clone();
                self.open_picker(dir);
            }
            KeyCode::Char('b') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.picker_valid_only = !p.valid_only;
                let dir = p.dir.clone();
                self.open_picker(dir);
            }
            KeyCode::Backspace if p.query.is_empty() => {
                if let Some(parent) = p.dir.parent().map(Path::to_path_buf) {
                    self.open_picker(parent);
                }
            }
            KeyCode::Backspace => {
                p.query.pop();
                p.refilter();
            }
            KeyCode::Char(c) if typing => {
                p.query.push(c);
                p.selected = 0;
                p.refilter();
            }
            _ => {
                // Allow closing the picker with its own key (e.g. Ctrl+p).
                if self.keymap.action(&key) == Some(Action::Open) {
                    self.overlay = None;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moved_stays_within_the_list() {
        assert_eq!(moved(0, JUMP, 50), 10);
        assert_eq!(moved(20, -JUMP, 50), 10);
        assert_eq!(moved(45, JUMP, 50), 49);
        assert_eq!(moved(3, -JUMP, 50), 0);
        assert_eq!(moved(7, isize::MIN, 50), 0);
        assert_eq!(moved(7, isize::MAX, 50), 49);
        assert_eq!(moved(0, JUMP, 0), 0);
        assert_eq!(moved(0, isize::MAX, 0), 0);
    }

    #[test]
    fn step_covers_the_movement_actions_only() {
        assert_eq!(step(Action::Up), Some(-1));
        assert_eq!(step(Action::Down), Some(1));
        assert_eq!(step(Action::JumpUp), Some(-JUMP));
        assert_eq!(step(Action::JumpDown), Some(JUMP));
        assert_eq!(step(Action::First), Some(isize::MIN));
        assert_eq!(step(Action::Last), Some(isize::MAX));
        assert_eq!(step(Action::ScrollDown), None);
    }
}
