use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use bevy::prelude::*;
use bevy_egui::egui;
use hf_core::{
    builtin_presets, clear_autosave, default_app_state_path, load_app_state, load_project,
    read_autosave, save_app_state, save_project_atomic, write_autosave, AppPersistentState,
    ClothPattern, DirtyFlags, Gender, GeneratorPayload, HistoryStack, HumanParams,
    InstitutionPreset, LogoDecal, ProjectFile,
};
use hf_ui::panels::catalog;
use hf_ui::{CameraFocus, StudioUiState, ThemeTokens, ToastState};

use crate::camera::OrbitCamera;

#[derive(Debug, Clone)]
pub enum PendingIntent {
    Exit,
    NewProject,
    Open(PathBuf),
}

#[derive(Resource)]
pub struct Session {
    pub project: ProjectFile,
    pub path: Option<PathBuf>,
    pub history: HistoryStack,
    pub has_unsaved_changes: bool,
    pub dirty: DirtyFlags,
    pub app_state: AppPersistentState,
    pub autosave_elapsed: f32,
    pub recovery_available: bool,
    /// The autosaved project itself, loaded once for the recovery banner.
    pub recovery_project: Option<ProjectFile>,
    pub pending_intent: Option<PendingIntent>,
    pub drag_snapshot: Option<GeneratorPayload>,
}

impl Session {
    #[must_use]
    pub fn new() -> Self {
        let app_state = load_app_state(&default_app_state_path()).unwrap_or_else(|error| {
            bevy::log::warn!("Could not load app state: {error}");
            AppPersistentState::default()
        });
        let recovery_project = read_autosave().unwrap_or_else(|error| {
            bevy::log::warn!("Could not inspect autosave: {error}");
            None
        });
        let recovery_available = recovery_project.is_some();
        let project = ProjectFile::new(
            "Proyek Baru",
            GeneratorPayload::Human(HumanParams::default()),
        );
        Self {
            project,
            path: None,
            history: HistoryStack::default(),
            has_unsaved_changes: false,
            dirty: DirtyFlags::ALL,
            app_state,
            autosave_elapsed: 0.0,
            recovery_available,
            recovery_project,
            pending_intent: None,
            drag_snapshot: None,
        }
    }

    pub fn mark_edited(&mut self, dirty: DirtyFlags) {
        self.has_unsaved_changes = true;
        self.dirty |= dirty;
        self.project.touch();
    }

    pub fn apply_preset(&mut self, preset: &InstitutionPreset) {
        if let Some(human) = self.project.payload.as_human_mut() {
            preset.apply_to(human);
        }
        self.mark_edited(DirtyFlags::ALL);
    }

    pub fn undo_payload(&mut self) -> bool {
        let Self {
            history, project, ..
        } = self;
        history.undo(&mut project.payload)
    }

    pub fn redo_payload(&mut self) -> bool {
        let Self {
            history, project, ..
        } = self;
        history.redo(&mut project.payload)
    }

    pub fn persist_app_state(&mut self) {
        if let Err(error) = save_app_state(&default_app_state_path(), &self.app_state) {
            bevy::log::warn!("Could not save app state: {error}");
        }
    }
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Resource)]
pub struct PresetCatalog(pub Vec<InstitutionPreset>);

impl PresetCatalog {
    #[must_use]
    pub fn load() -> Self {
        match hf_core::load_presets_from_dir(&hf_core::presets_dir()).or_else(|_| builtin_presets())
        {
            Ok(presets) => {
                info!("Loaded {} institution presets", presets.len());
                Self(presets)
            }
            Err(error) => {
                warn!("Could not load institution presets: {error}");
                Self(Vec::new())
            }
        }
    }
}

#[derive(Resource)]
pub struct ModularCatalog(pub hf_mesh::glb_loader::TemplateCatalog);

impl ModularCatalog {
    pub fn load() -> Self {
        let catalog =
            hf_mesh::glb_loader::TemplateCatalog::scan(&hf_core::assets_dir().join("templates"));
        for warning in &catalog.warnings {
            warn!("Modular asset skipped: {warning}");
        }
        Self(catalog)
    }
}

#[derive(Resource)]
pub struct UiSession {
    pub state: StudioUiState,
    pub theme: ThemeTokens,
    pub toast: ToastState,
    pub theme_applied: bool,
}

impl UiSession {
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: StudioUiState::default(),
            theme: ThemeTokens::load_or_default(&hf_core::theme_path()),
            toast: ToastState::default(),
            theme_applied: false,
        }
    }
}

impl Default for UiSession {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Resource, Default)]
pub struct AppRequests {
    pub new_project: bool,
    pub open_project: bool,
    pub save: bool,
    pub save_as: bool,
    pub quit: bool,
    pub undo: bool,
    pub redo: bool,
    pub toggle_turntable: bool,
    pub toggle_grid: bool,
    pub toggle_playback: bool,
    pub focus: Option<CameraFocus>,
}

#[allow(clippy::too_many_arguments)]
pub fn save_to_path(
    session: &mut Session,
    orbit: &OrbitCamera,
    toast: &mut ToastState,
    context: &egui::Context,
    path: PathBuf,
) -> bool {
    session.project.camera_bookmark = Some(orbit.bookmark());
    session.project.touch();
    match save_project_atomic(&path, &session.project) {
        Ok(()) => {
            session.path = Some(path.clone());
            session.has_unsaved_changes = false;
            session.drag_snapshot = None;
            session.app_state.record_recent_project(path.clone());
            session.app_state.last_autosave_path = None;
            session.persist_app_state();
            let _ = clear_autosave();
            toast.success(context, format!("Proyek disimpan: {}", file_label(&path)));
            true
        }
        Err(error) => {
            toast.danger(context, format!("Gagal menyimpan proyek: {error}"));
            false
        }
    }
}

pub fn save_current(
    session: &mut Session,
    orbit: &OrbitCamera,
    toast: &mut ToastState,
    context: &egui::Context,
) -> bool {
    if let Some(path) = session.path.clone() {
        save_to_path(session, orbit, toast, context, path)
    } else {
        save_as(session, orbit, toast, context)
    }
}

pub fn save_as(
    session: &mut Session,
    orbit: &OrbitCamera,
    toast: &mut ToastState,
    context: &egui::Context,
) -> bool {
    let suggested = session
        .path
        .as_ref()
        .and_then(|path| path.file_name())
        .and_then(|name| name.to_str())
        .unwrap_or("proyek.hforge.json")
        .to_owned();
    let Some(path) = rfd::FileDialog::new()
        .add_filter("HumanForge Project", &["json"])
        .set_file_name(suggested)
        .save_file()
    else {
        toast.info(context, "Simpan dibatalkan");
        return false;
    };
    save_to_path(
        session,
        orbit,
        toast,
        context,
        ensure_project_extension(path),
    )
}

pub fn open_project_path(
    session: &mut Session,
    orbit: &mut OrbitCamera,
    toast: &mut ToastState,
    context: &egui::Context,
    path: PathBuf,
) -> bool {
    match load_project(&path) {
        Ok(project) => {
            orbit.apply_bookmark(project.camera_bookmark.as_ref());
            session.project = project;
            session.path = Some(path.clone());
            session.history.clear();
            session.has_unsaved_changes = false;
            session.dirty = DirtyFlags::ALL;
            session.drag_snapshot = None;
            session.recovery_available = false;
            session.pending_intent = None;
            session.app_state.record_recent_project(path.clone());
            session.persist_app_state();
            let _ = clear_autosave();
            toast.success(context, format!("Proyek dibuka: {}", file_label(&path)));
            true
        }
        Err(error) => {
            toast.danger(context, format!("Gagal membuka proyek: {error}"));
            false
        }
    }
}

pub fn new_project(
    session: &mut Session,
    orbit: &mut OrbitCamera,
    toast: &mut ToastState,
    context: &egui::Context,
) {
    session.project = ProjectFile::new(
        "Proyek Baru",
        GeneratorPayload::Human(HumanParams::default()),
    );
    session.path = None;
    session.history.clear();
    session.has_unsaved_changes = false;
    session.dirty = DirtyFlags::ALL;
    session.drag_snapshot = None;
    session.pending_intent = None;
    session.recovery_available = false;
    orbit.apply_bookmark(session.project.camera_bookmark.as_ref());
    let _ = clear_autosave();
    toast.info(context, "Proyek baru dibuat");
}

pub fn write_recovery(session: &mut Session, orbit: &OrbitCamera) {
    session.project.camera_bookmark = Some(orbit.bookmark());
    match write_autosave(&session.project) {
        Ok(path) => {
            session.app_state.last_autosave_path = Some(path);
            session.persist_app_state();
            session.autosave_elapsed = 0.0;
        }
        Err(error) => {
            bevy::log::warn!("Autosave failed: {error}");
        }
    }
}

pub fn resume_recovery(
    session: &mut Session,
    orbit: &mut OrbitCamera,
    toast: &mut ToastState,
    context: &egui::Context,
) {
    match read_autosave() {
        Ok(Some(project)) => {
            orbit.apply_bookmark(project.camera_bookmark.as_ref());
            session.project = project;
            session.path = None;
            session.history.clear();
            session.has_unsaved_changes = true;
            session.dirty = DirtyFlags::ALL;
            session.drag_snapshot = None;
            session.recovery_available = false;
            let _ = clear_autosave();
            toast.success(
                context,
                "Sesi terakhir dipulihkan — simpan sebagai proyek baru",
            );
        }
        Ok(None) => toast.warning(context, "Tidak ada sesi autosave yang ditemukan"),
        Err(error) => toast.danger(context, format!("Gagal memulihkan sesi: {error}")),
    }
}

/// Smart Randomize: a tasteful, age-aware stylized human across the full
/// supported curve (2..85 years). Outfits stay coherent per age band —
/// kids get casual clothes, adults sometimes wear a full institution preset,
/// elders lean formal — and gender-inappropriate items (e.g. peci on women,
/// heavy beards on children) are never chosen. The caller records the undo
/// snapshot, so every roll is one Ctrl+Z away.
pub fn randomize_human(human: &mut HumanParams, presets: &[InstitutionPreset]) {
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0x9E37_79B9_7F4A_7C15, |duration| duration.as_nanos() as u64)
        ^ (human.name.len() as u64);
    let mut rng = Lcg::new(seed);
    let gender = if rng.next_u32().is_multiple_of(2) {
        Gender::Male
    } else {
        Gender::Female
    };
    human.profile.gender = gender;
    human.profile.age = rng.range(2.0, 85.0);
    let age = human.profile.age;
    let kid = age < 13.0;
    let senior = age >= 60.0;
    human.profile.skin_tone = *rng.pick(&catalog::SKIN_TONES);

    // Body: children stay light, elders soften, adults explore the range.
    human.body.body_preset = if kid {
        "slim"
    } else if senior {
        "average"
    } else {
        rng.pick(catalog::BODY_PRESETS).id
    }
    .to_owned();
    human.body.neck_preset = rng.pick(catalog::NECK_PRESETS).id.to_owned();
    human.body.arm_preset = rng.pick(catalog::ARM_PRESETS).id.to_owned();
    human.body.leg_preset = rng.pick(catalog::LEG_PRESETS).id.to_owned();
    human.body.height_scale = if kid {
        rng.range(0.9, 1.0)
    } else {
        rng.range(0.95, 1.05)
    };
    human.body.weight = if senior {
        rng.range(0.0, 0.6)
    } else {
        rng.range(-0.4, 0.4)
    };
    human.body.muscle = if kid {
        rng.range(0.0, 0.2)
    } else if senior {
        rng.range(0.0, 0.3)
    } else {
        rng.range(0.0, 0.85)
    };
    human.body.shoulder_width = rng.range(-0.35, 0.35);
    human.body.hip_width = rng.range(-0.35, 0.35);
    human.body.posture_slouch = if senior {
        rng.range(0.15, 0.5)
    } else {
        rng.range(0.0, 0.3)
    };

    human.face.head_preset = rng.pick(catalog::HEAD_PRESETS).id.to_owned();
    human.face.eye_preset = rng.pick(catalog::EYE_PRESETS).id.to_owned();
    human.face.eyebrow_preset = rng.pick(catalog::EYEBROW_PRESETS).id.to_owned();
    human.face.nose_preset = rng.pick(catalog::NOSE_PRESETS).id.to_owned();
    human.face.ear_preset = rng.pick(catalog::EAR_PRESETS).id.to_owned();
    human.face.mouth_preset = rng.pick(catalog::MOUTH_PRESETS).id.to_owned();
    human.face.eye_color = *rng.pick(&catalog::EYE_COLORS);

    // Hair: kid-friendly styles, gender-appropriate long hair, elders go grey.
    let hair_ids: &[&str] = if kid {
        &[
            "short_neat",
            "straight_short",
            "bob",
            "curly_keriting",
            "curly_afro",
            "side_part",
        ]
    } else if senior {
        &[
            "short_neat",
            "straight_short",
            "side_part",
            "bun",
            "ponytail",
            "hijab",
        ]
    } else {
        &[
            "short_neat",
            "straight_short",
            "side_part",
            "wavy_ikal",
            "curly_keriting",
            "bob",
            "ponytail",
            "bun",
            "hijab",
        ]
    };
    human.hair.style_preset = (*rng.pick(hair_ids)).to_owned();
    if human.hair.style_preset == "hijab" && gender == Gender::Male {
        human.hair.style_preset = "short_neat".to_owned();
    }
    human.hair.color = *rng.pick(&catalog::HAIR_COLORS[..6]);
    human.hair.grey_blend = if senior {
        rng.range(0.55, 0.95)
    } else if age >= 45.0 {
        rng.range(0.1, 0.45)
    } else {
        0.0
    };
    human.hair.curl_intensity = rng.range(0.0, 0.8);
    human.hair.facial_hair_preset = if gender == Gender::Male && !kid {
        rng.pick(catalog::FACIAL_HAIR_PRESETS).id.to_owned()
    } else {
        "none".to_owned()
    };

    // Wardrobe: coherent per age band. Adults sometimes wear a full
    // institution preset (uniforms already color-matched by hf_core).
    human.wardrobe.accessories.clear();
    if !kid && !senior && !presets.is_empty() && rng.next_u32().is_multiple_of(3) {
        rng.pick(presets).apply_to(human);
    } else if kid {
        human.wardrobe.preset_id = None;
        human.wardrobe.top_id = "tshirt".to_owned();
        human.wardrobe.bottom_id = "shorts".to_owned();
        human.wardrobe.shoe_id = "sneakers".to_owned();
        human.wardrobe.hat_id = if rng.next_u32().is_multiple_of(4) {
            "cap".to_owned()
        } else {
            "none".to_owned()
        };
        human.wardrobe.top_pattern = ClothPattern::Solid;
    } else if senior {
        human.wardrobe.preset_id = None;
        human.wardrobe.top_id = (*rng.pick(&["batik_korpri", "shirt_long"] as &[&str])).to_owned();
        human.wardrobe.bottom_id = "trousers_formal".to_owned();
        human.wardrobe.shoe_id = "formal_loafers".to_owned();
        human.wardrobe.hat_id = if gender == Gender::Male && rng.next_u32().is_multiple_of(3) {
            "peci".to_owned()
        } else {
            "none".to_owned()
        };
        human.wardrobe.top_pattern = if human.wardrobe.top_id == "batik_korpri" {
            ClothPattern::BatikKorpri
        } else {
            ClothPattern::Pinstripe
        };
    } else {
        human.wardrobe.preset_id = None;
        human.wardrobe.top_id =
            (*rng.pick(&["tshirt", "shirt_short", "tactical_shirt"] as &[&str])).to_owned();
        human.wardrobe.bottom_id = (*rng.pick(&["jeans", "trousers_formal"] as &[&str])).to_owned();
        human.wardrobe.shoe_id =
            (*rng.pick(&["sneakers", "formal_loafers", "combat_boots"] as &[&str])).to_owned();
        human.wardrobe.hat_id = if rng.next_u32().is_multiple_of(4) {
            if gender == Gender::Male {
                "cap".to_owned()
            } else {
                "none".to_owned()
            }
        } else {
            "none".to_owned()
        };
        human.wardrobe.top_pattern = ClothPattern::Solid;
    }
    // Randomize only the colors the preset did not already match.
    if human.wardrobe.preset_id.is_none() {
        human.wardrobe.top_primary_color = *rng.pick(&catalog::FABRIC_COLORS);
        human.wardrobe.top_secondary_color = *rng.pick(&catalog::FABRIC_COLORS);
        human.wardrobe.bottom_color = *rng.pick(&catalog::FABRIC_COLORS);
        human.wardrobe.shoe_color = *rng.pick(&catalog::FABRIC_COLORS);
        human.wardrobe.hat_color = *rng.pick(&catalog::FABRIC_COLORS);
    }
    human.normalize_in_place();
}

pub fn create_logo_decal(
    human: &mut HumanParams,
    asset_id: String,
    label: String,
    source_path: Option<PathBuf>,
) {
    let id = human.decals.iter().map(|decal| decal.id).max().unwrap_or(0) + 1;
    human.decals.push(LogoDecal {
        id,
        label,
        asset_id: Some(asset_id),
        source_path,
        ..LogoDecal::default()
    });
}

fn file_label(path: &std::path::Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .map_or_else(|| path.display().to_string(), str::to_owned)
}

fn ensure_project_extension(path: PathBuf) -> PathBuf {
    if path
        .to_string_lossy()
        .to_ascii_lowercase()
        .ends_with(".hforge.json")
    {
        path
    } else {
        path.with_extension("hforge.json")
    }
}

struct Lcg(u64);

impl Lcg {
    fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    fn next_u32(&mut self) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as u32
    }

    fn range(&mut self, min: f32, max: f32) -> f32 {
        let t = self.next_u32() as f32 / u32::MAX as f32;
        min + (max - min) * t
    }

    fn index(&mut self, len: usize) -> usize {
        if len == 0 {
            0
        } else {
            self.next_u32() as usize % len
        }
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.index(items.len()).min(items.len().saturating_sub(1))]
    }
}
