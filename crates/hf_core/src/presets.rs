use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::params::{DecalZone, HumanParams, WardrobeParams};

/// Built-in preset JSON shipped inside the binary for zero-asset startup.
pub const BUILTIN_PRESET_FILES: [(&str, &str); 5] = [
    (
        "sipil_casual.json",
        include_str!("../../../assets/presets/sipil_casual.json"),
    ),
    (
        "asn_khaki.json",
        include_str!("../../../assets/presets/asn_khaki.json"),
    ),
    (
        "asn_korpri.json",
        include_str!("../../../assets/presets/asn_korpri.json"),
    ),
    (
        "tni_ad_pdl.json",
        include_str!("../../../assets/presets/tni_ad_pdl.json"),
    ),
    (
        "polri_pdh.json",
        include_str!("../../../assets/presets/polri_pdh.json"),
    ),
];

/// Recommended logo placement zone advertised by an institution preset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresetDecalSlot {
    pub zone: DecalZone,
    pub label: String,
}

/// A pure-data institution outfit preset (`assets/presets/*.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InstitutionPreset {
    pub id: String,
    pub display_name: String,
    #[serde(default)]
    pub description: String,
    pub wardrobe: WardrobeParams,
    #[serde(default)]
    pub decal_slots: Vec<PresetDecalSlot>,
}

impl InstitutionPreset {
    /// Applies this preset's wardrobe to a human payload.
    pub fn apply_to(&self, human: &mut HumanParams) {
        human.wardrobe = self.wardrobe.clone();
        human.wardrobe.preset_id = Some(self.id.clone());
        human.wardrobe.normalize_in_place();
    }
}

/// Parses the five compiled-in institutional presets.
pub fn builtin_presets() -> Result<Vec<InstitutionPreset>, CoreError> {
    let mut presets = Vec::with_capacity(BUILTIN_PRESET_FILES.len());
    for (filename, contents) in BUILTIN_PRESET_FILES {
        let preset = serde_json::from_str(contents).map_err(|source| CoreError::Json {
            path: PathBuf::from(filename),
            source,
        })?;
        presets.push(preset);
    }
    Ok(presets)
}

/// Loads a single preset JSON file from disk.
pub fn load_preset_file(path: &Path) -> Result<InstitutionPreset, CoreError> {
    let bytes = fs::read(path).map_err(|source| CoreError::io(path, source))?;
    serde_json::from_slice(&bytes).map_err(|source| CoreError::Json {
        path: path.to_path_buf(),
        source,
    })
}

/// Loads every `*.json` preset in a directory, sorted by filename.
pub fn load_presets_from_dir(dir: &Path) -> Result<Vec<InstitutionPreset>, CoreError> {
    let entries = fs::read_dir(dir).map_err(|source| CoreError::io(dir, source))?;
    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|source| CoreError::io(dir, source))?;
        let path = entry.path();
        let is_json = path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("json"));
        if path.is_file() && is_json {
            paths.push(path);
        }
    }
    paths.sort();

    if paths.is_empty() {
        return Err(CoreError::EmptyPresetDirectory(dir.to_path_buf()));
    }

    let mut presets = Vec::with_capacity(paths.len());
    for path in paths {
        presets.push(load_preset_file(&path)?);
    }
    Ok(presets)
}

/// Finds a preset by its stable id.
pub fn find_preset<'a>(
    presets: &'a [InstitutionPreset],
    id: &str,
) -> Option<&'a InstitutionPreset> {
    presets.iter().find(|preset| preset.id == id)
}
