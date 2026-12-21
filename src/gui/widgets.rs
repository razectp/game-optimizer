//! Reusable egui widgets and small visual building blocks.

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, RichText, Sense, Stroke, Vec2,
};

use crate::macros::{key_display_label, SUPPORTED_KEYS};

use super::*;

pub(super) fn egui_key_to_code(key: egui::Key) -> Option<&'static str> {
    match key {
        egui::Key::F1 => Some("F1"),
        egui::Key::F2 => Some("F2"),
        egui::Key::F3 => Some("F3"),
        egui::Key::F4 => Some("F4"),
        egui::Key::F5 => Some("F5"),
        egui::Key::F6 => Some("F6"),
        egui::Key::F7 => Some("F7"),
        egui::Key::F8 => Some("F8"),
        egui::Key::F9 => Some("F9"),
        egui::Key::F10 => Some("F10"),
        egui::Key::F11 => Some("F11"),
        egui::Key::F12 => Some("F12"),
        egui::Key::Num0 => Some("0"),
        egui::Key::Num1 => Some("1"),
        egui::Key::Num2 => Some("2"),
        egui::Key::Num3 => Some("3"),
        egui::Key::Num4 => Some("4"),
        egui::Key::Num5 => Some("5"),
        egui::Key::Num6 => Some("6"),
        egui::Key::Num7 => Some("7"),
        egui::Key::Num8 => Some("8"),
        egui::Key::Num9 => Some("9"),
        egui::Key::Space => Some("SPACE"),
        egui::Key::Tab => Some("TAB"),
        egui::Key::Enter => Some("ENTER"),
        egui::Key::Backspace => Some("BACKSPACE"),
        egui::Key::Insert => Some("INSERT"),
        egui::Key::Delete => Some("DELETE"),
        egui::Key::Home => Some("HOME"),
        egui::Key::End => Some("END"),
        egui::Key::PageUp => Some("PAGEUP"),
        egui::Key::PageDown => Some("PAGEDOWN"),
        egui::Key::ArrowUp => Some("UP"),
        egui::Key::ArrowDown => Some("DOWN"),
        egui::Key::ArrowLeft => Some("LEFT"),
        egui::Key::ArrowRight => Some("RIGHT"),
        egui::Key::A => Some("A"),
        egui::Key::B => Some("B"),
        egui::Key::C => Some("C"),
        egui::Key::D => Some("D"),
        egui::Key::E => Some("E"),
        egui::Key::F => Some("F"),
        egui::Key::G => Some("G"),
        egui::Key::H => Some("H"),
        egui::Key::I => Some("I"),
        egui::Key::J => Some("J"),
        egui::Key::K => Some("K"),
        egui::Key::L => Some("L"),
        egui::Key::M => Some("M"),
        egui::Key::N => Some("N"),
        egui::Key::O => Some("O"),
        egui::Key::P => Some("P"),
        egui::Key::Q => Some("Q"),
        egui::Key::R => Some("R"),
        egui::Key::S => Some("S"),
        egui::Key::T => Some("T"),
        egui::Key::U => Some("U"),
        egui::Key::V => Some("V"),
        egui::Key::W => Some("W"),
        egui::Key::X => Some("X"),
        egui::Key::Y => Some("Y"),
        egui::Key::Z => Some("Z"),
        _ => None,
    }
}

pub(super) fn key_combo_box(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    key: &mut String,
    width: f32,
    allow_disable: bool,
    accent_when_set: bool,
) -> bool {
    let prev = key.clone();
    let label = if key.is_empty() {
        "Desativado".to_string()
    } else {
        key_display_label(key).to_string()
    };
    let text_color = if key.is_empty() {
        MUTED
    } else if accent_when_set {
        ACCENT
    } else {
        TEXT
    };
    egui::ComboBox::from_id_salt(id_salt)
        .selected_text(RichText::new(label).color(text_color).strong().size(12.0))
        .width(width)
        .show_ui(ui, |ui| {
            if allow_disable {
                ui.selectable_value(key, String::new(), "Desativado");
                ui.separator();
            }
            let mut last_cat = "";
            for spec in SUPPORTED_KEYS {
                if allow_disable && spec.vk == 0 {
                    continue;
                }
                if spec.category != last_cat {
                    if !last_cat.is_empty() {
                        ui.separator();
                    }
                    ui.label(
                        RichText::new(spec.category)
                            .color(MUTED)
                            .size(10.5)
                            .strong(),
                    );
                    last_cat = spec.category;
                }
                ui.selectable_value(key, spec.code.to_string(), spec.label);
            }
        });
    *key != prev
}

pub(super) fn status_dot(ui: &mut egui::Ui, color: Color32, radius: f32) {
    let side = (radius * 2.0 + 2.0).max(8.0);
    let spot = ui.allocate_response(Vec2::splat(side), Sense::hover());
    ui.painter()
        .circle_filled(spot.rect.center(), radius, color);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn styled_button(
    ui: &mut egui::Ui,
    label: impl Into<egui::WidgetText>,
    size: Option<Vec2>,
    inactive_bg: Color32,
    hovered_bg: Color32,
    active_bg: Color32,
    stroke: Stroke,
    corner: u8,
) -> egui::Response {
    ui.scope(|ui| {
        let w = &mut ui.style_mut().visuals.widgets;
        w.inactive.bg_fill = inactive_bg;
        w.inactive.weak_bg_fill = inactive_bg;
        w.inactive.bg_stroke = stroke;
        w.inactive.corner_radius = CornerRadius::same(corner);
        w.hovered.bg_fill = hovered_bg;
        w.hovered.bg_stroke = stroke;
        w.hovered.corner_radius = CornerRadius::same(corner);
        w.active.bg_fill = active_bg;
        w.active.bg_stroke = stroke;
        w.active.corner_radius = CornerRadius::same(corner);
        let btn = egui::Button::new(label)
            .stroke(stroke)
            .corner_radius(corner);
        match size {
            Some(sz) => ui.add_sized(sz, btn),
            None => ui.add(btn),
        }
    })
    .inner
}

pub(super) fn primary_button(
    ui: &mut egui::Ui,
    label: &str,
    size: Option<Vec2>,
    text_size: f32,
) -> egui::Response {
    styled_button(
        ui,
        RichText::new(label)
            .color(ACCENT_TEXT)
            .size(text_size)
            .strong(),
        size,
        ACCENT,
        Color32::from_rgb(251, 177, 45),
        Color32::from_rgb(217, 136, 6),
        Stroke::NONE,
        7,
    )
}

pub(super) fn secondary_button(
    ui: &mut egui::Ui,
    label: impl Into<egui::WidgetText>,
    size: Option<Vec2>,
) -> egui::Response {
    styled_button(
        ui,
        label,
        size,
        BG_ROW,
        Color32::from_rgb(45, 52, 66),
        ACCENT_SOFT,
        Stroke::new(1.0, STROKE),
        7,
    )
}

pub(super) fn danger_button(
    ui: &mut egui::Ui,
    label: &str,
    size: Option<Vec2>,
    text_size: f32,
) -> egui::Response {
    styled_button(
        ui,
        RichText::new(label)
            .color(DANGER_TEXT)
            .size(text_size)
            .strong(),
        size,
        DANGER_BG,
        Color32::from_rgb(118, 36, 36),
        Color32::from_rgb(140, 42, 42),
        Stroke::new(1.0, DANGER.gamma_multiply(0.55)),
        7,
    )
}

pub(super) fn section_label(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).color(MUTED).size(11.0).strong());
    ui.add_space(4.0);
}

pub(super) fn status_chip(ui: &mut egui::Ui, watching: bool) {
    let (label, color) = if watching {
        ("Vigiando", OK)
    } else {
        ("Em espera", MUTED)
    };
    egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(
            color.r(),
            color.g(),
            color.b(),
            28,
        ))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.45)))
        .corner_radius(16.0)
        .inner_margin(egui::Margin::symmetric(10, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                status_dot(ui, color, 3.5);
                ui.label(RichText::new(label).color(color).size(12.0).strong());
            });
        });
}

pub(super) fn kpi_badge(
    ui: &mut egui::Ui,
    label: &str,
    value: &str,
    dot: Option<Color32>,
    accent: Color32,
) {
    egui::Frame::new()
        .fill(BG_RAISED)
        .stroke(Stroke::new(1.0, STROKE))
        .corner_radius(7.0)
        .inner_margin(egui::Margin::symmetric(10, 5))
        .show(ui, |ui| {
            ui.set_min_height(18.0);
            ui.horizontal(|ui| {
                if let Some(dot_color) = dot {
                    status_dot(ui, dot_color, 3.5);
                }
                ui.label(RichText::new(label).color(MUTED).size(11.5));
                ui.label(RichText::new(value).color(accent).strong().size(12.0));
            });
        });
}

pub(super) fn kpi_button(
    ui: &mut egui::Ui,
    label: &str,
    value: &str,
    dot: Option<Color32>,
    accent: Color32,
    hover: &str,
) -> egui::Response {
    let mut job = egui::text::LayoutJob::default();
    let font = FontId::new(12.0, FontFamily::Proportional);
    if let Some(dot_color) = dot {
        job.append(
            "● ",
            0.0,
            egui::TextFormat {
                font_id: FontId::new(10.5, FontFamily::Proportional),
                color: dot_color,
                ..Default::default()
            },
        );
    }
    job.append(
        label,
        0.0,
        egui::TextFormat {
            font_id: font.clone(),
            color: MUTED,
            ..Default::default()
        },
    );
    job.append(
        &format!(" {value}"),
        0.0,
        egui::TextFormat {
            font_id: font,
            color: accent,
            ..Default::default()
        },
    );
    ui.scope(|ui| {
        ui.spacing_mut().button_padding = Vec2::new(10.0, 5.0);
        styled_button(
            ui,
            job,
            Some(Vec2::new(0.0, 28.0)),
            BG_RAISED,
            BG_ROW,
            ACCENT_SOFT,
            Stroke::new(1.0, STROKE),
            7,
        )
    })
    .inner
    .on_hover_text(hover)
}
