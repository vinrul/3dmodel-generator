#![forbid(unsafe_code)]
//! Core domain contracts for HumanForge.
//!
//! This crate is intentionally free of Bevy/egui dependencies so save/load,
//! presets, undo/redo and every parameter contract can be tested headlessly.

pub mod assets;
pub mod dirty;
pub mod error;
pub mod history;
pub mod params;
pub mod presets;
pub mod project;
pub mod project_io;

pub use assets::{assets_dir, presets_dir, theme_path};
pub use dirty::DirtyFlags;
pub use error::CoreError;
pub use history::{HistoryStack, MAX_HISTORY_SNAPSHOTS};
pub use params::{
    clamp_age, BodyParams, CharacterParams, ClothPattern, DecalMode, DecalZone, EyewearStyle, FaceParams, Gender,
    HairParams, HumanParams, LogoDecal, MaskStyle, MeshDetail, ProfileParams, WardrobeParams, MAX_AGE,
    MIN_AGE,
};
pub use presets::{
    builtin_presets, find_preset, load_preset_file, load_presets_from_dir, InstitutionPreset,
    PresetDecalSlot, BUILTIN_PRESET_FILES,
};
pub use project::{
    now_unix, AppPersistentState, CameraBookmark, EmbeddedAsset, GeneratorKind, GeneratorPayload,
    ProjectFile, CURRENT_SCHEMA_VERSION, DEFAULT_AUTOSAVE_INTERVAL_SECS, MAX_RECENT_PROJECTS,
};
pub use project_io::{
    clear_autosave, clear_autosave_in, default_app_data_dir, default_app_state_path,
    default_autosave_path, embed_image_bytes, embedded_asset_bytes, load_app_state, load_project,
    read_autosave, read_autosave_in, save_app_state, save_project_atomic, write_autosave,
    write_autosave_in, APP_STATE_FILE_NAME, AUTOSAVE_FILE_NAME,
};
