use egui::{Align2, Color32, Key, Pos2, Rect, Sense, Stroke, Vec2};
use crate::icons::{self, Icon};
use crate::theme::ThemeTokens;

use crate::widgets::common::{corner_radius, paint_surface, WidgetResponse};

#[derive(Debug, Clone, Copy)]
pub struct DropdownItem<'a> {
    pub id: &'a str,
    pub label: &'a str,
    pub swatch: Option<Color32>,
}

impl<'a> DropdownItem<'a> {
    pub const fn new(id: &'a str, label: &'a str) -> Self {
        Self {
            id,
            label,
            swatch: None,
        }
    }

    pub const fn swatch(mut self, color: Color32) -> Self {
        self.swatch = Some(color);
        self
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DropdownConfig<'a> {
    pub label: Option<&'a str>,
    pub placeholder: &'a str,
    pub searchable: bool,
    pub width: Option<f32>,
}

impl<'a> DropdownConfig<'a> {
    pub const fn new(placeholder: &'a str) -> Self {
        Self {
            label: None,
            placeholder,
            searchable: false,
            width: None,
        }
    }
}

pub fn hf_dropdown(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    id_salt: &str,
    selected: &mut String,
    items: &[DropdownItem<'_>],
    cfg: DropdownConfig<'_>,
) -> WidgetResponse {
    if let Some(label) = cfg.label {
        ui.label(
            egui::RichText::new(label)
                .size(12.0)
                .color(theme.colors.text_secondary),
        );
    }

    let width = cfg.width.unwrap_or_else(|| ui.available_width());
    let height = 32.0_f32;
    let (rect, allocation) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let id = allocation.id;
    let open_key = id.with(("hf_dropdown_open", id_salt));
    let query_key = id.with(("hf_dropdown_query", id_salt));
    let highlight_key = id.with(("hf_dropdown_highlight", id_salt));
    let mut open = ui
        .memory(|memory| memory.data.get_temp::<bool>(open_key))
        .unwrap_or(false);

    if allocation.clicked() {
        open = !open;
        if open {
            ui.memory_mut(|memory| {
                memory.data.insert_temp(query_key, String::new());
                memory.data.insert_temp(highlight_key, 0_usize);
            });
        }
        ui.memory_mut(|memory| memory.data.insert_temp(open_key, open));
    }

    let selected_item = items.iter().find(|item| item.id == selected);
    let hovered = allocation.hovered();
    let border = if open {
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

    let mut text_left = rect.left() + 10.0;
    if let Some(swatch) = selected_item.and_then(|item| item.swatch) {
        ui.painter().rect_filled(
            Rect::from_center_size(
                Pos2::new(text_left + 6.0, rect.center().y),
                Vec2::splat(12.0),
            ),
            corner_radius(3.0),
            swatch,
        );
        text_left += 20.0;
    }
    let text = selected_item.map_or_else(
        || {
            if selected.is_empty() {
                cfg.placeholder
            } else {
                selected.as_str()
            }
        },
        |item| item.label,
    );
    let text_color = if selected_item.is_some() || !selected.is_empty() {
        theme.colors.text_primary
    } else {
        theme.colors.text_muted
    };
    ui.painter().text(
        Pos2::new(text_left, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        theme.proportional_font(12.0),
        text_color,
    );
    icons::paint_icon(
        ui.painter(),
        Rect::from_center_size(
            Pos2::new(rect.right() - 14.0, rect.center().y),
            Vec2::splat(13.0),
        ),
        if open {
            Icon::ChevronUp
        } else {
            Icon::ChevronDown
        },
        if open {
            theme.colors.accent_hover
        } else {
            theme.colors.text_secondary
        },
    );

    let mut response = WidgetResponse::NONE;
    if open {
        let context = ui.ctx().clone();
        let popup_width = width.max(180.0);
        let show_search = cfg.searchable || items.len() > 6;
        let row_height = 30.0 + ui.spacing().item_spacing.y;
        let popup_height = (items.len() as f32 * row_height).min(240.0)
            + if show_search { 43.0 } else { 14.0 };
        let screen = context.screen_rect();
        let open_above = rect.bottom() + popup_height > screen.bottom()
            && rect.top() - screen.top() > screen.bottom() - rect.bottom();
        let (popup_y, pivot) = if open_above {
            (rect.top() - 4.0, Align2::LEFT_BOTTOM)
        } else {
            (rect.bottom() + 4.0, Align2::LEFT_TOP)
        };
        let mut chosen: Option<String> = None;
        let mut close = false;
        let inner = egui::Area::new(id.with(("hf_dropdown_popup", id_salt)))
            .pivot(pivot)
            .fixed_pos(Pos2::new(rect.left(), popup_y))
            .order(egui::Order::Foreground)
            .show(&context, |ui| {
                egui::Frame::new()
                    .fill(theme.colors.bg_card)
                    .stroke(Stroke::new(1.0_f32, theme.colors.border_strong))
                    .corner_radius(corner_radius(theme.radii.md))
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        ui.set_min_width(popup_width - 12.0);
                        ui.set_max_width(popup_width - 12.0);

                        let mut query = ui
                            .memory(|memory| memory.data.get_temp::<String>(query_key))
                            .unwrap_or_default();
                        if show_search {
                            ui.add(
                                egui::TextEdit::singleline(&mut query)
                                    .hint_text("Cari...")
                                    .font(theme.proportional_font(12.0))
                                    .text_color(theme.colors.text_primary),
                            );
                            ui.memory_mut(|memory| {
                                memory.data.insert_temp(query_key, query.clone());
                            });
                        }

                        let query_lower = query.to_lowercase();
                        let filtered: Vec<usize> = items
                            .iter()
                            .enumerate()
                            .filter(|(_, item)| {
                                query_lower.is_empty()
                                    || item.label.to_lowercase().contains(&query_lower)
                            })
                            .map(|(index, _)| index)
                            .collect();

                        let mut highlighted = ui
                            .memory(|memory| memory.data.get_temp::<usize>(highlight_key))
                            .unwrap_or(0);
                        if !filtered.is_empty() {
                            if ui.input(|input| input.key_pressed(Key::ArrowDown)) {
                                highlighted = (highlighted + 1) % filtered.len();
                            }
                            if ui.input(|input| input.key_pressed(Key::ArrowUp)) {
                                highlighted = (highlighted + filtered.len() - 1) % filtered.len();
                            }
                        }
                        highlighted = highlighted.min(filtered.len().saturating_sub(1));
                        ui.memory_mut(|memory| {
                            memory.data.insert_temp(highlight_key, highlighted);
                        });
                        if ui.input(|input| input.key_pressed(Key::Escape)) {
                            close = true;
                        }
                        if ui.input(|input| input.key_pressed(Key::Enter)) {
                            if let Some(index) = filtered.get(highlighted) {
                                chosen = Some(items[*index].id.to_owned());
                            }
                        }

                        egui::ScrollArea::vertical()
                            .max_height(240.0)
                            .show(ui, |ui| {
                                if filtered.is_empty() {
                                    ui.label(
                                        egui::RichText::new("Tidak ada hasil")
                                            .size(11.5)
                                            .color(theme.colors.text_muted),
                                    );
                                }
                                for (position, item_index) in filtered.iter().enumerate() {
                                    let item = &items[*item_index];
                                    let row = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 30.0),
                                        Sense::click(),
                                    );
                                    let row_rect = row.0;
                                    let row_response = row.1;
                                    let is_selected = item.id == selected.as_str();
                                    let is_highlighted = position == highlighted;
                                    if row_response.hovered() || is_highlighted {
                                        paint_surface(
                                            ui.painter(),
                                            row_rect,
                                            theme.radii.xs,
                                            if is_highlighted {
                                                theme.colors.bg_surface_active
                                            } else {
                                                theme.colors.bg_surface_hover
                                            },
                                            None,
                                        );
                                    }
                                    if is_selected {
                                        ui.painter().rect_filled(
                                            Rect::from_min_max(
                                                row_rect.left_top(),
                                                Pos2::new(row_rect.left() + 3.0, row_rect.bottom()),
                                            ),
                                            corner_radius(2.0),
                                            theme.colors.accent_primary,
                                        );
                                    }
                                    let mut item_text_left = row_rect.left() + 12.0;
                                    if let Some(swatch) = item.swatch {
                                        ui.painter().rect_filled(
                                            Rect::from_center_size(
                                                Pos2::new(item_text_left + 6.0, row_rect.center().y),
                                                Vec2::splat(12.0),
                                            ),
                                            corner_radius(3.0),
                                            swatch,
                                        );
                                        item_text_left += 20.0;
                                    }
                                    ui.painter().text(
                                        Pos2::new(item_text_left, row_rect.center().y),
                                        Align2::LEFT_CENTER,
                                        item.label,
                                        theme.proportional_font(12.0),
                                        if is_selected {
                                            theme.colors.text_primary
                                        } else {
                                            theme.colors.text_secondary
                                        },
                                    );
                                    if is_selected {
                                        icons::paint_icon(
                                            ui.painter(),
                                            Rect::from_center_size(
                                                Pos2::new(
                                                    row_rect.right() - 14.0,
                                                    row_rect.center().y,
                                                ),
                                                Vec2::splat(12.0),
                                            ),
                                            Icon::Check,
                                            theme.colors.accent_primary,
                                        );
                                    }
                                    if row_response.clicked() {
                                        chosen = Some(item.id.to_owned());
                                    }
                                }
                            });
                    });
            });

        let popup_rect = inner.response.rect;
        if let Some(chosen) = chosen {
            *selected = chosen;
            response = WidgetResponse::COMMITTED;
            close = true;
        }
        if context.input(|input| input.pointer.any_click()) {
            if let Some(pointer) = context.input(|input| input.pointer.interact_pos()) {
                if !popup_rect.contains(pointer) && !rect.contains(pointer) {
                    close = true;
                }
            }
        }
        if close {
            open = false;
        }
        ui.memory_mut(|memory| memory.data.insert_temp(open_key, open));
    }

    response
}
