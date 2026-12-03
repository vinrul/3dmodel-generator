use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::params::HumanParams;

/// Current `.hforge.json` schema version.
pub const CURRENT_SCHEMA_VERSION: u32 = 1;

/// Maximum number of entries kept in [`AppPersistentState::recent_projects`].
pub const MAX_RECENT_PROJECTS: usize = 8;

/// Default background auto-save interval in seconds.
pub const DEFAULT_AUTOSAVE_INTERVAL_SECS: u64 = 60;

/// Identifies which generator produced (or should produce) a payload/model.
///
/// Only [`GeneratorKind::Human`] exists in v1. Future `Animal`, `Building` and
/// `Prop` variants slot in here without changing [`ProjectFile`] shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GeneratorKind {
    Human,
}

impl GeneratorKind {
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Human => "Human",
        }
    }
}

impl fmt::Display for GeneratorKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.display_name())
    }
}

/// Tagged, extensible payload stored inside a project file.
///
/// Serialized as `{ "kind": "Human", "params": { ... } }`. Future generators
/// add variants here while `ProjectFile`, undo/redo, save/load, the viewport and
/// the exporters remain unchanged.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "params")]
pub enum GeneratorPayload {
    Human(HumanParams),
}

impl GeneratorPayload {
    pub const fn kind(&self) -> GeneratorKind {
        match self {
            Self::Human(_) => GeneratorKind::Human,
        }
    }

    pub const fn as_human(&self) -> Option<&HumanParams> {
        match self {
            Self::Human(params) => Some(params),
        }
    }

    pub fn as_human_mut(&mut self) -> Option<&mut HumanParams> {
        match self {
            Self::Human(params) => Some(params),
        }
    }
}

/// Last camera pose saved with the project so reopening restores the view.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CameraBookmark {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub target: [f32; 3],
}

impl Default for CameraBookmark {
    fn default() -> Self {
        Self {
            yaw: 0.55,
            pitch: 0.10,
            distance: 3.5,
            target: [0.0, 0.95, 0.0],
        }
    }
}

/// Self-contained binary asset embedded in the project file as Base64.
///
/// Custom logo uploads are stored here so a saved project never depends on the
/// original file path still existing on disk.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EmbeddedAsset {
    /// Stable hash-based key referenced by `LogoDecal::asset_id`.
    pub asset_id: String,
    /// Original display filename, e.g. `logo_instansi.png`.
    pub original_filename: String,
    /// `"image/png"`, `"image/jpeg"` or `"image/webp"`.
    pub mime_type: String,
    /// Standard Base64 encoding of the raw image bytes.
    pub data_base64: String,
}

/// The complete, generator-agnostic modeling session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectFile {
    pub schema_version: u32,
    pub project_name: String,
    pub created_at_unix: u64,
    pub updated_at_unix: u64,
    pub payload: GeneratorPayload,
    #[serde(default)]
    pub embedded_assets: HashMap<String, EmbeddedAsset>,
    #[serde(default)]
    pub camera_bookmark: Option<CameraBookmark>,
}

impl ProjectFile {
    /// Creates a new project with the current schema version and timestamps.
    pub fn new(project_name: impl Into<String>, payload: GeneratorPayload) -> Self {
        let now = now_unix();
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            project_name: project_name.into(),
            created_at_unix: now,
            updated_at_unix: now,
            payload,
            embedded_assets: HashMap::new(),
            camera_bookmark: Some(CameraBookmark::default()),
        }
    }

    /// Refreshes the modification timestamp.
    pub fn touch(&mut self) {
        self.updated_at_unix = now_unix();
    }

    #[must_use]
    pub fn with_camera_bookmark(mut self, bookmark: CameraBookmark) -> Self {
        self.camera_bookmark = Some(bookmark);
        self
    }

    pub fn embedded_asset(&self, asset_id: &str) -> Option<&EmbeddedAsset> {
        self.embedded_assets.get(asset_id)
    }
}

impl Default for ProjectFile {
    fn default() -> Self {
        Self::new("Untitled", GeneratorPayload::Human(HumanParams::default()))
    }
}

/// Persisted application preferences (e.g. `%APPDATA%/HumanForge/app_state.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppPersistentState {
    pub blender_path: Option<PathBuf>,
    /// Most recently opened/saved `.hforge.json` files, newest first. Max 8.
    pub recent_projects: Vec<PathBuf>,
    pub last_autosave_path: Option<PathBuf>,
    /// Background recovery-save interval. Defaults to 60 seconds.
    pub autosave_interval_secs: u64,
}

impl Default for AppPersistentState {
    fn default() -> Self {
        Self {
            blender_path: None,
            recent_projects: Vec::new(),
            last_autosave_path: None,
            autosave_interval_secs: DEFAULT_AUTOSAVE_INTERVAL_SECS,
        }
    }
}

impl AppPersistentState {
    /// Enforces the recent-project cap and repairs a zero auto-save interval.
    pub fn normalize(&mut self) {
        self.recent_projects
            .retain(|path| !path.as_os_str().is_empty());
        self.recent_projects.truncate(MAX_RECENT_PROJECTS);
        if self.autosave_interval_secs == 0 {
            self.autosave_interval_secs = DEFAULT_AUTOSAVE_INTERVAL_SECS;
        }
    }

    /// Records a project path at the front of the recent list, deduplicated.
    pub fn record_recent_project(&mut self, path: impl Into<PathBuf>) {
        let path = path.into();
        if path.as_os_str().is_empty() {
            return;
        }
        self.recent_projects
            .retain(|existing| !paths_equivalent(existing, &path));
        self.recent_projects.insert(0, path);
        self.recent_projects.truncate(MAX_RECENT_PROJECTS);
    }

    /// Interval safe to use even if the state was hand-edited to zero.
    pub fn effective_autosave_interval_secs(&self) -> u64 {
        if self.autosave_interval_secs == 0 {
            DEFAULT_AUTOSAVE_INTERVAL_SECS
        } else {
            self.autosave_interval_secs
        }
    }
}

/// Current Unix timestamp in seconds, or `0` if the clock is before the epoch.
pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

#[cfg(target_os = "windows")]
fn paths_equivalent(first: &Path, second: &Path) -> bool {
    first
        .to_string_lossy()
        .eq_ignore_ascii_case(&second.to_string_lossy())
}

#[cfg(not(target_os = "windows"))]
fn paths_equivalent(first: &Path, second: &Path) -> bool {
    first == second
}
