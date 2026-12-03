use egui::{Align2, Color32, Rect, Sense, Stroke, Vec2};
use crate::icons::{self, Icon};
use crate::theme::ThemeTokens;

use crate::widgets::common::{corner_radius, paint_surface, with_alpha, WidgetResponse};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

#[derive(Debug, Clone)]
pub struct ButtonConfig<'a> {
    pub label: &'a str,
    pub variant: ButtonVariant,
    pub icon: Option<Icon>,
    pub width: Option<f32>,
    pub height: Option<f32>,
}

impl<'a> ButtonConfig<'a> {
    pub fn new(label: &'a str, variant: ButtonVariant) -> Self {
        Self {
            label,
            variant,
            icon: None,
            width: None,
            height: None,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }
}

pub fn hf_button(ui: &mut egui::Ui, theme: &ThemeTokens, cfg: ButtonConfig<'_>, enabled: bool) -> WidgetResponse {
    let font = theme.proportional_font(12.5);
    let measured_text = ui
        .painter()
        .layout_no_wrap(cfg.label.to_owned(), font.clone(), theme.colors.text_primary)
        .size()
        .x;
    let icon_space = if cfg.icon.is_some() { 15.0 + 6.0 } else { 0.0 };
    let auto_width = measured_text + icon_space + theme.spacing.md * 2.0;
    let width = cfg
        .width
        .unwrap_or(auto_width)
        .max(24.0)
        .min(ui.available_width());
    let height = cfg.height.unwrap_or(theme.layout.control_height);
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(width, height),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );

    let hovered = enabled && response.hovered();
    let pressed = enabled && response.is_pointer_button_down_on();
    let (fill, stroke_color, text_color) = if !enabled {
        (
            theme.colors.bg_input,
            theme.colors.border_subtle,
            theme.colors.text_muted,
        )
    } else {
        match cfg.variant {
            ButtonVariant::Primary => {
                let fill = if pressed {
                    theme.colors.accent_pressed
                } else if hovered {
                    theme.colors.accent_hover
                } else {
                    theme.colors.accent_primary
                };
                (fill, Color32::TRANSPARENT, Color32::WHITE)
            }
            ButtonVariant::Secondary => (
                if hovered {
                    theme.colors.bg_surface_hover
                } else {
                    theme.colors.bg_card
                },
                if hovered {
                    theme.colors.border_strong
                } else {
                    theme.colors.border_subtle
                },
                theme.colors.text_primary,
            ),
            ButtonVariant::Ghost => (
                if hovered {
                    theme.colors.bg_surface_hover
                } else {
                    Color32::TRANSPARENT
                },
                Color32::TRANSPARENT,
                if hovered {
                    theme.colors.text_primary
                } else {
                    theme.colors.text_secondary
                },
            ),
            ButtonVariant::Danger => (
                if pressed {
                    with_alpha(theme.colors.danger, 90)
                } else if hovered {
                    with_alpha(theme.colors.danger, 64)
                } else {
                    with_alpha(theme.colors.danger, 34)
                },
                with_alpha(theme.colors.danger, 140),
                theme.colors.danger,
            ),
        }
    };

    let painter = ui.painter();
    paint_surface(
        painter,
        rect,
        theme.radii.sm,
        fill,
        if stroke_color == Color32::TRANSPARENT {
            None
        } else {
            Some((1.0, stroke_color))
        },
    );

    let content_width = measured_text + icon_space;
    let mut x = rect.center().x - content_width * 0.5;
    if let Some(icon) = cfg.icon {
        let icon_rect = Rect::from_min_size(
            egui::Pos2::new(x, rect.center().y - 7.5),
            Vec2::splat(15.0),
        );
        icons::paint_icon(painter, icon_rect, icon, text_color);
        x += 15.0 + 6.0;
    }
    painter.text(
        egui::Pos2::new(x, rect.center().y),
        Align2::LEFT_CENTER,
        cfg.label,
        font,
        text_color,
    );

    if hovered {
        painter.rect_stroke(
            rect,
            corner_radius(theme.radii.sm),
            Stroke::new(1.0_f32, with_alpha(theme.colors.accent_primary, 90)),
            egui::StrokeKind::Inside,
        );
    }

    let clicked = enabled && response.clicked();
    WidgetResponse {
        changed: clicked,
        committed: clicked,
    }
}

pub fn hf_icon_button(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    icon: Icon,
    tooltip: &str,
    enabled: bool,
) -> WidgetResponse {
    let size = theme.layout.control_height;
    let (rect, response) = ui.allocate_exact_size(
        Vec2::splat(size),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let hovered = enabled && response.hovered();
    let pressed = enabled && response.is_pointer_button_down_on();
    let fill = if !enabled {
        theme.colors.bg_input
    } else if pressed {
        theme.colors.bg_surface_active
    } else if hovered {
        theme.colors.bg_surface_hover
    } else {
        theme.colors.bg_card
    };
    let stroke = if enabled && hovered {
        theme.colors.border_strong
    } else {
        theme.colors.border_subtle
    };
    let color = if !enabled {
        theme.colors.text_muted
    } else if hovered {
        theme.colors.accent_hover
    } else {
        theme.colors.text_secondary
    };

    paint_surface(
        ui.painter(),
        rect,
        theme.radii.sm,
        fill,
        Some((1.0, stroke)),
    );
    icons::paint_icon(
        ui.painter(),
        rect.shrink(8.0),
        icon,
        color,
    );

    let clicked = enabled && response.clicked();
    if enabled {
        response.on_hover_text(tooltip);
    }
    WidgetResponse {
        changed: clicked,
        committed: clicked,
    }
}
