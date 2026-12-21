//! Visual theme: color tokens, fonts and egui style for the GUI.

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke, Vec2,
};

/// Warm amber — primary actions / brand energy.
pub(super) const ACCENT: Color32 = Color32::from_rgb(245, 158, 11);

pub(super) const ACCENT_SOFT: Color32 = Color32::from_rgb(58, 42, 18);

/// Calm emerald for “all good” status.
pub(super) const OK: Color32 = Color32::from_rgb(16, 185, 129);

pub(super) const BG: Color32 = Color32::from_rgb(15, 17, 22);

pub(super) const BG_RAISED: Color32 = Color32::from_rgb(22, 26, 34);

pub(super) const BG_ROW: Color32 = Color32::from_rgb(30, 35, 46);

pub(super) const STROKE: Color32 = Color32::from_rgb(45, 52, 66);

pub(super) const TEXT: Color32 = Color32::from_rgb(243, 244, 246);

pub(super) const MUTED: Color32 = Color32::from_rgb(156, 163, 175);

pub(super) const WARN: Color32 = Color32::from_rgb(249, 115, 22);

pub(super) const TUNNEL_COLOR: Color32 = Color32::from_rgb(56, 189, 248);

pub(super) const BG_MODAL: Color32 = Color32::from_rgb(18, 21, 28);

pub(super) const STROKE_STRONG: Color32 = Color32::from_rgb(62, 72, 92);

pub(super) const DANGER: Color32 = Color32::from_rgb(239, 68, 68);

pub(super) const DANGER_BG: Color32 = Color32::from_rgb(88, 28, 28);

pub(super) const DANGER_TEXT: Color32 = Color32::from_rgb(254, 202, 202);

pub(super) const ACCENT_TEXT: Color32 = Color32::from_rgb(20, 15, 8);

pub(super) fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    #[cfg(windows)]
    let candidates = [
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\calibri.ttf",
    ];
    #[cfg(not(windows))]
    let candidates = [
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf",
        "/usr/share/fonts/cantarell/Cantarell-Regular.otf",
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("ui".into(), FontData::from_owned(bytes).into());
            if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
                family.insert(0, "ui".into());
            }
            break;
        }
    }
    ctx.set_fonts(fonts);
}

pub(super) fn style_visuals(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = BG_MODAL;
    visuals.override_text_color = Some(TEXT);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, STROKE);
    visuals.widgets.inactive.bg_fill = BG_ROW;
    visuals.widgets.inactive.weak_bg_fill = BG_RAISED;
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(45, 52, 66);
    visuals.widgets.active.bg_fill = ACCENT_SOFT;
    visuals.selection.bg_fill = ACCENT_SOFT;
    visuals.extreme_bg_color = Color32::from_rgb(12, 14, 18);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);
    ctx.set_visuals(visuals);

    ctx.style_mut_of(egui::Theme::Dark, |style| {
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.button_padding = Vec2::new(12.0, 7.0);
        style.spacing.window_margin = egui::Margin::same(12);
        style.spacing.indent = 12.0;
    });
}

pub(super) fn paint_bg(ui: &egui::Ui) {
    let rect = ui.max_rect();
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, BG);
    let accent_line = egui::Rect::from_min_size(rect.min, Vec2::new(rect.width(), 2.0));
    painter.rect_filled(accent_line, 0.0, ACCENT.gamma_multiply(0.45));
}
