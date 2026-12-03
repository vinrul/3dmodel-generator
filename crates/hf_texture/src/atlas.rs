use std::collections::HashMap;
use std::io::Cursor;

use hf_core::{
    embedded_asset_bytes, ClothPattern, DecalMode, DecalZone, EmbeddedAsset, LogoDecal,
    WardrobeParams,
};
use image::{ImageReader, Limits, RgbaImage};
use thiserror::Error;
use tiny_skia::{FilterQuality, IntSize, Mask, PathBuilder, Pixmap, PixmapPaint, Rect, Transform};

use crate::{pattern, ATLAS_SIZE};

#[derive(Debug, Error)]
pub enum TextureError {
    #[error(transparent)]
    Core(#[from] hf_core::CoreError),
    #[error(transparent)]
    Image(#[from] image::ImageError),
    #[error("could not allocate RGBA texture")]
    Allocation,
}

pub fn decode_logo(asset: &EmbeddedAsset) -> Result<RgbaImage, TextureError> {
    decode_logo_bytes(&embedded_asset_bytes(asset)?)
}

pub fn decode_logo_bytes(bytes: &[u8]) -> Result<RgbaImage, TextureError> {
    let mut reader = ImageReader::with_format(Cursor::new(bytes), image::guess_format(bytes)?);
    let format = reader.format();
    if !matches!(
        format,
        Some(image::ImageFormat::Png | image::ImageFormat::Jpeg | image::ImageFormat::WebP)
    ) {
        return Err(TextureError::Image(image::ImageError::Unsupported(
            image::error::UnsupportedError::from_format_and_kind(
                format.map_or(image::error::ImageFormatHint::Unknown, Into::into),
                image::error::UnsupportedErrorKind::GenericFeature(
                    "expected PNG, JPEG or WebP".to_owned(),
                ),
            ),
        )));
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    Ok(reader.decode()?.into_rgba8())
}

#[derive(Default)]
pub struct LogoCache {
    decoded: HashMap<String, (RgbaImage, Pixmap)>,
}

impl LogoCache {
    pub fn image(&mut self, asset: &EmbeddedAsset) -> Result<&RgbaImage, TextureError> {
        if !self.decoded.contains_key(&asset.asset_id) {
            let image = decode_logo(asset)?;
            let mut data = image.as_raw().clone();
            for pixel in data.as_chunks_mut::<4>().0 {
                let alpha = u16::from(pixel[3]);
                for c in &mut pixel[..3] {
                    *c = ((u16::from(*c) * alpha + 127) / 255) as u8;
                }
            }
            let size =
                IntSize::from_wh(image.width(), image.height()).ok_or(TextureError::Allocation)?;
            let pixmap = Pixmap::from_vec(data, size).ok_or(TextureError::Allocation)?;
            self.decoded.insert(asset.asset_id.clone(), (image, pixmap));
        }
        Ok(&self.decoded[&asset.asset_id].0)
    }

    pub fn retain_assets(&mut self, assets: &HashMap<String, EmbeddedAsset>) {
        self.decoded.retain(|id, _| assets.contains_key(id));
    }
}

pub struct BakedTextures {
    pub top_cloth: RgbaImage,
    pub hat: RgbaImage,
}

#[derive(PartialEq, Clone)]
struct Cloth {
    primary: [f32; 3],
    secondary: [f32; 3],
    pattern: ClothPattern,
    style: String,
}

#[derive(Default)]
pub struct TextureBaker {
    top: Option<(Cloth, Pixmap)>,
    hat: Option<(Cloth, Pixmap)>,
    masks: HashMap<DecalZone, Mask>,
}

impl TextureBaker {
    pub fn bake(
        &mut self,
        wardrobe: &WardrobeParams,
        decals: &[LogoDecal],
        assets: &HashMap<String, EmbeddedAsset>,
        logos: &mut LogoCache,
    ) -> Result<BakedTextures, TextureError> {
        let top = Cloth {
            primary: wardrobe.top_primary_color,
            secondary: wardrobe.top_secondary_color,
            pattern: wardrobe.top_pattern,
            style: wardrobe.top_id.clone(),
        };
        let hat = Cloth {
            primary: wardrobe.hat_color,
            secondary: wardrobe.hat_color,
            pattern: ClothPattern::Solid,
            style: String::new(),
        };
        let mut top_cloth = base(&mut self.top, top)?;
        let mut hat = base(&mut self.hat, hat)?;
        logos.retain_assets(assets);
        for decal in decals.iter().filter(|decal| {
            decal.visible && decal.mode == DecalMode::BakedTexture && decal.opacity > 0.0
        }) {
            let Some(asset) = decal.asset_id.as_ref().and_then(|id| assets.get(id)) else {
                continue;
            };
            // One broken layer in a project must leave the base outfit and other layers usable.
            if logos.image(asset).is_err() {
                continue;
            }
            let source = &logos.decoded[&asset.asset_id].1;
            let dest = if decal.target_zone == DecalZone::HatFront {
                &mut hat
            } else {
                &mut top_cloth
            };
            let size = ATLAS_SIZE as f32;
            let [l, t, r, b] = decal.target_zone.uv_rect().map(|v| (v * size).round());
            let ([cx, cy], [w, h]) =
                decal.layout(r - l, b - t, source.width() as f32 / source.height() as f32);
            let (sin, cos) = decal.rotation_deg.to_radians().sin_cos();
            let (sx, sy) = (w / source.width() as f32, h / source.height() as f32);
            let transform = Transform::from_row(
                cos * sx,
                sin * sx,
                -sin * sy,
                cos * sy,
                l + cx - (cos * w - sin * h) * 0.5,
                t + cy - (sin * w + cos * h) * 0.5,
            );
            if let std::collections::hash_map::Entry::Vacant(entry) =
                self.masks.entry(decal.target_zone)
            {
                let mut mask = Mask::new(ATLAS_SIZE, ATLAS_SIZE).ok_or(TextureError::Allocation)?;
                let rect = Rect::from_ltrb(l, t, r, b).ok_or(TextureError::Allocation)?;
                mask.fill_path(
                    &PathBuilder::from_rect(rect),
                    tiny_skia::FillRule::Winding,
                    false,
                    Transform::identity(),
                );
                entry.insert(mask);
            }
            dest.draw_pixmap(
                0,
                0,
                source.as_ref(),
                &PixmapPaint {
                    opacity: decal.opacity.clamp(0.0, 1.0),
                    quality: FilterQuality::Bicubic,
                    ..PixmapPaint::default()
                },
                transform,
                self.masks.get(&decal.target_zone),
            );
        }
        let rgba = |pixmap: Pixmap| {
            RgbaImage::from_raw(ATLAS_SIZE, ATLAS_SIZE, pixmap.take())
                .ok_or(TextureError::Allocation)
        };
        Ok(BakedTextures {
            top_cloth: rgba(top_cloth)?,
            hat: rgba(hat)?,
        })
    }
}

fn base(cache: &mut Option<(Cloth, Pixmap)>, cloth: Cloth) -> Result<Pixmap, TextureError> {
    if let Some((previous, pixels)) = cache {
        if *previous == cloth {
            return Ok(pixels.clone());
        }
    }
    let mut pixmap = Pixmap::new(ATLAS_SIZE, ATLAS_SIZE).ok_or(TextureError::Allocation)?;
    pattern::fill(&mut pixmap, cloth.primary, cloth.secondary, cloth.pattern);
    pattern::tailoring(&mut pixmap, &cloth.style, cloth.secondary);
    *cache = Some((cloth, pixmap.clone()));
    Ok(pixmap)
}
