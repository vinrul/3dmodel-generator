use std::collections::HashMap;

use hf_core::{embed_image_bytes, DecalZone, LogoDecal, WardrobeParams};
use hf_texture::{LogoCache, TextureBaker, ATLAS_SIZE};
use image::{codecs::png::PngEncoder, ExtendedColorType, ImageEncoder, RgbaImage};

fn logo_bytes() -> Vec<u8> {
    let mut bytes = Vec::new();
    let pixels: Vec<_> = (0..24).flat_map(|_| [255_u8, 24, 195, 224]).collect();
    PngEncoder::new(&mut bytes)
        .write_image(&pixels, 6, 4, ExtendedColorType::Rgba8)
        .expect("test PNG encodes");
    bytes
}

#[test]
fn embedded_png_changes_only_its_requested_atlas_zone() {
    let zones = [
        DecalZone::ChestLeft,
        DecalZone::ChestRight,
        DecalZone::BackCenter,
        DecalZone::SleeveLeft,
        DecalZone::SleeveRight,
        DecalZone::HatFront,
    ];
    let mut assets = HashMap::new();
    let asset =
        embed_image_bytes(&mut assets, "mark.png", &logo_bytes()).expect("embedded fixture");
    let mut logos = LogoCache::default();
    let mut baker = TextureBaker::default();
    let outfit = WardrobeParams::default();
    let bare = baker
        .bake(&outfit, &[], &assets, &mut logos)
        .expect("base atlas");
    for zone in zones {
        for (x, y) in [(0.0, 0.0), (0.94, -0.91)] {
            let layer = LogoDecal {
                asset_id: Some(asset.asset_id.clone()),
                target_zone: zone,
                offset_x: x,
                offset_y: y,
                rotation_deg: 47.0,
                scale: 1.35,
                opacity: 0.76,
                ..LogoDecal::default()
            };
            let baked = baker
                .bake(&outfit, &[layer], &assets, &mut logos)
                .expect("bake embedded PNG");
            let (texture, base): (&RgbaImage, &RgbaImage) = if zone == DecalZone::HatFront {
                assert_eq!(baked.top_cloth, bare.top_cloth);
                (&baked.hat, &bare.hat)
            } else {
                assert_eq!(baked.hat, bare.hat);
                (&baked.top_cloth, &bare.top_cloth)
            };
            assert_eq!(texture.dimensions(), (ATLAS_SIZE, ATLAS_SIZE));
            let [l, t, r, b] = zone
                .uv_rect()
                .map(|v| (v * ATLAS_SIZE as f32).round() as u32);
            let mut changed = 0;
            for (px, py, pixel) in texture.enumerate_pixels() {
                if pixel != base.get_pixel(px, py) {
                    assert!(
                        (l..r).contains(&px) && (t..b).contains(&py),
                        "{zone:?} wrote outside zone at {px},{py}"
                    );
                    changed += 1;
                }
            }
            assert!(changed > 100, "{zone:?} was not painted");
        }
    }
}
