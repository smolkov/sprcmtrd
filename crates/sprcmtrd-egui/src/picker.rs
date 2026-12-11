//! The file picker: browses directories and searches their recordings, as in
//! the terminal viewer.

use std::path::{Path, PathBuf};

use eframe::egui::text::LayoutJob;
use eframe::egui::{
    self, Align2, Color32, FontId, Key, Modifiers, Rect, Role, Sense, Stroke, TextFormat, WidgetInfo, pos2, vec2,
};
use sprcmtrd_core::view::query::{Field, Query};
use sprcmtrd_core::view::viewer::moved;
use sprcmtrd_core::view::{Picker, PickerEntry};

use crate::keys;
use crate::load::Loader;
use crate::style::Style;

/// Height of a row of the list.
const ROW: f32 = 22.0;
/// Rows moved by one jump.
const JUMP: isize = 10;

/// The file picker window.
pub struct PickerWindow {
    picker: Option<Picker>,
    /// Subdirectories are searched too (kept for the next directory).
    recursive: bool,
    /// Only valid recordings are listed (kept for the next directory).
    valid_only: bool,
    /// The list scrolls to the selected entry.
    follow: bool,
}

/// What a key does in the picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    Close,
    Select(isize),
    Open,
    Parent,
    Recursive,
    ValidOnly,
    Themes,
}

fn command(key: Key, modifiers: Modifiers, empty: bool) -> Option<Command> {
    let ctrl = modifiers.ctrl || modifiers.command;
    match key {
        Key::Escape => Some(Command::Close),
        Key::P if ctrl => Some(Command::Close),
        Key::ArrowUp => Some(Command::Select(if ctrl { -JUMP } else { -1 })),
        Key::ArrowDown => Some(Command::Select(if ctrl { JUMP } else { 1 })),
        Key::PageUp => Some(Command::Select(-JUMP)),
        Key::PageDown => Some(Command::Select(JUMP)),
        Key::Home => Some(Command::Select(isize::MIN)),
        Key::End => Some(Command::Select(isize::MAX)),
        Key::Enter => Some(Command::Open),
        Key::R if ctrl => Some(Command::Recursive),
        Key::B if ctrl => Some(Command::ValidOnly),
        Key::E | Key::Comma if ctrl => Some(Command::Themes),
        Key::Backspace if empty => Some(Command::Parent),
        _ => None,
    }
}

/// What the rest of the window has to do for the picker.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Request {
    /// Open this recording.
    pub open: Option<PathBuf>,
    /// Show the themes.
    pub themes: bool,
}

impl Default for PickerWindow {
    fn default() -> Self {
        Self {
            picker: None,
            recursive: true,
            valid_only: false,
            follow: false,
        }
    }
}

impl PickerWindow {
    /// Whether it is shown.
    pub fn is_open(&self) -> bool {
        self.picker.is_some()
    }

    /// Opens it in `dir`, with the query when it is open there already.
    pub fn open(&mut self, dir: &Path, loader: &mut Loader) {
        let dir = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
        let query = match &self.picker {
            Some(p) if p.dir == dir => p.query.clone(),
            _ => String::new(),
        };
        let number = loader.scan(&dir, self.recursive, self.valid_only);
        self.picker = Some(Picker::new(dir, query, self.recursive, self.valid_only, number));
        self.follow = true;
    }

    /// Closes it and stops its scan.
    pub fn close(&mut self, loader: &mut Loader) {
        self.picker = None;
        loader.stop_scan();
    }

    /// Adds an entry found by scan `number`.
    pub fn push(&mut self, number: u64, entry: PickerEntry) {
        if let Some(p) = self.picker.as_mut().filter(|p| p.generation == number) {
            p.push(entry);
        }
    }

    /// Scan `number` ended.
    pub fn done(&mut self, number: u64, error: Option<String>) {
        if let Some(p) = self.picker.as_mut().filter(|p| p.generation == number) {
            p.scanning = false;
            if error.is_some() {
                p.error = error;
            }
        }
    }

    /// Draws it, if it is open.
    pub fn show(&mut self, ctx: &egui::Context, loader: &mut Loader, style: &Style) -> Request {
        let mut request = Request::default();
        let Some(empty) = self.picker.as_ref().map(|p| p.query.is_empty()) else {
            return request;
        };
        let mut commands = keys::take(ctx, |key, modifiers| command(key, modifiers, empty));

        let mut shown = true;
        let size = ctx.content_rect().size();
        egui::Window::new("Open recording")
            .open(&mut shown)
            .collapsible(false)
            .default_size(vec2((size.x * 0.85).min(1100.0), size.y * 0.75))
            .default_pos(pos2((size.x - (size.x * 0.85).min(1100.0)) / 2.0, size.y * 0.1))
            .show(ctx, |ui| commands.extend(self.contents(ui, style)));
        if !shown {
            commands.push(Command::Close);
        }
        for c in commands {
            self.run(c, loader, &mut request);
        }
        request
    }

    fn run(&mut self, command: Command, loader: &mut Loader, request: &mut Request) {
        let Some(p) = &mut self.picker else {
            return;
        };
        match command {
            Command::Close => self.close(loader),
            Command::Select(by) => {
                p.select(moved(p.selected, by, p.filtered.len()));
                self.follow = true;
            }
            Command::Open => match p.current().cloned() {
                Some(PickerEntry::Dir { path, .. }) => {
                    p.query.clear();
                    self.open(&path, loader);
                }
                Some(PickerEntry::Recording { path, .. }) => {
                    self.close(loader);
                    request.open = Some(path);
                }
                None => {}
            },
            Command::Parent => {
                if let Some(parent) = p.dir.parent().map(Path::to_path_buf) {
                    self.open(&parent, loader);
                }
            }
            Command::Recursive => {
                self.recursive = !self.recursive;
                self.rescan(loader);
            }
            Command::ValidOnly => {
                self.valid_only = !self.valid_only;
                self.rescan(loader);
            }
            Command::Themes => request.themes = true,
        }
    }

    fn rescan(&mut self, loader: &mut Loader) {
        if let Some(dir) = self.picker.as_ref().map(|p| p.dir.clone()) {
            self.open(&dir, loader);
        }
    }

    fn contents(&mut self, ui: &mut egui::Ui, style: &Style) -> Vec<Command> {
        let mut commands = Vec::new();
        let Some(p) = &mut self.picker else {
            return commands;
        };
        ui.horizontal(|ui| {
            if ui
                .button("Parent")
                .on_hover_text("To the parent directory (Backspace)")
                .clicked()
            {
                commands.push(Command::Parent);
            }
            let (mut recursive, mut valid_only) = (p.recursive, p.valid_only);
            if ui
                .checkbox(&mut recursive, "Subdirectories")
                .on_hover_text("Search all subdirectories (Ctrl+R)")
                .clicked()
            {
                commands.push(Command::Recursive);
            }
            if ui
                .checkbox(&mut valid_only, "Valid only")
                .on_hover_text("Only recordings that load completely (Ctrl+B)")
                .clicked()
            {
                commands.push(Command::ValidOnly);
            }
            ui.add(egui::Label::new(p.dir.display().to_string()).truncate());
        });
        let search = ui.add(
            egui::TextEdit::singleline(&mut p.query)
                .id_salt("search")
                .hint_text("Search: words, \"several words\", station:north, or / and a regular expression")
                .desired_width(f32::INFINITY),
        );
        if !search.has_focus() {
            search.request_focus();
        }
        if search.changed() {
            p.refilter();
            self.follow = true;
        }
        ui.add_space(4.0);

        let bottom = ui.spacing().interact_size.y + 4.0;
        let height = (ui.available_height() - bottom).max(ROW * 3.0);
        let follow = std::mem::take(&mut self.follow);
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .max_height(height)
            .show_viewport(ui, |ui, viewport| {
                ui.set_height(p.filtered.len() as f32 * ROW);
                let top = ui.max_rect().top();
                let rect_of = |k: usize| {
                    Rect::from_x_y_ranges(
                        ui.max_rect().x_range(),
                        top + k as f32 * ROW..=top + (k + 1) as f32 * ROW,
                    )
                };
                if follow {
                    ui.scroll_to_rect(rect_of(p.selected), None);
                }
                let rects: Vec<(usize, Rect)> = {
                    let first = (viewport.top() / ROW).floor().max(0.0) as usize;
                    let last = (viewport.bottom() / ROW).ceil().max(0.0) as usize;
                    (first..last.min(p.filtered.len())).map(|k| (k, rect_of(k))).collect()
                };
                // Only the rows in view: there can be thousands.
                for (k, rect) in rects {
                    let entry = &p.entries[p.filtered[k]];
                    let id = ui.scope_id().with(("entry", k));
                    let response = ui.interact(rect, id, Sense::click());
                    let selected = k == p.selected;
                    response.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, entry.name()));
                    row(ui, rect, p.parsed(), entry, (selected, response.hovered()), style);
                    if response.clicked() {
                        p.select(k);
                    }
                    if response.double_clicked() {
                        commands.push(Command::Open);
                    }
                }
            });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if p.scanning {
                ui.spinner();
            }
            let color = if p.error.is_some() { style.error } else { style.muted };
            ui.colored_label(color, status(p));
        });
        commands
    }
}

/// The line below the list.
fn status(p: &Picker) -> String {
    if let Some(e) = &p.error {
        return e.clone();
    }
    if p.entries.is_empty() {
        let what = if p.valid_only {
            "valid COMTRADE recordings"
        } else {
            "COMTRADE recordings"
        };
        return match (p.scanning, p.recursive) {
            (true, _) => "scanning".to_owned(),
            (false, true) => format!("no {what} here or in subdirectories"),
            (false, false) => format!("no {what} here"),
        };
    }
    let position = format!("{} / {}", p.selected + 1, p.filtered.len());
    let text = if p.filtered.is_empty() {
        format!("none of {} entries match", p.entries.len())
    } else if p.only_similar() {
        format!("no exact match · {} similar", p.filtered.len())
    } else if p.filtered.len() == p.entries.len() {
        format!("{position} entries")
    } else {
        format!("{position} · {} entries", p.entries.len())
    };
    // What matched where the row doesn't show it.
    let reasons = p.current().map(|e| p.parsed().reasons(e.fields())).unwrap_or_default();
    let reasons = reasons
        .iter()
        .map(|(field, what)| format!(" · {}: {what}", field.label()));
    text + &reasons.collect::<String>()
}

/// Draws a row of the list, with the text matching `query` highlighted.
fn row(
    ui: &egui::Ui,
    rect: Rect,
    query: &Query,
    entry: &PickerEntry,
    (selected, hovered): (bool, bool),
    style: &Style,
) {
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, 2.0, style.selection);
    } else if hovered {
        painter.rect_filled(rect, 2.0, style.grid());
    }
    let w = rect.width();
    // The columns: name, station, start, channels.
    let starts = [0.0, 0.45 * w, 0.70 * w, 0.88 * w, w];
    let cell = |column: usize, to: usize, job: LayoutJob| {
        let xs = rect.left() + starts[column] + 4.0..=rect.left() + starts[to] - 4.0;
        let area = Rect::from_x_y_ranges(xs, rect.y_range());
        let painter = painter.with_clip_rect(area.intersect(ui.clip_rect()));
        let galley = painter.layout_job(job);
        let at = Align2::LEFT_CENTER.anchor_size(pos2(area.left(), area.center().y), galley.size());
        painter.galley(at.min, galley, style.text);
    };
    let marked = |text: &str, field: Field, color: Color32| highlighted(query, entry, text, field, color, style);
    match entry {
        PickerEntry::Dir { name, .. } => cell(0, 4, marked(name, Field::Name, style.accent)),
        PickerEntry::Recording { name, details, .. } => {
            cell(0, 1, marked(name, Field::Name, style.text));
            match details {
                Ok((station, start, analog, binary)) => {
                    cell(1, 2, marked(station, Field::Station, style.text));
                    cell(2, 3, marked(start, Field::Date, style.muted));
                    cell(3, 4, plain(&format!("{analog}A {binary}D"), style.muted));
                }
                Err(e) => cell(1, 4, plain(e, style.error)),
            }
        }
    }
}

fn format(color: Color32) -> TextFormat {
    TextFormat::simple(FontId::proportional(13.0), color)
}

fn plain(text: &str, color: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.append(text, 0.0, format(color));
    job
}

/// `text` with the parts that match `query` in the accent and underlined, so
/// they show in a directory too, which is in the accent already.
fn highlighted(
    query: &Query,
    entry: &PickerEntry,
    text: &str,
    field: Field,
    color: Color32,
    style: &Style,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    let mut end = 0;
    for r in query.highlights(entry.fields(), field) {
        job.append(&text[end..r.start], 0.0, format(color));
        let mut matched = format(style.accent);
        matched.underline = Stroke::new(1.0, style.accent);
        job.append(&text[r.clone()], 0.0, matched);
        end = r.end;
    }
    job.append(&text[end..], 0.0, format(color));
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_are_text_and_ctrl_makes_commands() {
        assert_eq!(command(Key::R, Modifiers::NONE, true), None);
        assert_eq!(command(Key::R, Modifiers::CTRL, true), Some(Command::Recursive));
        assert_eq!(command(Key::Backspace, Modifiers::NONE, false), None);
        assert_eq!(command(Key::Backspace, Modifiers::NONE, true), Some(Command::Parent));
        assert_eq!(
            command(Key::ArrowDown, Modifiers::CTRL, true),
            Some(Command::Select(JUMP))
        );
    }

    #[test]
    fn status_says_what_is_listed() {
        let mut p = Picker::new("/".into(), String::new(), true, false, 1);
        assert_eq!(status(&p), "scanning");
        p.scanning = false;
        assert!(status(&p).contains("or in subdirectories"));
        for name in ["a.cfg", "b.cfg"] {
            p.push(PickerEntry::recording(name.into(), name.into(), Err("bad".into())));
        }
        assert_eq!(status(&p), "1 / 2 entries");
        p.query = "b.cfg".into();
        p.refilter();
        assert_eq!(status(&p), "1 / 1 · 2 entries");
        p.query = "x".into();
        p.refilter();
        assert_eq!(status(&p), "none of 2 entries match");
    }
}
