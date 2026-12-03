//! Phase 6 release-readiness end-to-end pipeline.
//!
//! Walks the full production path for three representative presets across
//! the supported age curve — a Sipil toddler (age 4), a TNI adult male
//! (age 28) whose custom logo survives a `.hforge.json` save/reload round
//! trip, and an ASN elderly female (age 70) — exporting and re-parsing a
//! valid rigged `.glb` for each.

use std::collections::HashMap;

use gltf::Gltf;
use hf_core::{
    builtin_presets, embed_image_bytes, embedded_asset_bytes, load_project, save_project_atomic,
    DecalMode, DecalZone, EmbeddedAsset, Gender, HumanParams, LogoDecal, ProjectFile,
};
use hf_export::{write_glb, BakedMaterial, BakedTextureSet};
use hf_mesh::{build_human_model, MaterialSlot};
use hf_rig::BONE_COUNT;
use hf_texture::{LogoCache, TextureBaker};
use image::{codecs::png::PngEncoder, ExtendedColorType, ImageEncoder};

/// Solid magenta 6x4 test logo (full opacity by default).
fn logo_bytes() -> Vec<u8> {
    let mut bytes = Vec::new();
    let pixels: Vec<_> = (0..24).flat_map(|_| [255_u8, 24, 195, 255]).collect();
    PngEncoder::new(&mut bytes)
        .write_image(&pixels, 6, 4, ExtendedColorType::Rgba8)
        .expect("test PNG encodes");
    bytes
}

fn preset(id: &str) -> hf_core::InstitutionPreset {
    builtin_presets()
        .expect("builtin presets load")
        .into_iter()
        .find(|preset| preset.id == id)
        .unwrap_or_else(|| panic!("preset '{id}' must exist"))
}

/// Builds, validates, bakes, exports and re-parses one character.
/// Returns the parsed glTF document plus the exported byte size.
fn export_and_validate(
    params: &HumanParams,
    assets: &HashMap<String, EmbeddedAsset>,
) -> (Gltf, usize) {
    let model = build_human_model(params).expect("model builds across the age curve");
    model.validate().expect("model is structurally valid");

    let mut logos = LogoCache::default();
    let mut baker = TextureBaker::default();
    let baked = baker
        .bake(&params.wardrobe, &params.decals, assets, &mut logos)
        .expect("atlas bakes with embedded logos");

    let mut textures = BakedTextureSet::new();
    let mut unique_slots = std::collections::HashSet::new();
    for slot in model
        .submeshes
        .iter()
        .filter(|mesh| !mesh.vertices.is_empty() && !mesh.indices.is_empty())
        .map(|mesh| mesh.material_slot.clone())
    {
        unique_slots.insert(slot.clone());
        let material = match &slot {
            MaterialSlot::TopCloth => {
                BakedMaterial::opaque([0.9, 0.9, 0.9]).with_albedo(baked.top_cloth.clone())
            }
            MaterialSlot::Hat => {
                BakedMaterial::opaque([0.2, 0.3, 0.14]).with_albedo(baked.hat.clone())
            }
            MaterialSlot::Skin => BakedMaterial::opaque([0.82, 0.64, 0.50]),
            MaterialSlot::Hair => BakedMaterial::opaque([0.12, 0.08, 0.06]),
            _ => BakedMaterial::opaque([0.5, 0.52, 0.55]),
        };
        textures.insert(slot, material);
    }

    let clips: Vec<_> = model
        .animations
        .iter()
        .filter(|clip| clip.name == "Walk")
        .collect();
    assert!(!clips.is_empty(), "every rig provides the Walk clip");

    let bytes = write_glb(&model, &textures, &clips).expect("GLB exports");
    let gltf = Gltf::from_slice(&bytes).expect("exported GLB parses via gltf::Gltf");

    // Fully rigged human output, identical contract for every age.
    let skins: Vec<_> = gltf.skins().collect();
    assert_eq!(skins.len(), 1);
    assert_eq!(skins[0].joints().len(), BONE_COUNT);
    let animations: Vec<_> = gltf.animations().collect();
    assert_eq!(animations.len(), 1);
    assert_eq!(animations[0].name(), Some("Walk"));
    assert!(gltf.images().count() >= 1, "baked albedo atlas is embedded");
    assert_eq!(gltf.materials().count(), unique_slots.len());
    (gltf, bytes.len())
}

/// Decodes every embedded image of an exported GLB from its buffer views.
fn embedded_images(gltf: &Gltf) -> Vec<image::RgbaImage> {
    let blob = gltf.blob.as_deref().expect("GLB carries a BIN chunk");
    let mut images = Vec::new();
    for image in gltf.images() {
        if let gltf::image::Source::View { view, .. } = image.source() {
            let bytes = &blob[view.offset()..view.offset() + view.length()];
            if let Ok(decoded) = image::load_from_memory(bytes) {
                images.push(decoded.to_rgba8());
            }
        }
    }
    images
}

/// True when any exported albedo pixel inside the zone is our magenta logo.
fn logo_painted_in_zone(gltf: &Gltf, zone: DecalZone) -> bool {
    let [l, t, r, b] = zone.uv_rect();
    for atlas in embedded_images(gltf) {
        let (width, height) = (atlas.width(), atlas.height());
        let x0 = (l * width as f32).round() as u32;
        let x1 = (r * width as f32).round() as u32;
        let y0 = (t * height as f32).round() as u32;
        let y1 = (b * height as f32).round() as u32;
        for y in y0..y1.min(height) {
            for x in x0..x1.min(width) {
                let pixel = atlas.get_pixel(x, y);
                if pixel.0[0] > 200 && pixel.0[1] < 100 && pixel.0[2] > 150 {
                    return true;
                }
            }
        }
    }
    false
}

#[test]
fn phase6_release_pipeline_sipil_toddel_asn_elderly_tni_logo_round_trip() {
    let empty: HashMap<String, EmbeddedAsset> = HashMap::new();

    // --- Sipil toddler, female, age 4 ------------------------------------
    let mut toddler = HumanParams::default();
    toddler.profile.gender = Gender::Female;
    toddler.profile.age = 4.0;
    preset("sipil_casual").apply_to(&mut toddler);
    toddler.normalize_in_place();
    assert_eq!(toddler.profile.age, 4.0, "age 4 stays inside the rig range");
    let (gltf, size) = export_and_validate(&toddler, &empty);
    drop(gltf);
    assert!(size > 4096, "toddler GLB is not a stub");

    // --- TNI adult male, age 28, embedded logo saved & reloaded ----------
    let logo = logo_bytes();
    let mut assets: HashMap<String, EmbeddedAsset> = HashMap::new();
    let asset = embed_image_bytes(&mut assets, "tni_logo.png", &logo).expect("logo embeds");

    let mut soldier = HumanParams::default();
    soldier.profile.gender = Gender::Male;
    soldier.profile.age = 28.0;
    preset("tni_ad_pdl").apply_to(&mut soldier);
    soldier.decals = vec![LogoDecal {
        id: 1,
        label: "Logo TNI".into(),
        asset_id: Some(asset.asset_id.clone()),
        target_zone: DecalZone::ChestLeft,
        mode: DecalMode::BakedTexture,
        ..LogoDecal::default()
    }];
    soldier.normalize_in_place();

    // Full .hforge.json round trip: the logo must survive on disk.
    let mut project =
        ProjectFile::new("Prajurit TNI AD", hf_core::GeneratorPayload::Human(soldier));
    project.embedded_assets = assets;
    let path = std::env::temp_dir().join(format!("phase6_tni_{}.hforge.json", std::process::id()));
    save_project_atomic(&path, &project).expect("project saves atomically");
    let reloaded = load_project(&path).expect("project reloads");
    let _ = std::fs::remove_file(&path);

    let reloaded_asset = reloaded
        .embedded_assets
        .get(&asset.asset_id)
        .expect("embedded logo survives the round trip");
    assert_eq!(
        embedded_asset_bytes(reloaded_asset).expect("decode"),
        logo,
        "logo bytes are preserved identically"
    );

    let soldier = reloaded.payload.as_human().expect("human payload");
    assert_eq!(soldier.profile.age, 28.0);
    assert_eq!(soldier.wardrobe.preset_id.as_deref(), Some("tni_ad_pdl"));
    let (gltf, size) = export_and_validate(soldier, &reloaded.embedded_assets);
    assert!(size > 4096);
    assert!(
        logo_painted_in_zone(&gltf, DecalZone::ChestLeft),
        "the reloaded logo is composited into the exported uniform atlas"
    );

    // --- ASN elderly female, age 70 --------------------------------------
    let mut elder = HumanParams::default();
    elder.profile.gender = Gender::Female;
    elder.profile.age = 70.0;
    preset("asn_korpri").apply_to(&mut elder);
    elder.normalize_in_place();
    assert_eq!(elder.profile.age, 70.0);
    let (gltf, size) = export_and_validate(&elder, &empty);
    assert_eq!(gltf.nodes().count(), BONE_COUNT + 1, "bones plus mesh node");
    assert!(size > 4096);
}
