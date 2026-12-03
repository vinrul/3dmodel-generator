use glam::{Mat4, Quat, Vec3};

use crate::{AgeProfile, AnimationClipData, SkeletonData, BONE_COUNT};

const HIPS: usize = 1;

/// Samples a looping clip and returns model-space joint matrices in binding order.
/// Keyframes use seconds. The caller controls playback rate and may seek directly.
#[must_use]
pub fn evaluate_pose(
    skeleton: &SkeletonData,
    clip: &AnimationClipData,
    time: f32,
    age_profile: &AgeProfile,
) -> Vec<Mat4> {
    let time = if time.is_finite() && clip.duration.is_finite() && clip.duration > 0.0 {
        time.rem_euclid(clip.duration)
    } else {
        0.0
    };

    let mut rotations = [Quat::IDENTITY; BONE_COUNT];
    for track in &clip.tracks {
        if let Some(rotation) = rotations.get_mut(track.bone_index) {
            *rotation = sample(&track.rotations, time, Quat::IDENTITY, shortest_slerp);
        }
    }
    let ratio = sample(&clip.hips_y_offset_ratio, time, 0.0, |a, b, t| {
        a + (b - a) * t
    });
    let leg_length = leg_length(skeleton).unwrap_or(age_profile.leg_length);
    global_pose(skeleton, &rotations, ratio * leg_length)
}

fn shortest_slerp(a: Quat, b: Quat, t: f32) -> Quat {
    let b = if a.dot(b) < 0.0 { -b } else { b };
    a.slerp(b, t).normalize()
}

fn sample<T: Copy>(
    keys: &[(f32, T)],
    time: f32,
    fallback: T,
    interpolate: impl Fn(T, T, f32) -> T,
) -> T {
    let next = keys.partition_point(|(key_time, _)| *key_time <= time);
    match (
        next.checked_sub(1).and_then(|i| keys.get(i)),
        keys.get(next),
    ) {
        (Some(&(start, a)), Some(&(end, b))) => interpolate(a, b, (time - start) / (end - start)),
        (Some(&(_, value)), None) | (None, Some(&(_, value))) => value,
        (None, None) => fallback,
    }
}

pub(crate) fn leg_length(skeleton: &SkeletonData) -> Option<f32> {
    skeleton
        .global_rest_matrices
        .get(HIPS)
        .map(|hips| hips.w_axis.y)
        .filter(|length| length.is_finite() && *length > 0.0)
}

pub(crate) fn global_pose(
    skeleton: &SkeletonData,
    rotations: &[Quat; BONE_COUNT],
    hip_offset: f32,
) -> Vec<Mat4> {
    let mut globals = Vec::with_capacity(skeleton.bone_count());
    for (index, bone) in skeleton.bones.iter().enumerate() {
        let rotation = rotations.get(index).copied().unwrap_or(Quat::IDENTITY);
        let local = bone.rest_local * Mat4::from_quat(rotation);
        let local = if index == HIPS {
            Mat4::from_translation(Vec3::Y * hip_offset) * local
        } else {
            local
        };
        let global = bone
            .parent_index
            .and_then(|parent| globals.get(parent))
            .map_or(local, |parent: &Mat4| *parent * local);
        globals.push(global);
    }
    globals
}
