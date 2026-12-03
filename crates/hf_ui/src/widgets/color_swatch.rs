use egui::{Align2, Color32, Key, Pos2, Rect, Sense, Stroke, Vec2};
use crate::icons::{self, Icon};
use crate::theme::ThemeTokens;

use crate::widgets::common::{corner_radius, paint_surface, WidgetResponse};

pub fn hf_color_swatch(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    id_salt: &str,
    color: &mut [f32; 3],
    palette: &[[f32; 3]],
) -> WidgetResponse {
    let id = ui.id().with(("hf_color_swatch", id_salt));
    let open_key = id.with("open");
    let hsv_key = id.with("hsv");
    let hex_key = id.with("hex");
    let sv_drag_key = id.with("sv_drag");
    let hue_drag_key = id.with("hue_drag");
    let mut open = ui
        .memory(|memory| memory.data.get_temp::<bool>(open_key))
        .unwrap_or(false);
    let mut response = WidgetResponse::NONE;
    let mut plus_rect = Rect::from_min_size(Pos2::ZERO, Vec2::ZERO);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for chip in palette {
            let (rect, chip_response) =
                ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
            let selected = colors_close(*color, *chip);
            ui.painter()
                .circle_filled(rect.center(), 9.0, color32(*chip));
            if selected {
                ui.painter().circle_stroke(
                    rect.center(),
                    9.5,
                    Stroke::new(2.0_f32, theme.colors.text_primary),
                );
                ui.painter().circle_stroke(
                    rect.center(),
                    7.0,
                    Stroke::new(1.0_f32, theme.colors.accent_primary),
                );
            } else if chip_response.hovered() {
                ui.painter().circle_stroke(
                    rect.center(),
                    10.0,
                    Stroke::new(1.0_f32, theme.colors.border_strong),
                );
            }
            if chip_response.clicked() && !selected {
                *color = *chip;
                response = WidgetResponse::COMMITTED;
                ui.memory_mut(|memory| {
                    memory
                        .data
                        .insert_temp(hsv_key, srgb_to_hsv(*chip));
                });
            }
        }

        let (rect, plus_response) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
        plus_rect = rect;
        ui.painter()
            .circle_filled(rect.center(), 9.0, theme.colors.bg_input);
        ui.painter().circle_stroke(
            rect.center(),
            9.5,
            Stroke::new(
                1.0_f32,
                if plus_response.hovered() || open {
                    theme.colors.accent_primary
                } else {
                    theme.colors.border_strong
                },
            ),
        );
        icons::paint_icon(
            ui.painter(),
            rect.shrink(4.0),
            Icon::Plus,
            theme.colors.text_secondary,
        );
        if plus_response.clicked() {
            open = !open;
            if open {
                ui.memory_mut(|memory| {
                    memory.data.insert_temp(hsv_key, srgb_to_hsv(*color));
                    memory
                        .data
                        .insert_temp(hex_key, format_hex(*color));
                });
            }
            ui.memory_mut(|memory| memory.data.insert_temp(open_key, open));
        }
    });

    if open {
        let context = ui.ctx().clone();
        let popup_pos = Pos2::new(plus_rect.left(), plus_rect.bottom() + 6.0);
        let mut close = false;
        let inner = egui::Area::new(id.with("popup"))
            .fixed_pos(popup_pos)
            .order(egui::Order::Foreground)
            .show(&context, |ui| {
                egui::Frame::new()
                    .fill(theme.colors.bg_card)
                    .stroke(Stroke::new(1.0_f32, theme.colors.border_strong))
                    .corner_radius(corner_radius(theme.radii.md))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(180.0);
                        let mut hsv = ui
                            .memory(|memory| memory.data.get_temp::<(f32, f32, f32)>(hsv_key))
                            .unwrap_or_else(|| srgb_to_hsv(*color));

                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("Warna Kustom")
                                    .size(11.5)
                                    .strong()
                                    .color(theme.colors.text_primary),
                            );
                            ui.painter().circle_filled(
                                Pos2::new(ui.max_rect().right() - 8.0, ui.max_rect().top() + 8.0),
                                7.0,
                                color32(*color),
                            );
                        });
                        ui.add_space(6.0);

                        let (sv_rect, sv_response) = ui.allocate_exact_size(
                            Vec2::new(178.0, 92.0),
                            Sense::click_and_drag(),
                        );
                        let columns = 12;
                        let rows = 8;
                        for row in 0..rows {
                            for column in 0..columns {
                                let s = column as f32 / (columns - 1) as f32;
                                let v = 1.0 - row as f32 / (rows - 1) as f32;
                                let cell = Rect::from_min_max(
                                    Pos2::new(
                                        sv_rect.left() + sv_rect.width() * column as f32 / columns as f32,
                                        sv_rect.top() + sv_rect.height() * row as f32 / rows as f32,
                                    ),
                                    Pos2::new(
                                        sv_rect.left()
                                            + sv_rect.width() * (column + 1) as f32 / columns as f32,
                                        sv_rect.top()
                                            + sv_rect.height() * (row + 1) as f32 / rows as f32,
                                    ),
                                );
                                ui.painter().rect_filled(
                                    cell,
                                    corner_radius(0.0),
                                    color32(hsv_to_srgb(hsv.0, s, v)),
                                );
                            }
                        }
                        let marker = Pos2::new(
                            sv_rect.left() + hsv.1 * sv_rect.width(),
                            sv_rect.top() + (1.0 - hsv.2) * sv_rect.height(),
                        );
                        ui.painter().circle_stroke(
                            marker,
                            5.0,
                            Stroke::new(1.5_f32, Color32::WHITE),
                        );
                        ui.painter().circle_stroke(
                            marker,
                            6.5,
                            Stroke::new(1.0_f32, Color32::BLACK),
                        );
                        if sv_response.clicked() || sv_response.dragged() {
                            if let Some(pointer) = sv_response.interact_pointer_pos() {
                                let s = ((pointer.x - sv_rect.left()) / sv_rect.width())
                                    .clamp(0.0, 1.0);
                                let v = 1.0
                                    - ((pointer.y - sv_rect.top()) / sv_rect.height())
                                        .clamp(0.0, 1.0);
                                hsv.1 = s;
                                hsv.2 = v;
                                *color = hsv_to_srgb(hsv.0, hsv.1, hsv.2);
                                response.changed = true;
                                if sv_response.dragged() {
                                    ui.memory_mut(|memory| {
                                        memory.data.insert_temp(sv_drag_key, true);
                                    });
                                }
                                if sv_response.clicked() {
                                    response.committed = true;
                                }
                            }
                        }
                        if sv_response.drag_stopped() {
                            let changed = ui
                                .memory(|memory| memory.data.get_temp::<bool>(sv_drag_key))
                                .unwrap_or(false);
                            if changed {
                                response.committed = true;
                            }
                            ui.memory_mut(|memory| {
                                memory.data.insert_temp(sv_drag_key, false);
                            });
                        }

                        ui.add_space(8.0);
                        let (hue_rect, hue_response) = ui.allocate_exact_size(
                            Vec2::new(178.0, 12.0),
                            Sense::click_and_drag(),
                        );
                        let hue_steps = 24;
                        for step in 0..hue_steps {
                            let h = step as f32 / hue_steps as f32;
                            let cell = Rect::from_min_max(
                                Pos2::new(
                                    hue_rect.left()
                                        + hue_rect.width() * step as f32 / hue_steps as f32,
                                    hue_rect.top(),
                                ),
                                Pos2::new(
                                    hue_rect.left()
                                        + hue_rect.width() * (step + 1) as f32 / hue_steps as f32,
                                    hue_rect.bottom(),
                                ),
                            );
                            ui.painter().rect_filled(
                                cell,
                                corner_radius(0.0),
                                color32(hsv_to_srgb(h, 1.0, 1.0)),
                            );
                        }
                        let hue_marker = hue_rect.left() + hsv.0 * hue_rect.width();
                        ui.painter().line_segment(
                            [
                                Pos2::new(hue_marker, hue_rect.top() - 2.0),
                                Pos2::new(hue_marker, hue_rect.bottom() + 2.0),
                            ],
                            Stroke::new(2.0_f32, Color32::WHITE),
                        );
                        if hue_response.clicked() || hue_response.dragged() {
                            if let Some(pointer) = hue_response.interact_pointer_pos() {
                                hsv.0 = ((pointer.x - hue_rect.left()) / hue_rect.width())
                                    .clamp(0.0, 0.999);
                                *color = hsv_to_srgb(hsv.0, hsv.1, hsv.2);
                                response.changed = true;
                                if hue_response.dragged() {
                                    ui.memory_mut(|memory| {
                                        memory.data.insert_temp(hue_drag_key, true);
                                    });
                                }
                                if hue_response.clicked() {
                                    response.committed = true;
                                }
                            }
                        }
                        if hue_response.drag_stopped() {
                            let changed = ui
                                .memory(|memory| memory.data.get_temp::<bool>(hue_drag_key))
                                .unwrap_or(false);
                            if changed {
                                response.committed = true;
                            }
                            ui.memory_mut(|memory| {
                                memory.data.insert_temp(hue_drag_key, false);
                            });
                        }

                        ui.add_space(8.0);
                        let mut hex_buffer = ui
                            .memory(|memory| memory.data.get_temp::<String>(hex_key))
                            .unwrap_or_else(|| format_hex(*color));
                        let hex_response = ui.add(
                            egui::TextEdit::singleline(&mut hex_buffer)
                                .hint_text("#RRGGBB")
                                .font(theme.mono_font(11.5))
                                .text_color(theme.colors.text_primary)
                                .desired_width(160.0),
                        );
                        if hex_response.has_focus() {
                            ui.memory_mut(|memory| {
                                memory.data.insert_temp(hex_key, hex_buffer.clone());
                            });
                            if ui.input(|input| input.key_pressed(Key::Enter)) {
                                if let Some(parsed) = parse_hex_color(&hex_buffer) {
                                    *color = parsed;
                                    hsv = srgb_to_hsv(parsed);
                                    response = WidgetResponse::COMMITTED;
                                }
                            }
                        } else {
                            hex_buffer = format_hex(*color);
                            ui.memory_mut(|memory| {
                                memory.data.insert_temp(hex_key, hex_buffer);
                            });
                        }

                        ui.add_space(6.0);
                        let (close_rect, close_response) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 26.0),
                            Sense::click(),
                        );
                        paint_surface(
                            ui.painter(),
                            close_rect,
                            theme.radii.xs,
                            if close_response.hovered() {
                                theme.colors.bg_surface_hover
                            } else {
                                theme.colors.bg_input
                            },
                            Some((1.0_f32, theme.colors.border_subtle)),
                        );
                        ui.painter().text(
                            close_rect.center(),
                            Align2::CENTER_CENTER,
                            "Selesai",
                            theme.proportional_font(11.5),
                            theme.colors.text_secondary,
                        );
                        if close_response.clicked() {
                            close = true;
                        }

                        ui.memory_mut(|memory| memory.data.insert_temp(hsv_key, hsv));
                    });
            });

        let popup_rect = inner.response.rect;
        if context.input(|input| input.pointer.any_click()) {
            if let Some(pointer) = context.input(|input| input.pointer.interact_pos()) {
                if !popup_rect.contains(pointer) && !plus_rect.contains(pointer) {
                    close = true;
                }
            }
        }
        if close {
            ui.memory_mut(|memory| memory.data.insert_temp(open_key, false));
        }
    }

    response
}

fn color32(color: [f32; 3]) -> Color32 {
    Color32::from_rgb(
        (color[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (color[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (color[2].clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

fn colors_close(first: [f32; 3], second: [f32; 3]) -> bool {
    (first[0] - second[0]).abs() < 0.01
        && (first[1] - second[1]).abs() < 0.01
        && (first[2] - second[2]).abs() < 0.01
}

fn format_hex(color: [f32; 3]) -> String {
    let c = color32(color);
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

fn parse_hex_color(value: &str) -> Option<[f32; 3]> {
    let hex = value.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let parsed = u32::from_str_radix(hex, 16).ok()?;
    Some([
        ((parsed >> 16) & 0xFF) as f32 / 255.0,
        ((parsed >> 8) & 0xFF) as f32 / 255.0,
        (parsed & 0xFF) as f32 / 255.0,
    ])
}

fn srgb_to_hsv(color: [f32; 3]) -> (f32, f32, f32) {
    let r = color[0].clamp(0.0, 1.0);
    let g = color[1].clamp(0.0, 1.0);
    let b = color[2].clamp(0.0, 1.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let h = if delta <= 1.0e-6 {
        0.0
    } else if max == r {
        ((g - b) / delta).rem_euclid(6.0) / 6.0
    } else if max == g {
        ((b - r) / delta + 2.0) / 6.0
    } else {
        ((r - g) / delta + 4.0) / 6.0
    };
    let s = if max <= 1.0e-6 { 0.0 } else { delta / max };
    (h.clamp(0.0, 1.0), s.clamp(0.0, 1.0), max.clamp(0.0, 1.0))
}

fn hsv_to_srgb(h: f32, s: f32, v: f32) -> [f32; 3] {
    let h = h.rem_euclid(1.0) * 6.0;
    let s = s.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);
    let sector = h.floor();
    let fraction = h - sector;
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * fraction);
    let t = v * (1.0 - s * (1.0 - fraction));
    match sector as i32 % 6 {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}
