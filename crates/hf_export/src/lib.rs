#![forbid(unsafe_code)]
//! Export pipeline for HumanForge.
//!
//! Phase 5 implements the generator-agnostic native glTF 2.0 Binary writer
//! and the Blender headless CLI bridge for `.fbx` / `.blend` output.

mod blender_bridge;
mod glb_writer;

use std::collections::HashMap;

use hf_core::{EyewearStyle, MaskStyle};
use hf_mesh::MaterialSlot;
use thiserror::Error;

pub use blender_bridge::{convert_glb, find_blender, ExportFormat};
pub use glb_writer::write_glb;

/// glTF Binary magic bytes.
pub const GLB_MAGIC: [u8; 4] = *b"glTF";

/// Fully baked PBR inputs for one material slot, ready for export.
///
/// The set maps every drawable slot of a [`hf_mesh::BuiltModel`] to its final
/// albedo texture (with custom logo decals already composited) and PBR
/// factors, so the exporter never needs to know which generator produced
/// the model. Static generators (future `Building` / `Prop`) simply omit
/// textures and provide plain color factors.
#[derive(Debug, Clone)]
pub struct BakedMaterial {
    /// sRGB base color in `0.0..=1.0`, converted to linear on export.
    pub base_color_factor: [f32; 4],
    pub metallic_factor: f32,
    pub roughness_factor: f32,
    pub double_sided: bool,
    /// Renders with alpha blending instead of opaque PBR.
    pub alpha_blend: bool,
    /// Albedo atlas with baked-in logos, PNG-encoded inside the `.glb`.
    pub albedo: Option<image::RgbaImage>,
}

impl BakedMaterial {
    #[must_use]
    pub fn for_face_accessory(slot: &MaterialSlot) -> Option<Self> {
        let (base_color_factor, metallic_factor, roughness_factor, alpha_blend) = match slot {
            MaterialSlot::EyewearFrame(style) => match style {
                EyewearStyle::Round => ([0.23, 0.19, 0.15, 1.0], 0.55, 0.31, false),
                EyewearStyle::White => ([0.94, 0.94, 0.92, 1.0], 0.02, 0.28, false),
                EyewearStyle::Sunglasses => ([0.08, 0.08, 0.09, 1.0], 0.02, 0.25, false),
            },
            MaterialSlot::EyewearLens(EyewearStyle::Sunglasses) =>
                ([0.10, 0.12, 0.15, 0.94], 0.0, 0.15, true),
            MaterialSlot::EyewearLens(_) => ([0.88, 0.94, 0.97, 0.12], 0.0, 0.10, true),
            MaterialSlot::MaskCloth(MaskStyle::Medical) => ([0.48, 0.79, 0.74, 1.0], 0.0, 0.85, false),
            MaterialSlot::MaskCloth(MaskStyle::Tactical) => ([0.13, 0.14, 0.15, 1.0], 0.0, 0.93, false),
            MaterialSlot::MaskElastic => ([0.88, 0.91, 0.89, 1.0], 0.0, 0.90, false),
            _ => return None,
        };
        Some(Self {
            base_color_factor,
            metallic_factor,
            roughness_factor,
            double_sided: alpha_blend || matches!(slot, MaterialSlot::MaskCloth(_) | MaterialSlot::MaskElastic),
            alpha_blend,
            albedo: None,
        })
    }

    /// Opaque material from a plain sRGB color.
    #[must_use]
    pub fn opaque(base_color_factor: [f32; 3]) -> Self {
        Self {
            base_color_factor: [
                base_color_factor[0],
                base_color_factor[1],
                base_color_factor[2],
                1.0,
            ],
            metallic_factor: 0.02,
            roughness_factor: 0.72,
            double_sided: false,
            alpha_blend: false,
            albedo: None,
        }
    }

    /// Attaches a baked albedo atlas (chainable).
    #[must_use]
    pub fn with_albedo(mut self, albedo: image::RgbaImage) -> Self {
        self.albedo = Some(albedo);
        self
    }

    /// Marks the material as alpha-blended (chainable).
    #[must_use]
    pub fn blended(mut self) -> Self {
        self.alpha_blend = true;
        self.double_sided = true;
        self
    }
}

/// Baked texture inputs keyed by drawable material slot.
pub type BakedTextureSet = HashMap<MaterialSlot, BakedMaterial>;

/// Every failure mode of the export pipeline, surfaced cleanly to the UI.
#[derive(Debug, Error)]
pub enum ExportError {
    #[error(transparent)]
    Mesh(#[from] hf_mesh::MeshError),

    #[error("model failed structural validation: {0}")]
    InvalidModel(String),

    #[error(transparent)]
    Io(#[from] std::io::Error),

    #[error("could not encode albedo texture: {0}")]
    Texture(String),

    #[error("Blender executable not found. Searched: {searched}")]
    BlenderNotFound { searched: String },

    #[error("Blender conversion failed:\n{stderr}")]
    ConversionFailed { stderr: String },

    #[error("converter script not found: {0}")]
    ScriptMissing(String),

    #[error("glTF JSON serialization failed: {0}")]
    Serialization(String),
}
