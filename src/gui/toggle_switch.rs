// Adapted from
// <https://github.com/emilk/egui/blob/master/crates/egui_demo_lib/src/demo/toggle_switch.rs>.

use eframe::egui;

fn toggle_ui(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let desired_size = ui.spacing().interact_size.y * egui::vec2(2.0, 1.0);
    let (rect, mut response) = ui.allocate_exact_size(desired_size, egui::Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, *on, ""));

    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool(response.id, *on);
        let visuals = ui.style().interact_selectable(&response, *on);
        let rect = rect.expand(visuals.expansion);
        // sharp rectangular track and knob per the DRG theme; accent fill when on
        let track = if *on {
            super::theme::ACCENT
        } else {
            super::theme::CONTROL
        };
        ui.painter().rect(
            rect,
            0.0,
            track,
            egui::Stroke::new(1.0, super::theme::BORDER_LIGHT),
        );
        let knob_w = rect.height() * 0.6;
        let x = egui::lerp(
            (rect.left() + 2.0 + knob_w / 2.0)..=(rect.right() - 2.0 - knob_w / 2.0),
            how_on,
        );
        let knob = egui::Rect::from_center_size(
            egui::pos2(x, rect.center().y),
            egui::vec2(knob_w, rect.height() - 4.0),
        );
        let knob_color = if *on {
            super::theme::BG
        } else {
            super::theme::TEXT_DIM
        };
        ui.painter().rect_filled(knob, 0.0, knob_color);
    }

    response
}

#[allow(clippy::needless_pass_by_ref_mut)]
pub fn toggle_switch(on: &mut bool) -> impl egui::Widget + '_ {
    move |ui: &mut egui::Ui| toggle_ui(ui, on)
}
