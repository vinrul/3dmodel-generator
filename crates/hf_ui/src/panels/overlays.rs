use crate::theme::ThemeTokens;
use egui::{Align2, Color32, Frame, Sense, Stroke};

use crate::panels::{ModalChoice, SettingsValues, StudioContext, StudioUiState, UiActions};
use crate::widgets::common::corner_radius;
use crate::widgets::{
    hf_button, hf_segmented, hf_stepper, ButtonConfig, ButtonVariant, StepperConfig,
};

pub fn show(
    context: &egui::Context,
    theme: &ThemeTokens,
    state: &mut StudioUiState,
    studio: &StudioContext<'_>,
    actions: &mut UiActions,
) {
    let any_modal =
        state.unsaved_modal_open || state.export_modal_open || state.settings_modal_open;
    if !any_modal {
        return;
    }

    let escape_pressed = context.input(|input| input.key_pressed(egui::Key::Escape));

    // Backdrop sits on `Order::Foreground` (blocking studio panels, viewport & HUD),
    // while modal windows sit strictly above it on `Order::Tooltip` so every modal
    // button and input receives clicks cleanly.
    egui::Area::new(egui::Id::new("hf_modal_backdrop"))
        .fixed_pos(egui::Pos2::ZERO)
        .order(egui::Order::Foreground)
        .show(context, |ui| {
            ui.painter()
                .rect_filled(context.screen_rect(), 0.0, Color32::from_black_alpha(165));
            let _ = ui.allocate_rect(context.screen_rect(), Sense::click());
        });

    if state.unsaved_modal_open {
        if escape_pressed {
            actions.modal_choice = Some(ModalChoice::Cancel);
            state.unsaved_modal_open = false;
        } else {
            unsaved_modal(context, theme, state, actions);
        }
    } else if state.export_modal_open {
        if escape_pressed {
            state.export_modal_open = false;
        } else {
            export_modal(context, theme, state, studio, actions);
        }
    } else if state.settings_modal_open {
        if escape_pressed {
            state.settings_modal_open = false;
        } else {
            settings_modal(context, theme, state, studio, actions);
        }
    }
}

fn modal_frame(theme: &ThemeTokens) -> Frame {
    Frame::new()
        .fill(theme.colors.bg_card)
        .stroke(Stroke::new(1.0_f32, theme.colors.border_strong))
        .corner_radius(corner_radius(theme.radii.lg))
        .inner_margin(egui::Margin::same(18))
}

fn unsaved_modal(
    context: &egui::Context,
    theme: &ThemeTokens,
    state: &mut StudioUiState,
    actions: &mut UiActions,
) {
    egui::Window::new("hf_unsaved_modal")
        .order(egui::Order::Tooltip)
        .title_bar(false)
        .resizable(false)
        .movable(false)
        .collapsible(false)
        .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .frame(modal_frame(theme))
        .show(context, |ui| {
            ui.set_width(410.0);
            ui.label(
                egui::RichText::new("Simpan perubahan sebelum keluar?")
                    .size(16.0)
                    .strong()
                    .color(theme.colors.text_primary),
            );
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(
                    "Proyek ini memiliki perubahan yang belum disimpan. Pilih tindakan untuk melanjutkan.",
                )
                .size(12.0)
                .color(theme.colors.text_secondary),
            );
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                if hf_button(
                    ui,
                    theme,
                    ButtonConfig::new("Simpan", ButtonVariant::Primary)
                        .width(104.0)
                        .height(32.0),
                    true,
                )
                .committed
                {
                    actions.modal_choice = Some(ModalChoice::Save);
                    state.unsaved_modal_open = false;
                }
                if hf_button(
                    ui,
                    theme,
                    ButtonConfig::new("Keluar Tanpa Simpan", ButtonVariant::Danger)
                        .width(170.0)
                        .height(32.0),
                    true,
                )
                .committed
                {
                    actions.modal_choice = Some(ModalChoice::Discard);
                    state.unsaved_modal_open = false;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if hf_button(
                        ui,
                        theme,
                        ButtonConfig::new("Batal", ButtonVariant::Ghost)
                            .width(72.0)
                            .height(32.0),
                        true,
                    )
                    .committed
                    {
                        actions.modal_choice = Some(ModalChoice::Cancel);
                        state.unsaved_modal_open = false;
                    }
                });
            });
        });
}

fn export_modal(
    context: &egui::Context,
    theme: &ThemeTokens,
    state: &mut StudioUiState,
    studio: &StudioContext<'_>,
    actions: &mut UiActions,
) {
    // Keep the clip toggles aligned with the model's clip list (new clips
    // default to selected) without resetting user choices every frame.
    if state.export_clip_selection.len() != studio.timeline_clips.len() {
        let previous = state.export_clip_selection.clone();
        state.export_clip_selection = studio
            .timeline_clips
            .iter()
            .enumerate()
            .map(|(index, _)| previous.get(index).copied().unwrap_or(true))
            .collect();
    }

    egui::Window::new("hf_export_modal")
        .order(egui::Order::Tooltip)
        .title_bar(false)
        .resizable(false)
        .movable(false)
        .collapsible(false)
        .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .frame(modal_frame(theme))
        .show(context, |ui| {
            ui.set_width(360.0);
            ui.label(
                egui::RichText::new("Export Model")
                    .size(16.0)
                    .strong()
                    .color(theme.colors.text_primary),
            );
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("Pilih format keluaran karakter.")
                    .size(12.0)
                    .color(theme.colors.text_secondary),
            );
            ui.add_space(12.0);
            let formats = ["GLB", "FBX", "Blend"];
            let _ = hf_segmented(
                ui,
                theme,
                "export_format",
                &formats,
                &mut state.export_format,
            );

            if !studio.timeline_clips.is_empty() {
                ui.add_space(12.0);
                ui.label(
                    egui::RichText::new("Klip Animasi")
                        .size(11.5)
                        .color(theme.colors.text_secondary),
                );
                ui.add_space(4.0);
                for (index, clip) in studio.timeline_clips.iter().enumerate() {
                    let selected = state.export_clip_selection[index];
                    let label = format!("{} — {:.2}s", clip.name, clip.duration);
                    let mut config = ButtonConfig::new(
                        &label,
                        if selected {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Secondary
                        },
                    )
                    .width(ui.available_width() - 8.0)
                    .height(26.0);
                    if selected {
                        config = config.icon(crate::icons::Icon::Check);
                    }
                    let response = hf_button(ui, theme, config, true);
                    if response.committed {
                        state.export_clip_selection[index] = !selected;
                    }
                }
            }

            ui.add_space(10.0);
            let hint = if state.export_format == 0 {
                "GLB native ditulis langsung tanpa Blender."
            } else {
                "FBX/Blend dikonversi via Blender headless — atur path di Pengaturan bila tidak terdeteksi."
            };
            ui.label(
                egui::RichText::new(hint)
                    .size(10.5)
                    .color(theme.colors.text_muted),
            );
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if hf_button(
                    ui,
                    theme,
                    ButtonConfig::new("Export", ButtonVariant::Primary)
                        .icon(crate::icons::Icon::Export)
                        .width(104.0)
                        .height(32.0),
                    true,
                )
                .committed
                {
                    actions.export = true;
                    state.export_modal_open = false;
                }
                if hf_button(
                    ui,
                    theme,
                    ButtonConfig::new("Batal", ButtonVariant::Ghost)
                        .width(72.0)
                        .height(32.0),
                    true,
                )
                .committed
                {
                    state.export_modal_open = false;
                }
            });
        });
}

fn settings_modal(
    context: &egui::Context,
    theme: &ThemeTokens,
    state: &mut StudioUiState,
    studio: &StudioContext<'_>,
    actions: &mut UiActions,
) {
    egui::Window::new("hf_settings_modal")
        .order(egui::Order::Tooltip)
        .title_bar(false)
        .resizable(false)
        .movable(false)
        .collapsible(false)
        .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .frame(modal_frame(theme))
        .show(context, |ui| {
            ui.set_width(430.0);
            ui.label(
                egui::RichText::new("Pengaturan")
                    .size(16.0)
                    .strong()
                    .color(theme.colors.text_primary),
            );
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("Lokasi executable Blender (untuk export FBX/Blend)")
                    .size(11.5)
                    .color(theme.colors.text_secondary),
            );
            ui.add_space(5.0);
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut state.blender_path_buffer)
                        .hint_text("C:\\Program Files\\Blender Foundation\\...\\blender.exe")
                        .font(theme.mono_font(11.0))
                        .desired_width(252.0),
                );
                if hf_button(
                    ui,
                    theme,
                    ButtonConfig::new("Deteksi", ButtonVariant::Secondary)
                        .width(72.0)
                        .height(30.0),
                    true,
                )
                .committed
                {
                    actions.detect_blender = true;
                }
                if hf_button(
                    ui,
                    theme,
                    ButtonConfig::new("Pilih...", ButtonVariant::Secondary)
                        .width(76.0)
                        .height(30.0),
                    true,
                )
                .committed
                {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Blender executable", &["exe"])
                        .pick_file()
                    {
                        state.blender_path_buffer = path.display().to_string();
                    }
                }
            });
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new("Interval Auto-Save (snapshot pemulihan sesi)")
                    .size(11.5)
                    .color(theme.colors.text_secondary),
            );
            ui.add_space(4.0);
            let interval_response = hf_stepper(
                ui,
                theme,
                &mut state.autosave_interval_buffer,
                StepperConfig {
                    label: None,
                    range: 10.0..=600.0,
                    step: 10.0,
                    default_value: hf_core::DEFAULT_AUTOSAVE_INTERVAL_SECS as f32,
                    suffix: "s",
                    decimals: 0,
                },
            );
            let _ = interval_response;
            ui.add_space(12.0);
            ui.label(
                egui::RichText::new(format!(
                    "Saat ini: {}s • Muat ulang assets/theme/theme.json untuk mengubah tema.",
                    studio.autosave_interval_secs
                ))
                .size(10.5)
                .color(theme.colors.text_muted),
            );
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                if hf_button(
                    ui,
                    theme,
                    ButtonConfig::new("Simpan", ButtonVariant::Primary)
                        .width(88.0)
                        .height(32.0),
                    true,
                )
                .committed
                {
                    actions.settings_saved = Some(SettingsValues {
                        blender_path: state.blender_path_buffer.clone(),
                        autosave_interval_secs: state.autosave_interval_buffer.max(10.0) as u64,
                    });
                    state.settings_modal_open = false;
                }
                if hf_button(
                    ui,
                    theme,
                    ButtonConfig::new("Muat Ulang Tema", ButtonVariant::Secondary)
                        .width(140.0)
                        .height(32.0),
                    true,
                )
                .committed
                {
                    actions.reload_theme = true;
                }
                if hf_button(
                    ui,
                    theme,
                    ButtonConfig::new("Batal", ButtonVariant::Ghost)
                        .width(72.0)
                        .height(32.0),
                    true,
                )
                .committed
                {
                    state.settings_modal_open = false;
                }
            });
        });
}
