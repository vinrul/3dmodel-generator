use egui::{Align2, Color32, Key, Pos2, Rect, Sense, Stroke, Vec2};
use crate::theme::ThemeTokens;

use crate::widgets::common::{
    clamp_range, corner_radius, format_number, parse_number, with_alpha, WidgetResponse,
};

pub struct SliderConfig<'a> {
    pub label: &'a str,
    pub range: std::ops::RangeInclusive<f32>,
    pub step: f32,
    pub default_value: f32,
    pub suffix: &'a str,
    pub decimals: usize,
}

pub fn hf_slider(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    value: &mut f32,
    cfg: SliderConfig<'_>,
) -> WidgetResponse {
    let min = *cfg.range.start();
    let max = *cfg.range.end();
    let width = ui.available_width();
    let (rect, allocation) = ui.allocate_exact_size(Vec2::new(width, 42.0), Sense::hover());
    let id = allocation.id;

    let track_rect = Rect::from_min_max(
        Pos2::new(rect.left(), rect.top() + 29.0),
        Pos2::new(rect.right(), rect.top() + 34.0),
    );
    let track_interaction = Rect::from_min_max(
        Pos2::new(rect.left(), rect.top() + 20.0),
        Pos2::new(rect.right(), rect.top() + 42.0),
    );
    let value_rect = Rect::from_min_max(
        Pos2::new(rect.right() - 96.0, rect.top()),
        Pos2::new(rect.right(), rect.top() + 19.0),
    );

    let track_response = ui.interact(
        track_interaction,
        id.with("slider_track"),
        Sense::click_and_drag(),
    );
    let value_response = ui.interact(
        value_rect,
        id.with("slider_value"),
        Sense::click(),
    );

    let editing_key = id.with("slider_editing");
    let buffer_key = id.with("slider_buffer");
    let focus_key = id.with("slider_focus");
    let drag_key = id.with("slider_drag_changed");
    let mut editing = ui
        .memory(|memory| memory.data.get_temp::<bool>(editing_key))
        .unwrap_or(false);
    let mut response = WidgetResponse::NONE;

    ui.painter().text(
        Pos2::new(rect.left(), rect.top() + 1.0),
        Align2::LEFT_TOP,
        cfg.label,
        theme.proportional_font(12.5),
        theme.colors.text_secondary,
    );

    let value_changed = |old: f32, new: f32| (old - new).abs() > 1.0e-6;
    if editing {
        let mut buffer = ui
            .memory(|memory| memory.data.get_temp::<String>(buffer_key))
            .unwrap_or_else(|| format_number(*value, cfg.decimals));
        let edit_response = ui.put(
            value_rect,
            egui::TextEdit::singleline(&mut buffer)
                .frame(false)
                .font(theme.mono_font(12.0))
                .text_color(theme.colors.text_primary),
        );
        let should_focus = ui
            .memory(|memory| memory.data.get_temp::<bool>(focus_key))
            .unwrap_or(false);
        if should_focus {
            edit_response.request_focus();
            ui.memory_mut(|memory| memory.data.insert_temp(focus_key, false));
        }
        let enter = ui.input(|input| input.key_pressed(Key::Enter));
        let escape = ui.input(|input| input.key_pressed(Key::Escape));
        if escape {
            ui.memory_mut(|memory| memory.data.insert_temp(editing_key, false));
        } else if enter || (edit_response.lost_focus() && !should_focus) {
            if let Some(parsed) = parse_number(&buffer) {
                let clamped = clamp_range(parsed, min, max);
                if value_changed(*value, clamped) {
                    *value = clamped;
                    response = WidgetResponse::COMMITTED;
                }
            }
            ui.memory_mut(|memory| memory.data.insert_temp(editing_key, false));
        }
        ui.memory_mut(|memory| memory.data.insert_temp(buffer_key, buffer));
    } else {
        let value_text = format!(
            "{}{}",
            format_number(*value, cfg.decimals),
            if cfg.suffix.is_empty() {
                String::new()
            } else {
                format!(" {}", cfg.suffix)
            }
        );
        ui.painter().text(
            Pos2::new(value_rect.right(), value_rect.center().y),
            Align2::RIGHT_CENTER,
            value_text,
            theme.mono_font(12.0),
            if value_response.hovered() {
                theme.colors.accent_hover
            } else {
                theme.colors.text_primary
            },
        );

        if value_response.clicked() {
            editing = true;
            ui.memory_mut(|memory| {
                memory.data.insert_temp(editing_key, true);
                memory
                    .data
                    .insert_temp(buffer_key, format_number(*value, cfg.decimals));
                memory.data.insert_temp(focus_key, true);
            });
        }

        if track_response.drag_started() {
            ui.memory_mut(|memory| memory.data.insert_temp(drag_key, false));
        }
        if track_response.double_clicked() {
            let old = *value;
            *value = clamp_range(cfg.default_value, min, max);
            if value_changed(old, *value) {
                response = WidgetResponse::COMMITTED;
            }
        } else if (track_response.clicked() || track_response.dragged()) && !editing {
            if let Some(pointer) = track_response.interact_pointer_pos() {
                let t = ((pointer.x - track_rect.left()) / track_rect.width().max(1.0))
                    .clamp(0.0, 1.0);
                let mut next = min + (max - min) * t;
                if ui.input(|input| input.modifiers.shift) {
                    let fine = cfg.step.max(1.0e-5) * 0.1;
                    next = (next / fine).round() * fine;
                }
                let next = clamp_range(next, min, max);
                if value_changed(*value, next) {
                    *value = next;
                    response.changed = true;
                    if track_response.dragged() {
                        ui.memory_mut(|memory| memory.data.insert_temp(drag_key, true));
                    }
                }
            }
            if track_response.clicked() {
                response.committed = true;
            }
        }

        if track_response.drag_stopped() {
            let changed = ui
                .memory(|memory| memory.data.get_temp::<bool>(drag_key))
                .unwrap_or(false);
            if changed {
                response.committed = true;
            }
            ui.memory_mut(|memory| memory.data.insert_temp(drag_key, false));
        }
    }

    let normalized = if max > min {
        ((*value - min) / (max - min)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let thumb_x = track_rect.left() + track_rect.width() * normalized;
    let hover_grow = ui.ctx().animate_bool(track_response.id.with("hover"), track_response.hovered());
    let thumb_radius = 6.5 + hover_grow * 1.0;

    ui.painter().rect_filled(
        track_rect,
        corner_radius(theme.radii.pill),
        theme.colors.bg_input,
    );

    let zero_t = if min < 0.0 && max > 0.0 {
        (0.0 - min) / (max - min)
    } else {
        0.0
    };
    let zero_x = track_rect.left() + track_rect.width() * zero_t;
    let fill_left = zero_x.min(thumb_x);
    let fill_right = zero_x.max(thumb_x);
    if fill_right - fill_left > 0.5 {
        ui.painter().rect_filled(
            Rect::from_min_max(
                Pos2::new(fill_left, track_rect.top()),
                Pos2::new(fill_right, track_rect.bottom()),
            ),
            corner_radius(theme.radii.pill),
            theme.colors.accent_primary,
        );
    }

    if max > min {
        let default_t = ((cfg.default_value - min) / (max - min)).clamp(0.0, 1.0);
        let default_x = track_rect.left() + track_rect.width() * default_t;
        ui.painter().line_segment(
            [
                Pos2::new(default_x, track_rect.top() - 2.0),
                Pos2::new(default_x, track_rect.bottom() + 2.0),
            ],
            Stroke::new(1.0_f32, with_alpha(theme.colors.text_muted, 180)),
        );
    }

    let thumb_center = Pos2::new(thumb_x, track_rect.center().y);
    ui.painter().circle_filled(
        Pos2::new(thumb_center.x, thumb_center.y + 1.5),
        thumb_radius,
        Color32::from_black_alpha(90),
    );
    ui.painter().circle_filled(
        thumb_center,
        thumb_radius,
        Color32::from_rgb(248, 250, 252),
    );
    ui.painter().circle_stroke(
        thumb_center,
        thumb_radius,
        Stroke::new(2.0_f32, theme.colors.accent_primary),
    );

    response
}
