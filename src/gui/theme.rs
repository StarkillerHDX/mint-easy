// DRG theme: how the app looks. `pal()` returns the colors of the scheme in use
// and `apply()` switches schemes, the only place that writes the egui visuals;
// `metrics()` returns the sizes the mod rows are built from. Fonts load here too.

use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui;
use eframe::epaint::{Color32, Rounding, Stroke};

use super::{GuiTheme, RowSize};

/// Every color the gui paints with, in the roles it paints them for.
pub(super) struct Palette {
    /// Deepest surface: text fields, progress track, the off state of a toggle.
    pub bg: Color32,
    pub panel: Color32,
    pub bottom_bar: Color32,
    pub control: Color32,
    pub control_hover: Color32,
    pub control_active: Color32,
    /// Stand-in tile drawn where a mod has no thumbnail.
    pub tile: Color32,
    pub border: Color32,
    pub border_light: Color32,
    pub row_line: Color32,
    pub row_hover: Color32,
    /// Strongest text, used for dialog titles only.
    pub title: Color32,
    pub text: Color32,
    pub text_bright: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,
    /// Author lines and other text that must stay behind the mod name.
    pub text_by: Color32,
    pub knob_off: Color32,
    /// DRG orange, for areas that carry black text and for the progress bar.
    pub accent: Color32,
    /// Accent for text, thin lines and small marks; darkened for the light
    /// scheme, where the orange itself is too weak against the panel.
    pub accent_fg: Color32,
    pub accent_faint: Color32,
    pub drop_scrim: Color32,
    pub drop_tint: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub err: Color32,
}

static DARK: Palette = Palette {
    bg: Color32::from_rgb(0x0d, 0x0c, 0x0b),
    panel: Color32::from_rgb(0x16, 0x14, 0x12),
    bottom_bar: Color32::from_rgb(0x12, 0x10, 0x0e),
    control: Color32::from_rgb(0x21, 0x1e, 0x1a),
    control_hover: Color32::from_rgb(0x2a, 0x26, 0x21),
    control_active: Color32::from_rgb(0x33, 0x2e, 0x27),
    tile: Color32::from_rgb(0x26, 0x22, 0x1d),
    border: Color32::from_rgb(0x2e, 0x2a, 0x25),
    border_light: Color32::from_rgb(0x3a, 0x35, 0x2e),
    row_line: Color32::from_rgb(0x1e, 0x1b, 0x18),
    row_hover: Color32::from_rgb(0x1b, 0x18, 0x15),
    title: Color32::WHITE,
    text: Color32::from_rgb(0xd8, 0xd3, 0xcb),
    text_bright: Color32::from_rgb(0xe8, 0xe2, 0xd8),
    text_dim: Color32::from_rgb(0x9a, 0x94, 0x8c),
    text_faint: Color32::from_rgb(0x6f, 0x6a, 0x62),
    text_by: Color32::from_rgb(0x8a, 0x84, 0x7b),
    knob_off: Color32::from_rgb(0x4a, 0x45, 0x3e),
    accent: Color32::from_rgb(0xf7, 0xa0, 0x1f),
    accent_fg: Color32::from_rgb(0xf7, 0xa0, 0x1f),
    accent_faint: Color32::from_rgba_premultiplied(33, 21, 4, 0x22),
    // a scrim so the list underneath stops competing, plus the accent tint
    drop_scrim: Color32::from_rgba_premultiplied(7, 7, 7, 240),
    drop_tint: Color32::from_rgba_premultiplied(15, 10, 2, 16),
    ok: Color32::from_rgb(0x7f, 0xbf, 0x6a),
    warn: Color32::from_rgb(0xe0, 0xb0, 0x50),
    err: Color32::from_rgb(0xe0, 0x6a, 0x50),
};

// The same warm neutrals turned around: every ink sits at the contrast its dark
// counterpart has, except the accent family, which cannot reach that on a light panel.
static LIGHT: Palette = Palette {
    bg: Color32::from_rgb(0xfd, 0xfb, 0xf7),
    panel: Color32::from_rgb(0xf2, 0xef, 0xe9),
    bottom_bar: Color32::from_rgb(0xea, 0xe6, 0xdf),
    control: Color32::from_rgb(0xe6, 0xe2, 0xda),
    control_hover: Color32::from_rgb(0xde, 0xd9, 0xcf),
    control_active: Color32::from_rgb(0xd2, 0xcb, 0xbd),
    tile: Color32::from_rgb(0xe4, 0xdf, 0xd6),
    border: Color32::from_rgb(0xd8, 0xd4, 0xce),
    border_light: Color32::from_rgb(0xca, 0xc4, 0xbc),
    row_line: Color32::from_rgb(0xe5, 0xe0, 0xd7),
    row_hover: Color32::from_rgb(0xeb, 0xe7, 0xe0),
    title: Color32::from_rgb(0x0c, 0x0a, 0x09),
    text: Color32::from_rgb(0x1c, 0x19, 0x16),
    text_bright: Color32::from_rgb(0x0c, 0x0a, 0x09),
    text_dim: Color32::from_rgb(0x5d, 0x58, 0x52),
    text_faint: Color32::from_rgb(0x7d, 0x76, 0x6d),
    text_by: Color32::from_rgb(0x6b, 0x66, 0x5f),
    knob_off: Color32::from_rgb(0xb3, 0xad, 0xa5),
    accent: Color32::from_rgb(0xf7, 0xa0, 0x1f),
    accent_fg: Color32::from_rgb(0x8c, 0x52, 0x00),
    accent_faint: Color32::from_rgba_premultiplied(44, 29, 6, 46),
    drop_scrim: Color32::from_rgba_premultiplied(235, 233, 229, 240),
    drop_tint: Color32::from_rgba_premultiplied(15, 10, 2, 16),
    ok: Color32::from_rgb(0x2d, 0x67, 0x1d),
    warn: Color32::from_rgb(0x75, 0x55, 0x00),
    err: Color32::from_rgb(0xaa, 0x39, 0x1c),
};

/// Every size a mod row is built from, so one setting can grow the whole row.
/// Sizes outside the list (dialogs, the bottom bar, the update card) are fixed.
pub(super) struct Metrics {
    /// Height of the row content; the state bar on the left is drawn this tall.
    pub row_height: f32,
    pub row_margin_y: f32,
    pub row_spacing_x: f32,
    pub bar_width: f32,
    pub thumb_w: f32,
    pub thumb_h: f32,
    pub tile_glyph: f32,
    pub handle_w: f32,
    pub handle_h: f32,
    pub dot_radius: f32,
    pub dot_gap_x: f32,
    pub dot_gap_y: f32,
    pub toggle_w: f32,
    pub toggle_h: f32,
    pub knob: f32,
    pub name_size: f32,
    /// Version, note excerpt and author line.
    pub small_size: f32,
    pub badge: f32,
    pub badge_glyph: f32,
    pub chip_size: f32,
    pub chip_pad_x: f32,
    pub chip_pad_y: f32,
    pub icon: f32,
    pub icon_glyph: f32,
    pub menu_size: f32,
}

static COMPACT: Metrics = Metrics {
    row_height: 34.0,
    row_margin_y: 5.0,
    row_spacing_x: 10.0,
    bar_width: 3.0,
    thumb_w: 56.0,
    thumb_h: 32.0,
    tile_glyph: 10.0,
    handle_w: 12.0,
    handle_h: 26.0,
    dot_radius: 1.4,
    dot_gap_x: 5.0,
    dot_gap_y: 7.0,
    toggle_w: 34.0,
    toggle_h: 18.0,
    knob: 12.0,
    name_size: 14.0,
    small_size: 11.0,
    badge: 18.0,
    badge_glyph: 11.0,
    chip_size: 10.0,
    chip_pad_x: 7.0,
    chip_pad_y: 2.0,
    icon: 18.0,
    icon_glyph: 11.0,
    menu_size: 14.0,
};

// Half again as tall, with the thumbnail keeping the shape mod.io images have.
static LARGE: Metrics = Metrics {
    row_height: 50.0,
    row_margin_y: 6.0,
    row_spacing_x: 12.0,
    bar_width: 4.0,
    thumb_w: 84.0,
    thumb_h: 48.0,
    tile_glyph: 12.0,
    handle_w: 14.0,
    handle_h: 34.0,
    dot_radius: 1.8,
    dot_gap_x: 6.0,
    dot_gap_y: 9.0,
    toggle_w: 44.0,
    toggle_h: 24.0,
    knob: 16.0,
    name_size: 17.0,
    small_size: 13.0,
    badge: 22.0,
    badge_glyph: 13.0,
    chip_size: 12.0,
    chip_pad_x: 8.0,
    chip_pad_y: 3.0,
    icon: 22.0,
    icon_glyph: 13.0,
    menu_size: 17.0,
};

static IS_LIGHT: AtomicBool = AtomicBool::new(false);
static SYSTEM_IS_LIGHT: AtomicBool = AtomicBool::new(false);
static IS_LARGE: AtomicBool = AtomicBool::new(false);

/// The colors of the scheme in use. Free-standing because the gui paints from
/// plain functions as much as from methods, and the app has one window.
pub(super) fn pal() -> &'static Palette {
    if IS_LIGHT.load(Ordering::Relaxed) {
        &LIGHT
    } else {
        &DARK
    }
}

/// The sizes the mod rows are built from.
pub(super) fn metrics() -> &'static Metrics {
    if IS_LARGE.load(Ordering::Relaxed) {
        &LARGE
    } else {
        &COMPACT
    }
}

/// Sets the row size. Nothing else needs telling: the rows read this while drawing.
pub(super) fn set_row_size(size: RowSize) {
    IS_LARGE.store(size == RowSize::Large, Ordering::Relaxed);
}

/// The scheme the desktop asks for, which "System" follows.
pub(super) fn set_system_scheme(light: bool) {
    SYSTEM_IS_LIGHT.store(light, Ordering::Relaxed);
}

/// Switches the palette and writes the matching visuals. Call this instead of
/// `ctx.set_visuals`, or the two halves of a scheme disagree.
pub(super) fn apply(ctx: &egui::Context, choice: Option<GuiTheme>) {
    let light = match choice {
        Some(GuiTheme::Light) => true,
        Some(GuiTheme::Dark) => false,
        None => SYSTEM_IS_LIGHT.load(Ordering::Relaxed),
    };
    IS_LIGHT.store(light, Ordering::Relaxed);
    ctx.set_visuals(visuals(light));
}

pub(super) fn tune_style(style: &mut egui::Style) {
    style.spacing.window_margin = egui::Margin::same(12.0);
    style.spacing.menu_margin = egui::Margin::same(8.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
}

fn visuals(light: bool) -> egui::Visuals {
    let p = if light { &LIGHT } else { &DARK };
    let mut v = if light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };

    v.panel_fill = p.panel;
    v.window_fill = p.panel;
    v.extreme_bg_color = p.bg;
    v.faint_bg_color = p.control;
    v.window_stroke = Stroke::new(1.0, p.border_light);
    v.window_rounding = Rounding::ZERO;
    v.menu_rounding = Rounding::ZERO;

    v.widgets.noninteractive.bg_fill = p.panel;
    v.widgets.noninteractive.weak_bg_fill = p.panel;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.inactive.bg_fill = p.control;
    v.widgets.inactive.weak_bg_fill = p.control;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border_light);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.hovered.bg_fill = p.control_hover;
    v.widgets.hovered.weak_bg_fill = p.control_hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.border_light);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text_bright);
    v.widgets.active.bg_fill = p.control_active;
    v.widgets.active.weak_bg_fill = p.control_active;
    v.widgets.active.bg_stroke = Stroke::new(1.0, p.accent_fg);
    v.widgets.active.fg_stroke = Stroke::new(1.0, p.text_bright);
    v.widgets.open.bg_fill = p.control;
    v.widgets.open.weak_bg_fill = p.control;
    v.widgets.open.bg_stroke = Stroke::new(1.0, p.border_light);
    v.widgets.open.fg_stroke = Stroke::new(1.0, p.text);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.rounding = Rounding::ZERO;
    }

    // The selection fill sits under text, so the light scheme keeps it weak
    // enough for near-black text to stay readable on top.
    v.selection.bg_fill = p.accent.gamma_multiply(if light { 0.30 } else { 0.4 });
    v.selection.stroke = Stroke::new(1.0, p.accent_fg);
    v.hyperlink_color = p.accent_fg;
    v.warn_fg_color = p.warn;
    v.error_fg_color = p.err;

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
