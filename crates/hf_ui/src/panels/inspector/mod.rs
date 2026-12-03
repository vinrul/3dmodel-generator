mod anatomy;
mod wardrobe;

use std::ops::RangeInclusive;

use egui::{Align2, Sense, Vec2};
use hf_core::{DirtyFlags, HumanParams};
use crate::icons;
use crate::theme::ThemeTokens;

use crate::panels::{catalog::CatalogItem, StudioContext, StudioUiState, StudioTab, UiActions};
use crate::widgets::{
    hf_asset_card_grid, hf_color_swatch, hf_dropdown, hf_slider, hf_stepper,
    DropdownConfig, SliderConfig, StepperConfig, WidgetResponse,
};

pub(crate) fn show(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    state: &mut StudioUiState,
    human: &mut HumanParams,
    studio: &StudioContext<'_>,
    actions: &mut UiActions,
) {
    let header = egui::Rect::from_min_size(
        ui.max_rect().left_top(),
        Vec2::new(ui.available_width(), 46.0),
    );
    ui.allocate_rect(header, Sense::hover());
    icons::paint_icon(
        ui.painter(),
        egui::Rect::from_center_size(
            egui::Pos2::new(header.left() + 22.0, header.center().y),
            Vec2::splat(18.0),
        ),
        state.active_tab.icon(),
        theme.colors.accent_hover,
    );
    ui.painter().text(
        egui::Pos2::new(header.left() + 42.0, header.center().y),
        Align2::LEFT_CENTER,
        state.active_tab.label(),
        theme.proportional_font(14.0),
        theme.colors.text_primary,
    );
    let close_rect = egui::Rect::from_center_size(
        egui::Pos2::new(header.right() - 24.0, header.center().y),
        Vec2::splat(30.0),
    );
    if ui
        .interact(
            close_rect,
            ui.id().with("inspector_close"),
            Sense::click(),
        )
        .clicked()
    {
        state.inspector_open = false;
    }
    icons::paint_icon(
        ui.painter(),
        close_rect.shrink(9.0),
        crate::icons::Icon::Close,
        theme.colors.text_muted,
    );
    ui.painter().line_segment(
        [header.left_bottom(), header.right_bottom()],
        egui::Stroke::new(1.0_f32, theme.colors.border_subtle),
    );

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .drag_to_scroll(state.active_tab != StudioTab::Logo)
        .show(ui, |ui| {
            ui.add_space(theme.spacing.md);
            match state.active_tab {
                StudioTab::Profile => anatomy::profile_tab(ui, theme, human, actions),
                StudioTab::Face => anatomy::face_tab(ui, theme, human, actions),
                StudioTab::Hair => anatomy::hair_tab(ui, theme, human, studio, actions),
                StudioTab::Body => anatomy::body_tab(ui, theme, human, actions),
                StudioTab::Wardrobe => {
                    wardrobe::wardrobe_tab(ui, theme, human, studio, actions);
                }
                StudioTab::Hat => wardrobe::hat_tab(ui, theme, human, studio, actions),
                StudioTab::Logo => {
                    wardrobe::logo_tab(ui, theme, state, human, studio, actions);
                }
            }
            ui.add_space(24.0);
        });
}

pub(crate) fn track(actions: &mut UiActions, response: WidgetResponse, dirty: DirtyFlags) {
    if response.changed {
        actions.changed = true;
        actions.dirty |= dirty;
    }
    if response.committed {
        actions.committed = true;
    }
}

pub(crate) fn note_reset(actions: &mut UiActions, dirty: DirtyFlags) {
    actions.changed = true;
    actions.committed = true;
    actions.dirty |= dirty;
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn tracked_slider(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    label: &str,
    value: &mut f32,
    range: RangeInclusive<f32>,
    step: f32,
    default_value: f32,
    suffix: &str,
    decimals: usize,
    actions: &mut UiActions,
    dirty: DirtyFlags,
) {
    let response = hf_slider(
        ui,
        theme,
        value,
        SliderConfig {
            label,
            range,
            step,
            default_value,
            suffix,
            decimals,
        },
    );
    track(actions, response, dirty);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn tracked_stepper(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    label: Option<&str>,
    value: &mut f32,
    range: RangeInclusive<f32>,
    step: f32,
    default_value: f32,
    suffix: &str,
    decimals: usize,
    actions: &mut UiActions,
    dirty: DirtyFlags,
) {
    let response = hf_stepper(
        ui,
        theme,
        value,
        StepperConfig {
            label,
            range,
            step,
            default_value,
            suffix,
            decimals,
        },
    );
    track(actions, response, dirty);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn tracked_dropdown(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    id_salt: &str,
    label: Option<&str>,
    value: &mut String,
    items: &'static [CatalogItem],
    actions: &mut UiActions,
    dirty: DirtyFlags,
) {
    let dropdown_items = crate::panels::catalog::dropdown_items(items);
    let mut selected = value.clone();
    let response = hf_dropdown(
        ui,
        theme,
        id_salt,
        &mut selected,
        &dropdown_items,
        DropdownConfig {
            label,
            placeholder: "Pilih...",
            searchable: items.len() > 6,
            width: None,
        },
    );
    if response.changed {
        *value = selected;
    }
    track(actions, response, dirty);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn tracked_cards(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    id_salt: &str,
    value: &mut String,
    items: &'static [CatalogItem],
    icon: crate::icons::Icon,
    columns: usize,
    actions: &mut UiActions,
    dirty: DirtyFlags,
) {
    let cards = crate::panels::catalog::asset_cards(items, icon);
    let mut selected = value.clone();
    let response = hf_asset_card_grid(ui, theme, id_salt, &cards, &mut selected, columns);
    if response.changed {
        *value = selected;
    }
    track(actions, response, dirty);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn tracked_color(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    id_salt: &str,
    color: &mut [f32; 3],
    palette: &[[f32; 3]],
    actions: &mut UiActions,
    dirty: DirtyFlags,
) {
    let response = hf_color_swatch(ui, theme, id_salt, color, palette);
    track(actions, response, dirty);
}

