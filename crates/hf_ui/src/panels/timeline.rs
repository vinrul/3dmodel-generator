use crate::icons::{self, Icon};
use crate::theme::ThemeTokens;
use egui::{Sense, Vec2};

use crate::panels::{StudioUiState, TimelineClip};
use crate::widgets::{
    hf_dropdown, hf_icon_button, hf_slider, hf_stepper, DropdownConfig, DropdownItem, SliderConfig,
    StepperConfig,
};

pub fn show(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    state: &mut StudioUiState,
    clips: &[TimelineClip<'_>],
) {
    if state.selected_clip > clips.len() {
        state.stop_playback();
    }
    ui.spacing_mut().item_spacing.x = theme.spacing.sm;
    ui.horizontal_centered(|ui| {
        let (play_rect, play_response) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
        let play_fill = if play_response.hovered() {
            theme.colors.accent_hover
        } else {
            theme.colors.accent_primary
        };
        ui.painter()
            .circle_filled(play_rect.center(), 16.0, play_fill);
        icons::paint_icon(
            ui.painter(),
            play_rect.shrink(9.0),
            if state.playing {
                Icon::Pause
            } else {
                Icon::Play
            },
            egui::Color32::WHITE,
        );
        if play_response.clicked() {
            state.toggle_playback(!clips.is_empty());
        }
        play_response.on_hover_text(if state.playing {
            "Jeda (Space)"
        } else {
            "Putar (Space)"
        });

        if hf_icon_button(ui, theme, Icon::Stop, "Stop / T-Pose", true).committed {
            state.stop_playback();
        }

        let clip_items: Vec<_> = std::iter::once(DropdownItem::new("T-Pose", "T-Pose"))
            .chain(
                clips
                    .iter()
                    .map(|clip| DropdownItem::new(clip.name, clip.name)),
            )
            .collect();
        let mut clip_selected = clip_items[state.selected_clip].id.to_owned();
        let clip_response = hf_dropdown(
            ui,
            theme,
            "timeline_clip",
            &mut clip_selected,
            &clip_items,
            DropdownConfig {
                label: None,
                placeholder: "Klip",
                searchable: false,
                width: Some(132.0),
            },
        );
        if clip_response.changed {
            if let Some(index) = clip_items.iter().position(|item| item.id == clip_selected) {
                if index == 0 {
                    state.stop_playback();
                } else {
                    state.selected_clip = index;
                    state.timeline_time = 0.0;
                }
            }
        }

        let mut speed = state.playback_speed;
        ui.allocate_ui_with_layout(
            Vec2::new(86.0, 30.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                hf_stepper(
                    ui,
                    theme,
                    &mut speed,
                    StepperConfig {
                        label: None,
                        range: 0.1..=3.0,
                        step: 0.1,
                        default_value: 1.0,
                        suffix: "x",
                        decimals: 1,
                    },
                );
            },
        );
        state.playback_speed = speed;

        let duration = state
            .selected_clip
            .checked_sub(1)
            .and_then(|index| clips.get(index))
            .map_or(0.0, |clip| clip.duration);
        let scrub_width = (ui.available_width() - 126.0).max(0.0);
        ui.allocate_ui_with_layout(
            Vec2::new(scrub_width, 44.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.add_enabled_ui(duration > 0.0, |ui| {
                    let response = hf_slider(
                        ui,
                        theme,
                        &mut state.timeline_time,
                        SliderConfig {
                            label: "Timeline",
                            range: 0.0..=duration,
                            step: 0.01,
                            default_value: 0.0,
                            suffix: "s",
                            decimals: 2,
                        },
                    );
                    if response.changed || response.committed {
                        state.playing = false;
                    }
                });
            },
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(format!("{:.2}s / {:.2}s", state.timeline_time, duration))
                    .font(theme.mono_font(11.0))
                    .color(theme.colors.text_secondary),
            );
        });
    });
}
