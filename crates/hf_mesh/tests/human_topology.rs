use hf_core::{Gender, GeneratorPayload, HumanParams};
use hf_mesh::{
    build_human_model, MaterialSlot, ModelGenerator, SubMesh, LOW_POLY_MAX_TRIANGLES,
    LOW_POLY_MIN_TRIANGLES,
};
use hf_rig::skeleton::{BONE_HEAD_TOP_END, BONE_LEFT_HAND, BONE_LEFT_UPLEG, BONE_SPINE, BONE_SPINE2};
use hf_rig::BONE_COUNT;

#[test]
fn skin_is_realistic_human_surface_with_grounded_feet() {
    for gender in [Gender::Male, Gender::Female] {
        let mut params = HumanParams::default();
        params.profile.gender = gender;
        params.wardrobe.top_id = "none".to_owned();
        params.wardrobe.bottom_id = "none".to_owned();
        params.wardrobe.shoe_id = "none".to_owned();
        let model = build_human_model(&params).expect("unclothed human builds");
        let skin = model
            .submeshes
            .iter()
            .find(|submesh| submesh.material_slot == MaterialSlot::Skin)
            .expect("skin submesh exists");

        assert!(skin.vertices.len() > 1000);
        assert!(skin.triangle_count() > 2000);

        let min_y = skin
            .vertices
            .iter()
            .map(|v| v.position[1])
            .fold(f32::INFINITY, f32::min);
        assert!(min_y.abs() < 1.0e-3, "feet grounded at Y=0, found {min_y}");

        let skel = model.skeleton.as_ref().expect("human is rigged");
        let joints = skel.rest_positions();
        let height = joints[BONE_HEAD_TOP_END].y;
        assert!(height > 1.45 && height < 2.05, "{gender:?} height {height}");
        assert!(joints[BONE_LEFT_HAND].x > 0.25, "left hand exists on +X");
    }
}

#[test]
fn human_model_obeys_mixamo_mesh_invariants() {
    let params = HumanParams::default();
    let model = build_human_model(&params).expect("default human builds");
    let skeleton = model.skeleton.as_ref().expect("human is rigged");
    assert_eq!(skeleton.bone_count(), BONE_COUNT);

    let total_triangles: usize = model.submeshes.iter().map(SubMesh::triangle_count).sum();
    assert!(
        (LOW_POLY_MIN_TRIANGLES..=LOW_POLY_MAX_TRIANGLES).contains(&total_triangles),
        "triangle count {total_triangles} outside budget"
    );

    for submesh in &model.submeshes {
        for vertex in &submesh.vertices {
            for value in vertex
                .position
                .iter()
                .chain(vertex.normal.iter())
                .chain(vertex.uv.iter())
                .chain(vertex.weights.iter())
            {
                assert!(value.is_finite(), "non-finite mesh attribute");
            }
            assert!((vertex.weight_sum() - 1.0).abs() <= 1.0e-3);
            for joint in vertex.joints {
                assert!((joint as usize) < skeleton.bone_count());
            }
        }
        for index in &submesh.indices {
            assert!((*index as usize) < submesh.vertices.len());
        }
    }
}

#[test]
fn triangle_budget_holds_across_ages_and_genders() {
    for gender in [Gender::Male, Gender::Female] {
        for age in [2.0_f32, 12.0, 30.0, 80.0] {
            let mut params = HumanParams::default();
            params.profile.gender = gender;
            params.profile.age = age;
            let model = build_human_model(&params).expect("human builds across the age range");
            let total_triangles: usize =
                model.submeshes.iter().map(SubMesh::triangle_count).sum();
            assert!(
                (LOW_POLY_MIN_TRIANGLES..=LOW_POLY_MAX_TRIANGLES).contains(&total_triangles),
                "{gender:?} age {age}: {total_triangles} triangles"
            );
        }
    }
}

#[test]
fn generator_trait_builds_human_payload() {
    let payload = GeneratorPayload::Human(HumanParams::default());
    let model = hf_mesh::HumanGenerator
        .build_model(&payload)
        .expect("generator builds human");
    assert_eq!(model.kind, hf_core::GeneratorKind::Human);
    assert!(model.skeleton.is_some());
}

#[test]
fn raising_arms_keeps_lower_legs_stationary() {
    let mut params = HumanParams::default();
    params.wardrobe.top_id = "none".to_owned();
    params.wardrobe.bottom_id = "none".to_owned();
    params.wardrobe.shoe_id = "none".to_owned();
    let model = build_human_model(&params).expect("human builds");
    let skeleton = model.skeleton.as_ref().expect("human is rigged");
    let skin = model
        .submeshes
        .iter()
        .find(|mesh| mesh.material_slot == MaterialSlot::Skin)
        .expect("skin exists");
    let bones = skeleton.rest_positions();
    let pose = hf_rig::evaluate_t_pose(skeleton);
    let palette: Vec<_> = pose
        .iter()
        .zip(&skeleton.inverse_bind_matrices)
        .map(|(posed, inverse_bind)| *posed * *inverse_bind)
        .collect();

    let mut checked = 0;
    for vertex in &skin.vertices {
        let point = glam::Vec3::from_array(vertex.position);
        let below_hips = point.y < bones[BONE_LEFT_UPLEG].y - 0.12 && point.y > 0.05;
        let mid_spine = point.x.abs() < 0.04
            && point.y > bones[BONE_SPINE].y
            && point.y < bones[BONE_SPINE2].y;
        if below_hips || mid_spine {
            let posed: glam::Vec3 = vertex
                .joints
                .into_iter()
                .zip(vertex.weights)
                .map(|(joint, weight)| palette[joint as usize].transform_point3(point) * weight)
                .sum();
            assert!(
                posed.abs_diff_eq(point, 1.0e-4),
                "unrelated vertex moved at {point:?} -> {posed:?}"
            );
            checked += 1;
        }
    }
    assert!(checked > 100);
}
