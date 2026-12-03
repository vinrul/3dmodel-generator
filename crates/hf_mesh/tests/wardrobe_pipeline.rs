use glam::Vec3;
use hf_core::{builtin_presets, DecalMode, DecalZone, HumanParams, LogoDecal};
use hf_mesh::glb_loader::{TemplateCatalog, TemplateCategory};
use hf_mesh::{build_human_model, build_human_with_templates, BuiltModel, MaterialSlot, SubMesh};
use std::fs;
use std::path::{Path, PathBuf};

fn part(model: &BuiltModel, slot: MaterialSlot) -> &SubMesh {
    model
        .submeshes
        .iter()
        .find(|mesh| mesh.material_slot == slot)
        .expect("material part exists")
}

#[test]
fn all_procedural_items_are_fitted_and_institution_outfits_remove_covered_skin() {
    let mut base = HumanParams::default();
    base.wardrobe.top_id = "none".into();
    base.wardrobe.bottom_id = "none".into();
    base.wardrobe.shoe_id = "none".into();
    let bare = build_human_model(&base).expect("unclothed model");
    let all_skin = part(&bare, MaterialSlot::Skin).triangle_count();
    for preset in builtin_presets().expect("built-in presets") {
        let mut params = base.clone();
        preset.apply_to(&mut params);
        let outfit = build_human_model(&params).expect("institution builds");
        outfit.validate().expect("valid skinned wardrobe");
        let removed = all_skin - part(&outfit, MaterialSlot::Skin).triangle_count();
        let shell_triangles: usize = [
            MaterialSlot::TopCloth,
            MaterialSlot::BottomCloth,
            MaterialSlot::Shoes,
        ]
        .into_iter()
        .map(|slot| part(&outfit, slot).triangle_count())
        .sum();
        assert_eq!(
            removed, shell_triangles,
            "each generated shell face replaces its covered body face"
        );
        for slot in [
            MaterialSlot::TopCloth,
            MaterialSlot::BottomCloth,
            MaterialSlot::Shoes,
        ] {
            let mesh = part(&outfit, slot);
            assert!(mesh.triangle_count() > 24);
            assert!(mesh
                .vertices
                .iter()
                .all(|vertex| vertex.uv.into_iter().all(|v| (0.0..=1.0).contains(&v))));
        }
    }
    for (items, slot) in [
        (
            &[
                "tshirt",
                "shirt_short",
                "shirt_long",
                "tactical_shirt",
                "jacket_formal",
                "batik_korpri",
            ][..],
            MaterialSlot::TopCloth,
        ),
        (
            &[
                "jeans",
                "trousers_formal",
                "tactical_pants",
                "skirt_knee",
                "shorts",
            ][..],
            MaterialSlot::BottomCloth,
        ),
        (
            &["sneakers", "formal_loafers", "combat_boots", "sandals"][..],
            MaterialSlot::Shoes,
        ),
        (
            &["cap", "beret_tni", "peci", "field_hat", "helmet"][..],
            MaterialSlot::Hat,
        ),
        (
            &[
                "glasses_round",
                "belt_tactical",
                "epaulettes",
                "nametag_plate",
            ][..],
            MaterialSlot::Accessory,
        ),
    ] {
        for id in items {
            let mut params = HumanParams::default();
            match slot {
                MaterialSlot::TopCloth => params.wardrobe.top_id = (*id).into(),
                MaterialSlot::BottomCloth => params.wardrobe.bottom_id = (*id).into(),
                MaterialSlot::Shoes => params.wardrobe.shoe_id = (*id).into(),
                MaterialSlot::Hat => params.wardrobe.hat_id = (*id).into(),
                _ => params.wardrobe.accessories.push((*id).into()),
            }
            let model = build_human_model(&params).expect("item builds");
            assert!(part(&model, slot.clone()).triangle_count() >= 2, "{id}");
        }
    }
}

#[test]
fn top_uv_covers_the_five_zones_and_hat_badge_stays_with_head() {
    let mut params = HumanParams::default();
    params.wardrobe.top_id = "tactical_shirt".into();
    params.wardrobe.hat_id = "cap".into();
    let zones = [
        DecalZone::ChestLeft,
        DecalZone::ChestRight,
        DecalZone::BackCenter,
        DecalZone::SleeveLeft,
        DecalZone::SleeveRight,
        DecalZone::HatFront,
    ];
    params.decals = zones
        .into_iter()
        .enumerate()
        .map(|(index, target_zone)| LogoDecal {
            id: index as u64 + 1,
            asset_id: Some("fixture".into()),
            target_zone,
            mode: DecalMode::BadgeMesh3D,
            ..LogoDecal::default()
        })
        .collect();
    let model = build_human_model(&params).expect("badge outfit");
    for (i, bone) in [4, 4, 4, 8, 12, 6].into_iter().enumerate() {
        let badge = part(&model, MaterialSlot::Badge3D(i as u64 + 1));
        assert!(badge.vertices.iter().all(|v| v.joints[0] == bone));
    }
}

struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn fixture() -> Fixture {
    let folder = std::env::temp_dir().join(format!("hf_phase4_glb_{}", std::process::id()));
    fs::create_dir_all(folder.join("hat")).expect("test directory");
    Fixture(folder)
}

fn triangle_glb(path: &Path) {
    let mut binary = Vec::new();
    for value in [
        0.0_f32, 0.0, 0.0, 0.1, 0.0, 0.0, 0.0, 0.1, 0.0, 0.3, 0.25, 0.7, 0.25, 0.5, 0.65,
    ] {
        binary.extend(value.to_le_bytes());
    }
    let json = serde_json::json!({
        "asset":{"version":"2.0"}, "scene":0, "scenes":[{"nodes":[0]}],
        "nodes":[{"mesh":0}], "meshes":[{"primitives":[{"attributes":{"POSITION":0,"TEXCOORD_0":1}}]}],
        "buffers":[{"byteLength":binary.len()}],
        "bufferViews":[{"buffer":0,"byteOffset":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":24}],
        "accessors":[
            {"bufferView":0,"componentType":5126,"type":"VEC3","min":[0.0,0.0,0.0],"max":[0.1,0.1,0.0],"count":3},
            {"bufferView":1,"componentType":5126,"type":"VEC2","count":3}
        ]
    });
    let mut data = serde_json::to_vec(&json).expect("fixture JSON");
    while !data.len().is_multiple_of(4) {
        data.push(b' ');
    }
    let mut blob = b"glTF".to_vec();
    blob.extend(2_u32.to_le_bytes());
    blob.extend(((28 + data.len() + binary.len()) as u32).to_le_bytes());
    blob.extend((data.len() as u32).to_le_bytes());
    blob.extend(b"JSON");
    blob.extend(&data);
    blob.extend((binary.len() as u32).to_le_bytes());
    blob.extend(b"BIN\0");
    blob.extend(binary);
    fs::write(path, blob).expect("valid GLB fixture");
}

#[test]
fn glb_catalog_loads_valid_pairs_and_falls_back_from_broken_files() {
    let root = fixture();
    assert!(TemplateCatalog::scan(&root.0.join("missing"))
        .entries
        .is_empty());
    let dir = root.0.join("hat");
    triangle_glb(&dir.join("custom.glb"));
    let metadata = |id: &str| {
        serde_json::json!({
            "id":id,"display_name":"Test hat","category":"hat","attach_mode":"rigid_bone",
            "anchor_bone":"Head","reference_height_m":1.74,"material_slot":"Hat","supports_decal_zones":["HatFront"]
        })
    };
    fs::write(dir.join("custom.meta.json"), metadata("custom").to_string()).expect("metadata");
    fs::write(dir.join("cap.glb"), b"bad GLB").expect("invalid GLB");
    fs::write(dir.join("cap.meta.json"), metadata("cap").to_string())
        .expect("invalid pair metadata");
    let catalog = TemplateCatalog::scan(&root.0);
    assert!(catalog.get(TemplateCategory::Hat, "custom").is_some());
    assert_eq!(catalog.warnings.len(), 1);
    let mut params = HumanParams::default();
    params.wardrobe.hat_id = "custom".into();
    let model = build_human_with_templates(&params, &catalog).expect("fit external hat");
    let hat = part(&model, MaterialSlot::Hat);
    assert_eq!(hat.triangle_count(), 1);
    assert_eq!(hat.vertices[0].uv, [0.3, 0.25]);
    assert_eq!(hat.vertices[0].joints[0], 6);
    let head = model.skeleton.as_ref().expect("rig").rest_positions()[6];
    assert!(Vec3::from_array(hat.vertices[0].position).abs_diff_eq(head, 1.0e-6));
    params.wardrobe.hat_id = "cap".into();
    let model = build_human_with_templates(&params, &catalog).expect("procedural fallback");
    assert!(part(&model, MaterialSlot::Hat).triangle_count() > 20);
}
