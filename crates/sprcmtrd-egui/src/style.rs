//! Colors of the window, from the same themes as the terminal viewer
//! ([`sprcmtrd_core::theme`]). Text modifiers and border lines of a theme
//! don't apply here.

use eframe::egui::{self, Color32, Stroke};
use sprcmtrd_core::theme::{self, Catalog, Color, ThemeKind, ThemeSpec};

/// The colors of a theme by role.
#[derive(Debug, Clone, PartialEq)]
pub struct Style {
    /// Dark or light background.
    pub kind: ThemeKind,
    /// Background.
    pub background: Color32,
    /// Normal text.
    pub text: Color32,
    /// Less important text.
    pub muted: Color32,
    /// Borders.
    pub border: Color32,
    /// Highlights.
    pub accent: Color32,
    /// Background of the selected item.
    pub selection: Color32,
    /// Alternating backgrounds of the analog rows.
    pub plot_shades: [Color32; 2],
    /// Warnings and abnormal binary states.
    pub warning: Color32,
    /// Errors.
    pub error: Color32,
    /// Trigger marker.
    pub trigger: Color32,
    /// Plot cursor.
    pub cursor: Color32,
    phase: [Color32; 4],
    palette: [Color32; 8],
}

impl Style {
    /// The colors of `spec` as RGB.
    pub fn from_spec(spec: &ThemeSpec) -> Self {
        let (dark, light) = ((24, 24, 24), (235, 235, 235));
        let (background, text) = match spec.kind {
            ThemeKind::Dark => (dark, light),
            ThemeKind::Light => (light, dark),
        };
        let on = |c: Color| {
            let (r, g, b) = c.rgb(text);
            Color32::from_rgb(r, g, b)
        };
        let behind = |c: Color| {
            let (r, g, b) = c.rgb(background);
            Color32::from_rgb(r, g, b)
        };
        let c = &spec.colors;
        Self {
            kind: spec.kind,
            background: behind(c.background),
            text: on(c.text),
            muted: on(c.muted),
            border: on(c.border),
            accent: on(c.accent),
            // The terminal's own colors are too strong behind colored text.
            selection: match c.selection {
                Color::Ansi(_) => behind(c.background).lerp_to_gamma(behind(c.selection), 0.45),
                selection => behind(selection),
            },
            plot_shades: c.plot_shades.map(behind),
            warning: on(c.warning),
            error: on(c.error),
            trigger: on(c.trigger),
            cursor: on(c.cursor),
            phase: c.phase.map(on),
            palette: c.palette.map(on),
        }
    }

    /// Color of a channel: by phase when known, else from the palette.
    pub fn channel(&self, phase: &str, position: usize) -> Color32 {
        match theme::phase_index(phase) {
            Some(p) => self.phase[p],
            None => self.palette[position % self.palette.len()],
        }
    }

    /// Color of binary channel `i`, as in the terminal viewer.
    pub fn binary(&self, i: usize) -> Color32 {
        self.channel("", i + 4)
    }

    /// The background with `part` of the text color in it.
    fn raised(&self, part: f32) -> Color32 {
        self.background.lerp_to_gamma(self.text, part)
    }

    /// Color of the grid lines.
    pub fn grid(&self) -> Color32 {
        self.raised(0.12)
    }

    fn visuals(&self) -> egui::Visuals {
        let mut v = match self.kind {
            ThemeKind::Dark => egui::Visuals::dark(),
            ThemeKind::Light => egui::Visuals::light(),
        };
        v.panel_fill = self.background;
        v.window_fill = self.background;
        v.window_stroke = Stroke::new(1.0, self.border);
        v.extreme_bg_color = self.raised(0.06);
        v.faint_bg_color = self.raised(0.04);
        v.weak_text_color = Some(self.muted);
        v.hyperlink_color = self.accent;
        v.warn_fg_color = self.warning;
        v.error_fg_color = self.error;
        v.selection.bg_fill = self.selection;
        v.selection.stroke = Stroke::new(1.0, self.accent);
        let text = Stroke::new(1.0, self.text);
        let fills = [
            (&mut v.widgets.noninteractive, 0.0),
            (&mut v.widgets.inactive, 0.10),
            (&mut v.widgets.hovered, 0.20),
            (&mut v.widgets.active, 0.30),
            (&mut v.widgets.open, 0.15),
        ];
        for (w, part) in fills {
            w.bg_fill = self.background.lerp_to_gamma(self.text, part);
            w.weak_bg_fill = w.bg_fill;
            w.fg_stroke = text;
        }
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, self.raised(0.25));
        v
    }
}

/// The themes there are and the one in use.
pub struct Themes {
    catalog: Catalog,
    /// The theme follows the system (`auto`).
    auto: bool,
    name: String,
    style: Style,
    /// `style` is not set in egui yet.
    changed: bool,
}

impl Themes {
    /// The themes of `catalog`, starting with `wanted` (`auto` without it).
    /// One that doesn't load gives `auto` and the error.
    pub fn new(catalog: Catalog, wanted: Option<&str>) -> (Self, Option<String>) {
        let mut themes = Self {
            style: Style::from_spec(&Catalog::builtin("dark")),
            catalog,
            auto: true,
            name: "dark".into(),
            changed: true,
        };
        let error = match wanted {
            None | Some("auto") => None,
            Some(name) => themes.choose(name).err(),
        };
        (themes, error)
    }

    /// The colors in use.
    pub fn style(&self) -> &Style {
        &self.style
    }

    /// Name of the theme in use.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether the theme follows the system.
    pub fn is_auto(&self) -> bool {
        self.auto
    }

    /// Names of all themes.
    pub fn names(&self) -> Vec<String> {
        self.catalog.names()
    }

    /// Follows the system from now on.
    pub fn choose_auto(&mut self) {
        self.auto = true;
    }

    /// Changes to the theme `name`.
    pub fn choose(&mut self, name: &str) -> Result<(), String> {
        let spec = self.catalog.load(name).map_err(|e| e.to_string())?;
        self.style = Style::from_spec(&spec);
        name.clone_into(&mut self.name);
        self.auto = false;
        self.changed = true;
        Ok(())
    }

    /// Changes to the next theme that loads; the error is of a skipped one.
    pub fn next(&mut self) -> Result<(), String> {
        let mut skipped = Vec::new();
        for name in self.catalog.cycle(&self.name, true) {
            match self.choose(&name) {
                Ok(()) => {
                    return match skipped.into_iter().next() {
                        None => Ok(()),
                        Some(e) => Err(format!("theme: {} · skipped {e}", self.name)),
                    };
                }
                Err(e) => skipped.push(e),
            }
        }
        Err("no other theme loads".into())
    }

    /// Follows the system if it should, and sets the colors in egui.
    pub fn update(&mut self, ctx: &egui::Context) {
        if self.auto {
            let kind = match ctx.system_theme() {
                Some(egui::Theme::Light) => ThemeKind::Light,
                _ => ThemeKind::Dark,
            };
            // A user's file may replace the theme of that name.
            if self.changed || self.name != kind.name() {
                if let Err(e) = self.choose(kind.name()) {
                    tracing::warn!("{e}");
                    self.style = Style::from_spec(&Catalog::builtin(kind.name()));
                    kind.name().clone_into(&mut self.name);
                    self.changed = true;
                }
                self.auto = true;
            }
        }
        if std::mem::take(&mut self.changed) {
            let theme = match self.style.kind {
                ThemeKind::Dark => egui::Theme::Dark,
                ThemeKind::Light => egui::Theme::Light,
            };
            ctx.set_theme(theme);
            ctx.set_visuals_of(theme, self.style.visuals());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_builtin_theme_is_readable() {
        let light = |c: Color32| f32::from(c.r()) * 0.3 + f32::from(c.g()) * 0.59 + f32::from(c.b()) * 0.11;
        for name in Catalog::default().names() {
            let s = Style::from_spec(&Catalog::builtin(&name));
            for c in [s.text, s.accent, s.error, s.warning, s.cursor] {
                let contrast = (light(c) - light(s.background)).abs();
                assert!(contrast > 40.0, "{name}: {c:?} on {:?}", s.background);
            }
            assert_eq!(s.kind == ThemeKind::Dark, light(s.background) < 128.0, "{name}");
        }
    }

    #[test]
    fn reset_is_the_default_of_the_kind() {
        for (name, dark) in [("dark", true), ("light", false)] {
            let mut spec = Catalog::builtin(name);
            spec.colors.background = Color::Reset;
            spec.colors.text = Color::Reset;
            let s = Style::from_spec(&spec);
            assert_eq!(s.background.r() < s.text.r(), dark);
        }
    }

    #[test]
    fn themes_change_and_errors_are_told() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("broken.toml"), "kind = 3").unwrap();
        let catalog = Catalog::new(Some(dir.path().to_owned()));
        let (mut t, error) = Themes::new(catalog.clone(), Some("nord"));
        assert_eq!((t.name(), error, t.is_auto()), ("nord", None, false));
        assert!(t.choose("broken").unwrap_err().contains("broken.toml"));
        assert_eq!(t.name(), "nord");
        t.choose("tokyonight").unwrap();
        // The broken one is next: skipped, and said so.
        assert!(t.next().unwrap_err().contains("skipped"));
        assert_eq!(t.name(), "dark");
        let (t, error) = Themes::new(catalog, Some("nope"));
        assert!(t.is_auto() && error.unwrap().contains("unknown theme 'nope'"));
    }

    #[test]
    fn channels_have_the_color_of_their_phase() {
        let s = Style::from_spec(&Catalog::builtin("nord"));
        assert_eq!(s.channel("L1", 5), s.channel("a", 0));
        assert_eq!(s.channel("", 1), s.channel("?", 9));
    }
}
