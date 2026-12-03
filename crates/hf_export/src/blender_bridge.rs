//! Blender headless CLI bridge for `.fbx` and `.blend` conversion.
//!
//! Writes the exported `.glb` to a temporary file, locates the Blender
//! executable (manual override first, then the standard Windows install
//! locations, then `PATH`) and runs `assets/scripts/blender_convert.py`
//! via `blender --background --factory-startup`. All failures surface as
//! structured [`ExportError`]s instead of panics.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::ExportError;

/// Supported export targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    /// Native glTF 2.0 Binary, written directly by `hf_export`.
    Glb,
    /// Autodesk FBX via the Blender bridge (Unity/Unreal compatible).
    Fbx,
    /// Native Blender file via the Blender bridge (packed textures).
    Blend,
}

impl ExportFormat {
    /// File extension used by `rfd` save dialogs and output paths.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Glb => "glb",
            Self::Fbx => "fbx",
            Self::Blend => "blend",
        }
    }

    /// The argument passed to `blender_convert.py`.
    #[must_use]
    pub const fn blender_argument(self) -> Option<&'static str> {
        match self {
            Self::Glb => None,
            Self::Fbx => Some("fbx"),
            Self::Blend => Some("blend"),
        }
    }
}

/// Locates the Blender executable.
///
/// Order: `manual` override (e.g. from `AppPersistentState.blender_path`),
/// then `C:\Program Files\Blender Foundation\Blender *\blender.exe`
/// (highest version first), then the system `PATH`.
pub fn find_blender(manual: Option<&Path>) -> Result<PathBuf, ExportError> {
    let mut searched: Vec<String> = Vec::new();

    if let Some(manual) = manual {
        if manual.is_file() {
            return Ok(manual.to_path_buf());
        }
        searched.push(manual.display().to_string());
    }

    for base in [
        "C:\\Program Files\\Blender Foundation",
        "C:\\Program Files (x86)\\Blender Foundation",
    ] {
        let base = Path::new(base);
        if let Ok(entries) = std::fs::read_dir(base) {
            let mut candidates: Vec<PathBuf> = entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    path.file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| name.to_ascii_lowercase().starts_with("blender"))
                })
                .collect();
            // Newest Blender version first ("Blender 4.2" > "Blender 3.6").
            candidates.sort_by(|a, b| b.cmp(a));
            for candidate in candidates {
                let blender = candidate.join("blender.exe");
                if blender.is_file() {
                    return Ok(blender);
                }
            }
        }
        searched.push(base.display().to_string());
    }

    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            for name in ["blender.exe", "blender"] {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Ok(candidate);
                }
            }
        }
    }
    searched.push("PATH".to_owned());

    Err(ExportError::BlenderNotFound {
        searched: searched.join(", "),
    })
}

/// Converts GLB bytes into `.fbx` or `.blend` via headless Blender.
///
/// `script` is the resolved `assets/scripts/blender_convert.py` path and
/// `blender` an optional manual executable override.
pub fn convert_glb(
    glb: &[u8],
    output: &Path,
    format: ExportFormat,
    blender: Option<&Path>,
    script: &Path,
) -> Result<(), ExportError> {
    let Some(format_arg) = format.blender_argument() else {
        return Ok(());
    };
    if !script.is_file() {
        return Err(ExportError::ScriptMissing(script.display().to_string()));
    }
    let blender = find_blender(blender)?;

    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos());
    let temp = std::env::temp_dir().join(format!("humanforge_export_{unique}.glb"));
    std::fs::write(&temp, glb)?;
    let result = run_blender(&blender, script, &temp, output, format_arg);
    let _ = std::fs::remove_file(&temp);
    result?;

    if !output.is_file() {
        return Err(ExportError::ConversionFailed {
            stderr: "Blender reported success but wrote no output file".to_owned(),
        });
    }
    Ok(())
}

fn run_blender(
    blender: &Path,
    script: &Path,
    input: &Path,
    output: &Path,
    format_arg: &str,
) -> Result<(), ExportError> {
    let status = Command::new(blender)
        .arg("--background")
        .arg("--factory-startup")
        .arg("--python")
        .arg(script)
        .arg("--")
        .arg(input)
        .arg(output)
        .arg(format_arg)
        .output();

    let output_bytes = match status {
        Ok(output_bytes) => output_bytes,
        Err(error) => {
            return Err(ExportError::ConversionFailed {
                stderr: format!("could not launch Blender: {error}"),
            });
        }
    };
    if output_bytes.status.success() && output.is_file() {
        return Ok(());
    }

    // Blender writes diagnostics to stderr; keep the tail for the toast.
    let stderr = String::from_utf8_lossy(&output_bytes.stderr);
    let mut lines: Vec<&str> = stderr.lines().collect();
    while lines.first().is_some_and(|line| line.trim().is_empty()) {
        lines.remove(0);
    }
    let tail: Vec<&str> = if lines.len() > 12 {
        lines[lines.len() - 12..].to_vec()
    } else {
        lines
    };
    Err(ExportError::ConversionFailed {
        stderr: if tail.is_empty() {
            format!("Blender exited with {}", output_bytes.status)
        } else {
            tail.join("\n")
        },
    })
}
