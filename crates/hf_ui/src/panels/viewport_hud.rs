use crate::icons::Icon;
use crate::theme::ThemeTokens;
use egui::{Align2, Color32, Frame, Stroke, Vec2};
use hf_core::ProjectFile;

use crate::panels::{CameraFocus, ShadingMode, StudioContext, StudioUiState, UiActions};
use crate::widgets::common::corner_radius;
use crate::widgets::{hf_button, hf_icon_button, hf_segmented, ButtonConfig, ButtonVariant};

pub fn show(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    state: &mut StudioUiState,
    project: &ProjectFile,
    studio: &StudioContext<'_>,
    actions: &mut UiActions,
) {
    let context = ui.ctx().clone();
    let viewport_rect = ui.max_rect();

    egui::Area::new(egui::Id::new("hf_stats_pill"))
        .fixed_pos(egui::Pos2::new(
            viewport_rect.left() + 16.0,
            viewport_rect.top() + 16.0,
        ))
        .order(egui::Order::Foreground)
        .interactable(false)
        .show(&context, |ui| {
            Frame::new()
                .fill(Color32::from_rgba_unmultiplied(20, 24, 32, 220))
                .stroke(Stroke::new(1.0_f32, theme.colors.border_subtle))
                .corner_radius(corner_radius(theme.radii.lg))
                .inner_margin(egui::Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(studio.active_generator.display_name())
                                .size(12.0)
                                .strong()
                                .color(theme.colors.accent_hover),
                        );
                        if let Some(human) = project.payload.as_human() {
                            stat_separator(ui, theme);
                            ui.label(
                                egui::RichText::new(human.profile.mesh_detail.display_name())
                                    .size(11.5)
                                    .strong()
                                    .color(match human.profile.mesh_detail {
                                        hf_core::MeshDetail::High => theme.colors.text_secondary,
                                        hf_core::MeshDetail::LowPoly => theme.colors.success,
                                    }),
                            );
                        }
                        stat_separator(ui, theme);
                        stat(ui, theme, "Tris", &format_count(studio.stats.triangles));
                        stat_separator(ui, theme);
                        stat(ui, theme, "Verts", &format_count(studio.stats.vertices));
                        stat_separator(ui, theme);
                        stat(ui, theme, "Bones", &studio.stats.bones.to_string());
                        if let Some(human) = project.payload.as_human() {
                            stat_separator(ui, theme);
                            stat(
                                ui,
                                theme,
                                "Age",
                                &format!("{} thn", human.profile.age.round() as i32),
                            );
                        }
                    });
                });
        });

    let inspector_offset = if state.inspector_open {
        theme.layout.inspector_width
    } else {
        0.0
    };
    egui::Area::new(egui::Id::new("hf_viewport_toolbar"))
        .anchor(
            Align2::RIGHT_TOP,
            Vec2::new(
                -(inspector_offset + 16.0),
                theme.layout.topbar_height + 16.0,
            ),
        )
        .order(egui::Order::Foreground)
        .show(&context, |ui| {
            Frame::new()
                .fill(Color32::from_rgba_unmultiplied(20, 24, 32, 232))
                .stroke(Stroke::new(1.0_f32, theme.colors.border_subtle))
                .corner_radius(corner_radius(theme.radii.lg))
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.set_width(312.0);
                    let mut shading_index = state.shading.index();
                    let shading_response = hf_segmented(
                        ui,
                        theme,
                        "shading_mode",
                        &ShadingMode::LABELS,
                        &mut shading_index,
                    );
                    if shading_response.changed {
                        state.shading = ShadingMode::from_index(shading_index);
                        actions.shading_changed = true;
                    }
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        focus_button(ui, theme, "Full", CameraFocus::Full, actions);
                        focus_button(ui, theme, "Wajah", CameraFocus::Face, actions);
                        focus_button(ui, theme, "Badan", CameraFocus::Torso, actions);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let grid_response = hf_icon_button(
                                ui,
                                theme,
                                Icon::Grid,
                                if state.show_grid {
                                    "Sembunyikan grid"
                                } else {
                                    "Tampilkan grid"
                                },
                                true,
                            );
                            if grid_response.committed {
                                state.show_grid = !state.show_grid;
                                actions.toggle_grid = true;
                            }
                            let turntable_response = hf_icon_button(
                                ui,
                                theme,
                                Icon::Camera,
                                if state.turntable {
                                    "Hentikan turntable"
                                } else {
                                    "Putar turntable"
                                },
                                true,
                            );
                            if turntable_response.committed {
                                state.turntable = !state.turntable;
                                actions.toggle_turntable = true;
                            }
                        });
                    });
                });
        });

    if studio.has_recovery && state.recovery_banner_visible {
        egui::Area::new(egui::Id::new("hf_recovery_banner"))
            .anchor(
                Align2::CENTER_TOP,
                Vec2::new(0.0, theme.layout.topbar_height + 16.0),
            )
            .order(egui::Order::Foreground)
            .show(&context, |ui| {
                Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(32, 29, 18, 238))
                    .stroke(Stroke::new(1.0_f32, theme.colors.warning))
                    .corner_radius(corner_radius(theme.radii.md))
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let title = studio
                                .recovery
                                .map(|project| project.project_name.clone())
                                .unwrap_or_else(|| "Sesi terakhir".to_owned());
                            let saved = studio
                                .recovery
                                .map(|project| minutes_since(project.updated_at_unix))
                                .unwrap_or_else(|| "baru saja".to_owned());
                            ui.label(
                                egui::RichText::new(format!("{title} ({saved})"))
                                    .size(12.0)
                                    .strong()
                                    .color(theme.colors.text_primary),
                            );
                            ui.label(
                                egui::RichText::new("Lanjutkan pekerjaan yang belum disimpan?")
                                    .size(11.0)
                                    .color(theme.colors.text_secondary),
                            );
                            if hf_button(
                                ui,
                                theme,
                                ButtonConfig::new("Lanjutkan", ButtonVariant::Primary)
                                    .width(90.0)
                                    .height(26.0),
                                true,
                            )
                            .committed
                            {
                                state.recovery_banner_visible = false;
                                actions.recovery_resume = true;
                            }
                            if hf_button(
                                ui,
                                theme,
                                ButtonConfig::new("Abaikan", ButtonVariant::Ghost)
                                    .width(70.0)
                                    .height(26.0),
                                true,
                            )
                            .committed
                            {
                                state.recovery_banner_visible = false;
                                actions.recovery_dismiss = true;
                            }
                        });
                    });
            });
    }

    // Quick Start card: one-click access to recent work on a fresh session.
    let quick_start = studio.current_path.is_none()
        && !studio.has_unsaved_changes
        && !studio.has_recovery
        && !state.quick_start_dismissed
        && !studio.recent_projects.is_empty();
    if quick_start {
        egui::Area::new(egui::Id::new("hf_quick_start"))
            .fixed_pos(egui::Pos2::new(
                viewport_rect.left() + 16.0,
                viewport_rect.top() + theme.layout.topbar_height + 16.0,
            ))
            .order(egui::Order::Foreground)
            .show(&context, |ui| {
                Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(20, 24, 32, 232))
                    .stroke(Stroke::new(1.0_f32, theme.colors.border_subtle))
                    .corner_radius(corner_radius(theme.radii.lg))
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(268.0);
                        ui.label(
                            egui::RichText::new("Mulai Cepat")
                                .size(13.0)
                                .strong()
                                .color(theme.colors.text_primary),
                        );
                        ui.label(
                            egui::RichText::new("Buka proyek terakhir atau mulai karakter baru.")
                                .size(10.5)
                                .color(theme.colors.text_secondary),
                        );
                        ui.add_space(6.0);
                        for path in studio.recent_projects.iter().take(3) {
                            let name = path
                                .file_stem()
                                .and_then(|stem| stem.to_str())
                                .unwrap_or("Proyek");
                            if hf_button(
                                ui,
                                theme,
                                ButtonConfig::new(name, ButtonVariant::Secondary)
                                    .icon(Icon::Folder)
                                    .width(ui.available_width() - 4.0)
                                    .height(28.0),
                                true,
                            )
                            .committed
                            {
                                actions.open_recent = Some(path.clone());
                            }
                        }
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new("…atau mulai dari nol (Ctrl+N)")
                                .size(10.0)
                                .color(theme.colors.text_muted),
                        );
                    });
            });
    }
}

fn stat(ui: &mut egui::Ui, theme: &ThemeTokens, label: &str, value: &str) {
    ui.label(
        egui::RichText::new(label)
            .size(10.5)
            .color(theme.colors.text_muted),
    );
    ui.label(
        egui::RichText::new(value)
            .font(theme.mono_font(11.0))
            .color(theme.colors.text_primary),
    );
}

fn stat_separator(ui: &mut egui::Ui, theme: &ThemeTokens) {
    ui.label(
        egui::RichText::new("•")
            .size(10.0)
            .color(theme.colors.text_muted),
    );
}

fn focus_button(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    label: &str,
    focus: CameraFocus,
    actions: &mut UiActions,
) {
    if hf_button(
        ui,
        theme,
        ButtonConfig::new(label, ButtonVariant::Secondary)
            .width(62.0)
            .height(26.0),
        true,
    )
    .committed
    {
        actions.focus = Some(focus);
    }
}

fn format_count(value: usize) -> String {
    let digits = value.to_string();
    let mut output = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, character) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            output.push(',');
        }
        output.push(character);
    }
    output
}

/// Human-friendly "how long ago" label for an autosaved project.
fn minutes_since(updated_at_unix: u64) -> String {
    let elapsed = hf_core::now_unix().saturating_sub(updated_at_unix);
    match elapsed {
        0..=59 => "baru saja".to_owned(),
        60..=3599 => format!("{} mnt lalu", elapsed / 60),
        _ => format!("{} jam lalu", elapsed / 3600),
    }
}
