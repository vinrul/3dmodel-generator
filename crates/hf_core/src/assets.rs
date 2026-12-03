use std::env;
use std::path::{Path, PathBuf};

/// Resolves the workspace `assets/` directory.
///
/// Checks next to the executable first (packaged releases), then falls back to
/// the compile-time `CARGO_MANIFEST_DIR` layout so `cargo run` works from both
/// the workspace root and a crate directory.
pub fn assets_dir() -> PathBuf {
    if let Ok(executable) = env::current_exe() {
        if let Some(parent) = executable.parent() {
            let candidate = parent.join("assets");
            if candidate.is_dir() {
                return candidate;
            }
        }
    }

    let manifest_assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    if manifest_assets.is_dir() {
        return manifest_assets;
    }

    manifest_assets
}

/// Resolves `assets/presets/`.
pub fn presets_dir() -> PathBuf {
    assets_dir().join("presets")
}

/// Resolves `assets/theme/theme.json`.
pub fn theme_path() -> PathBuf {
    assets_dir().join("theme").join("theme.json")
}
