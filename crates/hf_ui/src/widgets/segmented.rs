use egui::{Align2, Sense, Vec2};
use crate::theme::ThemeTokens;

use crate::widgets::common::{corner_radius, paint_surface, with_alpha, WidgetResponse};

pub fn hf_segmented(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    id_salt: &str,
    options: &[&str],
    selected: &mut usize,
) -> WidgetResponse {
    if options.is_empty() {
        return WidgetResponse::NONE;
    }
    if *selected >= options.len() {
        *selected = 0;
    }

    let height = 32.0_f32;
    let (rect, allocation) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), height),
        Sense::hover(),
    );
    let id = allocation.id.with(id_salt);
    paint_surface(
        ui.painter(),
        rect,
        theme.radii.sm,
        theme.colors.bg_input,
        Some((1.0_f32, theme.colors.border_subtle)),
    );

    let padding = 3.0_f32;
    let inner = rect.shrink(padding);
    let segment_width = inner.width() / options.len() as f32;
    let mut response = WidgetResponse::NONE;

    for (index, label) in options.iter().enumerate() {
        let segment_rect = egui::Rect::from_min_size(
            egui::Pos2::new(inner.left() + segment_width * index as f32, inner.top()),
            Vec2::new(segment_width, inner.height()),
        );
        let segment_response = ui.interact(
            segment_rect,
            id.with(("segment", index)),
            Sense::click(),
        );
        let active = index == *selected;
        let fill = if active {
            theme.colors.accent_primary
        } else if segment_response.hovered() {
            with_alpha(theme.colors.bg_surface_hover, 220)
        } else {
            egui::Color32::TRANSPARENT
        };
        if fill != egui::Color32::TRANSPARENT {
            ui.painter().rect_filled(
                segment_rect.shrink2(Vec2::new(1.0, 1.0)),
                corner_radius(theme.radii.xs),
                fill,
            );
        }
        ui.painter().text(
            segment_rect.center(),
            Align2::CENTER_CENTER,
            *label,
            theme.proportional_font(12.0),
            if active {
                egui::Color32::WHITE
            } else if segment_response.hovered() {
                theme.colors.text_primary
            } else {
                theme.colors.text_secondary
            },
        );
        if segment_response.clicked() && !active {
            *selected = index;
            response = WidgetResponse::COMMITTED;
        }
    }

    response
}
