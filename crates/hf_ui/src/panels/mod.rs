use std::path::{Path, PathBuf};

use egui::{Color32, Frame, Stroke};
use hf_core::{DirtyFlags, GeneratorKind, InstitutionPreset, ProjectFile};

use crate::icons::Icon;
use crate::theme::ThemeTokens;

pub mod catalog;
mod inspector;
mod nav_rail;
mod overlays;
mod timeline;
mod topbar;
mod viewport_hud;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StudioTab {
    Profile,
    Face,
    Hair,
    Body,
    Wardrobe,
    Hat,
    Logo,
}

impl StudioTab {
    pub const ALL: [Self; 7] = [
        Self::Profile,
        Self::Face,
        Self::Hair,
        Self::Body,
        Self::Wardrobe,
        Self::Hat,
        Self::Logo,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Profile => "Profil",
            Self::Face => "Wajah",
            Self::Hair => "Rambut",
            Self::Body => "Badan",
            Self::Wardrobe => "Pakaian",
            Self::Hat => "Topi+",
            Self::Logo => "Logo",
        }
    }

    #[must_use]
    pub const fn icon(self) -> Icon {
        match self {
            Self::Profile => Icon::User,
            Self::Face => Icon::Face,
            Self::Hair => Icon::Hair,
            Self::Body => Icon::Body,
            Self::Wardrobe => Icon::Shirt,
            Self::Hat => Icon::Hat,
            Self::Logo => Icon::Badge,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShadingMode {
    Solid,
    Wire,
    Bones,
}

impl ShadingMode {
    pub const LABELS: [&'static str; 3] = ["Solid", "Wire", "Bones"];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Solid => 0,
            Self::Wire => 1,
            Self::Bones => 2,
        }
    }

    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Wire,
            2 => Self::Bones,
            _ => Self::Solid,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraFocus {
    Full,
    Face,
    Torso,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModalChoice {
    Save,
    Discard,
    Cancel,
}

/// Transient UI state owned by `hf_app` and mutated by the panels.
#[derive(Debug, Clone)]
pub struct StudioUiState {
    pub active_tab: StudioTab,
    pub shading: ShadingMode,
    pub show_grid: bool,
    pub turntable: bool,
    pub inspector_open: bool,
    pub export_modal_open: bool,
    pub settings_modal_open: bool,
    pub unsaved_modal_open: bool,
    pub recovery_banner_visible: bool,
    pub selected_decal_index: usize,
    pub export_format: usize,
    /// Per-clip toggles aligned with `StudioContext::timeline_clips`.
    pub export_clip_selection: Vec<bool>,
    /// Hides the viewport Quick Start card until the next fresh project.
    pub quick_start_dismissed: bool,
    /// Auto-save interval (seconds) being edited in the Settings dialog.
    pub autosave_interval_buffer: f32,
    pub selected_clip: usize,
    pub playback_speed: f32,
    pub playing: bool,
    pub timeline_time: f32,
    pub blender_path_buffer: String,
}

impl Default for StudioUiState {
    fn default() -> Self {
        Self {
            active_tab: StudioTab::Profile,
            shading: ShadingMode::Solid,
            show_grid: true,
            turntable: false,
            inspector_open: true,
            export_modal_open: false,
            settings_modal_open: false,
            unsaved_modal_open: false,
            recovery_banner_visible: true,
            selected_decal_index: 0,
            export_format: 0,
            export_clip_selection: Vec::new(),
            quick_start_dismissed: false,
            autosave_interval_buffer: 0.0,
            selected_clip: 0,
            playback_speed: 1.0,
            playing: false,
            timeline_time: 0.0,
            blender_path_buffer: String::new(),
        }
    }
}

impl StudioUiState {
    pub fn toggle_playback(&mut self, has_clips: bool) {
        if has_clips {
            if self.selected_clip == 0 {
                self.selected_clip = 1;
                self.timeline_time = 0.0;
            }
            self.playing = !self.playing;
        }
    }

    pub fn stop_playback(&mut self) {
        self.selected_clip = 0;
        self.playing = false;
        self.timeline_time = 0.0;
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ViewportStats {
    pub triangles: usize,
    pub vertices: usize,
    pub bones: usize,
}

pub struct TimelineClip<'a> {
    pub name: &'a str,
    pub duration: f32,
}

pub struct TemplateCard<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub category: &'a str,
}

pub struct StudioContext<'a> {
    pub active_generator: GeneratorKind,
    pub presets: &'a [InstitutionPreset],
    pub recent_projects: &'a [PathBuf],
    pub current_path: Option<&'a Path>,
    pub stats: ViewportStats,
    pub is_rigged: bool,
    pub timeline_clips: &'a [TimelineClip<'a>],
    pub templates: &'a [TemplateCard<'a>],
    pub logo_previews: &'a std::collections::HashMap<String, egui::TextureHandle>,
    pub can_undo: bool,
    pub can_redo: bool,
    pub has_unsaved_changes: bool,
    pub has_recovery: bool,
    /// The autosaved project behind the recovery banner, when one exists.
    pub recovery: Option<&'a ProjectFile>,
    pub blender_path: Option<&'a Path>,
    pub autosave_interval_secs: u64,
}

/// Values committed by the Settings dialog "Simpan" button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsValues {
    /// Raw Blender executable path (empty clears the override).
    pub blender_path: String,
    /// Background auto-save interval in seconds.
    pub autosave_interval_secs: u64,
}

#[derive(Debug, Default)]
pub struct UiActions {
    pub changed: bool,
    pub committed: bool,
    pub dirty: DirtyFlags,
    pub new_project: bool,
    pub open_project: bool,
    pub open_recent: Option<PathBuf>,
    pub save: bool,
    pub save_as: bool,
    pub quit: bool,
    pub undo: bool,
    pub redo: bool,
    pub export: bool,
    pub upload_logo: bool,
    pub apply_preset: Option<String>,
    pub randomize: bool,
    pub modal_choice: Option<ModalChoice>,
    pub recovery_resume: bool,
    pub recovery_dismiss: bool,
    pub settings_saved: Option<SettingsValues>,
    /// Request Blender auto-detection to fill the settings buffer.
    pub detect_blender: bool,
    /// Request a hot reload of `assets/theme/theme.json`.
    pub reload_theme: bool,
    pub focus: Option<CameraFocus>,
    pub toggle_grid: bool,
    pub toggle_turntable: bool,
    pub shading_changed: bool,
}

impl UiActions {
    pub fn note_change(&mut self, dirty: DirtyFlags, committed: bool) {
        self.changed = true;
        self.dirty |= dirty;
        if committed {
            self.committed = true;
        }
    }
}

/// Draws the full four-region Dark Studio Pro shell.
pub fn draw_studio(
    context: &egui::Context,
    theme: &ThemeTokens,
    state: &mut StudioUiState,
    project: &mut ProjectFile,
    studio: StudioContext<'_>,
) -> UiActions {
    let mut actions = UiActions::default();

    egui::TopBottomPanel::top("hf_topbar")
        .exact_height(theme.layout.topbar_height)
        .frame(
            Frame::new()
                .fill(theme.colors.bg_rail)
                .inner_margin(egui::Margin::symmetric(10, 7)),
        )
        .show(context, |ui| {
            topbar::show(ui, theme, state, project, &studio, &mut actions);
        });

    if studio.is_rigged {
        egui::TopBottomPanel::bottom("hf_timeline")
            .exact_height(theme.layout.timeline_height)
            .frame(
                Frame::new()
                    .fill(theme.colors.bg_rail)
                    .inner_margin(egui::Margin::symmetric(12, 4)),
            )
            .show(context, |ui| {
                timeline::show(ui, theme, state, studio.timeline_clips);
            });
    }

    egui::SidePanel::left("hf_nav_rail")
        .exact_width(theme.layout.nav_rail_width)
        .resizable(false)
        .frame(
            Frame::new()
                .fill(theme.colors.bg_rail)
                .inner_margin(egui::Margin::symmetric(5, 10)),
        )
        .show(context, |ui| {
            nav_rail::show(ui, theme, state);
        });

    if state.inspector_open {
        egui::SidePanel::right("hf_inspector")
            .exact_width(theme.layout.inspector_width)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(theme.colors.bg_panel)
                    .inner_margin(egui::Margin::symmetric(10, 0)),
            )
            .show(context, |ui| {
                if let Some(human) = project.payload.as_human_mut() {
                    inspector::show(ui, theme, state, human, &studio, &mut actions);
                } else {
                    ui.label("Generator ini belum memiliki inspector.");
                }
            });
    }

    egui::CentralPanel::default()
        .frame(Frame::new().fill(Color32::TRANSPARENT))
        .show(context, |ui| {
            viewport_hud::show(ui, theme, state, project, &studio, &mut actions);
            ui.painter().rect_stroke(
                ui.max_rect(),
                egui::CornerRadius::same(0),
                Stroke::new(1.0_f32, theme.colors.border_subtle),
                egui::StrokeKind::Inside,
            );
        });

    overlays::show(context, theme, state, &studio, &mut actions);
    actions
}
