use std::collections::HashMap;
use std::path::PathBuf;

use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use hf_core::{ClothPattern, DirtyFlags, EmbeddedAsset, Gender, HumanParams};
use hf_export::{BakedMaterial, BakedTextureSet};
use hf_mesh::makehuman::{
    bottom_texture_filename, eye_texture_filename, eyebrow_texture_filename, hair_texture_filename,
    hat_texture_filename, makehuman_assets_dir, shoe_texture_filename, skin_texture_filename,
    top_texture_filename,
};
use hf_mesh::{BuiltModel, MaterialSlot};
use hf_rig::evaluate_age_profile;
use hf_texture::{LogoCache, TextureBaker};
use image::RgbaImage;

use crate::preview::{ModelPart, PreviewModel};
use crate::session::Session;

#[derive(Clone, PartialEq, Eq)]
struct TopTexKey {
    filename: Option<&'static str>,
    pattern: ClothPattern,
    primary: [u8; 3],
    secondary: [u8; 3],
}

#[derive(Resource, Default)]
pub struct PreviewTextures {
    baker: TextureBaker,
    pub logos: LogoCache,
    raw_mh_cache: HashMap<String, RgbaImage>,

    // Cached GPU image handles + exact keys so dragging unrelated sliders does 0ms texture work
    skin: Option<Handle<Image>>,
    skin_key: Option<&'static str>,

    eyes: Option<Handle<Image>>,
    eye_key: Option<[u8; 3]>,

    eyebrows: Option<Handle<Image>>,
    eyebrow_key: Option<&'static str>,

    hair: Option<Handle<Image>>,
    hair_key: Option<Option<&'static str>>,

    top: Option<Handle<Image>>,
    top_key: Option<TopTexKey>,

    bottom: Option<Handle<Image>>,
    bottom_key: Option<Option<&'static str>>,

    shoes: Option<Handle<Image>>,
    shoe_key: Option<Option<&'static str>>,

    hat: Option<Handle<Image>>,
    hat_key: Option<Option<&'static str>>,

    badges: HashMap<String, Handle<Image>>,
}

impl PreviewTextures {
    fn load_mh_raw(&mut self, filename: &str) -> Option<&RgbaImage> {
        if !self.raw_mh_cache.contains_key(filename) {
            let dir: PathBuf = makehuman_assets_dir()?;
            let path = dir.join("textures").join(filename);
            let img = image::open(&path).ok()?.to_rgba8();
            self.raw_mh_cache.insert(filename.to_owned(), img);
        }
        self.raw_mh_cache.get(filename)
    }

    fn bake_skin_image_export(&mut self, params: &HumanParams) -> Option<RgbaImage> {
        let fname = skin_texture_filename(params.profile.age, params.profile.gender);
        let src = self.load_mh_raw(fname)?.clone();
        let mul = skin_tint_mul(params.profile.skin_tone);
        Some(multiply_rgb(&src, mul))
    }

    fn bake_eye_image(&mut self, params: &HumanParams) -> Option<RgbaImage> {
        let src = self.load_mh_raw(eye_texture_filename())?.clone();
        let [ir, ig, ib] = params.face.eye_color;
        let mut out = src;
        for p in out.pixels_mut() {
            let r = p[0] as f32 / 255.0;
            let g = p[1] as f32 / 255.0;
            let b = p[2] as f32 / 255.0;
            let luma = r * 0.299 + g * 0.587 + b * 0.114;
            let iris_mask = smoothstep(0.08, 0.22, luma) * (1.0 - smoothstep(0.62, 0.80, luma));
            let tr = r * (1.0 - iris_mask) + (luma * (ir * 1.85 + 0.12)).min(1.0) * iris_mask;
            let tg = g * (1.0 - iris_mask) + (luma * (ig * 1.85 + 0.12)).min(1.0) * iris_mask;
            let tb = b * (1.0 - iris_mask) + (luma * (ib * 1.85 + 0.12)).min(1.0) * iris_mask;
            p[0] = to_u8(tr);
            p[1] = to_u8(tg);
            p[2] = to_u8(tb);
        }
        Some(out)
    }

    fn neutral_hair_luma(&mut self, filename: &str) -> Option<RgbaImage> {
        let src = self.load_mh_raw(filename)?;
        Some(to_neutral_hair_luma(src))
    }

    fn neutral_fabric_luma(&mut self, filename: &str) -> Option<RgbaImage> {
        let src = self.load_mh_raw(filename)?;
        Some(to_neutral_fabric_luma(src))
    }

    fn bake_hair_export(&mut self, filename: &str, params: &HumanParams) -> Option<RgbaImage> {
        let src = self.load_mh_raw(filename)?.clone();
        let target = effective_hair_color(params);
        Some(colorize_hair(&src, target))
    }

    fn bake_garment_export(
        &mut self,
        filename: &str,
        color: [f32; 3],
        pattern_img: Option<&RgbaImage>,
    ) -> Option<RgbaImage> {
        let src = self.load_mh_raw(filename)?.clone();
        if let Some(pat) = pattern_img {
            Some(blend_pattern_with_folds(&src, pat))
        } else {
            Some(colorize_fabric(&src, color))
        }
    }

    /// Bakes the complete export texture set (CPU-baked for 100% glTF/FBX/Blender portability).
    pub fn export_texture_set(
        &mut self,
        model: &BuiltModel,
        params: &HumanParams,
        assets: &HashMap<String, EmbeddedAsset>,
    ) -> Result<BakedTextureSet, hf_texture::TextureError> {
        let baked = self
            .baker
            .bake(&params.wardrobe, &params.decals, assets, &mut self.logos)?;
        let outfit = &params.wardrobe;
        let hair_rgb = effective_hair_color(params);

        let mut set = BakedTextureSet::new();
        for slot in model
            .submeshes
            .iter()
            .filter(|mesh| !mesh.vertices.is_empty() && !mesh.indices.is_empty())
            .map(|mesh| mesh.material_slot.clone())
        {
            let material = match &slot {
                MaterialSlot::Skin => {
                    if let Some(img) = self.bake_skin_image_export(params) {
                        cloth([1.0, 1.0, 1.0], 0.56).with_albedo(img)
                    } else {
                        cloth(params.profile.skin_tone, 0.56)
                    }
                }
                MaterialSlot::Eyes => {
                    if let Some(img) = self.bake_eye_image(params) {
                        cloth([1.0, 1.0, 1.0], 0.12).with_albedo(img)
                    } else {
                        cloth(params.face.eye_color, 0.12)
                    }
                }
                MaterialSlot::Generic(name) if name == "mh_eyebrows" => {
                    let fname = eyebrow_texture_filename(&params.face.eyebrow_preset);
                    let albedo = self.bake_hair_export(fname, params);
                    BakedMaterial {
                        base_color_factor: [1.0, 1.0, 1.0, 1.0],
                        metallic_factor: 0.0,
                        roughness_factor: 0.72,
                        double_sided: true,
                        alpha_blend: true,
                        albedo,
                    }
                }
                MaterialSlot::Generic(name) if name == "mh_facial_hair" => {
                    let mut m = cloth(hair_rgb, 0.80);
                    m.double_sided = true;
                    m
                }
                MaterialSlot::Generic(name) if name == "mh_stubble" => BakedMaterial {
                    base_color_factor: [hair_rgb[0], hair_rgb[1], hair_rgb[2], 0.58],
                    metallic_factor: 0.0,
                    roughness_factor: 0.86,
                    double_sided: true,
                    alpha_blend: true,
                    albedo: None,
                },
                MaterialSlot::Hair => {
                    if let Some(fname) = hair_texture_filename(&params.hair.style_preset) {
                        let albedo = self.bake_hair_export(fname, params);
                        BakedMaterial {
                            base_color_factor: [1.0, 1.0, 1.0, 1.0],
                            metallic_factor: 0.02,
                            roughness_factor: 0.62,
                            double_sided: true,
                            alpha_blend: true,
                            albedo,
                        }
                    } else {
                        let mut m = cloth(hair_rgb, 0.64);
                        m.double_sided = true;
                        m
                    }
                }
                MaterialSlot::TopCloth => {
                    let pat = (outfit.top_pattern != ClothPattern::Solid)
                        .then_some(&baked.top_cloth);
                    let img = top_texture_filename(&outfit.top_id, params.profile.gender)
                        .and_then(|f| self.bake_garment_export(f, outfit.top_primary_color, pat))
                        .unwrap_or_else(|| baked.top_cloth.clone());
                    let mut m = cloth([1.0, 1.0, 1.0], 0.74).with_albedo(img);
                    m.double_sided = true;
                    m
                }
                MaterialSlot::BottomCloth => {
                    if let Some(img) = bottom_texture_filename(&outfit.bottom_id)
                        .and_then(|f| self.bake_garment_export(f, outfit.bottom_color, None))
                    {
                        let mut m = cloth([1.0, 1.0, 1.0], 0.76).with_albedo(img);
                        m.double_sided = true;
                        m
                    } else {
                        cloth(outfit.bottom_color, 0.76)
                    }
                }
                MaterialSlot::Shoes => {
                    if let Some(img) = shoe_texture_filename(&outfit.shoe_id)
                        .and_then(|f| self.bake_garment_export(f, outfit.shoe_color, None))
                    {
                        cloth([1.0, 1.0, 1.0], 0.52).with_albedo(img)
                    } else {
                        cloth(outfit.shoe_color, 0.52)
                    }
                }
                MaterialSlot::Hat => {
                    let img = hat_texture_filename(&outfit.hat_id)
                        .and_then(|f| self.bake_garment_export(f, outfit.hat_color, None))
                        .unwrap_or_else(|| baked.hat.clone());
                    let mut m = cloth([1.0, 1.0, 1.0], 0.72).with_albedo(img);
                    m.double_sided = true;
                    m
                }
                MaterialSlot::Accessory => BakedMaterial {
                    base_color_factor: [0.18, 0.17, 0.15, 1.0],
                    metallic_factor: 0.35,
                    roughness_factor: 0.55,
                    double_sided: true,
                    alpha_blend: false,
                    albedo: None,
                },
                MaterialSlot::EyewearFrame(_) | MaterialSlot::EyewearLens(_)
                | MaterialSlot::MaskCloth(_) | MaterialSlot::MaskElastic => {
                    BakedMaterial::for_face_accessory(&slot).expect("face accessory material")
                }
                MaterialSlot::Badge3D(id) => {
                    let layer = params.decals.iter().find(|layer| layer.id == *id);
                    let alpha = layer.map_or(0.0, |layer| layer.opacity);
                    let albedo = layer
                        .and_then(|layer| layer.asset_id.as_ref())
                        .and_then(|asset_id| assets.get(asset_id))
                        .and_then(|asset| self.logos.image(asset).ok())
                        .cloned();
                    BakedMaterial {
                        base_color_factor: [1.0, 1.0, 1.0, alpha.clamp(0.0, 1.0)],
                        metallic_factor: 0.0,
                        roughness_factor: 0.55,
                        double_sided: true,
                        alpha_blend: albedo.is_some(),
                        albedo,
                    }
                }
                MaterialSlot::Generic(name) if name == "eye_white" => {
                    cloth([0.78, 0.74, 0.70], 0.25)
                }
                MaterialSlot::Generic(name) if name == "lips" => {
                    let [r, g, b] = params.profile.skin_tone;
                    cloth([r * 0.76 + 0.08, g * 0.62 + 0.04, b * 0.63 + 0.035], 0.58)
                }
                MaterialSlot::Generic(name) if name == "wardrobe_trim" => {
                    cloth(outfit.top_secondary_color, 0.72)
                }
                MaterialSlot::Generic(_) => cloth([0.55, 0.58, 0.64], 0.7),
            };
            set.insert(slot, material);
        }
        Ok(set)
    }
}

fn color_u8(c: [f32; 3]) -> [u8; 3] {
    [to_u8(c[0]), to_u8(c[1]), to_u8(c[2])]
}

fn skin_tint_mul(skin_tone: [f32; 3]) -> [f32; 3] {
    [
        (skin_tone[0] / 0.85).clamp(0.28, 1.30),
        (skin_tone[1] / 0.70).clamp(0.22, 1.30),
        (skin_tone[2] / 0.59).clamp(0.18, 1.30),
    ]
}

fn effective_hair_color(params: &HumanParams) -> [f32; 3] {
    let age = evaluate_age_profile(params.profile.age, params.profile.gender);
    let blend = age.effective_grey(params.hair.grey_blend);
    let [r, g, b] = params.hair.color;
    let luma = r * 0.2126 + g * 0.7152 + b * 0.0722;
    let grey = luma + (0.72 - luma) * blend;
    params.hair.color.map(|v| (v + (grey - v) * blend).clamp(0.0, 1.0))
}

fn cloth(color: [f32; 3], roughness: f32) -> BakedMaterial {
    BakedMaterial {
        base_color_factor: [color[0], color[1], color[2], 1.0],
        metallic_factor: 0.02,
        roughness_factor: roughness,
        double_sided: false,
        alpha_blend: false,
        albedo: None,
    }
}

pub fn update_preview_textures(
    mut session: ResMut<Session>,
    preview: Res<PreviewModel>,
    mut textures: ResMut<PreviewTextures>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    parts: Query<(&ModelPart, &MeshMaterial3d<StandardMaterial>)>,
) {
    if !session
        .dirty
        .intersects(DirtyFlags::TEXTURE | DirtyFlags::RIG_AND_MESH)
    {
        return;
    }
    let Some(params) = session.project.payload.as_human().cloned() else {
        return;
    };
    let assets = session.project.embedded_assets.clone();

    // 1. Skin: upload raw MakeHuman skin PNG ONLY when age band or gender switches; GPU tints skin_tone!
    let skin_fname = skin_texture_filename(params.profile.age, params.profile.gender);
    if textures.skin_key != Some(skin_fname) {
        if let Some(src) = textures.load_mh_raw(skin_fname).cloned() {
            let (w, h) = src.dimensions();
            replace_image(&mut images, &mut textures.skin, w, h, src.into_raw());
            textures.skin_key = Some(skin_fname);
        }
    }

    // 2. Eyes: small texture, only re-bake when eye_color actually changes
    let eye_k = color_u8(params.face.eye_color);
    if textures.eye_key != Some(eye_k) {
        if let Some(img) = textures.bake_eye_image(&params) {
            let (w, h) = img.dimensions();
            replace_image(&mut images, &mut textures.eyes, w, h, img.into_raw());
            textures.eye_key = Some(eye_k);
        }
    }

    // 3. Eyebrows: upload neutral alpha-luma once per preset; GPU tints hair color!
    let eb_fname = eyebrow_texture_filename(&params.face.eyebrow_preset);
    if textures.eyebrow_key != Some(eb_fname) {
        if let Some(img) = textures.neutral_hair_luma(eb_fname) {
            let (w, h) = img.dimensions();
            replace_image(&mut images, &mut textures.eyebrows, w, h, img.into_raw());
            textures.eyebrow_key = Some(eb_fname);
        }
    }

    // 4. Hair: upload neutral alpha-luma once per hair style; GPU tints hair color + grey_blend!
    let hair_fname = hair_texture_filename(&params.hair.style_preset);
    if textures.hair_key != Some(hair_fname) {
        if let Some(fname) = hair_fname {
            if let Some(img) = textures.neutral_hair_luma(fname) {
                let (w, h) = img.dimensions();
                replace_image(&mut images, &mut textures.hair, w, h, img.into_raw());
            }
        } else {
            textures.hair = None;
        }
        textures.hair_key = Some(hair_fname);
    }

    // 5. Top Cloth: Solid uses cached neutral fold luma + GPU tint (0ms); Pattern bakes only when changed!
    let top_fname = top_texture_filename(&params.wardrobe.top_id, params.profile.gender);
    let top_k = if params.wardrobe.top_pattern == ClothPattern::Solid {
        TopTexKey {
            filename: top_fname,
            pattern: ClothPattern::Solid,
            primary: [0, 0, 0],
            secondary: [0, 0, 0],
        }
    } else {
        TopTexKey {
            filename: top_fname,
            pattern: params.wardrobe.top_pattern,
            primary: color_u8(params.wardrobe.top_primary_color),
            secondary: color_u8(params.wardrobe.top_secondary_color),
        }
    };
    if textures.top_key.as_ref() != Some(&top_k) {
        if params.wardrobe.top_pattern == ClothPattern::Solid {
            if let Some(fname) = top_fname {
                if let Some(img) = textures.neutral_fabric_luma(fname) {
                    let (w, h) = img.dimensions();
                    replace_image(&mut images, &mut textures.top, w, h, img.into_raw());
                }
            } else {
                textures.top = None;
            }
        } else {
            let baked_pat = {
                let PreviewTextures { baker, logos, .. } = &mut *textures;
                baker.bake(&params.wardrobe, &[], &assets, logos).ok()
            };
            if let Some(baked) = baked_pat {
                let img = top_fname
                    .and_then(|f| {
                        textures.load_mh_raw(f).cloned().map(|folds| {
                            blend_pattern_with_folds(&folds, &baked.top_cloth)
                        })
                    })
                    .unwrap_or(baked.top_cloth);
                let (w, h) = img.dimensions();
                replace_image(&mut images, &mut textures.top, w, h, img.into_raw());
            }
        }
        textures.top_key = Some(top_k);
    }

    // 6. Bottom, Shoes, Hat: upload neutral fold luma ONCE per garment ID; GPU tints color!
    let bot_fname = bottom_texture_filename(&params.wardrobe.bottom_id);
    if textures.bottom_key != Some(bot_fname) {
        if let Some(fname) = bot_fname {
            if let Some(img) = textures.neutral_fabric_luma(fname) {
                let (w, h) = img.dimensions();
                replace_image(&mut images, &mut textures.bottom, w, h, img.into_raw());
            }
        } else {
            textures.bottom = None;
        }
        textures.bottom_key = Some(bot_fname);
    }

    let shoe_fname = shoe_texture_filename(&params.wardrobe.shoe_id);
    if textures.shoe_key != Some(shoe_fname) {
        if let Some(fname) = shoe_fname {
            if let Some(img) = textures.neutral_fabric_luma(fname) {
                let (w, h) = img.dimensions();
                replace_image(&mut images, &mut textures.shoes, w, h, img.into_raw());
            }
        } else {
            textures.shoes = None;
        }
        textures.shoe_key = Some(shoe_fname);
    }

    let hat_fname = hat_texture_filename(&params.wardrobe.hat_id);
    if textures.hat_key != Some(hat_fname) {
        if let Some(fname) = hat_fname {
            if let Some(img) = textures.neutral_fabric_luma(fname) {
                let (w, h) = img.dimensions();
                replace_image(&mut images, &mut textures.hat, w, h, img.into_raw());
            }
        } else {
            textures.hat = None;
        }
        textures.hat_key = Some(hat_fname);
    }

    // 7. Custom logo badges (cached per embedded asset_id — decoded only once!)
    textures.badges.retain(|id, _| assets.contains_key(id));
    for asset in params
        .decals
        .iter()
        .filter(|layer| layer.visible)
        .filter_map(|layer| layer.asset_id.as_ref().and_then(|id| assets.get(id)))
    {
        if textures.badges.contains_key(&asset.asset_id) {
            continue;
        }
        if let Ok(image) = textures.logos.image(asset) {
            let img_handle = images.add(texture_image(
                image.width(),
                image.height(),
                image.as_raw().clone(),
            ));
            textures.badges.insert(asset.asset_id.clone(), img_handle);
        }
    }

    // Cheap O(submeshes) StandardMaterial uniform update (instant on GPU!)
    for (part, handle) in &parts {
        let Some(mesh) = preview.model.submeshes.get(part.0) else {
            continue;
        };
        if let Some(material) = materials.get_mut(&handle.0) {
            *material = preview_material(&mesh.material_slot, &params, &textures);
        }
    }
    session.dirty.remove(DirtyFlags::TEXTURE);
}

fn replace_image(
    images: &mut Assets<Image>,
    handle: &mut Option<Handle<Image>>,
    w: u32,
    h: u32,
    bytes: Vec<u8>,
) {
    let same_dims = handle
        .as_ref()
        .and_then(|h| images.get(h))
        .is_some_and(|img| {
            img.texture_descriptor.size.width == w && img.texture_descriptor.size.height == h
        });
    if same_dims {
        if let Some(image) = handle.as_ref().and_then(|h| images.get_mut(h)) {
            image.data = bytes;
            return;
        }
    }
    *handle = Some(images.add(texture_image(w, h, bytes)));
}

fn texture_image(w: u32, h: u32, bytes: Vec<u8>) -> Image {
    Image::new(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        bytes,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

pub fn preview_material(
    slot: &MaterialSlot,
    params: &HumanParams,
    textures: &PreviewTextures,
) -> StandardMaterial {
    let outfit = &params.wardrobe;
    let mut material = StandardMaterial {
        perceptual_roughness: 0.74,
        metallic: 0.02,
        ..default()
    };
    match slot {
        MaterialSlot::Skin => {
            if let Some(tex) = textures.skin.clone() {
                material.base_color_texture = Some(tex);
                let [mr, mg, mb] = skin_tint_mul(params.profile.skin_tone);
                material.base_color = Color::srgb(mr, mg, mb);
            } else {
                material.base_color = srgb(params.profile.skin_tone);
            }
            material.perceptual_roughness = 0.56;
        }
        MaterialSlot::Eyes => {
            if let Some(tex) = textures.eyes.clone() {
                material.base_color_texture = Some(tex);
                material.base_color = Color::WHITE;
            } else {
                material.base_color = srgb(params.face.eye_color);
            }
            material.perceptual_roughness = 0.12;
            material.double_sided = true;
        }
        MaterialSlot::Generic(name) if name == "mh_eyebrows" => {
            material.base_color_texture = textures.eyebrows.clone();
            material.base_color = srgb(effective_hair_color(params));
            material.alpha_mode = AlphaMode::Blend;
            material.perceptual_roughness = 0.72;
            material.double_sided = true;
            material.cull_mode = None;
        }
        MaterialSlot::Generic(name) if name == "mh_facial_hair" => {
            material.base_color = srgb(effective_hair_color(params));
            material.perceptual_roughness = 0.80;
            material.double_sided = true;
            material.cull_mode = None;
        }
        MaterialSlot::Generic(name) if name == "mh_stubble" => {
            let [r, g, b] = effective_hair_color(params);
            material.base_color = Color::srgba(r, g, b, 0.58);
            material.alpha_mode = AlphaMode::Blend;
            material.perceptual_roughness = 0.86;
            material.double_sided = true;
            material.cull_mode = None;
        }
        MaterialSlot::Hair => {
            material.base_color = srgb(effective_hair_color(params));
            if let Some(tex) = textures.hair.clone() {
                material.base_color_texture = Some(tex);
                material.alpha_mode = AlphaMode::Mask(0.32);
                material.perceptual_roughness = 0.62;
            } else {
                material.perceptual_roughness = 0.64;
            }
            material.double_sided = true;
            material.cull_mode = None;
        }
        MaterialSlot::TopCloth => {
            if let Some(tex) = textures.top.clone() {
                material.base_color_texture = Some(tex);
                material.base_color = if outfit.top_pattern == ClothPattern::Solid {
                    srgb(outfit.top_primary_color)
                } else {
                    Color::WHITE
                };
            } else {
                material.base_color = srgb(outfit.top_primary_color);
            }
            material.double_sided = true;
            material.cull_mode = None;
        }
        MaterialSlot::BottomCloth => {
            material.base_color = srgb(outfit.bottom_color);
            material.base_color_texture = textures.bottom.clone();
            material.double_sided = true;
            material.cull_mode = None;
        }
        MaterialSlot::Shoes => {
            material.base_color = srgb(outfit.shoe_color);
            material.base_color_texture = textures.shoes.clone();
            material.perceptual_roughness = 0.52;
        }
        MaterialSlot::Hat => {
            material.base_color = srgb(outfit.hat_color);
            material.base_color_texture = textures.hat.clone();
            material.double_sided = true;
            material.cull_mode = None;
        }
        MaterialSlot::Accessory => {
            material.base_color = Color::srgb(0.18, 0.17, 0.15);
            material.metallic = 0.35;
            material.perceptual_roughness = 0.55;
            material.double_sided = true;
            material.cull_mode = None;
        }
        MaterialSlot::EyewearFrame(_) | MaterialSlot::EyewearLens(_)
        | MaterialSlot::MaskCloth(_) | MaterialSlot::MaskElastic => {
            let baked = BakedMaterial::for_face_accessory(slot).expect("face accessory material");
            let [r, g, b, a] = baked.base_color_factor;
            material.base_color = Color::srgba(r, g, b, a);
            material.metallic = baked.metallic_factor;
            material.perceptual_roughness = baked.roughness_factor;
            if baked.alpha_blend {
                material.alpha_mode = AlphaMode::Blend;
            }
            if baked.double_sided {
                material.double_sided = true;
                material.cull_mode = None;
            }
        }
        MaterialSlot::Badge3D(id) => {
            let layer = params.decals.iter().find(|layer| layer.id == *id);
            material.base_color_texture = layer
                .and_then(|layer| layer.asset_id.as_ref())
                .and_then(|id| textures.badges.get(id))
                .cloned();
            let alpha = layer
                .filter(|_| material.base_color_texture.is_some())
                .map_or(0.0, |layer| layer.opacity);
            material.base_color = Color::srgba(1.0, 1.0, 1.0, alpha);
            material.alpha_mode = AlphaMode::Blend;
            material.perceptual_roughness = 0.55;
            material.double_sided = true;
            material.cull_mode = None;
        }
        MaterialSlot::Generic(name) if name == "eye_white" => {
            material.base_color = Color::srgb(0.78, 0.74, 0.70);
            material.perceptual_roughness = 0.25;
            material.double_sided = true;
        }
        MaterialSlot::Generic(name) if name == "lips" => {
            let [r, g, b] = params.profile.skin_tone;
            material.base_color = srgb([r * 0.76 + 0.08, g * 0.62 + 0.04, b * 0.63 + 0.035]);
            material.perceptual_roughness = 0.58;
            material.double_sided = true;
        }
        MaterialSlot::Generic(name) if name == "wardrobe_trim" => {
            material.base_color = srgb(outfit.top_secondary_color);
            material.double_sided = true;
        }
        MaterialSlot::Generic(_) => {
            material.base_color = Color::srgb(0.55, 0.58, 0.64);
        }
    }
    material
}

fn to_neutral_hair_luma(src: &RgbaImage) -> RgbaImage {
    let mut out = src.clone();
    for p in out.pixels_mut() {
        if p[3] == 0 {
            continue;
        }
        let luma = (p[0] as f32 * 0.299 + p[1] as f32 * 0.587 + p[2] as f32 * 0.114) / 255.0;
        let v = to_u8((0.42 + luma * 0.95).clamp(0.22, 1.0));
        p[0] = v;
        p[1] = v;
        p[2] = v;
    }
    out
}

fn to_neutral_fabric_luma(src: &RgbaImage) -> RgbaImage {
    let mut out = src.clone();
    for p in out.pixels_mut() {
        let luma = (p[0] as f32 * 0.299 + p[1] as f32 * 0.587 + p[2] as f32 * 0.114) / 255.0;
        let v = to_u8((0.36 + luma * 0.92).clamp(0.18, 1.0));
        p[0] = v;
        p[1] = v;
        p[2] = v;
    }
    out
}

fn multiply_rgb(src: &RgbaImage, mul: [f32; 3]) -> RgbaImage {
    let mut out = src.clone();
    for p in out.pixels_mut() {
        p[0] = to_u8((p[0] as f32 / 255.0) * mul[0]);
        p[1] = to_u8((p[1] as f32 / 255.0) * mul[1]);
        p[2] = to_u8((p[2] as f32 / 255.0) * mul[2]);
    }
    out
}

fn colorize_hair(src: &RgbaImage, target: [f32; 3]) -> RgbaImage {
    let mut out = src.clone();
    for p in out.pixels_mut() {
        if p[3] == 0 {
            continue;
        }
        let luma = (p[0] as f32 * 0.299 + p[1] as f32 * 0.587 + p[2] as f32 * 0.114) / 255.0;
        let shade = (0.38 + luma * 1.35).clamp(0.18, 1.35);
        p[0] = to_u8(target[0] * shade);
        p[1] = to_u8(target[1] * shade);
        p[2] = to_u8(target[2] * shade);
    }
    out
}

fn colorize_fabric(src: &RgbaImage, target: [f32; 3]) -> RgbaImage {
    let mut out = src.clone();
    for p in out.pixels_mut() {
        let luma = (p[0] as f32 * 0.299 + p[1] as f32 * 0.587 + p[2] as f32 * 0.114) / 255.0;
        let shade = (0.30 + luma * 1.15).clamp(0.12, 1.28);
        p[0] = to_u8(target[0] * shade);
        p[1] = to_u8(target[1] * shade);
        p[2] = to_u8(target[2] * shade);
    }
    out
}

fn blend_pattern_with_folds(folds: &RgbaImage, pattern: &RgbaImage) -> RgbaImage {
    let (fw, fh) = folds.dimensions();
    let (pw, ph) = pattern.dimensions();
    let mut out = RgbaImage::new(fw, fh);
    for y in 0..fh {
        let py = (y * ph / fh.max(1)).min(ph.saturating_sub(1));
        for x in 0..fw {
            let px = (x * pw / fw.max(1)).min(pw.saturating_sub(1));
            let f = folds.get_pixel(x, y);
            let pat = pattern.get_pixel(px, py);
            let luma = (f[0] as f32 * 0.299 + f[1] as f32 * 0.587 + f[2] as f32 * 0.114) / 255.0;
            let shade = (0.45 + luma * 0.90).clamp(0.25, 1.25);
            out.put_pixel(
                x,
                y,
                image::Rgba([
                    to_u8((pat[0] as f32 / 255.0) * shade),
                    to_u8((pat[1] as f32 / 255.0) * shade),
                    to_u8((pat[2] as f32 / 255.0) * shade),
                    f[3],
                ]),
            );
        }
    }
    out
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0).max(1.0e-5)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn to_u8(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn srgb(color: [f32; 3]) -> Color {
    let [r, g, b] = color.map(|v| v.clamp(0.0, 1.0));
    Color::srgb(r, g, b)
}

#[allow(dead_code)]
fn _gender_check(_g: Gender) {}
