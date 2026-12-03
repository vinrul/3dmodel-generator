#![forbid(unsafe_code)]
//! Texture atlas generation and custom logo decal baking for HumanForge.
//!
//! Procedural cloth patterns and alpha compositing of embedded logo assets.

mod atlas;
mod pattern;

pub use atlas::{
    decode_logo, decode_logo_bytes, BakedTextures, LogoCache, TextureBaker, TextureError,
};

/// Standardized clothing UV atlas resolution in pixels.
pub const ATLAS_SIZE: u32 = 1024;

pub fn logo_thumbnail(image: &image::RgbaImage) -> image::RgbaImage {
    let longest = image.width().max(image.height());
    let scale = (256.0 / longest.max(1) as f32).min(1.0);
    image::imageops::thumbnail(
        image,
        ((image.width() as f32 * scale).round() as u32).max(1),
        ((image.height() as f32 * scale).round() as u32).max(1),
    )
}
