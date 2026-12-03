use glam::Vec3;
use hf_core::{Gender, HumanParams};
use hf_rig::skeleton::{
    BONE_LEFT_ARM, BONE_LEFT_FOOT, BONE_LEFT_HAND, BONE_LEFT_TOEBASE, BONE_RIGHT_ARM,
    BONE_RIGHT_HAND,
};
use hf_rig::{
    build_skeleton, builtin_animation_clips, evaluate_age_profile, evaluate_pose, evaluate_t_pose,
    BONE_COUNT,
};

#[test]
fn all_six_clips_produce_finite_transforms_and_loop_for_each_age() {
    for gender in [Gender::Male, Gender::Female] {
        for age in [2.0, 30.0, 80.0] {
            let mut params = HumanParams::default();
            params.profile.age = age;
            params.profile.gender = gender;
            let profile = evaluate_age_profile(age, gender);
            let skeleton = build_skeleton(&params);
            let clips = builtin_animation_clips(&skeleton, &profile);
            assert_eq!(
                clips
                    .iter()
                    .map(|clip| clip.name.as_str())
                    .collect::<Vec<_>>(),
                ["Idle", "Walk", "Run", "Salute", "Wave", "Sit"]
            );
            for clip in clips {
                assert!(!clip.tracks.is_empty(), "{}", clip.name);
                let pose_at = |time| evaluate_pose(&skeleton, &clip, time, &profile);
                let start = pose_at(0.0);
                let middle = pose_at(clip.duration * 0.5);
                let end = pose_at(clip.duration);
                for pose in [&start, &middle, &end] {
                    assert_eq!(pose.len(), BONE_COUNT);
                    assert!(
                        pose.iter().all(|matrix| matrix.is_finite()),
                        "{} at age {age}",
                        clip.name
                    );
                    assert_eq!(pose[0], glam::Mat4::IDENTITY);
                }
                assert_eq!(start, end, "{} at age {age}", clip.name);
                assert!(
                    start
                        .iter()
                        .zip(middle)
                        .any(|(a, b)| !a.abs_diff_eq(b, 0.0001)),
                    "{} must move at age {age}",
                    clip.name
                );
            }
        }
    }
}

#[test]
fn walk_support_foot_stays_at_rest_height_as_the_stride_passes_over_it() {
    for age in [2.0, 30.0, 80.0] {
        let mut params = HumanParams::default();
        params.profile.age = age;
        params.body.leg_length = 0.8;
        params.body.height_scale = 1.12;
        let profile = evaluate_age_profile(age, params.profile.gender);
        let skeleton = build_skeleton(&params);
        let clips = builtin_animation_clips(&skeleton, &profile);
        let walk = &clips[1];
        let rest = skeleton.rest_positions();
        let mut previous_z = f32::INFINITY;
        for frame in 2..36 {
            let phase = frame as f32 / 60.0;
            let pose = evaluate_pose(&skeleton, walk, phase * walk.duration, &profile);
            let ankle = pose[BONE_LEFT_FOOT].w_axis.truncate();
            assert!(
                (ankle.y - rest[BONE_LEFT_FOOT].y).abs() < 0.002,
                "age {age}, phase {phase}"
            );
            assert!((pose[BONE_LEFT_TOEBASE].w_axis.y - rest[BONE_LEFT_TOEBASE].y).abs() < 0.002);
            assert!(ankle.z < previous_z, "stance travels backward in place");
            previous_z = ankle.z;
        }
    }
}

#[test]
fn stop_pose_extends_both_arms_horizontally() {
    let rig = build_skeleton(&HumanParams::default());
    let pose = evaluate_t_pose(&rig);
    for (shoulder, wrist, direction) in [
        (BONE_LEFT_ARM, BONE_LEFT_HAND, Vec3::X),
        (BONE_RIGHT_ARM, BONE_RIGHT_HAND, Vec3::NEG_X),
    ] {
        let arm = (pose[wrist].w_axis - pose[shoulder].w_axis)
            .truncate()
            .normalize();
        assert!(arm.abs_diff_eq(direction, 1.0e-5));
    }
}
