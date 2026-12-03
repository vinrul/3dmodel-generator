use egui::{Align2, Sense, Stroke, Vec2};
use crate::icons::{self, Icon};
use crate::theme::ThemeTokens;

use crate::widgets::common::{corner_radius, with_alpha, WidgetResponse};

/// Collapsible inspector card with an optional quick-reset action.
///
/// The content closure receives `reset_clicked`, allowing the panel to apply
/// defaults to its fields before drawing the controls.
pub fn hf_section_card(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    id_salt: &str,
    title: &str,
    default_open: bool,
    show_reset: bool,
    add_contents: impl FnOnce(&mut egui::Ui, bool) -> WidgetResponse,
) -> WidgetResponse {
    let open_id = ui.id().with(("hf_section_open", id_salt));
    let mut open = ui
        .memory(|memory| memory.data.get_temp::<bool>(open_id))
        .unwrap_or(default_open);

    let mut response = WidgetResponse::NONE;
    egui::Frame::new()
        .fill(theme.colors.bg_card)
        .stroke(Stroke::new(1.0_f32, theme.colors.border_subtle))
        .corner_radius(corner_radius(theme.radii.md))
        .inner_margin(egui::Margin::same(theme.spacing.md as i8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let header_rect = ui
                .allocate_exact_size(
                    Vec2::new(ui.available_width(), 22.0),
                    Sense::click(),
                )
                .0;

            let painter = ui.painter();
            let chevron = if open {
                Icon::ChevronDown
            } else {
                Icon::ChevronRight
            };
            icons::paint_icon(
                painter,
                egui::Rect::from_center_size(
                    egui::Pos2::new(header_rect.left() + 8.0, header_rect.center().y),
                    Vec2::splat(14.0),
                ),
                chevron,
                theme.colors.text_secondary,
            );
            painter.text(
                egui::Pos2::new(header_rect.left() + 22.0, header_rect.center().y),
                Align2::LEFT_CENTER,
                title,
                theme.proportional_font(12.5),
                theme.colors.text_primary,
            );

            let mut reset_clicked = false;
            if open && show_reset {
                let reset_rect = egui::Rect::from_center_size(
                    egui::Pos2::new(header_rect.right() - 10.0, header_rect.center().y),
                    Vec2::splat(18.0),
                );
                let reset_response = ui.interact(
                    reset_rect,
                    ui.id().with(("hf_section_reset", id_salt)),
                    Sense::click(),
                );
                icons::paint_icon(
                    ui.painter(),
                    reset_rect.shrink(2.0),
                    Icon::Reset,
                    if reset_response.hovered() {
                        theme.colors.accent_hover
                    } else {
                        theme.colors.text_muted
                    },
                );
                let reset_clicked_now = reset_response.clicked();
                reset_response.on_hover_text("Reset bagian ini");
                reset_clicked = reset_clicked_now;
                if reset_clicked {
                    response = WidgetResponse::COMMITTED;
                }
            }

            let header_response = ui.interact(
                header_rect,
                ui.id().with(("hf_section_header", id_salt)),
                Sense::click(),
            );
            if header_response.clicked() && !reset_clicked {
                open = !open;
                ui.memory_mut(|memory| memory.data.insert_temp(open_id, open));
            }
            if header_response.hovered() {
                ui.painter().rect_stroke(
                    header_rect,
                    corner_radius(theme.radii.xs),
                    Stroke::new(1.0_f32, with_alpha(theme.colors.border_strong, 90)),
                    egui::StrokeKind::Inside,
                );
            }

            if open {
                ui.add_space(theme.spacing.sm);
                response.merge_assign(add_contents(ui, reset_clicked));
            }
        });

    response
}
