//! The channel list: which channels are drawn.

use eframe::egui::{self, Color32, RichText};
use sprcmtrd_core::view::Viewer;

use crate::style::Style;

/// Draws the list. With `follow` it scrolls to the selected channel. Returns
/// `true` when another channel was selected.
pub fn show(ui: &mut egui::Ui, viewer: &mut Viewer, style: &Style, follow: bool) -> bool {
    let Some(rec) = &mut viewer.recording else {
        return false;
    };
    ui.horizontal(|ui| {
        ui.strong("Channels");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mut set = None;
            if ui.small_button("none").on_hover_text("Hide all channels").clicked() {
                set = Some(false);
            }
            if ui.small_button("all").on_hover_text("Show all channels").clicked() {
                set = Some(true);
            }
            if let Some(shown) = set {
                rec.visible_analog.fill(shown);
                rec.visible_binary.fill(shown);
            }
        });
    });
    ui.separator();

    let data = std::sync::Arc::clone(&rec.data);
    let analog = data.analog_channels().enumerate().map(|(i, ch)| {
        let color = style.channel(&ch.info.phase, i);
        (ch.info.id.as_str(), ch.info.unit.as_str(), color)
    });
    let binary = data.binary_channels().enumerate().map(|(i, ch)| {
        let color = style.binary(i);
        (ch.info.id.as_str(), "", color)
    });
    let n_analog = rec.visible_analog.len();
    let mut clicked = None;
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        for (i, (id, unit, color)) in analog.chain(binary).enumerate() {
            if i == 0 && n_analog > 0 {
                ui.weak("Analog");
            }
            if i == n_analog {
                ui.weak("Binary");
            }
            let selected = i == viewer.selected;
            let fill = if selected {
                style.selection
            } else {
                Color32::TRANSPARENT
            };
            let shown = rec.visible_mut(i).expect("one per channel");
            let color = if *shown { color } else { style.muted };
            let row = egui::Frame::new().fill(fill).inner_margin(2).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    if ui.checkbox(shown, RichText::new(id).color(color)).clicked() {
                        clicked = Some(i);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.weak(unit);
                    });
                });
            });
            if follow && selected {
                row.response.scroll_to_me(None);
            }
        }
    });
    if let Some(i) = clicked {
        viewer.selected = i;
    }
    clicked.is_some()
}
