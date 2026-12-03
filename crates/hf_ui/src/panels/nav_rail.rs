use egui::{Align2, Rect, Sense, Vec2};
use crate::icons;
use crate::theme::ThemeTokens;

use crate::panels::{StudioTab, StudioUiState};
use crate::widgets::common::{corner_radius, paint_surface, with_alpha};

pub fn show(ui: &mut egui::Ui, theme: &ThemeTokens, state: &mut StudioUiState) {
    ui.add_space(2.0);
    for tab in StudioTab::ALL {
        let (rect, response) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), 56.0),
            Sense::click(),
        );
        let active = state.active_tab == tab;
        if active {
            paint_surface(
                ui.painter(),
                rect,
                theme.radii.md,
                with_alpha(theme.colors.accent_muted, 210),
                None,
            );
            ui.painter().rect_filled(
                Rect::from_min_max(
                    rect.left_top(),
                    egui::Pos2::new(rect.left() + 3.0, rect.bottom()),
                ),
                corner_radius(2.0),
                theme.colors.accent_primary,
            );
        } else if response.hovered() {
            paint_surface(
                ui.painter(),
                rect,
                theme.radii.md,
                theme.colors.bg_surface_hover,
                None,
            );
        }

        icons::paint_icon(
            ui.painter(),
            Rect::from_center_size(
                egui::Pos2::new(rect.center().x, rect.top() + 20.0),
                Vec2::splat(20.0),
            ),
            tab.icon(),
            if active {
                theme.colors.accent_hover
            } else if response.hovered() {
                theme.colors.text_primary
            } else {
                theme.colors.text_secondary
            },
        );
        ui.painter().text(
            egui::Pos2::new(rect.center().x, rect.bottom() - 12.0),
            Align2::CENTER_CENTER,
            tab.label(),
            theme.proportional_font(9.5),
            if active {
                theme.colors.text_primary
            } else {
                theme.colors.text_muted
            },
        );

        if response.clicked() {
            state.active_tab = tab;
        }
        response.on_hover_text(format!("Tab {}", tab.label()));
        ui.add_space(2.0);
    }
}
