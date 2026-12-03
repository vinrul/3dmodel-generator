use egui::{Align2, Key, Rect, Sense, Stroke, Vec2};
use crate::icons::{self, Icon};
use crate::theme::ThemeTokens;

use crate::widgets::common::{
    clamp_range, corner_radius, format_number, paint_surface, paint_text_left, parse_number,
    with_alpha, WidgetResponse,
};

pub struct StepperConfig<'a> {
    pub label: Option<&'a str>,
    pub range: std::ops::RangeInclusive<f32>,
    pub step: f32,
    pub default_value: f32,
    pub suffix: &'a str,
    pub decimals: usize,
}

pub fn hf_stepper(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    value: &mut f32,
    cfg: StepperConfig<'_>,
) -> WidgetResponse {
    if let Some(label) = cfg.label {
        ui.label(
            egui::RichText::new(label)
                .size(12.0)
                .color(theme.colors.text_secondary),
        );
    }

    let min = *cfg.range.start();
    let max = *cfg.range.end();
    let width = ui.available_width();
    let height = theme.layout.control_height;
    let (rect, allocation) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let id = allocation.id;

    let button_width = 22.0_f32.min(width * 0.25);
    let value_rect = Rect::from_min_max(rect.min, egui::pos2(rect.max.x - button_width, rect.max.y));
    let up_rect = Rect::from_min_max(
        egui::pos2(rect.max.x - button_width, rect.min.y),
        egui::pos2(rect.max.x, rect.center().y),
    );
    let down_rect = Rect::from_min_max(
        egui::pos2(rect.max.x - button_width, rect.center().y),
        rect.max,
    );

    let value_response = ui.interact(
        value_rect,
        id.with("stepper_value"),
        Sense::click_and_drag(),
    );
    let up_response = ui.interact(up_rect, id.with("stepper_up"), Sense::click());
    let down_response = ui.interact(down_rect, id.with("stepper_down"), Sense::click());

    let editing_key = id.with("stepper_editing");
    let buffer_key = id.with("stepper_buffer");
    let focus_key = id.with("stepper_focus");
    let drag_key = id.with("stepper_drag_changed");
    let hold_changed_key = id.with("stepper_hold_changed");
    let mut editing = ui
        .memory(|memory| memory.data.get_temp::<bool>(editing_key))
        .unwrap_or(false);

    let mut response = WidgetResponse::NONE;
    let modifiers = ui.input(|input| input.modifiers);
    let factor = if modifiers.shift {
        0.1
    } else if modifiers.command {
        5.0
    } else {
        1.0
    };

    let hovered = value_response.hovered() || up_response.hovered() || down_response.hovered();
    let border = if editing {
        theme.colors.accent_primary
    } else if hovered {
        theme.colors.border_strong
    } else {
        theme.colors.border_subtle
    };
    paint_surface(
        ui.painter(),
        rect,
        theme.radii.sm,
        theme.colors.bg_input,
        Some((1.0_f32, border)),
    );
    if up_response.hovered() || up_response.is_pointer_button_down_on() {
        ui.painter().rect_filled(
            up_rect.shrink(1.0),
            corner_radius(theme.radii.xs),
            with_alpha(theme.colors.bg_surface_hover, 170),
        );
    }
    if down_response.hovered() || down_response.is_pointer_button_down_on() {
        ui.painter().rect_filled(
            down_rect.shrink(1.0),
            corner_radius(theme.radii.xs),
            with_alpha(theme.colors.bg_surface_hover, 170),
        );
    }
    let separator = if editing {
        theme.colors.accent_primary
    } else {
        theme.colors.border_subtle
    };
    ui.painter().line_segment(
        [up_rect.left_top(), down_rect.left_bottom()],
        Stroke::new(1.0_f32, separator),
    );
    ui.painter().line_segment(
        [up_rect.left_bottom(), up_rect.right_bottom()],
        Stroke::new(1.0_f32, theme.colors.border_subtle),
    );
    let arrow_color = |is_hovered: bool| {
        if is_hovered {
            theme.colors.accent_hover
        } else {
            theme.colors.text_secondary
        }
    };
    icons::paint_icon(
        ui.painter(),
        up_rect.shrink(5.0),
        Icon::ChevronUp,
        arrow_color(up_response.hovered()),
    );
    icons::paint_icon(
        ui.painter(),
        down_rect.shrink(5.0),
        Icon::ChevronDown,
        arrow_color(down_response.hovered()),
    );

    if editing {
        let mut buffer = ui
            .memory(|memory| memory.data.get_temp::<String>(buffer_key))
            .unwrap_or_else(|| format_number(*value, cfg.decimals));
        let edit_rect = value_rect.shrink2(Vec2::new(8.0, 4.0));
        let edit_response = ui.put(
            edit_rect,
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
            editing = false;
            ui.memory_mut(|memory| memory.data.insert_temp(editing_key, false));
        } else if enter || (edit_response.lost_focus() && !should_focus) {
            if let Some(parsed) = parse_number(&buffer) {
                let clamped = clamp_range(parsed, min, max);
                if (clamped - *value).abs() > 1.0e-6 {
                    *value = clamped;
                    response = WidgetResponse::COMMITTED;
                }
            }
            editing = false;
            ui.memory_mut(|memory| memory.data.insert_temp(editing_key, false));
        }
        ui.memory_mut(|memory| memory.data.insert_temp(buffer_key, buffer));
    } else {
        if value_response.clicked() && !value_response.double_clicked() {
            editing = true;
            ui.memory_mut(|memory| {
                memory.data.insert_temp(editing_key, true);
                memory
                    .data
                    .insert_temp(buffer_key, format_number(*value, cfg.decimals));
                memory.data.insert_temp(focus_key, true);
            });
        }
        if value_response.double_clicked() || value_response.secondary_clicked() {
            let old = *value;
            *value = clamp_range(cfg.default_value, min, max);
            ui.memory_mut(|memory| memory.data.insert_temp(editing_key, false));
            if (*value - old).abs() > 1.0e-6 {
                response = WidgetResponse::COMMITTED;
            }
        }
        if value_response.drag_started() {
            ui.memory_mut(|memory| memory.data.insert_temp(drag_key, false));
        }
        if value_response.dragged() {
            let delta = ui.input(|input| input.pointer.delta().x);
            if delta.abs() > 0.0
                && step_value(value, delta * 0.25 * cfg.step * factor, min, max)
            {
                response.changed = true;
                ui.memory_mut(|memory| memory.data.insert_temp(drag_key, true));
            }
        }
        if value_response.drag_stopped() {
            let changed = ui
                .memory(|memory| memory.data.get_temp::<bool>(drag_key))
                .unwrap_or(false);
            if changed {
                response.committed = true;
            }
            ui.memory_mut(|memory| memory.data.insert_temp(drag_key, false));
        }
        if value_response.hovered() {
            let scroll = ui.input(|input| input.smooth_scroll_delta.y);
            if scroll.abs() > 0.5 && step_value(value, scroll.signum() * cfg.step * factor, min, max)
            {
                response.changed = true;
                response.committed = true;
            }
        }
    }

    let now = ui.input(|input| input.time);
    let hold_keys = [id.with("stepper_up_hold"), id.with("stepper_down_hold")];
    for (direction, button, key) in [
        (1.0_f32, &up_response, hold_keys[0]),
        (-1.0_f32, &down_response, hold_keys[1]),
    ] {
        let mut hold: Option<(f64, f64)> =
            ui.memory(|memory| memory.data.get_temp::<Option<(f64, f64)>>(key).flatten());
        if button.is_pointer_button_down_on() && !editing {
            match hold {
                None => {
                    if step_value(value, direction * cfg.step * factor, min, max) {
                        response.changed = true;
                        ui.memory_mut(|memory| {
                            memory.data.insert_temp(hold_changed_key, true);
                        });
                    }
                    hold = Some((now, now));
                }
                Some((start, last)) => {
                    if now - start > 0.35 && now - last > 0.06 {
                        if step_value(value, direction * cfg.step * factor, min, max) {
                            response.changed = true;
                            ui.memory_mut(|memory| {
                                memory.data.insert_temp(hold_changed_key, true);
                            });
                        }
                        hold = Some((start, now));
                    }
                }
            }
            ui.memory_mut(|memory| memory.data.insert_temp(key, hold));
        } else if hold.is_some() {
            ui.memory_mut(|memory| memory.data.remove_temp::<(f64, f64)>(key));
            let stepped = ui
                .memory(|memory| memory.data.get_temp::<bool>(hold_changed_key))
                .unwrap_or(false);
            if stepped {
                response.committed = true;
                ui.memory_mut(|memory| memory.data.remove_temp::<bool>(hold_changed_key));
            }
        }
    }

    if !editing {
        let text_rect = value_rect.shrink2(Vec2::new(8.0, 0.0));
        let formatted = format_number(*value, cfg.decimals);
        let value_width = paint_text_left(
            ui.painter(),
            text_rect,
            &formatted,
            theme.mono_font(12.0),
            theme.colors.text_primary,
        );
        if !cfg.suffix.is_empty() {
            ui.painter().text(
                egui::pos2(text_rect.left() + value_width + 4.0, text_rect.center().y),
                Align2::LEFT_CENTER,
                cfg.suffix,
                theme.proportional_font(10.5),
                theme.colors.text_muted,
            );
        }
    }

    response
}

fn step_value(value: &mut f32, delta: f32, min: f32, max: f32) -> bool {
    let old = *value;
    let next = clamp_range(*value + delta, min, max);
    *value = next;
    (next - old).abs() > 1.0e-6
}
