//! Phase 5 export contract tests.
//!
//! Both generator shapes required by the architecture must round-trip:
//! a fully rigged Human (baked logo textures + selected clips) and a
//! static `skeleton: None` fixture for future Building/Prop generators.

use std::collections::HashMap;
use std::path::Path;

use gltf::mesh::Semantic;
use gltf::Gltf;
use hf_core::{embed_image_bytes, DecalMode, DecalZone, GeneratorKind, HumanParams, LogoDecal};
use hf_export::{
    convert_glb, find_blender, write_glb, BakedMaterial, BakedTextureSet, ExportError,
    ExportFormat, GLB_MAGIC,
};
use hf_mesh::{build_human_model, BuiltModel, MaterialSlot, SubMesh, Vertex};
use hf_texture::{LogoCache, TextureBaker};
use image::{codecs::png::PngEncoder, ExtendedColorType, ImageEncoder};

fn logo_bytes() -> Vec<u8> {
    let mut bytes = Vec::new();
    let pixels: Vec<_> = (0..24).flat_map(|_| [255_u8, 24, 195, 224]).collect();
    PngEncoder::new(&mut bytes)
        .write_image(&pixels, 6, 4, ExtendedColorType::Rgba8)
        .expect("test PNG encodes");
    bytes
}

/// Checks the GLB container itself and re-parses the document strictly.
fn assert_valid_glb(bytes: &[u8]) -> Gltf {
    assert!(bytes.starts_with(&GLB_MAGIC), "GLB must start with glTF");
    let version = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
    let total = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
    assert_eq!(version, 2);
    assert_eq!(total as usize, bytes.len(), "header length must match file");

    let json_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    assert_eq!(&bytes[16..20], b"JSON");
    assert_eq!(json_len % 4, 0, "JSON chunk must be 4-byte padded");

    let bin_header = 12 + 8 + json_len;
    let bin_len =
        u32::from_le_bytes(bytes[bin_header..bin_header + 4].try_into().unwrap()) as usize;
    assert_eq!(&bytes[bin_header + 4..bin_header + 8], b"BIN\0");
    assert_eq!(bin_len % 4, 0, "BIN chunk must be 4-byte padded");
    assert_eq!(bin_header + 8 + bin_len, bytes.len());

    let gltf = Gltf::from_slice(bytes).expect("exported GLB parses via gltf::Gltf");
    let json: serde_json::Value =
        serde_json::from_slice(&bytes[20..20 + json_len]).expect("JSON chunk is valid JSON");
    for view in json["bufferViews"].as_array().expect("bufferViews exist") {
        assert_eq!(
            view["byteOffset"].as_u64().unwrap_or(0) % 4,
            0,
            "every bufferView must stay 4-byte aligned"
        );
    }
    gltf
}

#[test]
fn eyewear_lens_opacity_is_preserved_in_glb() {
    use hf_core::EyewearStyle;

    for (style, expected_alpha) in [(EyewearStyle::White, 0.12), (EyewearStyle::Sunglasses, 0.94)] {
        let mut params = HumanParams::default();
        params.wardrobe.accessories.push(style.id().to_owned());
        let model = build_human_model(&params).unwrap();
        let bytes = write_glb(&model, &BakedTextureSet::new(), &[]).unwrap();
        let document = assert_valid_glb(&bytes);
        let lenses: Vec<_> = document.materials()
            .filter(|material| material.alpha_mode() == gltf::material::AlphaMode::Blend)
            .collect();
        assert_eq!(lenses.len(), 1);
        assert!((lenses[0].pbr_metallic_roughness().base_color_factor()[3] - expected_alpha).abs() < 1e-6);
    }
}

#[test]
fn masks_export_as_opaque_cloth_with_their_own_materials() {
    use hf_core::MaskStyle;

    for (style, expected, triangles) in [
        (MaskStyle::Medical, [0.48, 0.79, 0.74], 84),
        (MaskStyle::Tactical, [0.13, 0.14, 0.15], 192),
    ] {
        let mut params = HumanParams::default();
        params.wardrobe.accessories.push(style.id().into());
        let model = build_human_model(&params).unwrap();
        let parts: Vec<_> = model.submeshes.iter().filter(|part| !part.indices.is_empty()).collect();
        let index = parts.iter().position(|part| part.material_slot == MaterialSlot::MaskCloth(style)).unwrap();
        let bytes = write_glb(&model, &BakedTextureSet::new(), &[]).unwrap();
        let gltf = assert_valid_glb(&bytes);
        let mask = gltf.meshes().next().unwrap().primitives().nth(index).unwrap();
        let material = mask.material();
        assert_eq!(mask.indices().unwrap().count(), triangles * 3);
        assert_eq!(material.alpha_mode(), gltf::material::AlphaMode::Opaque);
        assert!(material.double_sided());
        let [r, g, b, _] = material.pbr_metallic_roughness().base_color_factor();
        for (linear, srgb) in [r, g, b].into_iter().zip(expected) {
            let encoded = 1.055 * linear.powf(1.0 / 2.4) - 0.055;
            assert!((encoded - srgb).abs() < 1e-5);
        }
    }
}

#[test]
fn rigged_human_exports_logo_textures_skin_and_animations() {
    let mut params = HumanParams::default();
    params.wardrobe.top_id = "tactical_shirt".into();
    params.wardrobe.bottom_id = "tactical_pants".into();
    params.wardrobe.shoe_id = "combat_boots".into();
    params.wardrobe.hat_id = "beret_tni".into();

    let mut assets = HashMap::new();
    let asset = embed_image_bytes(&mut assets, "mark.png", &logo_bytes()).expect("fixture");
    params.decals = vec![
        LogoDecal {
            id: 1,
            label: "Korpri".into(),
            asset_id: Some(asset.asset_id.clone()),
            target_zone: DecalZone::ChestLeft,
            mode: DecalMode::BakedTexture,
            ..LogoDecal::default()
        },
        LogoDecal {
            id: 2,
            label: "Patch".into(),
            asset_id: Some(asset.asset_id.clone()),
            target_zone: DecalZone::SleeveLeft,
            mode: DecalMode::BadgeMesh3D,
            ..LogoDecal::default()
        },
    ];

    let model = build_human_model(&params).expect("dressed human builds");
    model.validate().expect("model is structurally valid");

    // Bake the atlas set exactly like the running application does.
    let mut logos = LogoCache::default();
    let mut baker = TextureBaker::default();
    let baked = baker
        .bake(&params.wardrobe, &params.decals, &assets, &mut logos)
        .expect("atlas bakes");
    let badge_albedo = logos.image(&asset).expect("embedded logo decodes").clone();

    let mut textures = BakedTextureSet::new();
    textures.insert(
        MaterialSlot::TopCloth,
        BakedMaterial::opaque([0.9, 0.9, 0.9]).with_albedo(baked.top_cloth.clone()),
    );
    textures.insert(
        MaterialSlot::Hat,
        BakedMaterial::opaque([0.2, 0.3, 0.14]).with_albedo(baked.hat.clone()),
    );
    for slot in model
        .submeshes
        .iter()
        .filter(|mesh| !mesh.vertices.is_empty() && !mesh.indices.is_empty())
        .map(|mesh| mesh.material_slot.clone())
    {
        textures.entry(slot.clone()).or_insert_with(|| match &slot {
            MaterialSlot::Badge3D(_) => BakedMaterial::opaque([1.0, 1.0, 1.0])
                .blended()
                .with_albedo(badge_albedo.clone()),
            MaterialSlot::Skin => BakedMaterial::opaque([0.82, 0.64, 0.50]),
            MaterialSlot::Hair => BakedMaterial::opaque([0.12, 0.08, 0.06]),
            _ => BakedMaterial::opaque([0.5, 0.52, 0.55]),
        });
    }

    let clips: Vec<_> = model
        .animations
        .iter()
        .filter(|clip| clip.name == "Walk" || clip.name == "Idle")
        .collect();
    assert_eq!(clips.len(), 2, "builtin rig must provide Walk and Idle");

    let bytes = write_glb(&model, &textures, &clips).expect("rigged GLB writes");
    let gltf = assert_valid_glb(&bytes);

    // Skin: 66 Mixamo joints with real inverse bind matrices.
    let skins: Vec<_> = gltf.skins().collect();
    assert_eq!(skins.len(), 1);
    assert_eq!(skins[0].joints().len(), hf_rig::BONE_COUNT);
    assert!(skins[0].inverse_bind_matrices().is_some());

    // Animations: exactly the selected clips, named after their source.
    let animations: Vec<_> = gltf.animations().collect();
    assert_eq!(animations.len(), 2);
    assert!(animations.iter().any(|clip| clip.name() == Some("Walk")));
    assert!(animations.iter().any(|clip| clip.name() == Some("Idle")));

    // Embedded albedo images: top cloth + hat + badge logo.
    assert!(gltf.images().count() >= 3);
    let unique_slots: std::collections::HashSet<MaterialSlot> = model
        .submeshes
        .iter()
        .filter(|mesh| !mesh.vertices.is_empty() && !mesh.indices.is_empty())
        .map(|mesh| mesh.material_slot.clone())
        .collect();
    assert_eq!(gltf.materials().count(), unique_slots.len());

    // One mesh, one primitive per drawable submesh, all fully skinned.
    assert_eq!(gltf.meshes().count(), 1);
    let primitives: Vec<_> = gltf.meshes().next().unwrap().primitives().collect();
    let drawable = model
        .submeshes
        .iter()
        .filter(|mesh| !mesh.vertices.is_empty() && !mesh.indices.is_empty())
        .count();
    assert_eq!(primitives.len(), drawable);
    for primitive in &primitives {
        assert!(primitive
            .attributes()
            .any(|(s, _)| s == Semantic::Positions));
        assert!(primitive.attributes().any(|(s, _)| s == Semantic::Normals));
        assert!(primitive
            .attributes()
            .any(|(s, _)| s == Semantic::TexCoords(0)));
        assert!(primitive
            .attributes()
            .any(|(s, _)| s == Semantic::Joints(0)));
        assert!(primitive
            .attributes()
            .any(|(s, _)| s == Semantic::Weights(0)));
    }

    // Round-tripped geometry matches the source submesh exactly.
    let blob = gltf.blob.as_deref();
    let reader = primitives[0].reader(|_| blob);
    let positions: Vec<[f32; 3]> = reader.read_positions().expect("positions").collect();
    let first = model
        .submeshes
        .iter()
        .find(|mesh| !mesh.vertices.is_empty() && !mesh.indices.is_empty())
        .unwrap();
    assert_eq!(positions.len(), first.vertices.len());
    assert_eq!(positions[0], first.vertices[0].position);

    // Bone nodes keep Mixamo names (including fingers and toes) so Mixamo/Blender/Unity/Unreal import cleanly.
    assert!(gltf.nodes().any(|node| node.name() == Some("mixamorig:Hips")));
    assert!(gltf.nodes().any(|node| node.name() == Some("mixamorig:Head")));
    assert!(gltf
        .nodes()
        .any(|node| node.name() == Some("mixamorig:LeftHandIndex1")));
    assert!(gltf
        .nodes()
        .any(|node| node.name() == Some("mixamorig:LeftToe1")));
}

#[test]
fn static_model_exports_without_skin_or_animations() {
    let wall = SubMesh {
        name: "building_wall".into(),
        material_slot: MaterialSlot::Generic("building_wall".into()),
        vertices: vec![
            Vertex::new(
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 1.0],
                [0.0, 0.0],
                [0, 0, 0, 0],
                [1.0, 0.0, 0.0, 0.0],
            ),
            Vertex::new(
                [1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0],
                [1.0, 0.0],
                [0, 0, 0, 0],
                [1.0, 0.0, 0.0, 0.0],
            ),
            Vertex::new(
                [1.0, 1.0, 0.0],
                [0.0, 0.0, 1.0],
                [1.0, 1.0],
                [0, 0, 0, 0],
                [1.0, 0.0, 0.0, 0.0],
            ),
            Vertex::new(
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 1.0],
                [0.0, 1.0],
                [0, 0, 0, 0],
                [1.0, 0.0, 0.0, 0.0],
            ),
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
    };
    let model = BuiltModel::new(GeneratorKind::Human, None, vec![wall], Vec::new());
    let mut textures = BakedTextureSet::new();
    textures.insert(
        MaterialSlot::Generic("building_wall".into()),
        BakedMaterial::opaque([0.72, 0.66, 0.47]),
    );

    let bytes = write_glb(&model, &textures, &[]).expect("static GLB writes");
    let gltf = assert_valid_glb(&bytes);

    assert_eq!(gltf.skins().count(), 0, "static models carry no skin");
    assert_eq!(gltf.animations().count(), 0);
    assert_eq!(gltf.images().count(), 0);
    assert_eq!(gltf.materials().count(), 1);
    assert_eq!(gltf.nodes().count(), 1, "only the mesh node exists");
    assert!(gltf.nodes().next().unwrap().skin().is_none());

    let primitive = gltf.meshes().next().unwrap().primitives().next().unwrap();
    assert!(primitive
        .attributes()
        .any(|(s, _)| s == Semantic::Positions));
    assert!(!primitive
        .attributes()
        .any(|(s, _)| s == Semantic::Joints(0)));
    assert!(!primitive
        .attributes()
        .any(|(s, _)| s == Semantic::Weights(0)));

    // The PBR base color is stored in linear space.
    let material = primitive.material();
    let factor = material.pbr_metallic_roughness().base_color_factor();
    let srgb = [0.72_f32, 0.66, 0.47];
    for channel in 0..3 {
        let expected = if srgb[channel] <= 0.04045 {
            srgb[channel] / 12.92
        } else {
            ((srgb[channel] + 0.055) / 1.055).powf(2.4)
        };
        assert!((factor[channel] - expected).abs() < 1.0e-4);
    }
}

#[test]
fn blender_bridge_reports_structured_errors_instead_of_panicking() {
    // A missing converter script fails deterministically before Blender runs.
    let result = convert_glb(
        &[0_u8; 8],
        Path::new("Z:/definitely/missing/out.fbx"),
        ExportFormat::Fbx,
        None,
        Path::new("Z:/definitely/missing/blender_convert.py"),
    );
    assert!(matches!(result, Err(ExportError::ScriptMissing(_))));

    // The native GLB format bypasses the bridge entirely.
    let result = convert_glb(
        &[0_u8; 8],
        Path::new("out.glb"),
        ExportFormat::Glb,
        None,
        Path::new("Z:/no/script.py"),
    );
    assert!(result.is_ok());

    // Detection never panics; it either finds Blender or reports clearly.
    let result = find_blender(Some(Path::new("Z:/no/blender/here/blender.exe")));
    assert!(result.is_ok() || matches!(result, Err(ExportError::BlenderNotFound { .. })));
}

/// Full round trip through the real Blender headless bridge.
///
/// Ignored in the default gate because it requires a local Blender install
/// and takes tens of seconds; run explicitly with `--ignored` when available.
#[test]
#[ignore = "requires a local Blender installation"]
fn blender_bridge_converts_real_rigged_glb_to_fbx_and_blend() {
    let mut params = HumanParams::default();
    params.wardrobe.top_id = "tactical_shirt".into();
    params.wardrobe.hat_id = "beret_tni".into();
    let mut assets = HashMap::new();
    let asset = embed_image_bytes(&mut assets, "mark.png", &logo_bytes()).expect("fixture");
    params.decals = vec![LogoDecal {
        id: 1,
        label: "Korpri".into(),
        asset_id: Some(asset.asset_id.clone()),
        target_zone: DecalZone::ChestLeft,
        ..LogoDecal::default()
    }];
    let model = build_human_model(&params).expect("model builds");

    let mut logos = LogoCache::default();
    let mut baker = TextureBaker::default();
    let baked = baker
        .bake(&params.wardrobe, &params.decals, &assets, &mut logos)
        .expect("atlas bakes");
    let mut textures = BakedTextureSet::new();
    for slot in model
        .submeshes
        .iter()
        .filter(|mesh| !mesh.vertices.is_empty() && !mesh.indices.is_empty())
        .map(|mesh| mesh.material_slot.clone())
    {
        let material = match &slot {
            MaterialSlot::TopCloth => {
                BakedMaterial::opaque([0.9, 0.9, 0.9]).with_albedo(baked.top_cloth.clone())
            }
            MaterialSlot::Hat => {
                BakedMaterial::opaque([0.2, 0.3, 0.14]).with_albedo(baked.hat.clone())
            }
            _ => BakedMaterial::opaque([0.55, 0.58, 0.64]),
        };
        textures.insert(slot, material);
    }

    let clips: Vec<_> = model
        .animations
        .iter()
        .filter(|clip| clip.name == "Walk")
        .collect();
    let glb = write_glb(&model, &textures, &clips).expect("rigged GLB writes");
    let script = hf_core::assets_dir()
        .join("scripts")
        .join("blender_convert.py");

    for format in [ExportFormat::Fbx, ExportFormat::Blend] {
        let output = std::env::temp_dir().join(format!(
            "humanforge_bridge_test_{}.{}",
            std::process::id(),
            format.extension()
        ));
        convert_glb(&glb, &output, format, None, &script)
            .unwrap_or_else(|error| panic!("{format:?} conversion failed: {error}"));
        let metadata = std::fs::metadata(&output)
            .unwrap_or_else(|error| panic!("{format:?} output missing: {error}"));
        assert!(
            metadata.len() > 1000,
            "{format:?} output is suspiciously small"
        );
        let _ = std::fs::remove_file(&output);
    }
}
