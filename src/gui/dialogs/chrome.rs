// Shared dialog chrome: title header with accent underline, section titles, and
// divider lines. Used by the settings, first-run and token dialogs.

use crate::gui::theme;
use eframe::egui::{self, Align, Layout, RichText, Ui};

/// Padded title row plus the accent underline. Returns true when the close X was clicked.
pub(in crate::gui) fn dialog_header(
    ui: &mut Ui,
    title: &str,
    subtitle: Option<&str>,
    closable: bool,
) -> bool {
    let mut close = false;
    egui::Frame::none()
        .inner_margin(egui::Margin {
            left: 16.0,
            right: 16.0,
            top: 13.0,
            bottom: 13.0,
        })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(title.to_uppercase())
                        .size(15.0)
                        .strong()
                        .color(theme::pal().title),
                );
                if let Some(sub) = subtitle {
                    ui.label(RichText::new(sub).size(12.0).color(theme::pal().text_faint));
                }
                if closable {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        // U+00D7: the fancier close glyphs are missing from Bahnschrift
                        let res = ui.add(
                            egui::Button::new(
                                RichText::new("\u{00d7}").size(16.0).color(theme::pal().text_faint),
                            )
                            .frame(false),
                        );
                        if res.clicked() {
                            close = true;
                        }
                    });
                }
            });
        });
    let (line, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 2.0), egui::Sense::hover());
    ui.painter().rect_filled(line, 0.0, theme::pal().accent_fg);
    close
}

pub(in crate::gui) fn section_title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text.to_uppercase()).size(11.0).color(theme::pal().text_dim));
    ui.add_space(8.0);
}

pub(in crate::gui) fn divider(ui: &mut Ui) {
    let (line, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(line, 0.0, theme::pal().border);
}

/// Accent-outlined button: the action a user most likely needs next, ranked
/// below the solid-orange primary action of the dialog.
pub(in crate::gui) fn accent_button(ui: &mut Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).color(theme::pal().accent_fg).strong())
            .fill(theme::pal().accent_faint)
            .stroke(egui::Stroke::new(1.0, theme::pal().accent_fg)),
    )
}

/// Height a scrolling dialog body may take before the window outgrows the app
/// window; `reserved` covers that dialog's header, footer and margins.
pub(in crate::gui) fn max_body_height(ui: &Ui, reserved: f32) -> f32 {
    (ui.ctx().screen_rect().height() - reserved).max(120.0)
}

/// Padded content block for one settings section.
pub(in crate::gui) fn section(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    egui::Frame::none()
        .inner_margin(egui::Margin {
            left: 16.0,
            right: 16.0,
            top: 14.0,
            bottom: 10.0,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            content(ui);
        });
}

/// Width of the label column: one value for every dialog, or their fields stop
/// lining up. It has to fit the longest label the dialogs use.
pub(in crate::gui) const FORM_LABEL_W: f32 = 110.0;

/// Fixed-width label slot so all fields in a dialog line up.
pub(in crate::gui) fn form_label(ui: &mut Ui, width: f32, text: &str, tooltip: Option<&str>) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, 24.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            // set_min_width, or the slot shrinks to the text and the field after it moves
            ui.set_min_width(width);
            let label = ui.label(RichText::new(text).size(12.0).color(theme::pal().text_dim));
            if let Some(tip) = tooltip {
                label.on_hover_text(tip);
            }
        },
    );
}
