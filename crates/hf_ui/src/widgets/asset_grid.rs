use egui::{Align2, Color32, Rect, Sense, Stroke, Vec2};
use crate::icons::{self, Icon};
use crate::theme::ThemeTokens;

use crate::widgets::common::{paint_surface, with_alpha, WidgetResponse};

#[derive(Debug, Clone)]
pub struct AssetCard<'a> {
    pub id: &'a str,
    pub label: &'a str,
    pub icon: Option<Icon>,
    pub badge: Option<&'a str>,
    pub swatch: Option<Color32>,
}

impl<'a> AssetCard<'a> {
    pub const fn new(id: &'a str, label: &'a str) -> Self {
        Self {
            id,
            label,
            icon: None,
            badge: None,
            swatch: None,
        }
    }

    pub const fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub const fn badge(mut self, badge: &'a str) -> Self {
        self.badge = Some(badge);
        self
    }

    pub const fn swatch(mut self, color: Color32) -> Self {
        self.swatch = Some(color);
        self
    }
}

pub fn hf_asset_card_grid(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    id_salt: &str,
    cards: &[AssetCard<'_>],
    selected: &mut String,
    columns: usize,
) -> WidgetResponse {
    if cards.is_empty() {
        return WidgetResponse::NONE;
    }
    let columns = columns.clamp(1, 4);
    let gap = theme.spacing.sm;
    let available = ui.available_width();
    let card_width = ((available - gap * (columns.saturating_sub(1) as f32)) / columns as f32)
        .max(72.0);
    let card_height = 74.0_f32;
    let mut response = WidgetResponse::NONE;

    for row in cards.chunks(columns) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for card in row {
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(card_width, card_height), Sense::hover());
                let card_response = ui.interact(
                    rect,
                    ui.id().with((id_salt, card.id)),
                    Sense::click(),
                );
                let is_selected = card.id == selected.as_str();
                let hovered = card_response.hovered();
                let fill = if is_selected {
                    with_alpha(theme.colors.accent_muted, 210)
                } else if hovered {
                    theme.colors.bg_surface_hover
                } else {
                    theme.colors.bg_card
                };
                paint_surface(
                    ui.painter(),
                    rect,
                    theme.radii.md,
                    fill,
                    Some((
                        if is_selected { 2.0 } else { 1.0 },
                        if is_selected {
                            theme.colors.accent_primary
                        } else if hovered {
                            theme.colors.border_strong
                        } else {
                            theme.colors.border_subtle
                        },
                    )),
                );

                let visual_center = egui::Pos2::new(rect.center().x, rect.top() + 25.0);
                if let Some(swatch) = card.swatch {
                    ui.painter().circle_filled(
                        visual_center,
                        12.0,
                        swatch,
                    );
                    ui.painter().circle_stroke(
                        visual_center,
                        12.0,
                        Stroke::new(
                            1.5_f32,
                            if is_selected {
                                theme.colors.text_primary
                            } else {
                                theme.colors.border_strong
                            },
                        ),
                    );
                } else {
                    let icon = card.icon.unwrap_or(Icon::Badge);
                    icons::paint_icon(
                        ui.painter(),
                        Rect::from_center_size(visual_center, Vec2::splat(26.0)),
                        icon,
                        if is_selected {
                            theme.colors.accent_primary
                        } else {
                            theme.colors.text_secondary
                        },
                    );
                }

                if let Some(badge) = card.badge {
                    let badge_rect = Rect::from_min_size(
                        egui::Pos2::new(rect.right() - 34.0, rect.top() + 7.0),
                        Vec2::new(27.0, 15.0),
                    );
                    paint_surface(
                        ui.painter(),
                        badge_rect,
                        4.0,
                        with_alpha(theme.colors.accent_muted, 230),
                        None,
                    );
                    ui.painter().text(
                        badge_rect.center(),
                        Align2::CENTER_CENTER,
                        badge,
                        theme.mono_font(8.5),
                        theme.colors.accent_hover,
                    );
                }

                ui.painter().text(
                    egui::Pos2::new(rect.center().x, rect.bottom() - 12.0),
                    Align2::CENTER_CENTER,
                    card.label,
                    theme.proportional_font(10.5),
                    if is_selected {
                        theme.colors.text_primary
                    } else {
                        theme.colors.text_secondary
                    },
                );

                if card_response.clicked() && !is_selected {
                    *selected = card.id.to_owned();
                    response = WidgetResponse::COMMITTED;
                }
            }
        });
        ui.add_space(theme.spacing.sm);
    }

    response
}
