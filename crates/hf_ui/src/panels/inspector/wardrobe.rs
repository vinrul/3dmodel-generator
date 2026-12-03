use crate::icons::Icon;
use crate::theme::ThemeTokens;
use egui::Color32;
use hf_core::{ClothPattern, DecalMode, DecalZone, DirtyFlags, EyewearStyle, HumanParams, MaskStyle};

use crate::panels::catalog;
use crate::panels::{StudioContext, StudioUiState, UiActions};
use crate::widgets::{
    hf_asset_card_grid, hf_button, hf_decal_canvas, hf_dropdown, hf_section_card, hf_segmented,
    AssetCard, ButtonConfig, ButtonVariant, DropdownConfig, DropdownItem, WidgetResponse,
};

use super::{note_reset, track, tracked_color, tracked_dropdown, tracked_slider, tracked_stepper};

pub(crate) fn wardrobe_tab(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    human: &mut HumanParams,
    studio: &StudioContext<'_>,
    actions: &mut UiActions,
) {
    let dirty = DirtyFlags::TEXTURE;
    let geometry = DirtyFlags::MESH | dirty;
    let _ = hf_section_card(
        ui,
        theme,
        "wardrobe_preset",
        "Preset Instansi",
        true,
        false,
        |ui, _reset| {
            if !studio.presets.is_empty() {
                let cards: Vec<AssetCard<'_>> = studio
                    .presets
                    .iter()
                    .map(|preset| {
                        AssetCard::new(preset.id.as_str(), preset.display_name.as_str())
                            .swatch(to_color32(preset.wardrobe.top_primary_color))
                    })
                    .collect();
                let mut selected = human.wardrobe.preset_id.clone().unwrap_or_default();
                let response = hf_asset_card_grid(
                    ui,
                    theme,
                    "wardrobe_preset_cards",
                    &cards,
                    &mut selected,
                    3,
                );
                if response.changed {
                    actions.apply_preset = Some(selected);
                    actions.changed = true;
                    actions.dirty |= DirtyFlags::ALL;
                }
            }
            WidgetResponse::NONE
        },
    );

    let _ = hf_section_card(
        ui,
        theme,
        "wardrobe_top",
        "Baju Atasan",
        true,
        true,
        |ui, reset| {
            if reset {
                let defaults = hf_core::WardrobeParams::default();
                human.wardrobe.top_id = defaults.top_id;
                human.wardrobe.top_primary_color = defaults.top_primary_color;
                human.wardrobe.top_secondary_color = defaults.top_secondary_color;
                human.wardrobe.top_pattern = defaults.top_pattern;
                note_reset(actions, geometry);
            }
            tracked_dropdown(
                ui,
                theme,
                "wardrobe_top_dropdown",
                Some("Model Baju"),
                &mut human.wardrobe.top_id,
                catalog::TOP_ITEMS,
                actions,
                geometry,
            );
            track_template_cards(
                ui,
                theme,
                "top_templates",
                "top",
                &mut human.wardrobe.top_id,
                studio,
                Icon::Shirt,
                actions,
                geometry,
            );
            tracked_color(
                ui,
                theme,
                "wardrobe_top_primary",
                &mut human.wardrobe.top_primary_color,
                &catalog::FABRIC_COLORS,
                actions,
                dirty,
            );
            tracked_color(
                ui,
                theme,
                "wardrobe_top_secondary",
                &mut human.wardrobe.top_secondary_color,
                &catalog::FABRIC_COLORS,
                actions,
                dirty,
            );

            let mut pattern_id = match human.wardrobe.top_pattern {
                ClothPattern::Solid => "solid",
                ClothPattern::CamoMilitary => "camo_military",
                ClothPattern::BatikKorpri => "batik_korpri",
                ClothPattern::Pinstripe => "pinstripe",
            }
            .to_owned();
            let pattern_items = catalog::dropdown_items(catalog::PATTERNS);
            let pattern_response = hf_dropdown(
                ui,
                theme,
                "wardrobe_pattern",
                &mut pattern_id,
                &pattern_items,
                DropdownConfig {
                    label: Some("Pola / Motif"),
                    placeholder: "Pilih pola",
                    searchable: false,
                    width: None,
                },
            );
            if pattern_response.changed {
                human.wardrobe.top_pattern = match pattern_id.as_str() {
                    "camo_military" => ClothPattern::CamoMilitary,
                    "batik_korpri" => ClothPattern::BatikKorpri,
                    "pinstripe" => ClothPattern::Pinstripe,
                    _ => ClothPattern::Solid,
                };
            }
            track(actions, pattern_response, dirty);
            WidgetResponse::NONE
        },
    );

    let _ = hf_section_card(
        ui,
        theme,
        "wardrobe_bottom",
        "Celana & Sepatu",
        true,
        true,
        |ui, reset| {
            if reset {
                let defaults = hf_core::WardrobeParams::default();
                human.wardrobe.bottom_id = defaults.bottom_id;
                human.wardrobe.bottom_color = defaults.bottom_color;
                human.wardrobe.shoe_id = defaults.shoe_id;
                human.wardrobe.shoe_color = defaults.shoe_color;
                note_reset(actions, geometry);
            }
            tracked_dropdown(
                ui,
                theme,
                "wardrobe_bottom_dropdown",
                Some("Celana / Rok"),
                &mut human.wardrobe.bottom_id,
                catalog::BOTTOM_ITEMS,
                actions,
                geometry,
            );
            track_template_cards(
                ui,
                theme,
                "bottom_templates",
                "bottom",
                &mut human.wardrobe.bottom_id,
                studio,
                Icon::Shirt,
                actions,
                geometry,
            );
            tracked_color(
                ui,
                theme,
                "wardrobe_bottom_color",
                &mut human.wardrobe.bottom_color,
                &catalog::FABRIC_COLORS,
                actions,
                dirty,
            );
            tracked_dropdown(
                ui,
                theme,
                "wardrobe_shoe_dropdown",
                Some("Sepatu"),
                &mut human.wardrobe.shoe_id,
                catalog::SHOE_ITEMS,
                actions,
                geometry,
            );
            track_template_cards(
                ui,
                theme,
                "shoe_templates",
                "shoes",
                &mut human.wardrobe.shoe_id,
                studio,
                Icon::Shirt,
                actions,
                geometry,
            );
            tracked_color(
                ui,
                theme,
                "wardrobe_shoe_color",
                &mut human.wardrobe.shoe_color,
                &catalog::FABRIC_COLORS,
                actions,
                dirty,
            );
            WidgetResponse::NONE
        },
    );
}

pub(crate) fn hat_tab(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    human: &mut HumanParams,
    studio: &StudioContext<'_>,
    actions: &mut UiActions,
) {
    let dirty = DirtyFlags::TEXTURE;
    let geometry = DirtyFlags::MESH | dirty;
    let _ = hf_section_card(
        ui,
        theme,
        "hat_main",
        "Topi / Baret / Peci",
        true,
        true,
        |ui, reset| {
            if reset {
                let defaults = hf_core::WardrobeParams::default();
                human.wardrobe.hat_id = defaults.hat_id;
                human.wardrobe.hat_color = defaults.hat_color;
                note_reset(actions, geometry);
            }
            tracked_dropdown(
                ui,
                theme,
                "hat_dropdown",
                Some("Jenis Topi"),
                &mut human.wardrobe.hat_id,
                catalog::HAT_ITEMS,
                actions,
                geometry,
            );
            track_template_cards(
                ui,
                theme,
                "hat_templates",
                "hat",
                &mut human.wardrobe.hat_id,
                studio,
                Icon::Hat,
                actions,
                geometry,
            );
            tracked_color(
                ui,
                theme,
                "hat_color",
                &mut human.wardrobe.hat_color,
                &catalog::FABRIC_COLORS,
                actions,
                dirty,
            );
            WidgetResponse::NONE
        },
    );

    let _ = hf_section_card(
        ui,
        theme,
        "hat_accessories",
        "Aksesoris",
        true,
        true,
        |ui, reset| {
            if reset {
                human.wardrobe.accessories.clear();
                note_reset(actions, geometry);
            }
            ui.horizontal_wrapped(|ui| {
                for (id, label) in catalog::ACCESSORIES
                    .iter()
                    .map(|item| (item.id, item.label))
                {
                    let active = human
                        .wardrobe
                        .accessories
                        .iter()
                        .any(|accessory| accessory == id);
                    let mut config = ButtonConfig::new(
                        label,
                        if active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Secondary
                        },
                    )
                    .height(28.0);
                    if active {
                        config = config.icon(Icon::Check);
                    }
                    let response = hf_button(ui, theme, config, true);
                    if response.committed {
                        if active {
                            human
                                .wardrobe
                                .accessories
                                .retain(|accessory| accessory != id);
                        } else {
                            if EyewearStyle::from_id(id).is_some() {
                                human.wardrobe.accessories.retain(|id| EyewearStyle::from_id(id).is_none());
                            }
                            if MaskStyle::from_id(id).is_some() {
                                human.wardrobe.accessories.retain(|id| MaskStyle::from_id(id).is_none());
                            }
                            human.wardrobe.accessories.push(id.to_owned());
                        }
                        track(actions, response, geometry);
                    }
                }
            });
            for item in studio
                .templates
                .iter()
                .filter(|item| item.category == "accessory")
            {
                let active = human.wardrobe.accessories.iter().any(|id| id == item.id);
                let mut selected = if active {
                    item.id.to_owned()
                } else {
                    String::new()
                };
                let card = AssetCard::new(item.id, item.name)
                    .icon(Icon::Badge)
                    .badge("GLB");
                let response = hf_asset_card_grid(ui, theme, item.id, &[card], &mut selected, 1);
                if response.changed && !active {
                    human.wardrobe.accessories.push(item.id.to_owned());
                    track(actions, response, geometry);
                }
                if active
                    && hf_button(
                        ui,
                        theme,
                        ButtonConfig::new("Lepas", ButtonVariant::Secondary),
                        true,
                    )
                    .committed
                {
                    human.wardrobe.accessories.retain(|id| id != item.id);
                    note_reset(actions, geometry);
                }
            }
            WidgetResponse::NONE
        },
    );
}

pub(crate) fn logo_tab(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    state: &mut StudioUiState,
    human: &mut HumanParams,
    studio: &StudioContext<'_>,
    actions: &mut UiActions,
) {
    let geometry = DirtyFlags::TEXTURE | DirtyFlags::MESH;
    if human.decals.is_empty() {
        ui.label(
            egui::RichText::new("Belum ada logo. Unggah PNG/JPG/WebP untuk mulai.")
                .size(11.5)
                .color(theme.colors.text_secondary),
        );
        ui.add_space(8.0);
        let width = ui.available_width();
        if hf_button(
            ui,
            theme,
            ButtonConfig::new("Upload Logo", ButtonVariant::Primary)
                .icon(Icon::Upload)
                .width(width)
                .height(34.0),
            true,
        )
        .committed
        {
            actions.upload_logo = true;
        }
        return;
    }

    if state.selected_decal_index >= human.decals.len() {
        state.selected_decal_index = human.decals.len() - 1;
    }

    ui.horizontal_wrapped(|ui| {
        for (index, decal) in human.decals.iter().enumerate() {
            let active = index == state.selected_decal_index;
            if hf_button(
                ui,
                theme,
                ButtonConfig::new(
                    &decal.label,
                    if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Secondary
                    },
                )
                .height(26.0),
                true,
            )
            .committed
            {
                state.selected_decal_index = index;
            }
        }
        if hf_button(
            ui,
            theme,
            ButtonConfig::new("Upload", ButtonVariant::Ghost)
                .icon(Icon::Upload)
                .height(26.0),
            true,
        )
        .committed
        {
            actions.upload_logo = true;
        }
    });
    ui.add_space(4.0);

    let selected_index = state.selected_decal_index.min(human.decals.len() - 1);
    let mut delete_requested = false;
    let _ = hf_section_card(
        ui,
        theme,
        "logo_layer",
        "Layer Logo",
        true,
        true,
        |ui, reset| {
            if let Some(decal) = human.decals.get_mut(selected_index) {
                let mut dirty = decal_dirty(decal.mode);
                if reset {
                    decal.offset_x = 0.0;
                    decal.offset_y = 0.0;
                    decal.scale = 1.0;
                    decal.rotation_deg = 0.0;
                    decal.opacity = 1.0;
                    note_reset(actions, dirty);
                }

                ui.label(
                    egui::RichText::new("Label")
                        .size(11.5)
                        .color(theme.colors.text_secondary),
                );
                let label_response = ui.add(
                    egui::TextEdit::singleline(&mut decal.label)
                        .font(theme.proportional_font(12.0))
                        .desired_width(f32::INFINITY),
                );
                if label_response.changed() {
                    actions.changed = true;
                }
                if label_response.lost_focus() {
                    actions.committed = true;
                }
                ui.add_space(4.0);

                let mut zone_id = zone_id(decal.target_zone).to_owned();
                let zone_items = vec![
                    DropdownItem::new("chest_left", "Dada Kiri"),
                    DropdownItem::new("chest_right", "Dada Kanan"),
                    DropdownItem::new("back_center", "Punggung"),
                    DropdownItem::new("sleeve_left", "Lengan Kiri"),
                    DropdownItem::new("sleeve_right", "Lengan Kanan"),
                    DropdownItem::new("hat_front", "Depan Topi"),
                ];
                let zone_response = hf_dropdown(
                    ui,
                    theme,
                    "logo_zone",
                    &mut zone_id,
                    &zone_items,
                    DropdownConfig {
                        label: Some("Zona Atribut"),
                        placeholder: "Pilih zona",
                        searchable: false,
                        width: None,
                    },
                );
                if zone_response.changed {
                    decal.target_zone = zone_from_id(&zone_id);
                }
                track(actions, zone_response, dirty);

                let mut mode_index = match decal.mode {
                    DecalMode::BakedTexture => 0,
                    DecalMode::BadgeMesh3D => 1,
                };
                let mode_response = hf_segmented(
                    ui,
                    theme,
                    "logo_mode",
                    &["Texture", "3D Badge"],
                    &mut mode_index,
                );
                if mode_response.changed {
                    decal.mode = if mode_index == 0 {
                        DecalMode::BakedTexture
                    } else {
                        DecalMode::BadgeMesh3D
                    };
                }
                track(actions, mode_response, geometry);
                dirty = decal_dirty(decal.mode);

                let canvas_response = hf_decal_canvas(
                    ui,
                    theme,
                    "logo_canvas",
                    decal,
                    decal
                        .asset_id
                        .as_ref()
                        .and_then(|id| studio.logo_previews.get(id)),
                );
                track(actions, canvas_response, dirty);

                tracked_stepper(
                    ui,
                    theme,
                    Some("Posisi X"),
                    &mut decal.offset_x,
                    -1.0..=1.0,
                    0.01,
                    0.0,
                    "",
                    2,
                    actions,
                    dirty,
                );
                tracked_stepper(
                    ui,
                    theme,
                    Some("Posisi Y"),
                    &mut decal.offset_y,
                    -1.0..=1.0,
                    0.01,
                    0.0,
                    "",
                    2,
                    actions,
                    dirty,
                );
                tracked_slider(
                    ui,
                    theme,
                    "Skala",
                    &mut decal.scale,
                    0.1..=2.0,
                    0.01,
                    1.0,
                    "×",
                    2,
                    actions,
                    dirty,
                );
                tracked_slider(
                    ui,
                    theme,
                    "Rotasi",
                    &mut decal.rotation_deg,
                    -180.0..=180.0,
                    1.0,
                    0.0,
                    "°",
                    0,
                    actions,
                    dirty,
                );
                tracked_slider(
                    ui,
                    theme,
                    "Opasitas",
                    &mut decal.opacity,
                    0.0..=1.0,
                    0.01,
                    1.0,
                    "",
                    2,
                    actions,
                    dirty,
                );

                ui.horizontal(|ui| {
                    let visible_label = if decal.visible {
                        "Sembunyikan"
                    } else {
                        "Tampilkan"
                    };
                    if hf_button(
                        ui,
                        theme,
                        ButtonConfig::new(visible_label, ButtonVariant::Secondary)
                            .icon(Icon::Eye)
                            .height(28.0),
                        true,
                    )
                    .committed
                    {
                        decal.visible = !decal.visible;
                        actions.changed = true;
                        actions.committed = true;
                        actions.dirty |= dirty;
                    }
                    if hf_button(
                        ui,
                        theme,
                        ButtonConfig::new("Hapus Logo", ButtonVariant::Danger)
                            .icon(Icon::Trash)
                            .height(28.0),
                        true,
                    )
                    .committed
                    {
                        delete_requested = true;
                    }
                });
            }
            WidgetResponse::NONE
        },
    );

    if delete_requested {
        let dirty = decal_dirty(human.decals[selected_index].mode);
        human.decals.remove(selected_index);
        state.selected_decal_index = human.decals.len().saturating_sub(1);
        actions.changed = true;
        actions.committed = true;
        actions.dirty |= dirty;
    }
}

fn to_color32(color: [f32; 3]) -> Color32 {
    Color32::from_rgb(
        (color[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (color[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (color[2].clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

fn zone_id(zone: DecalZone) -> &'static str {
    match zone {
        DecalZone::ChestLeft => "chest_left",
        DecalZone::ChestRight => "chest_right",
        DecalZone::BackCenter => "back_center",
        DecalZone::SleeveLeft => "sleeve_left",
        DecalZone::SleeveRight => "sleeve_right",
        DecalZone::HatFront => "hat_front",
    }
}

fn zone_from_id(id: &str) -> DecalZone {
    match id {
        "chest_right" => DecalZone::ChestRight,
        "back_center" => DecalZone::BackCenter,
        "sleeve_left" => DecalZone::SleeveLeft,
        "sleeve_right" => DecalZone::SleeveRight,
        "hat_front" => DecalZone::HatFront,
        _ => DecalZone::ChestLeft,
    }
}

fn decal_dirty(_mode: DecalMode) -> DirtyFlags {
    DirtyFlags::TEXTURE | DirtyFlags::MESH
}

#[allow(clippy::too_many_arguments)]
pub(super) fn track_template_cards(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    salt: &str,
    category: &str,
    selected: &mut String,
    studio: &StudioContext<'_>,
    icon: Icon,
    actions: &mut UiActions,
    dirty: DirtyFlags,
) {
    let cards: Vec<_> = studio
        .templates
        .iter()
        .filter(|item| item.category == category)
        .map(|item| AssetCard::new(item.id, item.name).icon(icon).badge("GLB"))
        .collect();
    let response = hf_asset_card_grid(ui, theme, salt, &cards, selected, 3);
    track(actions, response, dirty);
}
