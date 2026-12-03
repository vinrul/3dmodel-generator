use glam::Vec3;
use hf_rig::skeleton::{
    BONE_HEAD, BONE_HIPS, BONE_LEFT_ARM, BONE_LEFT_FOOT, BONE_LEFT_FOREARM, BONE_LEFT_HAND,
    BONE_LEFT_LEG, BONE_LEFT_TOEBASE, BONE_LEFT_UPLEG, BONE_NECK, BONE_RIGHT_ARM, BONE_RIGHT_FOOT,
    BONE_RIGHT_FOREARM, BONE_RIGHT_HAND, BONE_RIGHT_LEG, BONE_RIGHT_TOEBASE, BONE_RIGHT_UPLEG,
    BONE_SPINE, BONE_SPINE1, BONE_SPINE2,
};
use hf_rig::{SkeletonData, BONE_COUNT};

/// World-space bone head positions extracted from the 66-bone Mixamo rest skeleton.
#[must_use]
pub(crate) fn bone_points(skeleton: &SkeletonData) -> [Vec3; BONE_COUNT] {
    let mut points = [Vec3::ZERO; BONE_COUNT];
    for (target, source) in points.iter_mut().zip(skeleton.rest_positions()) {
        *target = source;
    }
    points
}

/// Computes smooth four-bone weights for one vertex against the 66-bone Mixamo rig.
#[must_use]
pub(crate) fn skin_weights(position: Vec3, bones: &[Vec3; BONE_COUNT]) -> ([u16; 4], [f32; 4]) {
    let mut distances: Vec<(f32, usize)> = bones
        .iter()
        .enumerate()
        .skip(1) // Skip Root (0) so weights bind to anatomical bones
        .map(|(index, bone)| {
            let mut distance = position.distance_squared(*bone);
            let opposite_side = (is_left_bone(index) && position.x < -0.004)
                || (is_right_bone(index) && position.x > 0.004);
            if opposite_side {
                distance *= 4.0;
            }
            (distance, index)
        })
        .collect();
    distances.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));

    let mut joints = [0_u16; 4];
    let mut weights = [0.0_f32; 4];
    let mut total = 0.0_f32;
    for (slot, (distance, index)) in distances.iter().take(4).enumerate() {
        let weight = 1.0 / (distance.max(0.0) + 1.0e-5).powi(2);
        joints[slot] = *index as u16;
        weights[slot] = weight;
        total += weight;
    }
    if total > 0.0 {
        for weight in &mut weights {
            *weight /= total;
        }
    } else {
        joints[0] = BONE_HIPS as u16;
        weights[0] = 1.0;
    }
    (joints, weights)
}

fn is_left_bone(index: usize) -> bool {
    matches!(index, 8 | 10..=28 | 48..=56)
}

fn is_right_bone(index: usize) -> bool {
    matches!(index, 9 | 29..=47 | 57..=65)
}

#[derive(Clone, Copy, Default)]
pub(crate) enum SkinRegion {
    #[default]
    Torso,
    Head,
    LeftArm,
    RightArm,
    LeftLeg,
    RightLeg,
}

pub(crate) type RegionWeights = [f32; 6];

pub(crate) fn subdivided_regions(
    mesh: &crate::QuadMesh,
    cage_regions: &[SkinRegion],
) -> Vec<RegionWeights> {
    let mut regions = vec![[0.0; 6]; mesh.vertex_count()];
    for quad in &mesh.quads {
        let region = cage_regions[quad[0] as usize] as usize;
        for &index in quad {
            regions[index as usize][region] += 1.0;
        }
    }
    for weights in &mut regions {
        let total: f32 = weights.iter().sum();
        if total > 0.0 {
            for weight in weights {
                *weight /= total;
            }
        }
    }
    regions
}

pub(crate) fn anatomical_skin_weights(
    position: Vec3,
    bones: &[Vec3; BONE_COUNT],
    regions: RegionWeights,
) -> ([u16; 4], [f32; 4]) {
    let mut influence = [0.0_f32; BONE_COUNT];
    let [torso, head, left_arm, right_arm, left_leg, right_leg] = regions;
    if torso > 0.0 {
        let y = position.y;
        let indices = [BONE_HIPS, BONE_SPINE, BONE_SPINE1, BONE_SPINE2, BONE_NECK];
        let upper = indices.partition_point(|&joint| bones[joint].y < y);
        let a = indices[upper.saturating_sub(1)];
        let b = indices[upper.min(indices.len() - 1)];
        if a == b {
            influence[a] += torso;
        } else {
            let t = smooth((y - bones[a].y) / (bones[b].y - bones[a].y).max(0.0001));
            influence[a] += torso * (1.0 - t);
            influence[b] += torso * t;
        }
    }
    if head > 0.0 {
        let neck_length = bones[BONE_HEAD].y - bones[BONE_NECK].y;
        let to_head = smooth(
            (position.y - bones[BONE_NECK].y - neck_length * 0.25)
                / (neck_length * 0.43).max(0.0001),
        );
        influence[BONE_NECK] += head * (1.0 - to_head);
        influence[BONE_HEAD] += head * to_head;
    }
    for ([shoulder, elbow, wrist], amount) in [
        ([BONE_LEFT_ARM, BONE_LEFT_FOREARM, BONE_LEFT_HAND], left_arm),
        (
            [BONE_RIGHT_ARM, BONE_RIGHT_FOREARM, BONE_RIGHT_HAND],
            right_arm,
        ),
    ] {
        if amount <= 0.0 {
            continue;
        }
        let to_lower = joint_blend(position, bones[shoulder], bones[elbow], bones[wrist]);
        let to_hand = joint_blend(
            position,
            bones[elbow],
            bones[wrist],
            bones[wrist] + (bones[wrist] - bones[elbow]),
        );
        influence[shoulder] += amount * (1.0 - to_lower);
        influence[elbow] += amount * to_lower * (1.0 - to_hand);
        influence[wrist] += amount * to_lower * to_hand;
    }
    for ([thigh, knee, ankle, toe], amount) in [
        (
            [
                BONE_LEFT_UPLEG,
                BONE_LEFT_LEG,
                BONE_LEFT_FOOT,
                BONE_LEFT_TOEBASE,
            ],
            left_leg,
        ),
        (
            [
                BONE_RIGHT_UPLEG,
                BONE_RIGHT_LEG,
                BONE_RIGHT_FOOT,
                BONE_RIGHT_TOEBASE,
            ],
            right_leg,
        ),
    ] {
        if amount <= 0.0 {
            continue;
        }
        let hip_length = bones[thigh].y - bones[knee].y;
        let to_thigh = smooth((bones[thigh].y - position.y) / (hip_length * 0.24).max(0.0001));
        let to_lower = joint_blend(position, bones[thigh], bones[knee], bones[ankle]);
        let to_foot = smooth(
            (bones[ankle].y + hip_length * 0.14 - position.y) / (hip_length * 0.19).max(0.0001),
        );
        let toe_length = bones[toe].z - bones[ankle].z;
        let to_toe = smooth(
            (position.z - bones[ankle].z - toe_length * 0.46) / (toe_length * 0.55).max(0.0001),
        );
        influence[BONE_HIPS] += amount * (1.0 - to_thigh);
        influence[thigh] += amount * to_thigh * (1.0 - to_lower);
        let shin = amount * to_thigh * to_lower;
        influence[knee] += shin * (1.0 - to_foot);
        influence[ankle] += shin * to_foot * (1.0 - to_toe);
        influence[toe] += shin * to_foot * to_toe;
    }

    let mut joints = [0; 4];
    let mut weights = [0.0; 4];
    for (joint, weight) in joints.iter_mut().zip(&mut weights) {
        if let Some((index, value)) = influence
            .iter_mut()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
        {
            *joint = index as u16;
            *weight = std::mem::take(value);
        }
    }
    let total: f32 = weights.iter().sum();
    if total > 0.0 {
        for weight in &mut weights {
            *weight /= total;
        }
    } else {
        joints[0] = BONE_HIPS as u16;
        weights[0] = 1.0;
    }
    (joints, weights)
}

fn joint_blend(point: Vec3, parent: Vec3, joint: Vec3, child: Vec3) -> f32 {
    let incoming = joint - parent;
    let outgoing = child - joint;
    let axis = (incoming.normalize_or_zero() + outgoing.normalize_or_zero()).normalize_or_zero();
    let radius = (incoming.length().min(outgoing.length()) * 0.23).max(0.0001);
    smooth(0.5 + (point - joint).dot(axis) / (2.0 * radius))
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
