//! The window is driven with keys and the mouse, without a screen.

use eframe::egui::{Event, MouseWheelUnit, PointerButton, Pos2, TouchPhase, Vec2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use super::*;

const SIZE: Vec2 = vec2(1200.0, 800.0);
/// A position over the plots of [`window`].
const PLOT: Pos2 = Pos2::new(900.0, 300.0);

fn data(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../sprcmtrd/tests/data")
        .join(file)
}

/// A window without a recording.
fn empty() -> Harness<'static, Option<App>> {
    let mut h = Harness::builder().with_size(SIZE).build_ui_state(
        |ui, app: &mut Option<App>| {
            app.get_or_insert_with(|| App::new(ui.ctx(), &Settings::default()))
                .ui(ui);
        },
        None,
    );
    steps(&mut h);
    h
}

/// A window showing the recording `file`.
fn window(file: &str) -> Harness<'static, Option<App>> {
    let mut h = empty();
    app(&mut h).set_recording(Comtrade::open(data(file)).unwrap());
    steps(&mut h);
    h
}

/// A few frames. Not until it is quiet: a spinner or a message never is.
fn steps(h: &mut Harness<'static, Option<App>>) {
    h.run_steps(4);
}

fn app<'a>(h: &'a mut Harness<'static, Option<App>>) -> &'a mut App {
    h.state_mut().as_mut().unwrap()
}

fn rec<'a>(h: &'a mut Harness<'static, Option<App>>) -> &'a mut Recording {
    app(h).viewer.recording.as_mut().unwrap()
}

fn press(h: &mut Harness<'static, Option<App>>, modifiers: Modifiers, key: Key) {
    h.key_press_modifiers(modifiers, key);
    steps(h);
}

fn key(h: &mut Harness<'static, Option<App>>, k: Key) {
    press(h, Modifiers::NONE, k);
}

fn pointer(h: &mut Harness<'static, Option<App>>, pos: Pos2, pressed: bool) {
    h.event(Event::PointerMoved(pos));
    h.step();
    h.event(Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
    steps(h);
}

fn click(h: &mut Harness<'static, Option<App>>, pos: Pos2) {
    pointer(h, pos, true);
    pointer(h, pos, false);
}

fn wheel(h: &mut Harness<'static, Option<App>>, modifiers: Modifiers, y: f32) {
    h.event(Event::PointerMoved(PLOT));
    h.step();
    h.event_modifiers(
        Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, y),
            phase: TouchPhase::Move,
            source: eframe::egui::MouseWheelSource::Wheel,
            modifiers,
        },
        modifiers,
    );
    h.run_steps(30);
}

/// Runs until `done`, for work in the background.
fn wait(h: &mut Harness<'static, Option<App>>, done: impl Fn(&App) -> bool) {
    let start = Instant::now();
    while !done(app(h)) {
        assert!(start.elapsed() < Duration::from_secs(20), "it never happened");
        std::thread::sleep(Duration::from_millis(5));
        h.step();
    }
    steps(h);
}

fn status(h: &mut Harness<'static, Option<App>>) -> String {
    app(h).status.as_ref().map(|s| s.text.clone()).unwrap_or_default()
}

#[test]
fn shows_the_channels_and_hides_them() {
    let mut h = window("fault_1999.cfg");
    h.get_by_label("IA [A]");
    // In the list and next to its strip.
    assert_eq!(h.query_all_by_label("TRIP").count(), 2);
    assert_eq!(
        h.query_all_by_label("SPARE").count(),
        1,
        "never changes: only in the list"
    );
    // The first channel, with the key and with the mouse.
    key(&mut h, Key::Space);
    assert!(h.query_by_label("IA [A]").is_none());
    h.get_by_label("IA").click();
    steps(&mut h);
    h.get_by_label("IA [A]");
    h.get_by_label("none").click();
    steps(&mut h);
    h.get_by_label_contains("No channels shown");
}

#[test]
fn an_empty_window_says_what_to_do() {
    let mut h = empty();
    h.get_by_label_contains("Open one or drop it");
    for k in [Key::R, Key::I, Key::ArrowLeft] {
        key(&mut h, k);
        assert!(status(&mut h).contains("no recording loaded"), "{k:?}");
    }
    assert!(h.get_by_label("RMS").accesskit_node().is_disabled());
}

#[test]
fn toolbar_and_keys_change_the_view() {
    let mut h = window("fault_2013.cfg");
    h.get_by_label("RMS").click();
    steps(&mut h);
    assert_eq!(app(&mut h).viewer.plot_view, PlotView::Rms);
    h.get_by_label("DC");
    key(&mut h, Key::F);
    assert_eq!(app(&mut h).viewer.plot_view, PlotView::Harmonics);
    key(&mut h, Key::Num3);
    h.get_by_label("IA h3 [%]");
    key(&mut h, Key::Z);
    assert_eq!(app(&mut h).viewer.plot_view, PlotView::Impedance);
    h.get_by_label("B-N");
    key(&mut h, Key::W);
    key(&mut h, Key::G);
    h.get_by_label("I ABCN [A]");
}

#[test]
fn a_view_that_is_not_available_is_off() {
    // One voltage only: no impedance.
    let h = window("fault_1999.cfg");
    assert!(h.get_by_label("Impedance").accesskit_node().is_disabled());
    assert!(!h.get_by_label("RMS").accesskit_node().is_disabled());
}

#[test]
fn tab_and_space_are_keys_of_the_viewer() {
    let mut h = window("fault_1999.cfg");
    h.get_by_label("RMS").click();
    steps(&mut h);
    // The button clicked last doesn't get them.
    key(&mut h, Key::Space);
    assert_eq!(app(&mut h).viewer.plot_view, PlotView::Rms);
    assert!(!rec(&mut h).visible_analog[0]);
    let view = rec(&mut h).view;
    key(&mut h, Key::ArrowDown);
    assert_eq!((app(&mut h).viewer.selected, rec(&mut h).view), (1, view));
    key(&mut h, Key::Tab);
    key(&mut h, Key::ArrowUp);
    assert_eq!(app(&mut h).viewer.selected, 1);
    assert_ne!(rec(&mut h).view, view, "zoomed");
}

#[test]
fn mouse_moves_the_cursor_and_the_window() {
    let mut h = window("fault_1999.cfg");
    let (start, end) = rec(&mut h).view;
    click(&mut h, PLOT);
    let cursor = rec(&mut h).cursor;
    assert!(cursor > 0.0 && cursor < end, "{cursor}");
    // Dragged far out: the end of the window.
    pointer(&mut h, PLOT, true);
    h.event(Event::PointerMoved(Pos2::new(5000.0, 300.0)));
    steps(&mut h);
    pointer(&mut h, Pos2::new(5000.0, 300.0), false);
    assert!((rec(&mut h).cursor - end).abs() < 1e-3);
    assert_eq!(rec(&mut h).view, (start, end));

    wheel(&mut h, Modifiers::CTRL | Modifiers::COMMAND, 120.0);
    let zoomed = rec(&mut h).view;
    assert!(zoomed.0 > start && zoomed.1 < end, "{zoomed:?}");
    wheel(&mut h, Modifiers::SHIFT, 60.0);
    let panned = rec(&mut h).view;
    assert!(panned.0 < zoomed.0, "{panned:?}");
    assert!((panned.1 - panned.0 - (zoomed.1 - zoomed.0)).abs() < 1e-9);
    // The wheel alone scrolls.
    wheel(&mut h, Modifiers::NONE, -60.0);
    assert_eq!(rec(&mut h).view, panned);
}

#[test]
fn moving_the_cursor_computes_no_lines() {
    for k in [Key::W, Key::F, Key::Z] {
        let mut h = window("fault_2013.cfg");
        key(&mut h, k);
        let before = app(&mut h).plots.computed();
        key(&mut h, Key::ArrowRight);
        click(&mut h, PLOT);
        assert!(before > 0 && app(&mut h).plots.computed() == before, "{k:?}");
        key(&mut h, Key::Plus);
        if k != Key::Z {
            assert!(app(&mut h).plots.computed() > before, "{k:?}");
        }
    }
}

#[test]
fn another_recording_replaces_the_lines() {
    let mut h = window("fault_1999.cfg");
    app(&mut h).set_recording(Comtrade::open(data("fault_2013.cfg")).unwrap());
    let before = app(&mut h).plots.computed();
    steps(&mut h);
    assert_eq!(before, 0);
    assert!(app(&mut h).plots.computed() > 0);
}

#[test]
fn windows_open_and_close() {
    let mut h = window("fault_2013.cfg");
    key(&mut h, Key::I);
    press(&mut h, Modifiers::SHIFT, Key::P);
    key(&mut h, Key::Questionmark);
    for text in ["Analog channels", "Symmetrical components", "Show the whole recording"] {
        assert!(h.query_all_by_label(text).next().is_some(), "{text}");
    }
    // The one opened last first; quitting closes a window before the viewer.
    key(&mut h, Key::Escape);
    assert!(!app(&mut h).windows.is_open(Kind::Help));
    key(&mut h, Key::Q);
    assert!(!app(&mut h).windows.is_open(Kind::Phasors));
    assert!(app(&mut h).windows.is_open(Kind::Info));
}

#[test]
fn loads_in_the_background() {
    let mut h = empty();
    app(&mut h).open(&data("fault_1999.cfg"));
    assert!(app(&mut h).loading.is_some());
    wait(&mut h, |a| a.viewer.recording.is_some());
    assert!(status(&mut h).starts_with("loaded fault_1999.cfg"));
    // One that can't be read keeps what is shown.
    for file in ["broken.cfg", "missing.cfg"] {
        app(&mut h).open(&data(file));
        wait(&mut h, |a| a.loading.is_none());
        assert!(app(&mut h).status.as_ref().unwrap().error, "{file}");
        assert_eq!(rec(&mut h).name, "fault_1999.cfg");
    }
}

#[test]
fn picker_searches_and_opens() {
    let mut h = empty();
    app(&mut h).open(&data(""));
    wait(&mut h, |a| a.picker.is_open());
    h.get_by_label("Open recording");
    // Letters are the search, not keys of the viewer.
    h.event(Event::Text("reclose".into()));
    key(&mut h, Key::R);
    wait(&mut h, |_| true);
    let start = Instant::now();
    while h.query_by_label("reclose_1999_ascii.cfg").is_none() {
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(5));
        h.step();
    }
    assert!(h.query_by_label("fault_1999.cfg").is_none());
    key(&mut h, Key::Enter);
    wait(&mut h, |a| a.viewer.recording.is_some());
    assert!(!app(&mut h).picker.is_open());
    assert_eq!(rec(&mut h).name, "reclose_1999_ascii.cfg");
    // Again from the directory of the recording.
    key(&mut h, Key::O);
    assert!(app(&mut h).picker.is_open());
    key(&mut h, Key::Escape);
    assert!(!app(&mut h).picker.is_open());
}

#[test]
fn themes_change_for_the_session() {
    let mut h = window("fault_1999.cfg");
    press(&mut h, Modifiers::SHIFT, Key::T);
    let name = app(&mut h).themes.name().to_owned();
    assert_eq!(status(&mut h), format!("theme: {name}"));
    h.get_by_label("Theme").click();
    steps(&mut h);
    h.get_by_label("nord").click();
    steps(&mut h);
    assert_eq!(app(&mut h).themes.name(), "nord");
    let fill = h.ctx.global_style().visuals.panel_fill;
    assert_eq!(fill, app(&mut h).themes.style().background);
}

#[test]
fn small_windows_dont_panic() {
    for (w, height) in [(60.0, 40.0), (200.0, 100.0), (480.0, 320.0)] {
        let mut h = window("fault_2013.cfg");
        h.set_size(vec2(w, height));
        for k in [Key::W, Key::R, Key::F, Key::Z, Key::I] {
            key(&mut h, k);
        }
    }
}
