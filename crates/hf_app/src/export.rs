//! Background export orchestration.
//!
//! `begin_export` bakes the texture set on the UI thread (cached and fast),
//! then hands everything to a worker thread so the viewport never stalls.
//! `poll_export_jobs` drains finished jobs once per frame and surfaces the
//! result as a toast with the output file size.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Mutex;

use bevy::prelude::*;
use bevy_egui::egui;
use hf_core::EmbeddedAsset;
use hf_export::{BakedTextureSet, ExportError, ExportFormat};
use hf_mesh::BuiltModel;
use hf_rig::AnimationClipData;
use hf_ui::ToastState;

use crate::preview::PreviewModel;
use crate::preview_materials::PreviewTextures;
use crate::session::{Session, UiSession};

/// A finished export waiting for its toast.
pub struct ExportOutcome {
    pub path: PathBuf,
    pub bytes: u64,
    pub format: ExportFormat,
}

/// Everything the worker thread needs; fully owned, no shared state.
struct ExportRequest {
    model: BuiltModel,
    textures: BakedTextureSet,
    clips: Vec<AnimationClipData>,
    output: PathBuf,
    format: ExportFormat,
    blender_path: Option<PathBuf>,
}

/// Owns the completion channel of the single active export job.
///
/// `Receiver` is `!Sync`, so it lives behind a `Mutex` to satisfy Bevy's
/// resource bounds. Only [`poll_export_jobs`] ever locks it.
#[derive(Resource, Default)]
pub struct ExportJobs {
    receiver: Option<Mutex<Receiver<Result<ExportOutcome, ExportError>>>>,
}

impl ExportJobs {
    pub fn is_busy(&self) -> bool {
        self.receiver.is_some()
    }

    fn start(&mut self, request: ExportRequest) {
        let (sender, receiver) = channel();
        self.receiver = Some(Mutex::new(receiver));
        let ExportRequest {
            model,
            textures,
            clips,
            output,
            format,
            blender_path,
        } = request;
        std::thread::spawn(move || {
            let clips: Vec<&AnimationClipData> = clips.iter().collect();
            let result =
                run_export(&model, &textures, &clips, &output, format, blender_path).map(|bytes| {
                    ExportOutcome {
                        path: output,
                        bytes,
                        format,
                    }
                });
            let _ = sender.send(result);
        });
    }
}

fn run_export(
    model: &BuiltModel,
    textures: &BakedTextureSet,
    clips: &[&AnimationClipData],
    output: &std::path::Path,
    format: ExportFormat,
    blender_path: Option<PathBuf>,
) -> Result<u64, ExportError> {
    let glb = hf_export::write_glb(model, textures, clips)?;
    match format {
        ExportFormat::Glb => {
            std::fs::write(output, &glb)?;
            Ok(glb.len() as u64)
        }
        format @ (ExportFormat::Fbx | ExportFormat::Blend) => {
            let script = hf_core::assets_dir()
                .join("scripts")
                .join("blender_convert.py");
            hf_export::convert_glb(&glb, output, format, blender_path.as_deref(), &script)?;
            Ok(std::fs::metadata(output).map_or(0, |metadata| metadata.len()))
        }
    }
}

/// Starts the export flow: format from the modal, clip toggles, save dialog,
/// texture baking, then the worker thread.
pub fn begin_export(
    session: &mut Session,
    preview: &PreviewModel,
    textures: &mut PreviewTextures,
    ui: &mut UiSession,
    context: &egui::Context,
    jobs: &mut ExportJobs,
) {
    let format = match ui.state.export_format {
        1 => ExportFormat::Fbx,
        2 => ExportFormat::Blend,
        _ => ExportFormat::Glb,
    };
    if jobs.is_busy() {
        ui.toast.info(context, "Export sebelumnya masih berjalan");
        return;
    }
    let assets: HashMap<String, EmbeddedAsset> = session.project.embedded_assets.clone();
    let Some(human) = session.project.payload.as_human() else {
        ui.toast
            .warning(context, "Generator ini belum mendukung export");
        return;
    };

    let dialog = rfd::FileDialog::new().set_file_name("character");
    let picked = match format {
        ExportFormat::Glb => dialog.add_filter("glTF Binary", &["glb"]).save_file(),
        ExportFormat::Fbx => dialog.add_filter("Autodesk FBX", &["fbx"]).save_file(),
        ExportFormat::Blend => dialog.add_filter("Blender", &["blend"]).save_file(),
    };
    let Some(mut output) = picked else {
        ui.toast.info(context, "Export dibatalkan");
        return;
    };
    if output
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| !extension.eq_ignore_ascii_case(format.extension()))
        .unwrap_or(true)
    {
        output.set_extension(format.extension());
    }

    let selection = ui.state.export_clip_selection.clone();
    let clips: Vec<AnimationClipData> = preview
        .model
        .animations
        .iter()
        .enumerate()
        .filter(|(index, _)| selection.get(*index).copied().unwrap_or(false))
        .map(|(_, clip)| clip.clone())
        .collect();

    let texture_set = match textures.export_texture_set(&preview.model, human, &assets) {
        Ok(set) => set,
        Err(error) => {
            ui.toast
                .danger(context, format!("Baking tekstur gagal: {error}"));
            return;
        }
    };

    jobs.start(ExportRequest {
        model: preview.model.clone(),
        textures: texture_set,
        clips,
        output,
        format,
        blender_path: session.app_state.blender_path.clone(),
    });
    ui.toast.info(
        context,
        format!(
            "Export .{} dimulai di latar belakang...",
            format.extension()
        ),
    );
}

/// Drains one finished export per frame and shows the file size toast.
pub fn poll_export_jobs(
    mut jobs: ResMut<ExportJobs>,
    mut ui: ResMut<UiSession>,
    mut contexts: bevy_egui::EguiContexts,
) {
    let Some(receiver) = jobs.receiver.take() else {
        return;
    };
    let outcome = match receiver.lock() {
        Ok(guard) => match guard.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(ExportError::ConversionFailed {
                stderr: "export worker terminated unexpectedly".to_owned(),
            })),
        },
        Err(poison) => Some(Err(ExportError::ConversionFailed {
            stderr: poison.to_string(),
        })),
    };
    let Some(result) = outcome else {
        jobs.receiver = Some(receiver);
        return;
    };
    let Some(context) = contexts.try_ctx_mut() else {
        return;
    };
    let toast: &mut ToastState = &mut ui.toast;
    match result {
        Ok(outcome) => {
            let name = outcome
                .path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("file");
            toast.success(
                context,
                format!(
                    "Exported {name} (.{}, {})",
                    outcome.format.extension(),
                    human_bytes(outcome.bytes)
                ),
            );
        }
        Err(ExportError::BlenderNotFound { .. }) => toast.warning(
            context,
            "Blender tidak ditemukan — atur path di Pengaturan / Blender",
        ),
        Err(error) => toast.danger(context, format!("Export gagal: {error}")),
    }
}

fn human_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    let size = bytes as f64;
    if size >= MB {
        format!("{:.1} MB", size / MB)
    } else if size >= KB {
        format!("{:.1} KB", size / KB)
    } else {
        format!("{bytes} B")
    }
}
