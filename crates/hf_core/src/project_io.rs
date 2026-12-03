use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use base64::Engine;
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::error::CoreError;
use crate::project::{AppPersistentState, EmbeddedAsset, ProjectFile, CURRENT_SCHEMA_VERSION};

/// File name used for background recovery snapshots.
pub const AUTOSAVE_FILE_NAME: &str = "autosave.hforge.json";
/// File name used for persistent application preferences.
pub const APP_STATE_FILE_NAME: &str = "app_state.json";

/// Saves a project atomically: write a sibling temp file, fsync, then rename.
///
/// A crash mid-write can never truncate or corrupt an existing save file.
pub fn save_project_atomic(path: impl AsRef<Path>, project: &ProjectFile) -> Result<(), CoreError> {
    write_json_atomic(path.as_ref(), project)
}

/// Loads and schema-validates a `.hforge.json` project file.
pub fn load_project(path: impl AsRef<Path>) -> Result<ProjectFile, CoreError> {
    let path = path.as_ref();
    let project: ProjectFile = read_json(path)?;
    if project.schema_version == 0 || project.schema_version > CURRENT_SCHEMA_VERSION {
        return Err(CoreError::UnsupportedSchemaVersion {
            found: project.schema_version,
            current: CURRENT_SCHEMA_VERSION,
        });
    }
    Ok(project)
}

/// Embeds raw image bytes into a project's asset map and returns the asset.
///
/// The asset id is derived from an FNV-1a fingerprint of the bytes, so the same
/// logo always maps to the same stable `asset_id` across sessions and machines.
pub fn embed_image_bytes(
    assets: &mut HashMap<String, EmbeddedAsset>,
    original_filename: &str,
    bytes: &[u8],
) -> Result<EmbeddedAsset, CoreError> {
    if bytes.is_empty() {
        return Err(CoreError::UnsupportedImageFormat {
            filename: original_filename.to_owned(),
        });
    }

    let mime_type = detect_mime_type(bytes, original_filename).ok_or_else(|| {
        CoreError::UnsupportedImageFormat {
            filename: original_filename.to_owned(),
        }
    })?;

    let asset_id = format!("img_{:016x}", asset_fingerprint(bytes));
    let asset = EmbeddedAsset {
        asset_id: asset_id.clone(),
        original_filename: original_filename.to_owned(),
        mime_type: mime_type.to_owned(),
        data_base64: base64::engine::general_purpose::STANDARD.encode(bytes),
    };
    assets.insert(asset_id, asset.clone());
    Ok(asset)
}

/// Decodes an embedded asset's Base64 bytes back to their original image bytes.
pub fn embedded_asset_bytes(asset: &EmbeddedAsset) -> Result<Vec<u8>, CoreError> {
    Ok(base64::engine::general_purpose::STANDARD.decode(asset.data_base64.as_bytes())?)
}

/// Writes a recovery snapshot to `dir/autosave.hforge.json`.
pub fn write_autosave_in(dir: &Path, project: &ProjectFile) -> Result<PathBuf, CoreError> {
    let path = dir.join(AUTOSAVE_FILE_NAME);
    save_project_atomic(&path, project)?;
    Ok(path)
}

/// Reads `dir/autosave.hforge.json`, returning `None` when absent.
pub fn read_autosave_in(dir: &Path) -> Result<Option<ProjectFile>, CoreError> {
    let path = dir.join(AUTOSAVE_FILE_NAME);
    match fs::metadata(&path) {
        Ok(metadata) if metadata.is_file() => load_project(&path).map(Some),
        Ok(_) => Ok(None),
        Err(source) if source.kind() == ErrorKind::NotFound => Ok(None),
        Err(source) => Err(CoreError::io(&path, source)),
    }
}

/// Deletes a recovery snapshot if it exists.
pub fn clear_autosave_in(dir: &Path) -> Result<(), CoreError> {
    let path = dir.join(AUTOSAVE_FILE_NAME);
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(source) if source.kind() == ErrorKind::NotFound => Ok(()),
        Err(source) => Err(CoreError::io(&path, source)),
    }
}

/// Writes a recovery snapshot to the platform app-data directory.
pub fn write_autosave(project: &ProjectFile) -> Result<PathBuf, CoreError> {
    write_autosave_in(&default_app_data_dir(), project)
}

/// Reads the platform app-data recovery snapshot, if present.
pub fn read_autosave() -> Result<Option<ProjectFile>, CoreError> {
    read_autosave_in(&default_app_data_dir())
}

/// Deletes the platform app-data recovery snapshot, if present.
pub fn clear_autosave() -> Result<(), CoreError> {
    clear_autosave_in(&default_app_data_dir())
}

/// Loads persisted app preferences, returning defaults when the file is absent.
pub fn load_app_state(path: &Path) -> Result<AppPersistentState, CoreError> {
    match fs::metadata(path) {
        Ok(metadata) if metadata.is_file() => {
            let mut state: AppPersistentState = read_json(path)?;
            state.normalize();
            Ok(state)
        }
        Ok(_) => Ok(AppPersistentState::default()),
        Err(source) if source.kind() == ErrorKind::NotFound => Ok(AppPersistentState::default()),
        Err(source) => Err(CoreError::io(path, source)),
    }
}

/// Persists app preferences atomically after enforcing normalisation rules.
pub fn save_app_state(path: &Path, state: &AppPersistentState) -> Result<(), CoreError> {
    let mut normalized = state.clone();
    normalized.normalize();
    write_json_atomic(path, &normalized)
}

/// `%LOCALAPPDATA%/HumanForge` on Windows, platform equivalent elsewhere.
pub fn default_app_data_dir() -> PathBuf {
    app_data_base().join("HumanForge")
}

/// Default persistent app-state path.
pub fn default_app_state_path() -> PathBuf {
    default_app_data_dir().join(APP_STATE_FILE_NAME)
}

/// Default auto-save path.
pub fn default_autosave_path() -> PathBuf {
    default_app_data_dir().join(AUTOSAVE_FILE_NAME)
}

#[cfg(target_os = "windows")]
fn app_data_base() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("APPDATA"))
        .map_or_else(|| PathBuf::from("."), PathBuf::from)
}

#[cfg(target_os = "macos")]
fn app_data_base() -> PathBuf {
    std::env::var_os("HOME").map_or_else(
        || PathBuf::from("."),
        |home| {
            PathBuf::from(home)
                .join("Library")
                .join("Application Support")
        },
    )
}

#[cfg(all(unix, not(target_os = "macos")))]
fn app_data_base() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME").map_or_else(
        || {
            std::env::var_os("HOME").map_or_else(
                || PathBuf::from("."),
                |home| PathBuf::from(home).join(".local").join("share"),
            )
        },
        PathBuf::from,
    )
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T, CoreError> {
    let bytes = fs::read(path).map_err(|source| CoreError::io(path, source))?;
    serde_json::from_slice(&bytes).map_err(|source| CoreError::Json {
        path: path.to_path_buf(),
        source,
    })
}

fn write_json_atomic<T: Serialize + ?Sized>(path: &Path, value: &T) -> Result<(), CoreError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|source| CoreError::io(parent, source))?;
        }
    }

    let bytes = serde_json::to_vec_pretty(value).map_err(CoreError::JsonEncode)?;
    let temporary = temporary_path_for(path);

    let result = write_bytes_then_rename(path, &temporary, &bytes);

    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn write_bytes_then_rename(path: &Path, temporary: &Path, bytes: &[u8]) -> Result<(), CoreError> {
    let mut file = File::create(temporary).map_err(|source| CoreError::io(temporary, source))?;
    file.write_all(bytes)
        .map_err(|source| CoreError::io(temporary, source))?;
    file.write_all(b"\n")
        .map_err(|source| CoreError::io(temporary, source))?;
    file.sync_all()
        .map_err(|source| CoreError::io(temporary, source))?;
    drop(file);
    fs::rename(temporary, path).map_err(|source| CoreError::io(path, source))
}

fn temporary_path_for(path: &Path) -> PathBuf {
    static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let mut temporary = path.as_os_str().to_os_string();
    temporary.push(format!(".tmp-{}-{sequence}", std::process::id()));
    PathBuf::from(temporary)
}

fn detect_mime_type(bytes: &[u8], original_filename: &str) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some("image/png");
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some("image/jpeg");
    }
    if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && bytes[8..].starts_with(b"WEBP") {
        return Some("image/webp");
    }

    let extension = Path::new(original_filename)
        .extension()
        .and_then(|extension| extension.to_str())?;
    match extension.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        _ => None,
    }
}

fn asset_fingerprint(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}
