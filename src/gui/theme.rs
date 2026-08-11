// DRG theme: color palette, egui Visuals, and font loading for the gui.

use eframe::egui;
use eframe::epaint::{Color32, Rounding, Stroke};

pub(super) const BG: Color32 = Color32::from_rgb(0x0d, 0x0c, 0x0b);
pub(super) const PANEL: Color32 = Color32::from_rgb(0x16, 0x14, 0x12);
pub(super) const BOTTOM_BAR: Color32 = Color32::from_rgb(0x12, 0x10, 0x0e);
pub(super) const CONTROL: Color32 = Color32::from_rgb(0x21, 0x1e, 0x1a);
pub(super) const CONTROL_HOVER: Color32 = Color32::from_rgb(0x2a, 0x26, 0x21);
pub(super) const CONTROL_ACTIVE: Color32 = Color32::from_rgb(0x33, 0x2e, 0x27);
pub(super) const TILE: Color32 = Color32::from_rgb(0x26, 0x22, 0x1d);
pub(super) const BORDER: Color32 = Color32::from_rgb(0x2e, 0x2a, 0x25);
pub(super) const BORDER_LIGHT: Color32 = Color32::from_rgb(0x3a, 0x35, 0x2e);
pub(super) const ROW_LINE: Color32 = Color32::from_rgb(0x1e, 0x1b, 0x18);
pub(super) const ROW_HOVER: Color32 = Color32::from_rgb(0x1b, 0x18, 0x15);
pub(super) const TEXT: Color32 = Color32::from_rgb(0xd8, 0xd3, 0xcb);
pub(super) const TEXT_BRIGHT: Color32 = Color32::from_rgb(0xe8, 0xe2, 0xd8);
pub(super) const TEXT_DIM: Color32 = Color32::from_rgb(0x9a, 0x94, 0x8c);
pub(super) const TEXT_FAINT: Color32 = Color32::from_rgb(0x6f, 0x6a, 0x62);
pub(super) const TEXT_BY: Color32 = Color32::from_rgb(0x8a, 0x84, 0x7b);
pub(super) const KNOB_OFF: Color32 = Color32::from_rgb(0x4a, 0x45, 0x3e);
pub(super) const ACCENT: Color32 = Color32::from_rgb(0xf7, 0xa0, 0x1f);
pub(super) const ACCENT_FAINT: Color32 = Color32::from_rgba_premultiplied(33, 21, 4, 0x22);
// Drag-drop overlay: a scrim so the list underneath stops competing, plus the accent tint.
pub(super) const DROP_SCRIM: Color32 = Color32::from_rgba_premultiplied(7, 7, 7, 240);
pub(super) const DROP_TINT: Color32 = Color32::from_rgba_premultiplied(15, 10, 2, 16);

pub(super) const OK: Color32 = Color32::from_rgb(0x7f, 0xbf, 0x6a);
pub(super) const WARN: Color32 = Color32::from_rgb(0xe0, 0xb0, 0x50);
pub(super) const ERR: Color32 = Color32::from_rgb(0xe0, 0x6a, 0x50);

pub(super) fn tune_style(style: &mut egui::Style) {
    style.spacing.window_margin = egui::Margin::same(12.0);
    style.spacing.menu_margin = egui::Margin::same(8.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
}

pub(super) fn visuals() -> egui::Visuals {
    let mut v = egui::Visuals::dark();

    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.extreme_bg_color = BG;
    v.faint_bg_color = CONTROL;
    v.window_stroke = Stroke::new(1.0, BORDER_LIGHT);
    v.window_rounding = Rounding::ZERO;
    v.menu_rounding = Rounding::ZERO;

    v.widgets.noninteractive.bg_fill = PANEL;
    v.widgets.noninteractive.weak_bg_fill = PANEL;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.inactive.bg_fill = CONTROL;
    v.widgets.inactive.weak_bg_fill = CONTROL;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_LIGHT);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.hovered.bg_fill = CONTROL_HOVER;
    v.widgets.hovered.weak_bg_fill = CONTROL_HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, BORDER_LIGHT);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT_BRIGHT);
    v.widgets.active.bg_fill = CONTROL_ACTIVE;
    v.widgets.active.weak_bg_fill = CONTROL_ACTIVE;
    v.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.active.fg_stroke = Stroke::new(1.0, TEXT_BRIGHT);
    v.widgets.open.bg_fill = CONTROL;
    v.widgets.open.weak_bg_fill = CONTROL;
    v.widgets.open.bg_stroke = Stroke::new(1.0, BORDER_LIGHT);
    v.widgets.open.fg_stroke = Stroke::new(1.0, TEXT);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.rounding = Rounding::ZERO;
    }

    v.selection.bg_fill = ACCENT.gamma_multiply(0.4);
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    v.hyperlink_color = ACCENT;
    v.warn_fg_color = WARN;
    v.error_fg_color = ERR;

    v
}

// Bahnschrift is not redistributable, so it is read from the system at runtime.
// If the file is missing, the egui default font chain stays in place.
pub(super) fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    fonts.font_data.insert(
        "my_font".to_owned(),
        egui::FontData::from_static(include_bytes!("../../assets/NotoSansSC-Light.ttf")),
    );

    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "my_font".to_owned());

    fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default()
        .insert(0, "my_font".to_owned());

    if let Ok(data) = std::fs::read(r"C:\Windows\Fonts\bahnschrift.ttf") {
        fonts
            .font_data
            .insert("bahnschrift".to_owned(), egui::FontData::from_owned(data));
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "bahnschrift".to_owned());
    } else {
        tracing::debug!("bahnschrift.ttf not found, keeping default fonts");
    }

    ctx.set_fonts(fonts);
}
