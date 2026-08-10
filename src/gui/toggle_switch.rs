// Adapted from
// <https://github.com/emilk/egui/blob/master/crates/egui_demo_lib/src/demo/toggle_switch.rs>.

use eframe::egui;

fn toggle_ui(ui: &mut egui::Ui, on: &mut bool, anim_id: Option<egui::Id>) -> egui::Response {
    let (rect, mut response) =
        ui.allocate_exact_size(egui::vec2(34.0, 18.0), egui::Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, *on, ""));

    if ui.is_rect_visible(rect) {
        // response.id is positional; reorderable rows pass an item-stable id instead
        // so the knob animation state follows the item
        let how_on = ui
            .ctx()
            .animate_bool(anim_id.unwrap_or(response.id), *on);
        let (track, border, knob_color) = if *on {
            (
                super::theme::ACCENT_FAINT,
                super::theme::ACCENT,
                super::theme::ACCENT,
            )
        } else {
            (
                super::theme::BG,
                super::theme::BORDER_LIGHT,
                super::theme::KNOB_OFF,
            )
        };
        ui.painter()
            .rect(rect, 0.0, track, egui::Stroke::new(1.0, border));
        let x = egui::lerp((rect.left() + 8.0)..=(rect.right() - 8.0), how_on);
        let knob = egui::Rect::from_center_size(
            egui::pos2(x, rect.center().y),
            egui::vec2(12.0, 12.0),
        );
        ui.painter().rect_filled(knob, 0.0, knob_color);
    }

    response
}

#[allow(clippy::needless_pass_by_ref_mut)]
pub fn toggle_switch(on: &mut bool) -> impl egui::Widget + '_ {
    move |ui: &mut egui::Ui| toggle_ui(ui, on, None)
}

#[allow(clippy::needless_pass_by_ref_mut)]
pub fn toggle_switch_keyed(anim_id: egui::Id, on: &mut bool) -> impl egui::Widget + '_ {
    move |ui: &mut egui::Ui| toggle_ui(ui, on, Some(anim_id))
}
