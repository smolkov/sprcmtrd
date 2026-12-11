//! File picker overlay.

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Row, Table, TableState};

use super::{centered, overlay_block};
use crate::tui::app::App;
use crate::tui::theme::Theme;
use crate::view::query::{Field, Query};
use crate::view::{Picker, PickerEntry};

const SPINNER: [char; 4] = ['◐', '◓', '◑', '◒'];

pub fn render(f: &mut Frame, area: Rect, app: &App, p: &Picker) {
    let theme = &app.theme;
    let mode = if p.recursive {
        "with subdirectories"
    } else {
        "this directory only"
    };
    let shown = if p.valid_only { " · valid only" } else { "" };
    // Modes before the directory, so a long path can't push them out.
    let title = format!("Open recording · {mode}{shown} · {}", p.dir.display());
    let inner = overlay_block(f, centered(area, 85, 75), app, &title);
    let [input, list, bottom] =
        Layout::vertical([Constraint::Length(2), Constraint::Min(0), Constraint::Length(1)]).areas(inner);

    let mut input_line = vec![
        Span::styled("› ", theme.accent()),
        Span::raw(p.query.clone()),
        Span::styled("▏", theme.accent()),
    ];
    if p.scanning {
        input_line.push(Span::styled(
            format!("  {} scanning", SPINNER[app.frame % SPINNER.len()]),
            theme.muted(),
        ));
    }
    f.render_widget(Paragraph::new(Line::from(input_line)), input);

    let total = p.filtered.len();
    let empty = total == 0;
    // A column for the scrollbar when the rows don't fit.
    let scrolls = total > list.height as usize && list.height > 0;
    let (list, track) = if scrolls {
        let [list, track] = Layout::horizontal([Constraint::Min(0), Constraint::Length(1)]).areas(list);
        (list, Some(track))
    } else {
        (list, None)
    };
    // Only the rows in view: there can be thousands. The selected one is the
    // last of them when it is further down.
    let height = list.height as usize;
    let offset = (p.selected + 1).saturating_sub(height).min(p.selected);
    let in_view = p.filtered.iter().skip(offset).take(height);
    let rows: Vec<Row> = in_view.map(|&i| row(theme, p.parsed(), &p.entries[i])).collect();
    let table = Table::new(
        rows,
        [
            Constraint::Percentage(45),
            Constraint::Percentage(25),
            Constraint::Length(19),
            Constraint::Length(9),
        ],
    )
    .row_highlight_style(theme.selection());
    let mut state = TableState::default().with_selected((!empty).then_some(p.selected - offset));
    f.render_stateful_widget(table, list, &mut state);
    if let Some(track) = track {
        super::scrollbar(f, track, (total, height, offset), theme, true);
    }

    // The keys of the picker are its own: say how to get to the settings.
    let hint = "Ctrl+e settings";
    let hint_width = if bottom.width >= 60 { hint.len() as u16 + 1 } else { 0 };
    let [bottom, corner] = Layout::horizontal([Constraint::Min(0), Constraint::Length(hint_width)]).areas(bottom);
    f.render_widget(
        Paragraph::new(Line::styled(hint, theme.muted())).alignment(Alignment::Right),
        corner,
    );

    let message = if let Some(e) = &p.error {
        Line::styled(e.clone(), theme.error())
    } else if empty && !p.scanning {
        let what = if p.valid_only {
            "valid COMTRADE recordings"
        } else {
            "COMTRADE recordings"
        };
        Line::styled(
            if p.recursive {
                format!("no {what} here or in subdirectories")
            } else {
                format!("no {what} here (Ctrl+r searches subdirectories)")
            },
            theme.muted(),
        )
    } else {
        // The selected entry's position; the number found when a filter
        // hides some.
        let position = format!("{} / {}", p.selected + 1, p.filtered.len());
        let text = if p.entries.is_empty() {
            "0 entries".to_owned()
        } else if p.filtered.is_empty() {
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
        Line::styled(text + &reasons.collect::<String>(), theme.muted())
    };
    f.render_widget(Paragraph::new(message), bottom);
}

/// The table row of `entry`, with the text matching `query` highlighted.
fn row(theme: &Theme, query: &Query, entry: &PickerEntry) -> Row<'static> {
    let fields = entry.fields();
    let cell = |before: &'static str, text: &str, field: Field, style: Style, matched: Style| {
        let mut spans = vec![Span::styled(before, style)];
        let mut end = 0;
        for r in query.highlights(fields, field) {
            spans.push(Span::styled(text[end..r.start].to_owned(), style));
            spans.push(Span::styled(text[r.clone()].to_owned(), matched));
            end = r.end;
        }
        spans.push(Span::styled(text[end..].to_owned(), style));
        Line::from(spans)
    };
    let (plain, matched) = (Style::new(), theme.matched());
    match entry {
        PickerEntry::Dir { name, .. } => {
            // Already in the accent.
            let matched = matched.add_modifier(Modifier::UNDERLINED);
            Row::new([cell("▸ ", name, Field::Name, theme.accent(), matched)])
        }
        PickerEntry::Recording { name, details, .. } => {
            let name = cell("  ", name, Field::Name, plain, matched);
            match details {
                Ok((station, start, a, d)) => Row::new([
                    name,
                    cell("", station, Field::Station, plain, matched),
                    cell("", start, Field::Date, theme.muted(), matched),
                    Line::styled(format!("{a}A {d}D"), theme.muted()),
                ]),
                Err(e) => Row::new([name, Line::styled(e.clone(), theme.error())]),
            }
        }
    }
}
