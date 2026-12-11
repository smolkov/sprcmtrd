//! Recording information overlay (same content as the `info` command).

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::Line;

use super::{centered, overlay_block, scrolled_text};
use crate::format::sections;
use crate::tui::app::App;

pub fn render(f: &mut Frame, area: Rect, app: &App, scroll: u16) {
    let inner = overlay_block(f, centered(area, 85, 85), app, "Recording info");
    let Some(rec) = &app.recording else {
        return;
    };
    let mut lines: Vec<Line<'static>> = Vec::new();
    for (title, body) in sections(&rec.data) {
        if let Some(t) = title {
            lines.push(Line::raw(""));
            lines.push(Line::styled(t.to_owned(), app.theme.accent()));
        }
        lines.extend(body.lines().map(|l| Line::raw(l.to_owned())));
    }
    scrolled_text(f, inner, app, lines, scroll);
}
