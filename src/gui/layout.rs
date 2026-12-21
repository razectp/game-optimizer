//! Layout helpers: shared scroll-area ids, responsive breakpoints and modal
//! sizing/rendering used across the GUI views.

use super::*;

pub(super) const SCROLL_AREA_IDS: &[&str] = &[
    "responsive-body-scroll",
    "main-games-scroll",
    "main-logs-scroll",
    "sidebar-settings-scroll",
    "tunnel-modal-scroll",
    "process-modal-content-scroll",
    "process-list-scroll",
    "custom-games-scroll",
    "builtin-games-scroll",
    "reclaim-rules-scroll",
    "protected-rules-scroll",
    "macro-modal-scroll",
    "macro-rules-scroll",
];

pub(super) fn narrow_layout(width: f32) -> bool {
    width < 760.0
}

pub(super) fn contain_list_scroll(ui: &egui::Ui, viewport: egui::Rect) {
    // At the list boundary egui normally passes the remaining wheel delta to
    // its parent. Keep the surrounding dialog/body still while hovering a list.
    let hover_rect = viewport.expand2(Vec2::new(ui.spacing().scroll.bar_width, 0.0));
    if ui.rect_contains_pointer(hover_rect) {
        ui.input_mut(|input| input.smooth_scroll_delta.y = 0.0);
    }
}

pub(super) fn modal_size(content_rect: egui::Rect, ideal: Vec2) -> Vec2 {
    let margin = 28.0;
    let max_w = (content_rect.width() - margin).max(300.0);
    let max_h = (content_rect.height() - margin).max(240.0);
    Vec2::new(ideal.x.min(max_w), ideal.y.min(max_h))
}

/// Ideal size for the large macros modal: 94% of the viewport width and
/// 92% of its height, capped at 1100x900. `modal_size` applies the final
/// viewport-margin clamp on top of this.
pub(super) fn macro_modal_ideal_size(content_rect: egui::Rect) -> Vec2 {
    Vec2::new(
        (content_rect.width() * 0.94).min(1100.0),
        (content_rect.height() * 0.92).min(900.0),
    )
}

pub(super) fn game_card_layout(total_w: f32) -> (usize, f32) {
    let gap = 10.0;
    let cols = ((total_w + gap) / 290.0).floor().clamp(1.0, 4.0) as usize;
    let card_w = ((total_w - gap * (cols.saturating_sub(1) as f32)) / cols as f32).max(230.0);
    (cols, card_w)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn show_centered_modal<R>(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    subtitle: Option<&str>,
    ideal_size: Vec2,
    accent_border: bool,
    allow_escape_close: bool,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> (bool, R) {
    let size = modal_size(ctx.content_rect(), ideal_size);
    let inner_size = (size - Vec2::splat(36.0)).max(Vec2::new(260.0, 200.0));
    let border = if accent_border {
        ACCENT.gamma_multiply(0.85)
    } else {
        STROKE_STRONG
    };
    let frame = egui::Frame::new()
        .fill(BG_MODAL)
        .stroke(Stroke::new(1.2, border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(18))
        .shadow(ctx.style_of(egui::Theme::Dark).visuals.popup_shadow);

    let mut close_clicked = false;
    let modal_resp = egui::Modal::new(egui::Id::new(id))
        .backdrop_color(Color32::from_black_alpha(175))
        .frame(frame)
        .show(ctx, |ui| {
            ui.allocate_ui_with_layout(inner_size, egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_min_size(inner_size);
                ui.set_max_size(inner_size);

                ui.horizontal(|ui| {
                    let title_w = (inner_size.x - 40.0).max(160.0);
                    let header_h = if subtitle.is_some() { 38.0 } else { 24.0 };
                    ui.allocate_ui_with_layout(
                        Vec2::new(title_w, header_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_max_width(title_w);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(title).color(TEXT).size(16.0).strong(),
                                )
                                .truncate(),
                            );
                            if let Some(sub) = subtitle {
                                ui.add(
                                    egui::Label::new(RichText::new(sub).color(MUTED).size(12.0))
                                        .truncate(),
                                );
                            }
                        },
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if styled_button(
                            ui,
                            RichText::new("✕").color(MUTED).size(13.0).strong(),
                            Some(Vec2::splat(28.0)),
                            BG_RAISED,
                            BG_ROW,
                            ACCENT_SOFT,
                            Stroke::new(1.0, STROKE),
                            7,
                        )
                        .on_hover_text("Fechar (Esc)")
                        .clicked()
                        {
                            close_clicked = true;
                        }
                    });
                });

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(8.0);

                body(ui)
            })
            .inner
        });

    let escape_pressed = allow_escape_close
        && modal_resp.is_top_modal
        && !modal_resp.any_popup_open
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));

    let should_close = close_clicked
        || (!modal_resp.any_popup_open && modal_resp.backdrop_response.clicked())
        || modal_resp.response.should_close()
        || escape_pressed;

    (should_close, modal_resp.inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn all_scroll_areas_have_independent_stable_ids() {
        let unique: HashSet<_> = SCROLL_AREA_IDS.iter().copied().collect();
        assert_eq!(unique.len(), SCROLL_AREA_IDS.len());
    }

    #[test]
    fn narrow_layout_breakpoint_keeps_sidebar_in_vertical_scroll_content() {
        assert!(narrow_layout(640.0));
        assert!(!narrow_layout(880.0));
    }

    struct ScrollSnapshot {
        first_id: egui::Id,
        first_rect: egui::Rect,
        first_offset: f32,
        first_max: f32,
        sibling_offset: f32,
        parent_offset: f32,
    }

    fn scroll_fixture(
        ctx: &egui::Context,
        pointer: Option<egui::Pos2>,
        delta: f32,
        contain: bool,
    ) -> ScrollSnapshot {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 320.0),
            )),
            events: pointer.map(egui::Event::PointerMoved).into_iter().collect(),
            ..Default::default()
        };
        let mut snapshot = None;
        let output = ctx.run_ui(input, |ui| {
            // Inject the same wheel delta consumed by egui's ScrollArea, without
            // making this regression depend on platform wheel smoothing.
            ui.input_mut(|input| input.smooth_scroll_delta = egui::vec2(0.0, delta));
            let parent = egui::ScrollArea::vertical()
                .id_salt(SCROLL_AREA_IDS[5])
                .max_height(220.0)
                .auto_shrink([false; 2])
                .show(ui, |ui| {
                    let first = egui::ScrollArea::vertical()
                        .id_salt(SCROLL_AREA_IDS[6])
                        .max_height(80.0)
                        .auto_shrink([false; 2])
                        .show(ui, |ui| {
                            ui.allocate_space(egui::vec2(200.0, 500.0));
                        });
                    if contain {
                        contain_list_scroll(ui, first.inner_rect);
                    }
                    let sibling = egui::ScrollArea::vertical()
                        .id_salt(SCROLL_AREA_IDS[7])
                        .max_height(80.0)
                        .auto_shrink([false; 2])
                        .show(ui, |ui| {
                            ui.allocate_space(egui::vec2(200.0, 500.0));
                        });
                    ui.allocate_space(egui::vec2(200.0, 400.0));
                    (first, sibling)
                });
            let (first, sibling) = parent.inner;
            snapshot = Some(ScrollSnapshot {
                first_id: first.id,
                first_rect: first.inner_rect,
                first_offset: first.state.offset.y,
                first_max: first.content_size.y - first.inner_rect.height(),
                sibling_offset: sibling.state.offset.y,
                parent_offset: parent.state.offset.y,
            });
        });
        output.drop_without_applying_deltas();
        snapshot.unwrap()
    }

    #[test]
    fn wheel_at_process_list_boundary_does_not_scroll_the_dialog() {
        for contain in [false, true] {
            let ctx = egui::Context::default();
            ctx.set_fonts(egui::FontDefinitions::empty());
            let initial = scroll_fixture(&ctx, None, 0.0, contain);
            let mut state = egui::scroll_area::State::load(&ctx, initial.first_id).unwrap();
            state.offset.y = initial.first_max;
            state.store(&ctx, initial.first_id);
            let result = scroll_fixture(&ctx, Some(initial.first_rect.center()), -40.0, contain);
            assert_eq!(result.sibling_offset, 0.0);
            if contain {
                assert_eq!(result.parent_offset, 0.0);
            } else {
                assert!(
                    result.parent_offset > 0.0,
                    "fixture must reproduce scroll chaining"
                );
            }
        }
    }

    #[test]
    fn wheel_scrolls_only_the_hovered_process_list() {
        let ctx = egui::Context::default();
        ctx.set_fonts(egui::FontDefinitions::empty());
        let initial = scroll_fixture(&ctx, None, 0.0, true);
        let result = scroll_fixture(&ctx, Some(initial.first_rect.center()), -40.0, true);
        assert!(result.first_offset > 0.0);
        assert_eq!(result.sibling_offset, 0.0);
        assert_eq!(result.parent_offset, 0.0);
    }

    #[test]
    fn modal_size_fits_within_small_default_and_large_viewports() {
        let macro_ideal = egui::vec2(820.0, 620.0);
        for (vw, vh, expected) in [
            (640.0, 420.0, egui::vec2(612.0, 392.0)),
            (880.0, 560.0, egui::vec2(820.0, 532.0)),
            (1040.0, 680.0, egui::vec2(820.0, 620.0)),
            (1920.0, 1080.0, egui::vec2(820.0, 620.0)),
        ] {
            let content = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(vw, vh));
            let sized = modal_size(content, macro_ideal);
            assert_eq!(sized, expected, "unexpected modal size for {vw}x{vh}");
            assert!(sized.x <= vw - 28.0);
            assert!(sized.y <= vh - 28.0);
        }

        let small_content = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(640.0, 420.0));
        for ideal in [egui::vec2(780.0, 580.0), egui::vec2(660.0, 560.0)] {
            let sized = modal_size(small_content, ideal);
            assert!(sized.x <= 612.0);
            assert!(sized.y <= 392.0);
        }
    }

    #[test]
    fn macro_modal_ideal_size_uses_most_of_viewport_with_cap() {
        let large = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1920.0, 1080.0));
        assert_eq!(macro_modal_ideal_size(large), egui::vec2(1100.0, 900.0));

        let medium = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 700.0));
        let sized = macro_modal_ideal_size(medium);
        assert!(
            (sized.x - 846.0).abs() < 0.01,
            "94% of width, got {}",
            sized.x
        );
        assert!(
            (sized.y - 644.0).abs() < 0.01,
            "92% of height, got {}",
            sized.y
        );
        assert!(sized.x <= 1100.0 && sized.y <= 900.0);
    }

    #[test]
    fn game_card_layout_scales_fluidly_across_widths() {
        assert_eq!(game_card_layout(360.0), (1, 360.0));

        let (cols_600, w_600) = game_card_layout(600.0);
        assert_eq!(cols_600, 2);
        assert!((w_600 - 295.0).abs() < 0.01);

        let (cols_920, w_920) = game_card_layout(920.0);
        assert_eq!(cols_920, 3);
        assert!((w_920 - 300.0).abs() < 0.01);

        let (cols_1280, w_1280) = game_card_layout(1280.0);
        assert_eq!(cols_1280, 4);
        assert!((w_1280 - 312.5).abs() < 0.01);
    }

    #[test]
    fn centered_modal_renders_centered_inside_viewport_and_respects_escape_guard() {
        let ctx = egui::Context::default();
        ctx.set_fonts(egui::FontDefinitions::empty());
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1040.0, 680.0));

        let run_frame = |events: Vec<egui::Event>, allow_escape: bool| {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            };
            let mut body_rect = egui::Rect::NOTHING;
            let mut should_close = false;
            let output = ctx.run_ui(input, |_ui| {
                let (closed, rect) = show_centered_modal(
                    &ctx,
                    "test_centered_modal",
                    "Modal de Teste",
                    Some("Subtítulo de teste"),
                    egui::vec2(820.0, 620.0),
                    true,
                    allow_escape,
                    |ui| {
                        let rect = ui.max_rect();
                        ui.allocate_space(ui.available_size());
                        rect
                    },
                );
                should_close = closed;
                body_rect = rect;
            });
            output.drop_without_applying_deltas();
            (should_close, body_rect)
        };

        // Frame 1: settles modal layout
        let (closed_1, _) = run_frame(Vec::new(), true);
        assert!(!closed_1);

        // Frame 2: verify centered bounds & Escape blocked when allow_escape_close is false
        let escape_event = egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let (closed_2, rect_2) = run_frame(vec![escape_event.clone()], false);
        assert!(!closed_2);
        assert!(
            screen.contains_rect(rect_2),
            "modal rect {rect_2:?} outside {screen:?}"
        );
        assert!((rect_2.center().x - screen.center().x).abs() <= 4.0);
        assert!(
            (rect_2.width() - 784.0).abs() <= 4.0,
            "expected inner width ~784, got {}",
            rect_2.width()
        );

        // Frame 3: Escape closes when allow_escape_close is true
        let (closed_3, _) = run_frame(vec![escape_event], true);
        assert!(closed_3);
    }

    #[test]
    fn combobox_inside_centered_modal_keeps_modal_open_on_popup_escape() {
        let ctx = egui::Context::default();
        ctx.set_fonts(egui::FontDefinitions::empty());
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1040.0, 680.0));
        let mut selected = "F1".to_string();

        let run_step = |events: Vec<egui::Event>, selected: &mut String| {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            };
            let mut should_close = false;
            let mut btn_rect = egui::Rect::NOTHING;
            let output = ctx.run_ui(input, |_ui| {
                let (closed, rect) = show_centered_modal(
                    &ctx,
                    "test_combo_modal",
                    "Modal Combo",
                    None,
                    egui::vec2(640.0, 480.0),
                    false,
                    true,
                    |ui| {
                        let resp = egui::ComboBox::from_id_salt("test-modal-combo")
                            .selected_text(selected.as_str())
                            .show_ui(ui, |ui| {
                                ui.selectable_value(selected, "F1".into(), "F1");
                                ui.selectable_value(selected, "F2".into(), "F2");
                            });
                        resp.response.rect
                    },
                );
                should_close = closed;
                btn_rect = rect;
            });
            output.drop_without_applying_deltas();
            (should_close, btn_rect)
        };

        let _ = run_step(Vec::new(), &mut selected);
        let (_, combo_rect) = run_step(Vec::new(), &mut selected);

        // Click ComboBox to open its popup
        let click_pos = combo_rect.center();
        let (closed_open, _) = run_step(
            vec![
                egui::Event::PointerMoved(click_pos),
                egui::Event::PointerButton {
                    pos: click_pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos: click_pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            &mut selected,
        );
        assert!(!closed_open);
        assert!(egui::Popup::is_any_open(&ctx));

        // Pressing Escape while ComboBox popup is open should close only the popup, not the modal
        let (closed_after_esc, _) = run_step(
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            &mut selected,
        );
        assert!(!closed_after_esc);
    }
}
