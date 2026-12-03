use crate::icons::{self, Icon};
use crate::theme::ThemeTokens;
use egui::{Align2, Sense, Stroke, Vec2};
use hf_core::DirtyFlags;

use crate::panels::{StudioContext, StudioUiState, UiActions};
use crate::widgets::common::{corner_radius, paint_surface};
use crate::widgets::{
    hf_button, hf_dropdown, hf_icon_button, ButtonConfig, ButtonVariant, DropdownConfig,
    DropdownItem, WidgetResponse,
};

pub fn show(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    state: &mut StudioUiState,
    project: &mut hf_core::ProjectFile,
    studio: &StudioContext<'_>,
    actions: &mut UiActions,
) {
    ui.spacing_mut().item_spacing.x = theme.spacing.sm;
    ui.horizontal_centered(|ui| {
        let (badge_rect, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
        paint_surface(
            ui.painter(),
            badge_rect,
            7.0,
            theme.colors.accent_primary,
            None,
        );
        ui.painter().text(
            badge_rect.center(),
            Align2::CENTER_CENTER,
            "HF",
            theme.mono_font(10.0),
            egui::Color32::WHITE,
        );
        ui.label(
            egui::RichText::new("HumanForge")
                .size(13.5)
                .strong()
                .color(theme.colors.text_primary),
        );

        let file_open_key = ui.id().with("hf_file_menu_open");
        let mut file_open = ui
            .memory(|memory| memory.data.get_temp::<bool>(file_open_key))
            .unwrap_or(false);
        let (file_rect, file_response) =
            ui.allocate_exact_size(Vec2::new(58.0, 30.0), Sense::click());
        paint_surface(
            ui.painter(),
            file_rect,
            theme.radii.sm,
            if file_response.hovered() || file_open {
                theme.colors.bg_surface_hover
            } else {
                theme.colors.bg_card
            },
            Some((1.0_f32, theme.colors.border_subtle)),
        );
        ui.painter().text(
            egui::Pos2::new(file_rect.left() + 11.0, file_rect.center().y),
            Align2::LEFT_CENTER,
            "File",
            theme.proportional_font(12.0),
            theme.colors.text_primary,
        );
        icons::paint_icon(
            ui.painter(),
            egui::Rect::from_center_size(
                egui::Pos2::new(file_rect.right() - 11.0, file_rect.center().y),
                Vec2::splat(12.0),
            ),
            if file_open {
                Icon::ChevronUp
            } else {
                Icon::ChevronDown
            },
            theme.colors.text_secondary,
        );
        if file_response.clicked() {
            file_open = !file_open;
            ui.memory_mut(|memory| memory.data.insert_temp(file_open_key, file_open));
        }
        file_response.on_hover_text("Menu berkas");

        let title_response = ui.label(
            egui::RichText::new(&project.project_name)
                .size(12.5)
                .color(theme.colors.text_secondary),
        );
        if let Some(path) = studio.current_path {
            title_response.on_hover_text(path.display().to_string());
        }
        if studio.has_unsaved_changes {
            ui.label(
                egui::RichText::new("•")
                    .size(16.0)
                    .color(theme.colors.warning),
            );
        }

        ui.add_space(theme.spacing.sm);

        let mut generator_selected = "human".to_owned();
        let generator_items = [DropdownItem::new(
            "human",
            studio.active_generator.display_name(),
        )];
        let _ = hf_dropdown(
            ui,
            theme,
            "generator_switcher",
            &mut generator_selected,
            &generator_items,
            DropdownConfig {
                label: None,
                placeholder: "Generator",
                searchable: false,
                width: Some(104.0),
            },
        );

        if let Some(human) = project.payload.as_human_mut() {
            let preset_items: Vec<DropdownItem<'_>> = studio
                .presets
                .iter()
                .map(|preset| DropdownItem::new(preset.id.as_str(), preset.display_name.as_str()))
                .collect();
            let mut preset_selected = human.wardrobe.preset_id.clone().unwrap_or_default();
            let preset_response = hf_dropdown(
                ui,
                theme,
                "preset_instansi",
                &mut preset_selected,
                &preset_items,
                DropdownConfig {
                    label: None,
                    placeholder: "Preset Instansi",
                    searchable: false,
                    width: Some(160.0),
                },
            );
            if preset_response.changed {
                actions.apply_preset = Some(preset_selected);
            }
        }

        if hf_icon_button(ui, theme, Icon::Randomize, "Acak penampilan", true).committed {
            actions.randomize = true;
            actions.changed = true;
            actions.dirty |= DirtyFlags::ALL;
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if hf_button(
                ui,
                theme,
                ButtonConfig {
                    label: "Export",
                    variant: ButtonVariant::Primary,
                    icon: Some(Icon::Export),
                    width: Some(92.0),
                    height: Some(30.0),
                },
                true,
            )
            .committed
            {
                state.export_modal_open = true;
            }

            if hf_icon_button(ui, theme, Icon::Focus, "Inspector", true).committed {
                state.inspector_open = !state.inspector_open;
            }
            if hf_icon_button(ui, theme, Icon::Redo, "Redo (Ctrl+Y)", studio.can_redo).committed {
                actions.redo = true;
            }
            if hf_icon_button(ui, theme, Icon::Undo, "Undo (Ctrl+Z)", studio.can_undo).committed {
                actions.undo = true;
            }
            if hf_icon_button(ui, theme, Icon::Save, "Simpan (Ctrl+S)", true).committed {
                actions.save = true;
            }
            if hf_icon_button(ui, theme, Icon::Settings, "Pengaturan", true).committed {
                open_settings(state, studio);
            }
        });

        if file_open {
            file_open = draw_file_menu(ui, theme, state, file_rect, studio, actions);
            ui.memory_mut(|memory| memory.data.insert_temp(file_open_key, file_open));
        }
    });
}

fn open_settings(state: &mut StudioUiState, studio: &StudioContext<'_>) {
    if state.blender_path_buffer.is_empty() {
        if let Some(path) = studio.blender_path {
            state.blender_path_buffer = path.display().to_string();
        }
    }
    state.autosave_interval_buffer = studio.autosave_interval_secs.max(1) as f32;
    state.settings_modal_open = true;
}

fn draw_file_menu(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    state: &mut StudioUiState,
    trigger_rect: egui::Rect,
    studio: &StudioContext<'_>,
    actions: &mut UiActions,
) -> bool {
    let context = ui.ctx().clone();
    let mut close = false;
    let inner = egui::Area::new(egui::Id::new("hf_file_menu"))
        .fixed_pos(egui::Pos2::new(
            trigger_rect.left(),
            trigger_rect.bottom() + 4.0,
        ))
        .order(egui::Order::Foreground)
        .show(&context, |ui| {
            egui::Frame::new()
                .fill(theme.colors.bg_card)
                .stroke(Stroke::new(1.0_f32, theme.colors.border_strong))
                .corner_radius(corner_radius(theme.radii.md))
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.set_width(224.0);
                    if menu_button(ui, theme, "Proyek Baru", "Ctrl+N", Some(Icon::NewFile))
                        .committed
                    {
                        actions.new_project = true;
                        close = true;
                    }
                    if menu_button(ui, theme, "Buka Proyek...", "Ctrl+O", Some(Icon::Folder))
                        .committed
                    {
                        actions.open_project = true;
                        close = true;
                    }
                    if menu_button(ui, theme, "Simpan", "Ctrl+S", Some(Icon::Save)).committed {
                        actions.save = true;
                        close = true;
                    }
                    if menu_button(
                        ui,
                        theme,
                        "Simpan Sebagai...",
                        "Ctrl+Shift+S",
                        Some(Icon::Save),
                    )
                    .committed
                    {
                        actions.save_as = true;
                        close = true;
                    }
                    if menu_button(ui, theme, "Pengaturan / Blender", "", Some(Icon::Settings))
                        .committed
                    {
                        open_settings(state, studio);
                        close = true;
                    }
                    ui.add_space(4.0);
                    if menu_button(ui, theme, "Keluar", "Ctrl+Q", Some(Icon::Close)).committed {
                        actions.quit = true;
                        close = true;
                    }

                    if !studio.recent_projects.is_empty() {
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new("PROYEK TERAKHIR")
                                .size(9.5)
                                .color(theme.colors.text_muted),
                        );
                        ui.add_space(2.0);
                        for path in studio.recent_projects.iter().take(8) {
                            let label = path
                                .file_stem()
                                .and_then(|stem| stem.to_str())
                                .unwrap_or("Proyek");
                            if menu_button(ui, theme, label, "", Some(Icon::Folder)).committed {
                                actions.open_recent = Some(path.clone());
                                close = true;
                            }
                        }
                    }
                });
        });
    let popup_rect = inner.response.rect;
    if context.input(|input| input.pointer.any_click()) {
        if let Some(pointer) = context.input(|input| input.pointer.interact_pos()) {
            if !popup_rect.contains(pointer) && !trigger_rect.contains(pointer) {
                close = true;
            }
        }
    }
    !close
}

fn menu_button(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    label: &str,
    shortcut: &str,
    icon: Option<Icon>,
) -> WidgetResponse {
    let text = if shortcut.is_empty() {
        label.to_owned()
    } else {
        format!("{label}    {shortcut}")
    };
    let mut cfg = ButtonConfig::new(&text, ButtonVariant::Ghost)
        .width(208.0)
        .height(28.0);
    if let Some(icon) = icon {
        cfg = cfg.icon(icon);
    }
    hf_button(ui, theme, cfg, true)
}
