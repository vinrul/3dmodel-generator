use hf_core::{DecalMode, DecalZone, Gender, HumanParams, LogoDecal};
use hf_mesh::{build_human_model, MaterialSlot};
use hf_rig::BONE_COUNT;

#[test]
fn makehuman_builds_valid_66_bone_mixamo_model_across_ages_and_genders() {
    let mut heights = Vec::new();
    for age in [2.0, 12.0, 30.0, 80.0] {
        for gender in [Gender::Male, Gender::Female] {
            let mut params = HumanParams::default();
            params.profile.age = age;
            params.profile.gender = gender;
            params.hair.style_preset = if gender == Gender::Female {
                "ponytail".to_owned()
            } else {
                "short_neat".to_owned()
            };
            let model = build_human_model(&params).expect("MakeHuman build succeeds");
            model.validate().expect("model validation");

            let skel = model.skeleton.as_ref().expect("Mixamo skeleton present");
            assert_eq!(skel.bone_count(), BONE_COUNT);
            assert_eq!(skel.bones[1].name, "mixamorig:Hips");
            assert_eq!(skel.bones[14].name, "mixamorig:LeftHandThumb1");
            assert_eq!(skel.bones[47].name, "mixamorig:RightHandPinky3");
            assert_eq!(skel.bones[51].name, "mixamorig:LeftToeBase");
            assert_eq!(skel.bones[56].name, "mixamorig:LeftToe5");
            assert_eq!(skel.bones[65].name, "mixamorig:RightToe5");
            skel.validate().expect("skeleton validation");

            let skin = model
                .submeshes
                .iter()
                .find(|s| s.material_slot == MaterialSlot::Skin)
                .expect("Skin submesh");
            assert!(skin.triangle_count() > 5_000, "realistic MakeHuman body");

            let has_eyes = model
                .submeshes
                .iter()
                .any(|s| s.material_slot == MaterialSlot::Eyes);
            let has_hair = model
                .submeshes
                .iter()
                .any(|s| s.material_slot == MaterialSlot::Hair);
            assert!(has_eyes, "MakeHuman eyes present");
            assert!(has_hair, "MakeHuman hair present");

            let max_y = skel.rest_positions()[hf_rig::skeleton::BONE_HEAD_TOP_END].y;
            if gender == Gender::Male {
                heights.push((age, max_y));
            }
        }
    }
    // Toddler age 2 must be clearly shorter than adult age 30
    assert!(
        heights[0].1 < 1.15 && heights[2].1 > 1.50,
        "unexpected heights: {heights:?}"
    );
}

#[test]
fn makehuman_nose_mancung_vs_pesek_and_custom_logo_decal_work() {
    let mut mancung = HumanParams::default();
    mancung.face.nose_preset = "mancung_sharp".to_owned();
    mancung.face.nose_bridge = 0.8;
    let m1 = build_human_model(&mancung).expect("mancung");

    let mut pesek = HumanParams::default();
    pesek.face.nose_preset = "pesek_flat".to_owned();
    pesek.face.nose_bridge = -0.8;
    let m2 = build_human_model(&pesek).expect("pesek");

    let max_z = |m: &hf_mesh::BuiltModel| {
        m.submeshes
            .iter()
            .find(|s| s.material_slot == MaterialSlot::Skin)
            .unwrap()
            .vertices
            .iter()
            .filter(|v| v.position[1] > 1.35 && v.position[0].abs() < 0.03)
            .map(|v| v.position[2])
            .fold(f32::NEG_INFINITY, f32::max)
    };
    assert!(
        max_z(&m1) > max_z(&m2) + 0.004,
        "mancung ({}) should protrude more than pesek ({})",
        max_z(&m1),
        max_z(&m2)
    );

    // Verify custom logo projects cleanly onto fitted MakeHuman shirt
    let mut with_logo = HumanParams::default();
    with_logo.wardrobe.hat_id = "fedora".to_owned();
    with_logo.decals.push(LogoDecal {
        id: 7,
        label: "Logo".to_owned(),
        asset_id: Some("asset_1".to_owned()),
        source_path: None,
        target_zone: DecalZone::ChestLeft,
        offset_x: 0.0,
        offset_y: 0.0,
        scale: 1.0,
        rotation_deg: 0.0,
        opacity: 1.0,
        mode: DecalMode::BakedTexture,
        visible: true,
    });
    let m3 = build_human_model(&with_logo).expect("with logo + fedora");
    assert!(m3
        .submeshes
        .iter()
        .any(|s| s.material_slot == MaterialSlot::Badge3D(7)));
    assert!(m3
        .submeshes
        .iter()
        .any(|s| s.material_slot == MaterialSlot::Hat));
}
