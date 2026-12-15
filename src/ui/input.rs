use super::icons::draw_icon;
use super::icons::IconKind;
use super::theme::{C_FAINT, FIELD_H, LABEL_W};
use super::widgets::{draw_spinner, glass_frame, glass_rect, text_width};
use egui::{Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, Vec2};

pub fn proxy_badge(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(38.0, 15.0), Sense::hover());
    let painter = ui.painter().clone();
    glass_rect(&painter, rect, 7, Color32::from_white_alpha(13), 32);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        "PROXY",
        FontId::monospace(8.5),
        Color32::from_rgba_unmultiplied(190, 200, 220, 205),
    );
}

pub fn row_label(ui: &mut egui::Ui, label: &str) {
    row_label_w(ui, label, LABEL_W);
}

pub fn row_label_w(ui: &mut egui::Ui, label: &str, width: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, FIELD_H), Sense::hover());
    ui.painter().text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.0),
        Color32::from_gray(175),
    );
}

#[allow(clippy::too_many_arguments)]
pub fn glass_input(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut String,
    hint: &str,
    password: bool,
    mut show: Option<&mut bool>,
    slot: &mut Option<egui::Id>,
    salt: &str,
    label_w: f32,
) -> bool {
    let mut changed = false;
    let total_w = ui.available_width();
    ui.allocate_ui_with_layout(
        Vec2::new(total_w, FIELD_H),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_width(total_w);
            ui.set_max_width(total_w);
            row_label_w(ui, label, label_w);
            ui.add_space(6.0);
            let visible_now = show.as_ref().map(|flag| **flag).unwrap_or(false);
            let right_pad = if show.is_some() { 50.0 } else { 28.0 };
            let field_w = ui.available_width().max(10.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(field_w, FIELD_H), Sense::hover());
            let painter = ui.painter().clone();
            painter.rect_filled(rect, CornerRadius::same(7), Color32::from_black_alpha(75));
            let paste_event_text = ui.ctx().input(|input| {
                input.events.iter().find_map(|event| match event {
                    egui::Event::Paste(text) => Some(text.clone()),
                    _ => None,
                })
            });
            let ctrl_v_pressed = ui.ctx().input(|input| {
                (input.modifiers.command || (input.modifiers.ctrl && !input.modifiers.alt))
                    && input.key_pressed(egui::Key::V)
            });
            let field_id = ui.make_persistent_id(salt);
            let inner = Rect::from_min_max(
                egui::pos2(rect.left() + 10.0, rect.top() + 5.0),
                egui::pos2(rect.right() - right_pad, rect.bottom() - 5.0),
            );
            let secondary_released = ui.ctx().input(|input| {
                input
                    .pointer
                    .button_released(egui::PointerButton::Secondary)
                    && input
                        .pointer
                        .interact_pos()
                        .map(|pos| inner.contains(pos))
                        .unwrap_or(false)
            });
            let response = ui.put(
                inner,
                egui::TextEdit::singleline(value)
                    .id(field_id)
                    .font(FontId::proportional(12.0))
                    .hint_text(hint.to_string())
                    .password(password && !visible_now)
                    .frame(egui::Frame::NONE)
                    .align(Align2::LEFT_CENTER),
            );
            *slot = Some(response.id);
            changed = response.changed();
            if response.clicked() || response.secondary_clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Focus);
                response.request_focus();
            }
            let secondary_clicked = response.secondary_clicked() || secondary_released;
            let focused = response.has_focus() || response.clicked();
            let want_clipboard = (focused || secondary_clicked)
                && (ctrl_v_pressed
                    || secondary_clicked
                    || (paste_event_text.is_some() && !changed));
            if want_clipboard {
                if let Some(text) = crate::hotkey::get_trimmed() {
                    *value = text;
                    reset_text_state(ui.ctx(), response.id, value.chars().count());
                    changed = true;
                }
            } else if focused && paste_event_text.is_some() && changed {
                let trimmed = value.trim().to_string();
                if trimmed != *value {
                    *value = trimmed;
                    reset_text_state(ui.ctx(), response.id, value.chars().count());
                }
            }
            let focus_t = ui.ctx().animate_bool_with_time(
                ui.scope_id().with(salt).with("focus"),
                response.has_focus(),
                0.15,
            );
            painter.rect_stroke(
                rect.shrink(0.5),
                CornerRadius::same(7),
                Stroke::new(
                    1.0,
                    Color32::from_white_alpha((24.0 + 46.0 * focus_t) as u8),
                ),
                egui::epaint::StrokeKind::Inside,
            );
            let buttons: &[(f32, bool)] = if show.is_some() {
                &[(12.0, true), (34.0, false)]
            } else {
                &[(12.0, false)]
            };
            for &(offset, is_eye) in buttons {
                let btn_rect = Rect::from_center_size(
                    egui::pos2(rect.right() - offset, rect.center().y),
                    Vec2::new(18.0, 18.0),
                );
                let btn_resp = ui.interact(
                    btn_rect,
                    ui.scope_id()
                        .with(salt)
                        .with(if is_eye { "eye" } else { "paste" }),
                    Sense::click(),
                );
                let hover_t = ui.ctx().animate_bool_with_time(
                    ui.scope_id()
                        .with(salt)
                        .with(if is_eye { "eye_hover" } else { "paste_hover" }),
                    btn_resp.hovered(),
                    0.15,
                );
                glass_rect(
                    &painter,
                    btn_rect,
                    6,
                    Color32::from_white_alpha((12.0 + 14.0 * hover_t) as u8),
                    (22.0 + 23.0 * hover_t) as u8,
                );
                let kind = if is_eye {
                    if show.as_ref().map(|flag| **flag).unwrap_or(false) {
                        IconKind::Eye
                    } else {
                        IconKind::EyeSlash
                    }
                } else {
                    IconKind::Clipboard
                };
                draw_icon(&painter, btn_rect, kind, Color32::from_rgb(205, 205, 215));
                if btn_resp.clicked() {
                    if is_eye {
                        if let Some(flag) = show.as_mut() {
                            **flag = !**flag;
                        }
                    } else {
                        if let Some(text) = crate::hotkey::get_trimmed() {
                            *value = text;
                            reset_text_state(ui.ctx(), response.id, value.chars().count());
                            changed = true;
                        }
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Focus);
                        response.request_focus();
                    }
                }
            }
        },
    );
    changed
}

pub fn reset_text_state(context: &egui::Context, id: egui::Id, char_count: usize) {
    let mut state = egui::widgets::text_edit::TextEditState::default();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::one(
            egui::text::CCursor::new(char_count),
        )));
    state.store(context, id);
}

pub fn section_card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let inner_w = (ui.available_width() - 24.0).max(10.0);
    let response = egui::Frame::NONE
        .fill(Color32::from_black_alpha(85))
        .stroke(Stroke::new(1.0, Color32::from_black_alpha(110)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(10)
        .outer_margin(egui::Margin {
            left: 2,
            right: 2,
            top: 0,
            bottom: 0,
        })
        .show(ui, |ui| {
            ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| {
                ui.set_width(inner_w);
                ui.set_max_width(inner_w);
                add(ui)
            })
            .inner
        });
    let rect = response.response.rect;
    ui.painter().line_segment(
        [
            egui::pos2(rect.left() + 12.0, rect.top() + 0.5),
            egui::pos2(rect.right() - 12.0, rect.top() + 0.5),
        ],
        Stroke::new(1.0, Color32::from_white_alpha(20)),
    );
    response.inner
}

pub fn section_caption(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).size(11.0).strong().color(C_FAINT));
    ui.add_space(6.0);
}

pub fn update_action_button(
    ui: &mut egui::Ui,
    label: &str,
    salt: &str,
    accent: bool,
    downloading: bool,
    progress: f32,
) -> egui::Response {
    let width = text_width(ui, label, 12.0) + 42.0;
    let (response, rect) =
        glass_frame(ui, Vec2::new(width, 26.0), 8, salt, false, 22, accent, true);
    let painter = ui.painter().clone();
    if downloading {
        let fill_w = rect.width() * progress.clamp(0.0, 1.0);
        let fill_rect =
            Rect::from_min_max(rect.min, egui::pos2(rect.left() + fill_w, rect.bottom()));
        painter.clone().with_clip_rect(rect).rect_filled(
            fill_rect,
            CornerRadius::same(8),
            Color32::from_rgba_unmultiplied(129, 140, 248, 55),
        );
    }
    let icon_center = egui::pos2(rect.left() + 14.0, rect.center().y);
    let time = ui.ctx().input(|input| input.time) as f32;
    if downloading {
        draw_spinner(
            &painter,
            icon_center,
            6.0,
            time,
            Color32::from_rgb(235, 238, 255),
        );
    } else {
        draw_icon(
            &painter,
            Rect::from_center_size(icon_center, Vec2::new(16.0, 16.0)),
            IconKind::TrayDown,
            Color32::from_rgb(235, 238, 255),
        );
    }
    painter.text(
        egui::pos2(rect.left() + 24.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.0),
        Color32::from_rgb(235, 238, 255),
    );
    response
}

pub fn status_badge(painter: &egui::Painter, rect: Rect, ok: bool, label: &str, fade: f32) {
    let fade = fade.clamp(0.0, 1.0);
    let (fill, stroke_color, text_color) = if ok {
        (
            Color32::from_rgba_unmultiplied(16, 185, 129, (30.0 * fade) as u8),
            Color32::from_rgba_unmultiplied(16, 185, 129, (175.0 * fade) as u8),
            Color32::from_rgba_unmultiplied(52, 224, 170, (255.0 * fade) as u8),
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(244, 63, 94, (28.0 * fade) as u8),
            Color32::from_rgba_unmultiplied(244, 63, 94, (170.0 * fade) as u8),
            Color32::from_rgba_unmultiplied(253, 164, 175, (255.0 * fade) as u8),
        )
    };
    painter.rect_filled(rect, CornerRadius::same(8), fill);
    painter.rect_stroke(
        rect.shrink(0.5),
        CornerRadius::same(8),
        Stroke::new(1.0, stroke_color),
        egui::epaint::StrokeKind::Inside,
    );
    let center_y = rect.center().y;
    let text_x = if ok {
        let left = rect.left() + 8.0;
        let points = [
            egui::pos2(left, center_y + 0.5),
            egui::pos2(left + 3.5, center_y + 3.5),
            egui::pos2(left + 8.0, center_y - 3.0),
        ];
        painter.line_segment([points[0], points[1]], Stroke::new(1.6, text_color));
        painter.line_segment([points[1], points[2]], Stroke::new(1.6, text_color));
        rect.center().x + 6.0
    } else {
        rect.center().x
    };
    painter.text(
        egui::pos2(text_x, center_y),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.0),
        text_color,
    );
}
