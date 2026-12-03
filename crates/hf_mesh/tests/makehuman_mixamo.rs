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

#[test]
fn eyebrow_thickness_and_facial_hair_presets_visibly_affect_mesh() {
    let mut thin = HumanParams::default();
    thin.face.eyebrow_thickness = 0.5;
    let m_thin = build_human_model(&thin).expect("thin eyebrows");

    let mut thick = HumanParams::default();
    thick.face.eyebrow_thickness = 1.5;
    let m_thick = build_human_model(&thick).expect("thick eyebrows");

    let brow_span = |m: &hf_mesh::BuiltModel| {
        let eb = m
            .submeshes
            .iter()
            .find(|s| s.name == "Eyebrows")
            .expect("eyebrows submesh");
        let min_y = eb.vertices.iter().map(|v| v.position[1]).fold(f32::INFINITY, f32::min);
        let max_y = eb.vertices.iter().map(|v| v.position[1]).fold(f32::NEG_INFINITY, f32::max);
        max_y - min_y
    };
    assert!(
        brow_span(&m_thick) > brow_span(&m_thin) * 1.35,
        "thick eyebrow span ({}) must clearly exceed thin ({})",
        brow_span(&m_thick),
        brow_span(&m_thin)
    );

    // None omits facial hair
    let none = build_human_model(&HumanParams::default()).expect("no facial hair");
    assert!(!none.submeshes.iter().any(|s| s.name == "FacialHair"));

    // All 4 facial hair presets produce valid skinned submeshes
    for preset in ["stubble", "mustache", "goatee", "full_beard"] {
        let mut p = HumanParams::default();
        p.hair.facial_hair_preset = preset.to_owned();
        let m = build_human_model(&p).expect(preset);
        m.validate().expect(preset);
        let fh = m
            .submeshes
            .iter()
            .find(|s| s.name == "FacialHair")
            .unwrap_or_else(|| panic!("missing FacialHair submesh for {preset}"));
        assert!(fh.triangle_count() > 20, "{preset} should have sculpted triangles");
    }
}

#[test]
fn low_poly_mode_stays_under_10k_tris_for_default_and_heaviest_presets() {
    use hf_core::MeshDetail;

    // 1. Default Male: High vs LowPoly
    let high = build_human_model(&HumanParams::default()).expect("high detail male");
    let mut low_male_p = HumanParams::default();
    low_male_p.profile.mesh_detail = MeshDetail::LowPoly;
    let low_male = build_human_model(&low_male_p).expect("low poly male");
    low_male.validate().expect("low poly male valid");
    assert_eq!(
        low_male.skeleton.as_ref().expect("skeleton").bones.len(),
        BONE_COUNT
    );
    assert!(
        high.stats.total_triangles > MeshDetail::LOW_POLY_MAX_TRIS,
        "high detail should exceed 10k tris (got {})",
        high.stats.total_triangles
    );
    assert!(
        low_male.stats.total_triangles <= MeshDetail::LOW_POLY_MAX_TRIS
            && low_male.stats.total_triangles >= 2_500,
        "low poly default male tris out of expected range: {}",
        low_male.stats.total_triangles
    );
    assert!(
        low_male.stats.total_vertices < high.stats.total_vertices,
        "low poly vertices ({}) should be well below high detail ({})",
        low_male.stats.total_vertices,
        high.stats.total_vertices
    );

    // 2. Default Female in LowPoly (uses female1605 CC0 proxy)
    let mut low_female_p = HumanParams::default();
    low_female_p.profile.gender = Gender::Female;
    low_female_p.profile.mesh_detail = MeshDetail::LowPoly;
    let low_female = build_human_model(&low_female_p).expect("low poly female");
    low_female.validate().expect("low poly female valid");
    assert!(
        low_female.stats.total_triangles <= MeshDetail::LOW_POLY_MAX_TRIS
            && low_female.stats.total_triangles >= 2_500,
        "low poly female tris out of expected range: {}",
        low_female.stats.total_triangles
    );

    // 3. Worst-case heaviest wardrobe + hair + full beard + fedora + accessories in LowPoly
    let mut heavy = HumanParams::default();
    heavy.profile.mesh_detail = MeshDetail::LowPoly;
    heavy.hair.style_preset = "bob".to_owned();
    heavy.hair.facial_hair_preset = "full_beard".to_owned();
    heavy.wardrobe.top_id = "jacket_formal".to_owned();
    heavy.wardrobe.bottom_id = "shorts".to_owned();
    heavy.wardrobe.shoe_id = "sneakers".to_owned();
    heavy.wardrobe.hat_id = "fedora".to_owned();
    heavy.wardrobe.accessories = vec!["glasses".to_owned(), "watch".to_owned()];
    let low_heavy = build_human_model(&heavy).expect("low poly heavy combo");
    low_heavy.validate().expect("low poly heavy valid");
    assert!(
        low_heavy.stats.total_triangles <= MeshDetail::LOW_POLY_MAX_TRIS,
        "heaviest low poly combo exceeded 10,000 tris: {}",
        low_heavy.stats.total_triangles
    );
    assert!(
        low_heavy.stats.total_triangles >= 4_000,
        "heaviest low poly combo was over-decimated: {}",
        low_heavy.stats.total_triangles
    );
    eprintln!(
        "MeshDetail stats -> High male: {} tris / {} verts | LowPoly male: {} tris / {} verts | LowPoly female: {} tris / {} verts | LowPoly heavy: {} tris / {} verts",
        high.stats.total_triangles,
        high.stats.total_vertices,
        low_male.stats.total_triangles,
        low_male.stats.total_vertices,
        low_female.stats.total_triangles,
        low_female.stats.total_vertices,
        low_heavy.stats.total_triangles,
        low_heavy.stats.total_vertices,
    );
}

#[test]
fn sanggul_bun_hijab_rounded_full_ear_coverage_and_braid_work() {
    use hf_core::MeshDetail;
    use hf_mesh::makehuman::{hair_proxy_id, hair_texture_filename};

    // 1. Braid replaces Keriting (with backwards-compatible alias), distinct from wavy_ikal
    assert_eq!(hair_proxy_id("braid"), Some("hair_braid01"));
    assert_eq!(hair_proxy_id("curly_keriting"), Some("hair_braid01"));
    assert_eq!(hair_proxy_id("wavy_ikal"), Some("hair_bob02"));
    assert_eq!(hair_texture_filename("bun"), Some("hair_ponytail01.png"));

    // 2. Sculpted Donut Sanggul ("bun"): protrudes behind upper skull, no hanging ponytail tail
    let mut bun_p = HumanParams::default();
    bun_p.profile.gender = Gender::Female;
    bun_p.hair.style_preset = "bun".to_owned();
    let bun_model = build_human_model(&bun_p).expect("bun model");
    bun_model.validate().expect("bun valid");
    let bun_hair = bun_model
        .submeshes
        .iter()
        .find(|s| s.material_slot == MaterialSlot::Hair)
        .expect("bun hair submesh");
    let skin = bun_model
        .submeshes
        .iter()
        .find(|s| s.material_slot == MaterialSlot::Skin)
        .expect("skin submesh");
    let skel = bun_model.skeleton.as_ref().unwrap().rest_positions();
    let neck_y = skel[hf_rig::skeleton::BONE_NECK].y;
    let skull_min_z = skin
        .vertices
        .iter()
        .filter(|v| v.position[1] > neck_y + 0.04)
        .map(|v| v.position[2])
        .fold(f32::INFINITY, f32::min);
    let bun_min_z = bun_hair
        .vertices
        .iter()
        .map(|v| v.position[2])
        .fold(f32::INFINITY, f32::min);
    let bun_min_y = bun_hair
        .vertices
        .iter()
        .map(|v| v.position[1])
        .fold(f32::INFINITY, f32::min);
    assert!(
        bun_min_z < skull_min_z - 0.045,
        "donut sanggul should protrude cleanly behind skull: bun_min_z={bun_min_z}, skull_min_z={skull_min_z}"
    );
    assert!(
        bun_min_y > neck_y,
        "sanggul should not keep the low hanging ponytail tail: bun_min_y={bun_min_y}, neck_y={neck_y}"
    );

    // LowPoly bun stays under 10k tris
    bun_p.profile.mesh_detail = MeshDetail::LowPoly;
    let bun_low = build_human_model(&bun_p).expect("bun low poly");
    bun_low.validate().expect("bun low poly valid");
    assert!(bun_low.stats.total_triangles <= MeshDetail::LOW_POLY_MAX_TRIS);

    // 3. Hijab: rounded dome top + covers full crown & protruding ears completely
    let mut hijab_p = HumanParams::default();
    hijab_p.profile.gender = Gender::Female;
    hijab_p.hair.style_preset = "hijab".to_owned();
    hijab_p.face.ear_size = 1.3;
    hijab_p.face.ear_protrusion = 1.0;
    let hijab_model = build_human_model(&hijab_p).expect("hijab model");
    hijab_model.validate().expect("hijab valid");
    let hijab = hijab_model
        .submeshes
        .iter()
        .find(|s| s.material_slot == MaterialSlot::Hair)
        .expect("hijab submesh");
    let h_skin = hijab_model
        .submeshes
        .iter()
        .find(|s| s.material_slot == MaterialSlot::Skin)
        .expect("hijab skin");
    let h_skel = hijab_model.skeleton.as_ref().unwrap().rest_positions();
    let h_neck_y = h_skel[hf_rig::skeleton::BONE_NECK].y;
    let h_eye_y = h_skel[hf_rig::skeleton::BONE_LEFT_EYE].y;

    let skin_crown_y = h_skin
        .vertices
        .iter()
        .map(|v| v.position[1])
        .fold(f32::NEG_INFINITY, f32::max);
    let hijab_top_y = hijab
        .vertices
        .iter()
        .map(|v| v.position[1])
        .fold(f32::NEG_INFINITY, f32::max);
    assert!(
        hijab_top_y > skin_crown_y + 0.010,
        "hijab dome must cover full crown: hijab_top_y={hijab_top_y}, skin_crown_y={skin_crown_y}"
    );

    let ear_max_x = h_skin
        .vertices
        .iter()
        .filter(|v| v.position[1] > h_neck_y + 0.03 && v.position[1] < h_eye_y + 0.04)
        .map(|v| v.position[0].abs())
        .fold(0.0_f32, f32::max);
    let hijab_ear_max_x = hijab
        .vertices
        .iter()
        .filter(|v| v.position[1] > h_neck_y + 0.03 && v.position[1] < h_eye_y + 0.04)
        .map(|v| v.position[0].abs())
        .fold(0.0_f32, f32::max);
    assert!(
        hijab_ear_max_x > ear_max_x + 0.008,
        "hijab must completely cover protruding ears: hijab_ear_max_x={hijab_ear_max_x}, ear_max_x={ear_max_x}"
    );

    // Check smooth rounded top (not flat!): upper 3.5 cm of dome must have intermediate rings with smooth tapering width
    let upper_mid_max_x = hijab
        .vertices
        .iter()
        .filter(|v| v.position[1] > hijab_top_y - 0.025 && v.position[1] < hijab_top_y - 0.006)
        .map(|v| v.position[0].abs())
        .fold(0.0_f32, f32::max);
    assert!(
        upper_mid_max_x > 0.025 && upper_mid_max_x < hijab_ear_max_x * 0.78,
        "hijab top should taper smoothly in a rounded dome: upper_mid_max_x={upper_mid_max_x}, hijab_ear_max_x={hijab_ear_max_x}"
    );

    // LowPoly hijab stays under 10k tris
    hijab_p.profile.mesh_detail = MeshDetail::LowPoly;
    let hijab_low = build_human_model(&hijab_p).expect("hijab low poly");
    hijab_low.validate().expect("hijab low poly valid");
    assert!(hijab_low.stats.total_triangles <= MeshDetail::LOW_POLY_MAX_TRIS);
}

#[test]
fn eyewear_has_clearance_and_earpieces_across_makehuman_profiles() {
    use hf_core::{EyewearStyle, MeshDetail};
    use hf_rig::skeleton::{BONE_HEAD, BONE_LEFT_EYE, BONE_RIGHT_EYE};

    for (style, gender, age, detail) in [
        (EyewearStyle::Round, Gender::Male, 30.0, MeshDetail::High),
        (EyewearStyle::White, Gender::Female, 12.0, MeshDetail::LowPoly),
        (EyewearStyle::Sunglasses, Gender::Male, 75.0, MeshDetail::High),
    ] {
        let mut params = HumanParams::default();
        params.profile.gender = gender;
        params.profile.age = age;
        params.profile.mesh_detail = detail;
        params.wardrobe.accessories = vec![
            EyewearStyle::Round.id().into(),
            style.id().into(),
            "nametag_plate".into(),
        ];
        let model = build_human_model(&params).unwrap();
        let part = |slot| model.submeshes.iter().find(|mesh| mesh.material_slot == slot).unwrap();
        let frame = part(MaterialSlot::EyewearFrame(style));
        let lenses = part(MaterialSlot::EyewearLens(style));
        let eyewear_triangles = frame.triangle_count() + lenses.triangle_count();
        assert!(eyewear_triangles <= 600, "{style:?}: {eyewear_triangles} tris");
        if detail == MeshDetail::LowPoly {
            assert!(model.stats.total_triangles <= MeshDetail::LOW_POLY_MAX_TRIS);
        }
        assert_eq!(
            model.submeshes.iter().filter(|mesh| matches!(mesh.material_slot, MaterialSlot::EyewearFrame(_))).count(),
            1
        );
        assert_eq!(part(MaterialSlot::Accessory).name, "Nametag");
        let bones = model.skeleton.as_ref().unwrap().rest_positions();
        let eyes = [bones[BONE_LEFT_EYE], bones[BONE_RIGHT_EYE]];
        let spacing = (eyes[0].x - eyes[1].x).abs();
        for eye in eyes {
            assert!(frame.vertices.iter().any(|vertex| {
                let [x, y, z] = vertex.position;
                x * eye.x > 0.0 && x.abs() > eye.x.abs()
                    && (y - eye.y).abs() < spacing * 0.6 && z < eye.z - spacing
            }), "earpiece on side {eye:?} for {style:?}");
        }
        assert!(lenses.vertices.iter().all(|v| v.position[2] > eyes[0].z.max(eyes[1].z)));
        for lens in lenses.vertices.chunks_exact(lenses.vertices.len() / 2) {
            let edge = &lens[1..];
            let rear_z = edge[0].position[2];
            let skin = part(MaterialSlot::Skin);
            for vertex in skin.vertices.iter().filter(|v| v.position[2] >= rear_z) {
                let p = glam::Vec2::from_slice(&vertex.position);
                let inside = edge.iter().zip(edge.iter().cycle().skip(1)).all(|(a, b)| {
                    let a = glam::Vec2::from_slice(&a.position);
                    let b = glam::Vec2::from_slice(&b.position);
                    (b - a).perp_dot(p - a) >= 0.0
                });
                assert!(!inside, "skin must stay behind the lens for {style:?}");
            }
        }
        assert!(frame.vertices.iter().chain(&lenses.vertices).all(|v| {
            v.joints[0] == BONE_HEAD as u16 && v.weights[0] == 1.0
        }));
    }
}

#[test]
fn masks_keep_their_triangle_budget_and_can_be_worn_with_glasses() {
    use hf_core::{EyewearStyle, MaskStyle, MeshDetail};
    use hf_rig::skeleton::{BONE_HEAD, BONE_NECK};

    for (gender, age, detail) in [
        (Gender::Male, 30.0, MeshDetail::High),
        (Gender::Female, 12.0, MeshDetail::LowPoly),
    ] {
        for (style, budget) in [(MaskStyle::Medical, 108), (MaskStyle::Tactical, 192)] {
            let mut params = HumanParams::default();
            params.profile.gender = gender;
            params.profile.age = age;
            params.profile.mesh_detail = detail;
            params.wardrobe.accessories = vec![
                EyewearStyle::Round.id().into(),
                MaskStyle::Medical.id().into(),
                style.id().into(),
            ];
            let model = build_human_model(&params).unwrap();
            model.validate().unwrap();
            let masks: Vec<_> = model.submeshes.iter().filter(|part| {
                matches!(part.material_slot, MaterialSlot::MaskCloth(_) | MaterialSlot::MaskElastic)
            }).collect();
            assert_eq!(
                masks.iter().map(|part| part.triangle_count()).sum::<usize>(),
                budget
            );
            assert_eq!(masks[0].material_slot, MaterialSlot::MaskCloth(style));
            assert!(model.submeshes.iter().any(|part| {
                part.material_slot == MaterialSlot::EyewearFrame(EyewearStyle::Round)
            }));
            let cloth = masks[0];
            assert!(cloth.vertices.iter().any(|v| v.joints[0] == BONE_HEAD as u16 && v.weights[0] == 1.0));
            if style == MaskStyle::Tactical {
                assert!(cloth.vertices.iter().any(|v| v.joints[1] == BONE_NECK as u16 && v.weights[1] == 1.0));
            } else {
                assert_eq!(masks[1].material_slot, MaterialSlot::MaskElastic);
            }
            if detail == MeshDetail::LowPoly {
                assert!(model.stats.total_triangles <= MeshDetail::LOW_POLY_MAX_TRIS);
            }
        }
    }
}
