use hf_core::{Gender, HumanParams};
use hf_rig::{
    build_skeleton, evaluate_age_profile, AgeProfile, BONE_COUNT, MAX_RIG_AGE, MIN_RIG_AGE,
};

fn profile(age: f32, gender: Gender) -> AgeProfile {
    evaluate_age_profile(age, gender)
}

#[test]
fn age_profile_follows_documented_growth_knots() {
    let toddler = profile(2.0, Gender::Male);
    assert!((toddler.total_height - 0.86).abs() < 1.0e-4);
    assert!((toddler.head_height_ratio - 0.22).abs() < 1.0e-4);
    assert!(toddler.cheek_chubbiness > 0.7);

    let adult_male = profile(30.0, Gender::Male);
    let adult_female = profile(30.0, Gender::Female);
    assert!((adult_male.total_height - 1.74).abs() < 1.0e-4);
    assert!((adult_female.total_height - 1.62).abs() < 1.0e-4);
    assert!((adult_male.head_height_ratio - 0.133).abs() < 1.0e-4);
    assert!(adult_male.shoulder_factor > adult_female.shoulder_factor);
    assert!(adult_female.hip_factor > adult_male.hip_factor);
    assert!(adult_male.auto_grey < 1.0e-4);

    let elderly = profile(85.0, Gender::Male);
    assert!((elderly.total_height - 1.62).abs() < 1.0e-4);
    assert!((elderly.auto_grey - 0.95).abs() < 1.0e-4);
    assert!(elderly.spine_slouch_degrees > 13.0);
    assert!(elderly.cheek_chubbiness < -0.35);
}

#[test]
fn age_curves_are_monotonic_in_each_life_stage() {
    for gender in [Gender::Male, Gender::Female] {
        let mut previous_height = 0.0_f32;
        let mut previous_head_ratio = 1.0_f32;
        for step in 0..=28 {
            let age = 2.0 + step as f32;
            let current = profile(age, gender);
            assert!(current.total_height >= previous_height - 1.0e-4);
            assert!(current.head_height_ratio <= previous_head_ratio + 1.0e-4);
            previous_height = current.total_height;
            previous_head_ratio = current.head_height_ratio;
        }

        let mut previous_slouch = -1.0_f32;
        let mut previous_grey = -1.0_f32;
        let mut previous_cheek = 1.0_f32;
        for step in 0..=55 {
            let age = 30.0 + step as f32;
            let current = profile(age, gender);
            assert!(current.spine_slouch_degrees >= previous_slouch - 1.0e-4);
            assert!(current.auto_grey >= previous_grey - 1.0e-4);
            assert!(current.cheek_chubbiness <= previous_cheek + 1.0e-4);
            if step == 0 {
                previous_height = current.total_height;
            } else {
                assert!(current.total_height <= previous_height + 1.0e-4);
                previous_height = current.total_height;
            }
            previous_slouch = current.spine_slouch_degrees;
            previous_grey = current.auto_grey;
            previous_cheek = current.cheek_chubbiness;
        }
    }
    assert_eq!(MIN_RIG_AGE, 2.0);
    assert_eq!(MAX_RIG_AGE, 85.0);
}

#[test]
fn skeleton_has_documented_topology_and_valid_inverse_binds() {
    let skeleton = build_skeleton(&HumanParams::default());
    skeleton.validate().expect("skeleton contract");
    assert_eq!(skeleton.bone_count(), BONE_COUNT);
    assert_eq!(skeleton.bones[0].name, "Root");
    assert_eq!(skeleton.bones[1].name, "mixamorig:Hips");
    assert_eq!(
        skeleton.bones[hf_rig::skeleton::BONE_LEFT_INDEX1].name,
        "mixamorig:LeftHandIndex1"
    );
    assert_eq!(
        skeleton.bones[hf_rig::skeleton::BONE_RIGHT_TOE1 + 4].name,
        "mixamorig:RightToe5"
    );
    assert!(skeleton.bones[0].parent_index.is_none());

    for (index, bone) in skeleton.bones.iter().enumerate() {
        if let Some(parent) = bone.parent_index {
            assert!(parent < index, "bone {index} parent {parent} is not earlier");
        }
        let global = skeleton.global_rest_matrices[index];
        let inverse = skeleton.inverse_bind_matrices[index];
        assert!(global.to_cols_array().iter().all(|value| value.is_finite()));
        assert!(inverse.to_cols_array().iter().all(|value| value.is_finite()));
        let product = global * inverse;
        for (lhs, rhs) in product
            .to_cols_array()
            .iter()
            .zip(glam::Mat4::IDENTITY.to_cols_array().iter())
        {
            assert!((lhs - rhs).abs() < 1.0e-4);
        }
        assert!(global.determinant().abs() > 1.0e-6);
        assert!(inverse.determinant().abs() > 1.0e-6);
    }
}

#[test]
fn skeleton_applies_every_proportion_control() {
    let neutral = build_skeleton(&HumanParams::default());
    let neutral_points = neutral.rest_positions();
    let head_index = hf_rig::skeleton::BONE_HEAD;
    let upper_arm_left = hf_rig::skeleton::BONE_LEFT_ARM;
    let upper_leg_left = hf_rig::skeleton::BONE_LEFT_UPLEG;
    let hand_left = hf_rig::skeleton::BONE_LEFT_HAND;
    let chest = hf_rig::skeleton::BONE_SPINE2;
    let eye_left = hf_rig::skeleton::BONE_LEFT_EYE;

    let mut taller = HumanParams::default();
    taller.body.height_scale = 1.15;
    let taller_points = build_skeleton(&taller).rest_positions();
    assert!(taller_points[head_index].y > neutral_points[head_index].y + 0.05);
    assert!(taller_points[1].y > neutral_points[1].y);

    let mut broad = HumanParams::default();
    broad.body.shoulder_width = 1.0;
    let broad_points = build_skeleton(&broad).rest_positions();
    assert!(broad_points[upper_arm_left].x > neutral_points[upper_arm_left].x + 0.01);

    let mut wide_hips = HumanParams::default();
    wide_hips.body.hip_width = 1.0;
    let wide_hip_points = build_skeleton(&wide_hips).rest_positions();
    assert!(wide_hip_points[upper_leg_left].x > neutral_points[upper_leg_left].x + 0.005);

    let mut long_arm = HumanParams::default();
    long_arm.body.arm_length = 1.0;
    let long_arm_points = build_skeleton(&long_arm).rest_positions();
    assert!(long_arm_points[hand_left].y < neutral_points[hand_left].y - 0.01);

    let mut long_leg = HumanParams::default();
    long_leg.body.leg_length = 1.0;
    let long_leg_points = build_skeleton(&long_leg).rest_positions();
    assert!(long_leg_points[upper_leg_left].y > neutral_points[upper_leg_left].y + 0.005);

    let mut large_head = HumanParams::default();
    large_head.face.head_scale = 1.15;
    let large_head_points = build_skeleton(&large_head).rest_positions();
    assert!((large_head_points[head_index].y - neutral_points[head_index].y).abs() > 0.005);
    assert!(large_head_points[eye_left].x > neutral_points[eye_left].x + 0.002);

    let mut slouched = HumanParams::default();
    slouched.body.posture_slouch = 1.0;
    let slouched_points = build_skeleton(&slouched).rest_positions();
    assert!(slouched_points[chest].z > neutral_points[chest].z + 0.0005);
    assert!(slouched_points[head_index].z > neutral_points[head_index].z + 0.01);
}
