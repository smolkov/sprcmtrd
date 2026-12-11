//! Rendering of the TUI layout and overlays.

mod channels;
mod config;
mod filepicker;
mod footer;
mod header;
mod help;
mod impedance;
mod info;
mod phasors;
mod plot;
mod time_axis;

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::widgets::{Block, Clear, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState, Wrap};

use super::app::{App, Overlay};
use super::theme::Theme;

/// Smallest supported terminal size.
pub const MIN_SIZE: (u16, u16) = (80, 24);
/// Width from which the big header banner is shown.
const BIG_HEADER_WIDTH: u16 = 100;

/// Draws the whole screen.
pub fn draw(f: &mut Frame, app: &App) {
    let area = f.area();
    f.render_widget(Block::new().style(app.theme.base()), area);

    if area.width < MIN_SIZE.0 || area.height < MIN_SIZE.1 {
        let text = format!(
            "Terminal too small: {}×{}\nneeds at least {}×{}",
            area.width, area.height, MIN_SIZE.0, MIN_SIZE.1
        );
        let y = area.height / 2;
        let msg = Rect {
            y: area.y + y.saturating_sub(1),
            height: 2.min(area.height),
            ..area
        };
        f.render_widget(
            Paragraph::new(text)
                .alignment(Alignment::Center)
                .style(app.theme.warning()),
            msg,
        );
        return;
    }

    let header_height = if area.width >= BIG_HEADER_WIDTH { 3 } else { 1 };
    let [header_area, body, footer_area] = Layout::vertical([
        Constraint::Length(header_height),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(area);

    header::render(f, header_area, app);
    match (&app.recording, app.sidebar) {
        (Some(rec), true) => {
            let width = channels::width(rec).min(body.width / 3);
            let [side, main] = Layout::horizontal([Constraint::Length(width), Constraint::Min(0)]).areas(body);
            channels::render(f, side, app);
            plot::render(f, main, app);
        }
        _ => plot::render(f, body, app),
    }
    footer::render(f, footer_area, app);

    match &app.overlay {
        Some(Overlay::Help { scroll }) => help::render(f, area, app, *scroll),
        Some(Overlay::Info { scroll }) => info::render(f, area, app, *scroll),
        Some(Overlay::Phasors { scroll }) => phasors::render(f, area, app, *scroll),
        Some(Overlay::Picker(p)) => filepicker::render(f, area, app, p),
        Some(Overlay::Config(state)) => config::render(f, area, app, state),
        None => {}
    }
}

/// A rectangle of `width_pct` × `height_pct` percent centered in `area`.
fn centered(area: Rect, width_pct: u16, height_pct: u16) -> Rect {
    let width = area.width * width_pct / 100;
    let height = area.height * height_pct / 100;
    Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    }
}

/// A vertical scrollbar in `track` for `total` rows of which `viewport`
/// are shown from row `offset`: track `│` in the border style, thumb in the
/// accent (ratatui's `█`, so it shows without colors too), no arrows.
fn scrollbar(
    f: &mut Frame,
    track: Rect,
    (total, viewport, offset): (usize, usize, usize),
    theme: &Theme,
    focused: bool,
) {
    let mut state = ScrollbarState::new(total.saturating_sub(viewport) + 1)
        .position(offset)
        .viewport_content_length(viewport);
    let bar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
        .begin_symbol(None)
        .end_symbol(None)
        .track_symbol(Some(ratatui::symbols::line::VERTICAL))
        .track_style(theme.border(focused))
        .thumb_style(theme.accent());
    f.render_stateful_widget(bar, track, &mut state);
}

/// Draws an overlay frame (cleared background, bordered block) and returns its inner area.
fn overlay_block(f: &mut Frame, area: Rect, app: &App, title: &str) -> Rect {
    f.render_widget(Clear, area);
    let block = app
        .theme
        .block()
        .title(format!(" {title} "))
        .title_style(app.theme.title(true))
        .border_style(app.theme.border(true))
        .style(app.theme.base());
    let inner = block.inner(area);
    f.render_widget(block, area);
    inner
}

/// Renders scrollable text lines; the scroll offset is clamped to the content.
fn scrolled_text(f: &mut Frame, area: Rect, app: &App, lines: Vec<ratatui::text::Line<'static>>, scroll: u16) {
    let max = (lines.len() as u16).saturating_sub(area.height);
    app.overlay_scroll_max.set(max);
    f.render_widget(
        Paragraph::new(lines)
            .style(app.theme.base())
            .wrap(Wrap { trim: false })
            .scroll((scroll.min(max), 0)),
        area,
    );
}

#[cfg(test)]
mod tests {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::buffer::Buffer;

    use super::*;
    use crate::args::{GlobalOpts, ThemeChoice};
    use crate::comtrade::Comtrade;
    use crate::context::Context;

    fn app() -> App {
        app_with_config(None)
    }

    /// Test app; `config_path` is where the configuration overlay saves.
    fn app_with_config(config_path: Option<std::path::PathBuf>) -> App {
        try_app("dark", true, config_path).unwrap()
    }

    /// Test app with `theme`, colors on unless `no_color`; user themes are in
    /// `themes/` next to `config_path`.
    fn try_app(theme: &str, no_color: bool, config_path: Option<std::path::PathBuf>) -> anyhow::Result<App> {
        let ctx = Context {
            global: GlobalOpts {
                theme: Some(ThemeChoice::named(theme)),
                secondary: false,
                no_color,
                verbose: 0,
            },
            config: Default::default(),
            config_path,
        };
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let mut app = App::new(&ctx, tx)?;
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/fault_1999.cfg");
        app.set_recording(Comtrade::open(path).unwrap());
        Ok(app)
    }

    fn render(app: &App, w: u16, h: u16) -> String {
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| draw(f, app)).unwrap();
        text(t.backend().buffer())
    }

    fn text(buf: &Buffer) -> String {
        let mut s = String::new();
        for y in 0..buf.area.height {
            for x in 0..buf.area.width {
                s.push_str(buf[(x, y)].symbol());
            }
            s.push('\n');
        }
        s
    }

    #[test]
    fn renders_main_layout() {
        let screen = render(&app(), 110, 30);
        if std::env::var_os("SHOW_SCREEN").is_some() {
            println!("{screen}");
        }
        assert!(screen.contains("fault_1999.cfg"));
        assert!(screen.contains("Channels"));
        assert!(screen.contains("IA [A]"));
        assert!(screen.contains("TRIP"));
        assert!(screen.contains("quit"));
    }

    #[test]
    fn renders_overlays_and_small_terminal() {
        let mut app = app();
        app.on_key(KeyEvent::new(KeyCode::Char('i'), KeyModifiers::NONE));
        let screen = render(&app, 100, 30);
        assert!(screen.contains("Recording info"));
        assert!(screen.contains("SUBSTATION A"));
        app.on_key(KeyEvent::new(KeyCode::Char('?'), KeyModifiers::SHIFT));
        let help = render(&app, 100, 50);
        assert!(help.contains("Next color theme"), "{help}");
        // The nine harmonic order keys share one line.
        assert!(
            help.lines()
                .any(|l| l.contains("1 … 9 ") && l.contains("Harmonics view: show / hide order 1 … 9")),
            "{help}"
        );
        assert!(!help.contains("order 2"), "{help}");
        assert!(render(&app, 60, 20).contains("Terminal too small"));
    }

    #[test]
    fn phasors_overlay_follows_the_cursor() {
        use crate::tui::app::Overlay;

        let mut app = app();
        press(&mut app, KeyCode::Char('P'), KeyModifiers::SHIFT);
        assert!(matches!(app.overlay, Some(Overlay::Phasors { .. })));
        let screen = render(&app, 110, 40);
        if std::env::var_os("SHOW_SCREEN").is_some() {
            println!("{screen}");
        }
        for text in [
            "Phasors at ",
            "1 cycle at 50.000 Hz · angles to IA · primary",
            "Fundamental",
            "Symmetrical components",
            "IA IB IC",
            "Harmonics in % of the fundamental",
            "THD 2–",
        ] {
            assert!(screen.contains(text), "{text}\n{screen}");
        }
        // The diagram is drawn with braille dots.
        assert!(
            screen.chars().any(|c| ('\u{2801}'..='\u{28ff}').contains(&c)),
            "{screen}"
        );
        // The smallest terminal still has room for the diagram and the text.
        let small = render(&app, 80, 24);
        assert!(small.contains("Fundamental"), "{small}");

        // ← / → move the cursor with the overlay open; ↓ scrolls it.
        let before = app.recording.as_ref().unwrap().cursor;
        press(&mut app, KeyCode::Right, KeyModifiers::NONE);
        assert!(matches!(app.overlay, Some(Overlay::Phasors { .. })));
        assert!(app.recording.as_ref().unwrap().cursor > before);
        render(&app, 80, 24);
        press(&mut app, KeyCode::Down, KeyModifiers::NONE);
        assert_eq!(overlay_scroll(&app), 1.min(app.overlay_scroll_max.get()));
        press(&mut app, KeyCode::Char('P'), KeyModifiers::SHIFT);
        assert!(app.overlay.is_none());
        press(&mut app, KeyCode::Char('P'), KeyModifiers::SHIFT);
        press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
        assert!(app.overlay.is_none());
        // `p` stays primary / secondary.
        press(&mut app, KeyCode::Char('p'), KeyModifiers::NONE);
        assert!(app.overlay.is_none());
    }

    #[test]
    fn phasors_overlay_needs_a_recording() {
        let ctx = Context {
            global: GlobalOpts {
                theme: Some(ThemeChoice::named("dark")),
                secondary: false,
                no_color: true,
                verbose: 0,
            },
            config: Default::default(),
            config_path: None,
        };
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let mut app = App::new(&ctx, tx).unwrap();
        press(&mut app, KeyCode::Char('P'), KeyModifiers::SHIFT);
        assert!(app.overlay.is_none());
        assert!(app.status.as_ref().unwrap().text.contains("no recording loaded"));
    }

    /// Second to last row: the time axis inside the plot border.
    fn axis_row(screen: &str) -> &str {
        let rows: Vec<&str> = screen.lines().collect();
        rows[rows.len() - 3]
    }

    #[test]
    fn time_axis_always_shows_cursor_time() {
        let mut app = app();
        // 2 kHz: one decimal shows every sample time exactly.
        assert!(axis_row(&render(&app, 110, 30)).contains("▲ 0.0 ms"));

        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        let rec = app.recording.as_ref().unwrap();
        assert!(rec.data.time().contains(&rec.cursor), "cursor snaps to a sample");
        assert!(axis_row(&render(&app, 110, 30)).contains("▲ 2.0 ms"));

        // At the right edge the label flips to the left of the marker.
        let last = *app.recording.as_ref().unwrap().data.time().last().unwrap();
        app.recording.as_mut().unwrap().cursor = last;
        assert!(
            axis_row(&render(&app, 110, 30))
                .trim_end_matches(['│', ' '])
                .ends_with("139.5 ms ▲")
        );

        // Zoomed in, the label stays visible on the narrowest supported terminal.
        for _ in 0..6 {
            app.on_key(KeyEvent::new(KeyCode::Char('+'), KeyModifiers::NONE));
        }
        assert!(axis_row(&render(&app, 80, 24)).contains("139.5 ms ▲"));
    }

    fn press(app: &mut App, code: KeyCode, mods: KeyModifiers) {
        app.on_key(KeyEvent::new(code, mods));
    }

    #[tokio::test]
    async fn config_overlay_opens_from_the_picker() {
        use crate::tui::app::Overlay;

        let dir = tempfile::tempdir().unwrap();
        let mut app = app_with_config(Some(dir.path().join("sprcmtrd/config.toml")));
        for key in ['e', ','] {
            app.open_picker(dir.path().to_path_buf());
            // `c` is text here, and the text stays.
            press(&mut app, KeyCode::Char('c'), KeyModifiers::NONE);
            press(&mut app, KeyCode::Char(key), KeyModifiers::CONTROL);
            assert!(matches!(app.overlay, Some(Overlay::Config(_))), "Ctrl+{key}");
            press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
            let Some(Overlay::Picker(p)) = &app.overlay else {
                panic!("not back in the picker");
            };
            assert_eq!((p.query.as_str(), p.dir.as_path()), ("c", dir.path()));
            // From the main view, closing leaves no picker behind.
            press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
            press(&mut app, KeyCode::Char('c'), KeyModifiers::NONE);
            press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
            assert!(app.overlay.is_none());
        }
    }

    #[test]
    fn config_overlay_creates_file_and_saves_changes() {
        use crate::config::AppConfig;
        use crate::tui::app::Overlay;
        use crate::tui::keys::{Action, BINDINGS};

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sprcmtrd/config.toml");
        let mut app = app_with_config(Some(path.clone()));

        // Ctrl+, opens it (terminals with the kitty keyboard protocol);
        // the missing file is created with the current settings.
        press(&mut app, KeyCode::Char(','), KeyModifiers::CONTROL);
        assert!(matches!(app.overlay, Some(Overlay::Config(_))));
        let saved = AppConfig::load_from(&path).unwrap();
        assert_eq!(saved.theme, Some(ThemeChoice::named("dark")));
        assert_eq!(saved.keys["quit"], ["q", "ctrl+c"]);
        let screen = render(&app, 100, 30);
        assert!(screen.contains("Configuration"));
        assert!(screen.contains("◀ dark ▶"));
        assert!(screen.contains("zoom_in"));

        // Theme row: Enter switches and saves.
        press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        assert_eq!(app.theme_name, "light");
        assert_eq!(
            AppConfig::load_from(&path).unwrap().theme,
            Some(ThemeChoice::named("light"))
        );
        // ← goes back.
        press(&mut app, KeyCode::Left, KeyModifiers::NONE);
        assert_eq!(app.theme_name, "dark");
        press(&mut app, KeyCode::Left, KeyModifiers::NONE);
        assert_eq!(app.theme_name, "tokyonight");
        assert!(render(&app, 100, 30).contains("◀ tokyonight ▶"));
        assert_eq!(
            AppConfig::load_from(&path).unwrap().theme,
            Some(ThemeChoice::named("tokyonight"))
        );
        press(&mut app, KeyCode::Right, KeyModifiers::NONE);
        assert_eq!(app.theme_name, "dark");

        // Rebind zoom_in to x (free).
        let row = 1 + BINDINGS.iter().position(|b| b.name == "zoom_in").unwrap();
        for _ in 0..row {
            press(&mut app, KeyCode::Down, KeyModifiers::NONE);
        }
        press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        assert!(render(&app, 100, 30).contains("press a key"));
        press(&mut app, KeyCode::Char('x'), KeyModifiers::NONE);
        let x = KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE);
        assert_eq!(app.keymap.action(&x), Some(Action::ZoomIn));
        assert_eq!(AppConfig::load_from(&path).unwrap().keys["zoom_in"], ["x"]);

        // A key used by another action is refused.
        press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        press(&mut app, KeyCode::Char('q'), KeyModifiers::NONE);
        assert!(render(&app, 100, 30).contains("already used by 'quit'"));
        assert_eq!(app.keymap.action(&x), Some(Action::ZoomIn));

        // Backspace restores the default.
        press(&mut app, KeyCode::Backspace, KeyModifiers::NONE);
        assert_eq!(AppConfig::load_from(&path).unwrap().keys["zoom_in"], ["+", "="]);

        // Esc closes; the saved file loads on the next start.
        press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
        assert!(app.overlay.is_none());
        let saved = AppConfig::load_from(&path).unwrap();
        crate::tui::keys::KeyMap::new(&saved.keys).unwrap();
    }

    #[test]
    fn config_overlay_fallback_key_without_config_dir() {
        let mut app = app();
        press(&mut app, KeyCode::Char('c'), KeyModifiers::NONE);
        press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        assert!(render(&app, 100, 30).contains("changes are not saved"));
    }

    #[test]
    fn named_themes_color_and_shape_the_blocks() {
        use ratatui::style::Color;

        let app = try_app("nord", false, None).unwrap();
        assert!(!app.theme.plain);
        let mut t = Terminal::new(TestBackend::new(110, 30)).unwrap();
        t.draw(|f| draw(f, &app)).unwrap();
        let buf = t.backend().buffer();
        let screen = text(buf);
        // Rounded borders; the focused sidebar's border in the accent color.
        assert!(screen.contains("╭ Channels"), "{screen}");
        let y = (0..buf.area.height).find(|&y| buf[(0, y)].symbol() == "╭").unwrap();
        let expected = if app.truecolor {
            Color::Rgb(0x88, 0xc0, 0xd0)
        } else {
            app.theme.accent
        };
        assert_eq!(buf[(0, y)].fg, expected);
        assert!(matches!(buf[(1, y + 1)].bg, Color::Rgb(..) | Color::Indexed(_)));

        // --no-color beats a named theme: no colors, plain borders.
        let plain = try_app("tokyonight", true, None).unwrap();
        assert!(plain.theme.plain);
        assert!(render(&plain, 110, 30).contains("┌ Channels"));

        let err = format!("{:#}", try_app("nordd", false, None).err().unwrap());
        assert!(err.contains("unknown theme 'nordd'"), "{err}");
    }

    #[test]
    fn theme_key_cycles_and_skips_broken_user_themes() {
        use crate::tui::app::StatusKind;

        let dir = tempfile::tempdir().unwrap();
        let themes = dir.path().join("themes");
        std::fs::create_dir_all(&themes).unwrap();
        // After the built-in ones by name: broken first, then a working one.
        std::fs::write(
            themes.join("a-broken.toml"),
            "kind = \"dark\"\n[colors]\nacent = \"red\"\n",
        )
        .unwrap();
        std::fs::write(themes.join("b-mine.toml"), "extends = \"nord\"\n").unwrap();
        let mut app = try_app("tokyonight", false, Some(dir.path().join("config.toml"))).unwrap();

        press(&mut app, KeyCode::Char('T'), KeyModifiers::SHIFT);
        assert_eq!(app.theme_name, "b-mine");
        let status = app.status.as_ref().unwrap();
        assert_eq!(status.kind, StatusKind::Error);
        assert!(status.text.contains("theme: b-mine · skipped") && status.text.contains("a-broken.toml"));
        press(&mut app, KeyCode::Char('T'), KeyModifiers::SHIFT);
        assert_eq!(app.theme_name, "dark");
        assert_eq!(app.status.as_ref().unwrap().text, "theme: dark");
        assert!(!app.theme.plain);

        // The broken one is an error when chosen at startup.
        let err = try_app("a-broken", false, Some(dir.path().join("config.toml")))
            .err()
            .unwrap();
        assert!(format!("{err:#}").contains("acent"));
    }

    /// The buffer cell where `needle` starts (single-width text only).
    fn cell_of(buf: &Buffer, needle: &str) -> (u16, u16) {
        for y in 0..buf.area.height {
            let row: Vec<&str> = (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect();
            let text = row.concat();
            if let Some(i) = text.find(needle) {
                return (text[..i].chars().count() as u16, y);
            }
        }
        panic!("{needle} not drawn:\n{}", text(buf));
    }

    #[test]
    fn view_tabs_shorten_to_fit() {
        let mut app = app();
        let full = render(&app, 110, 30);
        assert!(
            full.contains("┌ [w Plot] │ r RMS │ f Harmonics │ z Impedance ┃ g Group ─"),
            "{full}"
        );
        press(&mut app, KeyCode::Char('f'), KeyModifiers::NONE);
        let at = |w: u16| {
            let screen = render(&app, w, 24);
            screen.lines().find(|l| l.contains("┌ Channels")).unwrap().to_owned()
        };
        // Keys first, then the inactive names, then the orders not shown,
        // then the other tabs; the current view's name always stays.
        assert!(at(160).contains("┌ w Plot │ r RMS │ [f Harmonics] │ z Impedance ┃ g Group · [1] 2 3"));
        assert!(at(150).contains("┌ Plot │ RMS │ [Harmonics] │ Impedance ┃ Group · [1] 2 3"));
        assert!(at(120).contains("┌ w r [Harmonics] z ┃ g · [1] 2 3 4 5 6 7 8 9 · channels"));
        assert!(at(100).contains("┌ w r [Harmonics] z ┃ g · 1 · channels"));
        let tiny = at(90);
        assert!(tiny.contains("┌ Harmonics 1 · channels 1–3 of 7 ─"), "{tiny}");
        assert!(!tiny.contains("[Harmonics]"), "{tiny}");
    }

    #[test]
    fn view_tabs_mark_views_that_cant_open() {
        use ratatui::style::Modifier;

        // No line frequency: RMS, harmonics and impedance crossed out.
        let app = app_with_sine(0.0, 0.0);
        let mut t = Terminal::new(TestBackend::new(110, 30)).unwrap();
        t.draw(|f| draw(f, &app)).unwrap();
        let buf = t.backend().buffer();
        for name in ["RMS", "Harmonics", "Impedance"] {
            let (x, y) = cell_of(buf, &format!(" {name} "));
            assert!(buf[(x + 1, y)].modifier.contains(Modifier::CROSSED_OUT), "{name}");
        }
        let (x, y) = cell_of(buf, "[w Plot]");
        assert!(!buf[(x + 3, y)].modifier.contains(Modifier::CROSSED_OUT));
        assert!(buf[(x + 3, y)].modifier.contains(Modifier::BOLD));

        // fault_1999 has a line frequency but no voltage group: only the
        // impedance view is crossed out.
        let app = super::tests::app();
        let mut t = Terminal::new(TestBackend::new(110, 30)).unwrap();
        t.draw(|f| draw(f, &app)).unwrap();
        let buf = t.backend().buffer();
        let (x, y) = cell_of(buf, " RMS ");
        assert!(!buf[(x + 1, y)].modifier.contains(Modifier::CROSSED_OUT));
        let (x, y) = cell_of(buf, " Impedance ");
        assert!(buf[(x + 1, y)].modifier.contains(Modifier::CROSSED_OUT));
    }

    #[test]
    fn waveform_and_next_view_keys() {
        use crate::view::PlotView;

        // w from every view.
        let mut app = app_with_loops();
        for key in ['r', 'f', 'z'] {
            press(&mut app, KeyCode::Char(key), KeyModifiers::NONE);
            assert_ne!(app.plot_view, PlotView::Waveform, "{key}");
            press(&mut app, KeyCode::Char('w'), KeyModifiers::NONE);
            assert_eq!(app.plot_view, PlotView::Waveform, "{key}");
        }

        // v goes through all views and wraps to the waveform.
        let mut seen = Vec::new();
        for _ in 0..4 {
            press(&mut app, KeyCode::Char('v'), KeyModifiers::NONE);
            seen.push(app.plot_view);
        }
        assert_eq!(
            seen,
            [
                PlotView::Rms,
                PlotView::Harmonics,
                PlotView::Impedance,
                PlotView::Waveform
            ]
        );

        // fault_1999 has no voltage group: v skips the impedance view.
        let mut app = super::tests::app();
        let mut seen = Vec::new();
        for _ in 0..3 {
            press(&mut app, KeyCode::Char('v'), KeyModifiers::NONE);
            seen.push(app.plot_view);
        }
        assert_eq!(seen, [PlotView::Rms, PlotView::Harmonics, PlotView::Waveform]);

        // Without a line frequency only the waveform is left.
        let mut app = app_with_sine(0.0, 0.0);
        press(&mut app, KeyCode::Char('v'), KeyModifiers::NONE);
        assert_eq!(app.plot_view, PlotView::Waveform);
    }

    #[test]
    fn view_tabs_show_rebound_keys() {
        use crate::tui::keys::{Action, KeySpec};

        let mut app = app();
        app.keymap.set(Action::RmsView, vec![KeySpec::parse("x").unwrap()]);
        app.keymap
            .set(Action::GroupView, vec![KeySpec::parse("ctrl+g").unwrap()]);
        let screen = render(&app, 120, 30);
        assert!(screen.contains("│ x RMS │"), "{screen}");
        assert!(screen.contains("┃ Ctrl+g Group"), "{screen}");
    }

    #[test]
    fn group_toggle_in_the_title() {
        use ratatui::style::Modifier;

        let mut app = app_with_loops();
        let off = render(&app, 150, 32);
        assert!(off.contains("┃ g Group"), "{off}");
        press(&mut app, KeyCode::Char('g'), KeyModifiers::NONE);
        let on = render(&app, 150, 32);
        assert!(on.contains("┃ [g Group] "), "{on}");
        assert!(!on.contains("grouped ·"), "{on}");

        // Crossed out in the impedance view, where grouping doesn't apply.
        press(&mut app, KeyCode::Char('z'), KeyModifiers::NONE);
        let mut t = Terminal::new(TestBackend::new(170, 40)).unwrap();
        t.draw(|f| draw(f, &app)).unwrap();
        let buf = t.backend().buffer();
        let (x, y) = cell_of(buf, "[g Group]");
        assert!(buf[(x + 1, y)].modifier.contains(Modifier::CROSSED_OUT));
        // g still switches it there.
        press(&mut app, KeyCode::Char('g'), KeyModifiers::NONE);
        assert!(!app.grouped);
    }

    #[test]
    fn view_tabs_without_a_recording() {
        let mut app = app();
        app.recording = None;
        let screen = render(&app, 110, 30);
        assert!(
            screen.contains("[w Plot] │ r RMS │ f Harmonics │ z Impedance ┃ g Group ─"),
            "{screen}"
        );
    }

    #[test]
    fn analog_plots_alternate_background_shades() {
        use ratatui::style::Color;

        use crate::tui::theme::Theme;

        let mut app = app();
        // Colors on (the test app runs with --no-color).
        app.theme = Theme::dark();
        let mut t = Terminal::new(TestBackend::new(110, 30)).unwrap();
        t.draw(|f| draw(f, &app)).unwrap();
        let buf = t.backend().buffer();

        // Background in the middle of the plot on the row of each channel
        // label, and in the gutter on the value line below it (the label of
        // the selected channel has the selection background).
        let bg_of = |label: &str| {
            let y = (0..buf.area.height)
                .find(|&y| {
                    let row: String = (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect();
                    row.contains(label)
                })
                .unwrap_or_else(|| panic!("{label} not drawn"));
            (buf[(80, y)].bg, buf[(25, y + 1)].bg)
        };
        let [light, dark] = Theme::dark().plot_shades;
        assert_ne!(light, dark);
        // Plot and gutter share the shade; 1st light, 2nd dark, 3rd light again.
        assert_eq!(bg_of("IA [A]"), (light, light));
        assert_eq!(bg_of("IB [A]"), (dark, dark));
        assert_eq!(bg_of("IC [A]"), (light, light));
        // Without colors there is no shading.
        assert_eq!(Theme::plain().plot_background(0), Color::Reset);
        assert_eq!(Theme::plain().plot_background(1), Color::Reset);
    }

    #[test]
    fn plot_area_scrolls_and_keeps_the_time_axis() {
        let mut app = app();
        // Without the sidebar, channel names on screen are plot labels.
        app.sidebar = false;
        let screen = render(&app, 80, 24);
        if std::env::var_os("SHOW_SCREEN").is_some() {
            println!("{screen}");
        }
        // 4 analog plots and 3 binary strips (one never changes and is
        // hidden) don't fit in 19 rows at 80×24.
        assert!(screen.contains("channels 1–3 of 7"), "{screen}");
        assert!(screen.contains("IA [A]") && !screen.contains("TRIP"));
        assert!(axis_row(&screen).contains("0.0 ms"));

        // One page down; the time axis stays on the bottom row.
        press(&mut app, KeyCode::PageDown, KeyModifiers::NONE);
        let screen = render(&app, 80, 24);
        assert!(screen.contains("channels 2–7 of 7"), "{screen}");
        assert!(screen.contains("TRIP") && !screen.contains("IA [A]"));
        assert!(axis_row(&screen).contains("0.0 ms"));
        press(&mut app, KeyCode::PageUp, KeyModifiers::NONE);
        assert!(render(&app, 80, 24).contains("channels 1–3 of 7"));

        // Selecting a channel in the sidebar scrolls its plot into view.
        // VA, the 4th analog channel, is below the first page.
        app.sidebar = true;
        for _ in 0..3 {
            press(&mut app, KeyCode::Down, KeyModifiers::NONE);
        }
        let screen = render(&app, 80, 24);
        assert!(
            screen.contains("channels 2–7 of 7") && screen.contains("VA [kV]"),
            "{screen}"
        );

        // With room for everything there is no scrolling.
        assert!(!render(&app, 110, 40).contains("channels"));
    }

    #[test]
    fn jump_keys_move_the_channel_selection() {
        let mut app = app();
        let last = app.recording.as_ref().unwrap().n_channels() - 1;
        let n_analog = app.recording.as_ref().unwrap().visible_analog.len();
        assert!(last > n_analog, "the fixture has binary channels");

        // Fewer than 10 channels: a jump stops at the end, past the separator.
        press(&mut app, KeyCode::Down, KeyModifiers::CONTROL);
        assert_eq!(app.selected, last);
        press(&mut app, KeyCode::Up, KeyModifiers::CONTROL);
        assert_eq!(app.selected, 0);
        press(&mut app, KeyCode::Char('J'), KeyModifiers::SHIFT);
        assert_eq!(app.selected, last);
        press(&mut app, KeyCode::Char('K'), KeyModifiers::SHIFT);
        assert_eq!(app.selected, 0);
        press(&mut app, KeyCode::End, KeyModifiers::NONE);
        assert_eq!(app.selected, last);
        press(&mut app, KeyCode::Home, KeyModifiers::NONE);
        assert_eq!(app.selected, 0);
    }

    #[test]
    fn jump_keys_scroll_the_selected_plot_into_view() {
        let mut app = app();
        assert!(render(&app, 80, 24).contains("channels 1–3 of 7"));
        press(&mut app, KeyCode::PageDown, KeyModifiers::NONE);
        press(&mut app, KeyCode::PageUp, KeyModifiers::NONE);
        assert!(!app.plot_follow.get());

        // The last channel is hidden by default, so there is no plot to follow.
        press(&mut app, KeyCode::End, KeyModifiers::NONE);
        assert!(app.plot_follow.get());
        assert!(render(&app, 80, 24).contains("channels 1–3 of 7"));

        // Shown, End scrolls to it and Home back.
        press(&mut app, KeyCode::Char(' '), KeyModifiers::NONE);
        press(&mut app, KeyCode::Home, KeyModifiers::NONE);
        assert!(render(&app, 80, 24).contains("channels 1–3 of 8"));
        press(&mut app, KeyCode::End, KeyModifiers::NONE);
        assert!(render(&app, 80, 24).contains("–8 of 8"));
        press(&mut app, KeyCode::Home, KeyModifiers::NONE);
        assert!(render(&app, 80, 24).contains("channels 1–3 of 8"));
    }

    #[test]
    fn jump_keys_do_nothing_with_the_plot_focused() {
        let mut app = app();
        press(&mut app, KeyCode::Tab, KeyModifiers::NONE);
        press(&mut app, KeyCode::Down, KeyModifiers::NONE);
        press(&mut app, KeyCode::Down, KeyModifiers::NONE);
        let view = app.recording.as_ref().unwrap().view;
        for (code, mods) in [
            (KeyCode::Down, KeyModifiers::CONTROL),
            (KeyCode::Up, KeyModifiers::CONTROL),
            (KeyCode::Char('J'), KeyModifiers::SHIFT),
            (KeyCode::End, KeyModifiers::NONE),
            (KeyCode::Home, KeyModifiers::NONE),
        ] {
            press(&mut app, code, mods);
            assert_eq!(app.selected, 0);
            assert_eq!(app.recording.as_ref().unwrap().view, view);
        }
    }

    /// Scroll offset of the open text overlay.
    fn overlay_scroll(app: &App) -> u16 {
        use crate::tui::app::Overlay;

        match app.overlay {
            Some(Overlay::Help { scroll } | Overlay::Info { scroll } | Overlay::Phasors { scroll }) => scroll,
            _ => panic!("no text overlay open"),
        }
    }

    #[test]
    fn overlay_scroll_keys_stay_in_range() {
        // Wide, so no help line wraps: `scrolled_text` counts lines before wrapping.
        let (w, h) = (140, 24);
        let mut app = app();
        press(&mut app, KeyCode::Char('?'), KeyModifiers::SHIFT);
        render(&app, w, h);
        let max = app.overlay_scroll_max.get();
        assert!(max > 11, "the help must not fit: {max}");

        press(&mut app, KeyCode::Down, KeyModifiers::CONTROL);
        assert_eq!(overlay_scroll(&app), 10);
        press(&mut app, KeyCode::End, KeyModifiers::NONE);
        assert_eq!(overlay_scroll(&app), max);
        assert!(render(&app, w, h).contains("config.toml"));

        // At the end, further keys stay there and one ↑ moves at once.
        press(&mut app, KeyCode::Down, KeyModifiers::NONE);
        press(&mut app, KeyCode::Down, KeyModifiers::CONTROL);
        assert_eq!(overlay_scroll(&app), max);
        press(&mut app, KeyCode::Up, KeyModifiers::NONE);
        assert_eq!(overlay_scroll(&app), max - 1);

        press(&mut app, KeyCode::Home, KeyModifiers::NONE);
        assert_eq!(overlay_scroll(&app), 0);
        assert!(render(&app, w, h).contains("Quit"));
        press(&mut app, KeyCode::Up, KeyModifiers::CONTROL);
        assert_eq!(overlay_scroll(&app), 0);
    }

    /// App with an open file picker listing `n` directories.
    fn app_with_picker(n: usize) -> App {
        use crate::tui::app::Overlay;
        use crate::view::{Picker, PickerEntry};

        let mut app = app();
        let mut picker = Picker::new(".".into(), String::new(), true, false, 0);
        for i in 0..n {
            picker.push(PickerEntry::dir(format!("dir{i}"), format!("dir{i}").into()));
        }
        app.overlay = Some(Overlay::Picker(picker));
        app
    }

    fn picker_selected(app: &App) -> usize {
        use crate::tui::app::Overlay;

        match &app.overlay {
            Some(Overlay::Picker(p)) => p.selected,
            _ => panic!("no picker open"),
        }
    }

    /// The symbols of column `x` from row `y0` on, `n` rows.
    fn column(buf: &Buffer, x: u16, y0: u16, n: u16) -> String {
        (y0..y0 + n).map(|y| buf[(x, y)].symbol()).collect()
    }

    /// App with a recording of `n` analog channels, all shown in the sidebar.
    fn app_with_channels(n: usize) -> App {
        let mut cfg = format!("S,D,1999\n{n},{n}A,0D\n");
        for i in 1..=n {
            cfg += &format!("{i},CH{i},,,A,1,0,0,-1e9,1e9,1,1,P\n");
        }
        cfg += "50\n1\n1000,10\n01/01/2020,00:00:00.000000\n01/01/2020,00:00:00.000000\nASCII\n1\n";
        let dat: String = (0..10)
            .map(|k| format!("{},{}{}\n", k + 1, k * 1000, ",1".repeat(n)))
            .collect();
        let mut app = app();
        app.set_recording(Comtrade::from_readers(cfg.as_bytes(), dat.as_bytes()).unwrap());
        app
    }

    #[test]
    fn sidebar_shows_its_scroll_position() {
        let draw_at = |app: &App, h: u16| {
            let mut t = Terminal::new(TestBackend::new(80, h)).unwrap();
            t.draw(|f| draw(f, app)).unwrap();
            t.backend().buffer().clone()
        };
        let mut app = app_with_channels(40);
        let buf = draw_at(&app, 24);
        let screen = text(&buf);
        assert!(screen.contains(" 1 / 40 ┘"), "{screen}");
        // The sidebar's right border: the thumb at the top, the track below.
        let (x, y) = cell_of(&buf, "┌ Channels");
        let right = x + crate::tui::widgets::channels::width(app.recording.as_ref().unwrap()) - 1;
        let bottom = (y..buf.area.height).find(|&r| buf[(right, r)].symbol() == "┘").unwrap();
        let bar = column(&buf, right, y + 1, bottom - y - 1);
        assert!(bar.starts_with('█') && bar.ends_with('│'), "{bar:?}\n{screen}");

        // The last channel: the thumb at the bottom.
        press(&mut app, KeyCode::End, KeyModifiers::NONE);
        let buf = draw_at(&app, 24);
        let screen = text(&buf);
        assert!(screen.contains(" 40 / 40 ┘"), "{screen}");
        let bar = column(&buf, right, y + 1, bottom - y - 1);
        assert!(bar.starts_with('│') && bar.ends_with('█'), "{bar:?}\n{screen}");

        // Everything fits: neither.
        let app = app_with_channels(10);
        let buf = draw_at(&app, 24);
        let screen = text(&buf);
        assert!(!screen.contains("/ 10 ┘"), "{screen}");
        let right = x + crate::tui::widgets::channels::width(app.recording.as_ref().unwrap()) - 1;
        assert!(!column(&buf, right, y + 1, 10).contains('█'));
    }

    #[test]
    fn picker_shows_its_scroll_position() {
        // The scrollbar in the column left of the overlay's right border.
        let bar = |app: &App| {
            let mut t = Terminal::new(TestBackend::new(80, 24)).unwrap();
            t.draw(|f| draw(f, app)).unwrap();
            let buf = t.backend().buffer().clone();
            let (x, y) = cell_of(&buf, "┌ Open recording");
            let right = (x..buf.area.width).find(|&c| buf[(c, y)].symbol() == "┐").unwrap();
            column(&buf, right - 1, y + 3, 10)
        };
        let mut app = app_with_picker(100);
        let screen = render(&app, 80, 24);
        assert!(screen.contains("1 / 100 entries"), "{screen}");
        assert!(bar(&app).starts_with('█'), "{:?}\n{screen}", bar(&app));
        press(&mut app, KeyCode::End, KeyModifiers::NONE);
        assert!(render(&app, 80, 24).contains("100 / 100 entries"));
        // A filter that hides some.
        for c in "dir1".chars() {
            press(&mut app, KeyCode::Char(c), KeyModifiers::NONE);
        }
        let screen = render(&app, 80, 24);
        assert!(screen.contains(" / 11 · 100 entries"), "{screen}");
        for c in "x".chars() {
            press(&mut app, KeyCode::Char(c), KeyModifiers::NONE);
        }
        assert!(render(&app, 80, 24).contains("none of 100 entries match"));
        // A short list: no scrollbar.
        let app = app_with_picker(3);
        let screen = render(&app, 80, 24);
        assert!(screen.contains("1 / 3 entries"), "{screen}");
        assert!(!bar(&app).contains('█'), "{screen}");
    }

    /// Test app in `theme` with the file picker open on recordings of the
    /// stations SOUTH and NORTH, searched with `query`.
    fn app_with_search(no_color: bool, query: &str) -> App {
        use crate::comtrade::Config;
        use crate::tui::app::Overlay;
        use crate::view::{Picker, PickerEntry};

        let mut app = try_app("dark", no_color, None).unwrap();
        let mut picker = Picker::new(".".into(), String::new(), true, false, 0);
        picker.push(PickerEntry::dir("northern/".into(), "northern".into()));
        for station in ["SOUTH", "NORTH"] {
            let config = format!(
                "{station},RELAY 21,1999\n1,0A,1D\n1,TRIP_A,,LINE 4,0\n50\n1\n1000,10\n\
                 20/10/2026,14:00:00.000000\n20/10/2026,14:00:00.000000\nASCII\n1\n"
            );
            let name = format!("REC_{}.cfg", &station[..1]);
            let config = Config::parse(&config).map_err(|e| e.to_string());
            picker.push(PickerEntry::recording(name.clone(), name.into(), config));
        }
        picker.scanning = false;
        app.overlay = Some(Overlay::Picker(picker));
        for c in query.chars() {
            press(&mut app, KeyCode::Char(c), KeyModifiers::NONE);
        }
        app
    }

    #[test]
    fn picker_highlights_what_matched() {
        use ratatui::style::{Color, Modifier};

        // The bold text of each row of the list, by row.
        let bold = |app: &App| -> Vec<String> {
            let mut t = Terminal::new(TestBackend::new(110, 24)).unwrap();
            t.draw(|f| draw(f, app)).unwrap();
            let buf = t.backend().buffer().clone();
            let (x, y) = cell_of(&buf, "┌ Open recording");
            (y + 3..y + 6)
                .map(|row| {
                    (x + 1..x + 92)
                        .map(|c| &buf[(c, row)])
                        .filter(|c| c.modifier.contains(Modifier::BOLD) && c.symbol() != " ")
                        .inspect(|c| assert!(c.fg != Color::Reset || app.theme.plain))
                        .map(|c| c.symbol())
                        .collect()
                })
                .collect()
        };
        let dir = "▸northern/";
        assert_eq!(bold(&app_with_search(true, "")), [dir, "", ""]);
        assert_eq!(bold(&app_with_search(true, "north")), [dir, "NORTH", ""]);
        assert_eq!(bold(&app_with_search(true, "rec out")), ["RECOUT", "", ""]);
        assert_eq!(bold(&app_with_search(true, "/rec_n")), ["REC_N", "", ""]);
        // Only after the conversion: the whole column.
        assert_eq!(bold(&app_with_search(true, "rec.n")), ["REC_N.cfg", "", ""]);
        assert_eq!(
            bold(&app_with_search(true, "14:00:00 south")),
            ["SOUTH14:00:00", "", ""]
        );
        // With colors the selected row is bold anyway.
        assert_eq!(bold(&app_with_search(false, "circuit:line rec"))[1], "REC");
    }

    #[test]
    fn picker_says_what_matched_elsewhere() {
        let screen = render(&app_with_search(true, "line4 2026-10"), 110, 24);
        assert!(screen.contains("1 / 2 · 3 entries · circuit: LINE 4 "), "{screen}");
        let screen = render(&app_with_search(true, "trip relay"), 110, 24);
        assert!(screen.contains(" · channel: TRIP_A · device: RELAY 21 "), "{screen}");
        let screen = render(&app_with_search(true, "sotuh"), 110, 24);
        assert!(screen.contains("no exact match · 1 similar  "), "{screen}");
        let screen = render(&app_with_search(true, "realy"), 110, 24);
        assert!(
            screen.contains("no exact match · 2 similar · device: RELAY 21 "),
            "{screen}"
        );
        let screen = render(&app_with_search(true, "south"), 110, 24);
        assert!(screen.contains("1 / 1 · 3 entries  "), "{screen}");
    }

    #[test]
    fn picker_jump_keys_move_the_selection() {
        let mut app = app_with_picker(25);
        for (code, mods, expected) in [
            (KeyCode::Down, KeyModifiers::CONTROL, 10),
            (KeyCode::PageDown, KeyModifiers::NONE, 20),
            (KeyCode::Down, KeyModifiers::CONTROL, 24),
            (KeyCode::Up, KeyModifiers::CONTROL, 14),
            (KeyCode::PageUp, KeyModifiers::NONE, 4),
            (KeyCode::Up, KeyModifiers::CONTROL, 0),
            (KeyCode::End, KeyModifiers::NONE, 24),
            (KeyCode::Up, KeyModifiers::NONE, 23),
            (KeyCode::Home, KeyModifiers::NONE, 0),
            (KeyCode::Down, KeyModifiers::NONE, 1),
        ] {
            press(&mut app, code, mods);
            assert_eq!(picker_selected(&app), expected, "{code:?} {mods:?}");
        }
    }

    #[test]
    fn picker_jump_keys_handle_an_empty_list_and_typing() {
        use crate::tui::app::Overlay;

        let mut app = app_with_picker(0);
        for (code, mods) in [
            (KeyCode::Down, KeyModifiers::CONTROL),
            (KeyCode::PageDown, KeyModifiers::NONE),
            (KeyCode::End, KeyModifiers::NONE),
            (KeyCode::Home, KeyModifiers::NONE),
        ] {
            press(&mut app, code, mods);
            assert_eq!(picker_selected(&app), 0);
        }

        // J types into the filter instead of jumping.
        press(&mut app, KeyCode::Char('J'), KeyModifiers::SHIFT);
        let Some(Overlay::Picker(p)) = &app.overlay else {
            panic!("no picker open");
        };
        assert_eq!(p.query, "J");
    }

    /// App with one channel: 100 A peak at 50 Hz with `dc` A of DC, 2 kHz,
    /// trigger after 100 ms, line frequency `line` Hz.
    fn app_with_sine(dc: f64, line: f64) -> App {
        let mut cfg = String::from("S,D,1999\n2,1A,1D\n1,IA,A,LINE,A,0.001,0,0,-1e9,1e9,1,1,P\n1,TRIP,,LINE,0\n");
        cfg += &format!("{line}\n1\n2000,800\n01/01/2020,00:00:00.000000\n01/01/2020,00:00:00.100000\nASCII\n1\n");
        let mut dat = String::new();
        for k in 0..800 {
            let t = k as f64 / 2000.0;
            let v = dc + 100.0 * (2.0 * std::f64::consts::PI * 50.0 * t).sin();
            dat += &format!(
                "{},{},{},{}\n",
                k + 1,
                (t * 1e6).round(),
                (v * 1000.0).round(),
                u8::from(k >= 400)
            );
        }
        let mut app = app();
        app.set_recording(Comtrade::from_readers(cfg.as_bytes(), dat.as_bytes()).unwrap());
        app
    }

    #[test]
    fn rms_view_keys_change_the_plot() {
        let mut app = app_with_sine(10.0, 50.0);
        let waveform = render(&app, 110, 30);
        assert!(
            waveform.contains("[w Plot] │ r RMS │ f Harmonics │ z Impedance ┃ g Group"),
            "{waveform}"
        );

        press(&mut app, KeyCode::Char('r'), KeyModifiers::NONE);
        let with_dc = render(&app, 110, 30);
        assert!(with_dc.contains("RMS]"), "{with_dc}");
        // sqrt(100² / 2 + 10²).
        assert!(with_dc.contains("▸ 71.41"), "{with_dc}");
        assert!(with_dc.contains("RMS with DC, 1 cycle (fitted to IA)"), "{with_dc}");
        assert!(with_dc.contains("↓ 0"), "{with_dc}");

        press(&mut app, KeyCode::Char('d'), KeyModifiers::NONE);
        let without_dc = render(&app, 110, 30);
        assert!(without_dc.contains("RMS-DC]"), "{without_dc}");
        assert!(without_dc.contains("▸ 70.71"), "{without_dc}");
        assert!(without_dc.contains("RMS without DC"), "{without_dc}");

        // The time axis and the binary strip stay the same.
        let strip = |screen: &str| {
            let plots = screen.lines().filter_map(|r| r.split("││").nth(1));
            plots.into_iter().find(|r| r.starts_with("TRIP")).unwrap().to_owned()
        };
        assert_eq!(strip(&waveform), strip(&with_dc));
        assert_eq!(axis_row(&waveform), axis_row(&with_dc));

        // Off again: exactly the waveform, apart from the footer message
        // (with DC again, the RMS tab shows the DC setting).
        press(&mut app, KeyCode::Char('d'), KeyModifiers::NONE);
        press(&mut app, KeyCode::Char('r'), KeyModifiers::NONE);
        app.status = None;
        let again = render(&app, 110, 30);
        let body = |s: &str| s.lines().rev().skip(1).map(str::to_owned).collect::<Vec<_>>();
        assert_eq!(body(&again), body(&waveform));
    }

    #[test]
    fn rms_view_without_a_reference_uses_the_nominal_window() {
        // No voltage or current to measure: a unit neither of them.
        let mut cfg = String::from("S,D,1999\n1,1A,0D\n1,P1,,,bar,0.001,0,0,-1e9,1e9,1,1,P\n");
        cfg += "50\n1\n1000,100\n01/01/2020,00:00:00.000000\n01/01/2020,00:00:00.000000\nASCII\n1\n";
        let dat: String = (0..100).map(|k| format!("{},{},5000\n", k + 1, k * 1000)).collect();
        let mut app = app();
        app.set_recording(Comtrade::from_readers(cfg.as_bytes(), dat.as_bytes()).unwrap());
        press(&mut app, KeyCode::Char('r'), KeyModifiers::NONE);
        assert!(render(&app, 110, 30).contains("RMS with DC, 1 cycle (20.00 ms)"));
    }

    #[test]
    fn rms_view_title_reads_at_the_smallest_size() {
        let mut app = app();
        press(&mut app, KeyCode::Char('r'), KeyModifiers::NONE);
        press(&mut app, KeyCode::Char('d'), KeyModifiers::NONE);
        let screen = render(&app, 80, 24);
        assert!(screen.contains("RMS-DC · channels 1–3 of 7"), "{screen}");
        assert!(screen.contains("window 199.5 ms"), "{screen}");
    }

    #[test]
    fn rms_view_needs_a_line_frequency() {
        use crate::view::PlotView;

        let mut app = app_with_sine(0.0, 0.0);
        press(&mut app, KeyCode::Char('r'), KeyModifiers::NONE);
        assert_eq!(app.plot_view, PlotView::Waveform);
        assert!(render(&app, 110, 30).contains("no line frequency"));

        // Opening such a recording in the RMS view goes back to the waveform.
        let mut app = app_with_sine(0.0, 50.0);
        press(&mut app, KeyCode::Char('r'), KeyModifiers::NONE);
        assert_eq!(app.plot_view, PlotView::Rms);
        let other = app_with_sine(0.0, 0.0).recording.take().unwrap();
        let data = std::sync::Arc::into_inner(other.data).unwrap();
        app.set_recording(data);
        assert_eq!(app.plot_view, PlotView::Waveform);
        assert!(render(&app, 110, 30).contains("no line frequency"));
    }

    #[test]
    fn rms_view_stays_when_opening_another_recording() {
        use crate::view::PlotView;

        let mut app = app_with_sine(0.0, 50.0);
        press(&mut app, KeyCode::Char('r'), KeyModifiers::NONE);
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/fault_1999.cfg");
        app.set_recording(Comtrade::open(path).unwrap());
        assert_eq!(app.plot_view, PlotView::Rms);
    }

    #[test]
    fn rms_key_without_a_recording_says_so() {
        let mut app = app();
        app.recording = None;
        press(&mut app, KeyCode::Char('r'), KeyModifiers::NONE);
        assert!(app.status.as_ref().unwrap().text.contains("no recording loaded"));
    }

    /// App with one channel IA: 100 A peak at `f` Hz plus a 3rd harmonic of
    /// 20 A, 4 kHz, 200 ms, trigger after 100 ms, line frequency 50 Hz.
    fn app_with_harmonic(f: f64) -> App {
        let mut cfg = String::from("S,D,1999\n1,1A,0D\n1,IA,A,LINE,A,0.001,0,0,-1e9,1e9,1,1,P\n");
        cfg += "50\n1\n4000,800\n01/01/2020,00:00:00.000000\n01/01/2020,00:00:00.100000\nASCII\n1\n";
        let mut dat = String::new();
        for k in 0..800 {
            let t = k as f64 / 4000.0;
            let w = 2.0 * std::f64::consts::PI * f * t;
            let v = 100.0 * w.sin() + 20.0 * (3.0 * w).sin();
            dat += &format!("{},{},{}\n", k + 1, (t * 1e6).round(), (v * 1000.0).round());
        }
        let mut app = app();
        app.set_recording(Comtrade::from_readers(cfg.as_bytes(), dat.as_bytes()).unwrap());
        app
    }

    #[test]
    fn harmonics_view_shows_the_chosen_orders() {
        use crate::view::PlotView;

        // 55 Hz: the window follows the measured frequency.
        let mut app = app_with_harmonic(55.0);
        press(&mut app, KeyCode::Char('f'), KeyModifiers::NONE);
        assert_eq!(app.plot_view, PlotView::Harmonics);
        let screen = render(&app, 110, 30);
        assert!(screen.contains("Harmonics]"), "{screen}");
        assert!(screen.contains("IA h1 [A]"), "{screen}");
        // 100 / √2.
        assert!(screen.contains("▸ 70.7"), "{screen}");
        assert!(!screen.contains("IA h3"), "{screen}");
        assert!(screen.contains("harmonics 1, 1 cycle (fitted to IA)"), "{screen}");
        assert!(screen.contains("↓ 0"), "{screen}");

        press(&mut app, KeyCode::Char('3'), KeyModifiers::NONE);
        let screen = render(&app, 110, 30);
        assert!(screen.contains("IA h3 [%]"), "{screen}");
        // 20 % within the one-cycle window at 55 Hz.
        assert!(screen.contains("▸ 19.99"), "{screen}");
        assert!(screen.contains("harmonics 1 3"), "{screen}");

        // Order 1 off: only the 3rd; both off: a hint.
        press(&mut app, KeyCode::Char('1'), KeyModifiers::NONE);
        let screen = render(&app, 110, 30);
        assert!(!screen.contains("IA h1"), "{screen}");
        press(&mut app, KeyCode::Char('3'), KeyModifiers::NONE);
        let screen = render(&app, 110, 30);
        assert!(screen.contains("No harmonic orders shown"), "{screen}");

        // f again: the waveform.
        press(&mut app, KeyCode::Char('f'), KeyModifiers::NONE);
        assert_eq!(app.plot_view, PlotView::Waveform);
    }

    #[test]
    fn selected_channel_is_marked_in_the_plots() {
        let marked = |screen: &str| -> Vec<String> {
            screen
                .lines()
                .filter_map(|l| l.split("││").nth(1))
                .filter(|r| r.starts_with('▶'))
                .map(|r| r.split("  ").next().unwrap_or("").trim().to_owned())
                .collect()
        };
        let mut app = app();
        let screen = render(&app, 110, 40);
        assert_eq!(marked(&screen), ["▶ IA [A]"], "{screen}");
        // The next channel in the sidebar.
        press(&mut app, KeyCode::Down, KeyModifiers::NONE);
        assert_eq!(marked(&render(&app, 110, 40)), ["▶ IB [A]"]);

        // Harmonics view: every row of the selected channel.
        press(&mut app, KeyCode::Char('f'), KeyModifiers::NONE);
        press(&mut app, KeyCode::Char('3'), KeyModifiers::NONE);
        let screen = render(&app, 110, 40);
        assert_eq!(marked(&screen), ["▶ IB h1 [A]", "▶ IB h3 [%]"], "{screen}");
        // All orders in the title only when they fit beside the tabs.
        assert!(screen.contains("[Harmonics] z ┃ g · 1 3 · "), "{screen}");
        let wide = render(&app, 160, 40);
        assert!(
            wide.contains("[f Harmonics] │ z Impedance ┃ g Group · [1] 2 [3] 4 5 6 7 8 9 "),
            "{wide}"
        );
    }

    #[test]
    fn harmonics_title_is_short_when_narrow() {
        let mut app = app();
        press(&mut app, KeyCode::Char('f'), KeyModifiers::NONE);
        press(&mut app, KeyCode::Char('3'), KeyModifiers::NONE);
        let screen = render(&app, 80, 24);
        assert!(screen.contains(" Harmonics 1 3 · "), "{screen}");
        assert!(!screen.contains("[3]"), "{screen}");
    }

    #[test]
    fn harmonic_keys_act_only_in_the_harmonics_view() {
        let mut app = app_with_harmonic(50.0);
        press(&mut app, KeyCode::Char('3'), KeyModifiers::NONE);
        assert!(!app.harmonics[2]);
        assert!(app.status.as_ref().is_none_or(|s| !s.text.contains("harmonics")));
        // r from the harmonics view goes to the RMS view.
        press(&mut app, KeyCode::Char('f'), KeyModifiers::NONE);
        press(&mut app, KeyCode::Char('r'), KeyModifiers::NONE);
        assert_eq!(app.plot_view, crate::view::PlotView::Rms);
    }

    #[test]
    fn harmonics_view_needs_a_line_frequency_and_the_sample_rate() {
        use crate::view::PlotView;

        let mut app = app_with_sine(0.0, 0.0);
        press(&mut app, KeyCode::Char('f'), KeyModifiers::NONE);
        assert_eq!(app.plot_view, PlotView::Waveform);
        assert!(render(&app, 110, 30).contains("no harmonics view"));

        // 2 kHz at 50 Hz: orders up to 19, so all of 1 … 9.
        let mut app = app_with_sine(0.0, 50.0);
        press(&mut app, KeyCode::Char('f'), KeyModifiers::NONE);
        press(&mut app, KeyCode::Char('9'), KeyModifiers::NONE);
        assert!(app.harmonics[8]);
    }

    /// App with `fault_2013` (voltages VA, VB, VC and currents IA, IB, IC).
    fn app_with_loops() -> App {
        let mut app = app();
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/fault_2013.cfg");
        app.set_recording(Comtrade::open(path).unwrap());
        app
    }

    #[test]
    fn impedance_view_shows_the_loops_at_the_cursor() {
        use crate::view::PlotView;

        let mut app = app_with_loops();
        press(&mut app, KeyCode::Char('z'), KeyModifiers::NONE);
        assert_eq!(app.plot_view, PlotView::Impedance);
        let rec = app.recording.as_mut().unwrap();
        rec.view = (-0.02, 0.08);
        rec.set_cursor(0.04);
        let screen = render(&app, 140, 40);
        assert!(
            screen.contains("[Impedance] ┃ Group · -20.0 ms … 80.0 ms · primary Ω "),
            "{screen}"
        );
        assert!(
            screen.contains("L-N (k0 = 0)") && screen.contains("L-L  R "),
            "{screen}"
        );
        assert!(
            screen.contains("impedance from VA VB VC and IA IB IC, k0 = 0"),
            "{screen}"
        );
        // As `sprcmtrd impedance tests/data/fault_2013.cfg --at 40`.
        for row in [
            "A-N       199.6     0.000     199.6     0.0°",
            "B-N       5.108   -204.5m     5.112    -2.3°",
            "A-B       14.23    -14.67     20.44   -45.9°",
            "B-C       15.22     13.47     20.32    41.5°",
        ] {
            assert!(screen.contains(row), "{row}\n{screen}");
        }
        // Without colors the loops are told apart by their names.
        let canvas: String = screen
            .lines()
            .filter(|l| !l.contains("-N ") && !l.contains("-B "))
            .collect();
        for name in ["AB", "BC", "CA"] {
            assert!(canvas.contains(name), "{name}\n{screen}");
        }

        // The zoom sets the time range.
        press(&mut app, KeyCode::Char('-'), KeyModifiers::NONE);
        let screen = render(&app, 140, 40);
        assert!(!screen.contains("-20.0 ms … 80.0 ms"), "{screen}");

        press(&mut app, KeyCode::Char('z'), KeyModifiers::NONE);
        assert_eq!(app.plot_view, PlotView::Waveform);
    }

    #[test]
    fn impedance_view_stacks_on_a_narrow_terminal() {
        let mut app = app_with_loops();
        press(&mut app, KeyCode::Char('z'), KeyModifiers::NONE);
        let screen = render(&app, 80, 24);
        let row_of = |text: &str| {
            screen
                .lines()
                .position(|l| l.contains(text))
                .unwrap_or_else(|| panic!("{text}\n{screen}"))
        };
        assert!(row_of("L-N (k0 = 0)") < row_of("L-L  R "), "{screen}");
        assert!(row_of("C-N ") < row_of("L-L  R "), "{screen}");
        assert!(screen.contains("C-A "), "{screen}");
    }

    #[test]
    fn impedance_view_needs_voltages_and_currents() {
        use crate::view::PlotView;

        // fault_1999 has one voltage only, no voltage group.
        let mut app = app();
        press(&mut app, KeyCode::Char('z'), KeyModifiers::NONE);
        assert_eq!(app.plot_view, PlotView::Waveform);
        assert!(
            app.status
                .as_ref()
                .unwrap()
                .text
                .contains("no voltage and current A/B/C groups")
        );

        // Opening such a recording in the view goes back to the waveform.
        let mut app = app_with_loops();
        press(&mut app, KeyCode::Char('z'), KeyModifiers::NONE);
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/fault_1999.cfg");
        app.set_recording(Comtrade::open(path).unwrap());
        assert_eq!(app.plot_view, PlotView::Waveform);
        assert!(app.status.as_ref().unwrap().text.contains("no impedance view"));
    }

    /// `fault_2013` around the fault, cursor at 40 ms.
    fn app_at_the_fault() -> App {
        let mut app = app_with_loops();
        let rec = app.recording.as_mut().unwrap();
        rec.view = (-0.02, 0.06);
        rec.set_cursor(0.04);
        app
    }

    #[test]
    fn grouped_phases_share_a_plot() {
        let mut app = app_at_the_fault();
        let single = render(&app, 110, 32);
        assert!(single.contains("▸ -3.226k"), "{single}");
        press(&mut app, KeyCode::Char('g'), KeyModifiers::NONE);
        assert!(app.grouped);
        let screen = render(&app, 110, 32);
        assert!(
            screen.contains("[Plot] │ RMS │ Harmonics │ Impedance ┃ [Group] "),
            "{screen}"
        );
        assert!(screen.contains("grouped: 2 groups"), "{screen}");
        // IA is selected, so its group's row is marked.
        assert!(screen.contains("▶ I ABCN [A]"), "{screen}");
        // The same values as in the single rows. VC and VN are hidden.
        for line in [
            "A ▸ 0.000",
            "B ▸ -3.226k",
            "C ▸ 389.7",
            "N ▸ -2.837k",
            "V AB [kV]",
            "B ▸ -21.65",
        ] {
            assert!(screen.contains(line), "{line}\n{screen}");
        }
        assert!(!screen.contains("IB [A]"), "{screen}");
        // Without colors the traces are named in the plot.
        let plot: String = screen
            .lines()
            .skip_while(|l| !l.contains("I ABCN"))
            .take(11)
            .filter_map(|l| l.split("││").nth(1))
            .map(|l| l.chars().skip(16).collect::<String>())
            .collect();
        for name in ['A', 'B', 'C', 'N'] {
            assert!(plot.contains(name), "{name}\n{screen}");
        }

        // g again: one row per channel.
        press(&mut app, KeyCode::Char('g'), KeyModifiers::NONE);
        app.status = None;
        let body = |s: &str| s.lines().rev().skip(1).map(str::to_owned).collect::<Vec<_>>();
        assert_eq!(body(&render(&app, 110, 32)), body(&single));
    }

    #[test]
    fn grouped_rows_hold_only_shown_channels() {
        let mut app = app_at_the_fault();
        press(&mut app, KeyCode::Char('g'), KeyModifiers::NONE);
        // Hide IB.
        press(&mut app, KeyCode::Down, KeyModifiers::NONE);
        press(&mut app, KeyCode::Char(' '), KeyModifiers::NONE);
        let screen = render(&app, 110, 32);
        assert!(screen.contains("I ACN [A]"), "{screen}");
        assert!(!screen.contains("B ▸ -3.226k"), "{screen}");
        // IC selected: the group row is marked.
        press(&mut app, KeyCode::Down, KeyModifiers::NONE);
        assert!(render(&app, 110, 32).contains("▶ I ACN [A]"));
    }

    #[test]
    fn grouping_works_in_the_rms_and_harmonics_views() {
        let mut app = app_at_the_fault();
        press(&mut app, KeyCode::Char('r'), KeyModifiers::NONE);
        // The true RMS with DC, as in the single row of IB.
        assert!(render(&app, 110, 40).contains("▸ 3.742k"));
        press(&mut app, KeyCode::Char('g'), KeyModifiers::NONE);
        let screen = render(&app, 110, 32);
        assert!(screen.contains("[RMS] │ Harmonics │ Impedance ┃ [Group] "), "{screen}");
        assert!(screen.contains("▶ I ABCN [A]"), "{screen}");
        assert!(screen.contains("B ▸ 3.742k"), "{screen}");
        press(&mut app, KeyCode::Char('f'), KeyModifiers::NONE);
        press(&mut app, KeyCode::Char('3'), KeyModifiers::NONE);
        let screen = render(&app, 110, 40);
        assert!(screen.contains("I ABCN h1 [A]"), "{screen}");
        assert!(screen.contains("I ABCN h3 [%]"), "{screen}");
    }

    #[test]
    fn grouping_without_a_full_group_and_at_the_smallest_size() {
        // fault_1999: IA IB IC are a group, VA stays alone.
        let mut app = app();
        press(&mut app, KeyCode::Char('g'), KeyModifiers::NONE);
        let screen = render(&app, 110, 32);
        assert!(screen.contains("I ABC [A]") && screen.contains("VA [kV]"), "{screen}");
        assert!(screen.contains("grouped: 1 group"), "{screen}");
        // 80×24 with fault_2013: both group rows with all their value lines.
        let mut app = app_at_the_fault();
        press(&mut app, KeyCode::Char('g'), KeyModifiers::NONE);
        let screen = render(&app, 80, 24);
        for line in ["I ABCN [A]", "N ▸ -2.837k", "V AB [kV]", "B ▸ -21.65"] {
            assert!(screen.contains(line), "{line}\n{screen}");
        }
    }

    #[test]
    fn zoom_and_cursor_keys_change_view() {
        let mut app = app();
        let full = app.recording.as_ref().unwrap().view;
        app.on_key(KeyEvent::new(KeyCode::Char('+'), KeyModifiers::NONE));
        let zoomed = app.recording.as_ref().unwrap().view;
        assert!((zoomed.1 - zoomed.0 - (full.1 - full.0) / 2.0).abs() < 1e-9);
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert!(app.recording.as_ref().unwrap().cursor > 0.0);
        app.on_key(KeyEvent::new(KeyCode::Char('0'), KeyModifiers::NONE));
        assert_eq!(app.recording.as_ref().unwrap().view, full);
        app.on_key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE));
        assert!(app.quit);
    }
}
