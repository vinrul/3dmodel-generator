use glam::{Mat4, Vec3};
use hf_core::HumanParams;

use crate::{BoneData, HumanProportions, SkeletonData};

/// Number of bones in the Mixamo-compatible humanoid rig (66 bones):
/// Root + 52 Mixamo core bones + HeadTop_End + LeftEye/RightEye + 10 individual Toe bones.
pub const BONE_COUNT: usize = 66;

pub const BONE_ROOT: usize = 0;
pub const BONE_HIPS: usize = 1;
pub const BONE_SPINE: usize = 2;
pub const BONE_SPINE1: usize = 3;
pub const BONE_SPINE2: usize = 4;
pub const BONE_NECK: usize = 5;
pub const BONE_HEAD: usize = 6;
pub const BONE_HEAD_TOP_END: usize = 7;
pub const BONE_LEFT_EYE: usize = 8;
pub const BONE_RIGHT_EYE: usize = 9;

pub const BONE_LEFT_SHOULDER: usize = 10;
pub const BONE_LEFT_ARM: usize = 11;
pub const BONE_LEFT_FOREARM: usize = 12;
pub const BONE_LEFT_HAND: usize = 13;
pub const BONE_LEFT_THUMB1: usize = 14;
pub const BONE_LEFT_INDEX1: usize = 17;
pub const BONE_LEFT_MIDDLE1: usize = 20;
pub const BONE_LEFT_RING1: usize = 23;
pub const BONE_LEFT_PINKY1: usize = 26;

pub const BONE_RIGHT_SHOULDER: usize = 29;
pub const BONE_RIGHT_ARM: usize = 30;
pub const BONE_RIGHT_FOREARM: usize = 31;
pub const BONE_RIGHT_HAND: usize = 32;
pub const BONE_RIGHT_THUMB1: usize = 33;
pub const BONE_RIGHT_INDEX1: usize = 36;
pub const BONE_RIGHT_MIDDLE1: usize = 39;
pub const BONE_RIGHT_RING1: usize = 42;
pub const BONE_RIGHT_PINKY1: usize = 45;

pub const BONE_LEFT_UPLEG: usize = 48;
pub const BONE_LEFT_LEG: usize = 49;
pub const BONE_LEFT_FOOT: usize = 50;
pub const BONE_LEFT_TOEBASE: usize = 51;
pub const BONE_LEFT_TOE1: usize = 52;

pub const BONE_RIGHT_UPLEG: usize = 57;
pub const BONE_RIGHT_LEG: usize = 58;
pub const BONE_RIGHT_FOOT: usize = 59;
pub const BONE_RIGHT_TOEBASE: usize = 60;
pub const BONE_RIGHT_TOE1: usize = 61;

const BONE_NAMES: [&str; BONE_COUNT] = [
    "Root",
    "mixamorig:Hips",
    "mixamorig:Spine",
    "mixamorig:Spine1",
    "mixamorig:Spine2",
    "mixamorig:Neck",
    "mixamorig:Head",
    "mixamorig:HeadTop_End",
    "mixamorig:LeftEye",
    "mixamorig:RightEye",
    "mixamorig:LeftShoulder",
    "mixamorig:LeftArm",
    "mixamorig:LeftForeArm",
    "mixamorig:LeftHand",
    "mixamorig:LeftHandThumb1",
    "mixamorig:LeftHandThumb2",
    "mixamorig:LeftHandThumb3",
    "mixamorig:LeftHandIndex1",
    "mixamorig:LeftHandIndex2",
    "mixamorig:LeftHandIndex3",
    "mixamorig:LeftHandMiddle1",
    "mixamorig:LeftHandMiddle2",
    "mixamorig:LeftHandMiddle3",
    "mixamorig:LeftHandRing1",
    "mixamorig:LeftHandRing2",
    "mixamorig:LeftHandRing3",
    "mixamorig:LeftHandPinky1",
    "mixamorig:LeftHandPinky2",
    "mixamorig:LeftHandPinky3",
    "mixamorig:RightShoulder",
    "mixamorig:RightArm",
    "mixamorig:RightForeArm",
    "mixamorig:RightHand",
    "mixamorig:RightHandThumb1",
    "mixamorig:RightHandThumb2",
    "mixamorig:RightHandThumb3",
    "mixamorig:RightHandIndex1",
    "mixamorig:RightHandIndex2",
    "mixamorig:RightHandIndex3",
    "mixamorig:RightHandMiddle1",
    "mixamorig:RightHandMiddle2",
    "mixamorig:RightHandMiddle3",
    "mixamorig:RightHandRing1",
    "mixamorig:RightHandRing2",
    "mixamorig:RightHandRing3",
    "mixamorig:RightHandPinky1",
    "mixamorig:RightHandPinky2",
    "mixamorig:RightHandPinky3",
    "mixamorig:LeftUpLeg",
    "mixamorig:LeftLeg",
    "mixamorig:LeftFoot",
    "mixamorig:LeftToeBase",
    "mixamorig:LeftToe1",
    "mixamorig:LeftToe2",
    "mixamorig:LeftToe3",
    "mixamorig:LeftToe4",
    "mixamorig:LeftToe5",
    "mixamorig:RightUpLeg",
    "mixamorig:RightLeg",
    "mixamorig:RightFoot",
    "mixamorig:RightToeBase",
    "mixamorig:RightToe1",
    "mixamorig:RightToe2",
    "mixamorig:RightToe3",
    "mixamorig:RightToe4",
    "mixamorig:RightToe5",
];

const BONE_PARENTS: [Option<usize>; BONE_COUNT] = [
    None,     // 0 Root
    Some(0),  // 1 Hips
    Some(1),  // 2 Spine
    Some(2),  // 3 Spine1
    Some(3),  // 4 Spine2
    Some(4),  // 5 Neck
    Some(5),  // 6 Head
    Some(6),  // 7 HeadTop_End
    Some(6),  // 8 LeftEye
    Some(6),  // 9 RightEye
    Some(4),  // 10 LeftShoulder
    Some(10), // 11 LeftArm
    Some(11), // 12 LeftForeArm
    Some(12), // 13 LeftHand
    Some(13), // 14 LeftHandThumb1
    Some(14), // 15 LeftHandThumb2
    Some(15), // 16 LeftHandThumb3
    Some(13), // 17 LeftHandIndex1
    Some(17), // 18 LeftHandIndex2
    Some(18), // 19 LeftHandIndex3
    Some(13), // 20 LeftHandMiddle1
    Some(20), // 21 LeftHandMiddle2
    Some(21), // 22 LeftHandMiddle3
    Some(13), // 23 LeftHandRing1
    Some(23), // 24 LeftHandRing2
    Some(24), // 25 LeftHandRing3
    Some(13), // 26 LeftHandPinky1
    Some(26), // 27 LeftHandPinky2
    Some(27), // 28 LeftHandPinky3
    Some(4),  // 29 RightShoulder
    Some(29), // 30 RightArm
    Some(30), // 31 RightForeArm
    Some(31), // 32 RightHand
    Some(32), // 33 RightHandThumb1
    Some(33), // 34 RightHandThumb2
    Some(34), // 35 RightHandThumb3
    Some(32), // 36 RightHandIndex1
    Some(36), // 37 RightHandIndex2
    Some(37), // 38 RightHandIndex3
    Some(32), // 39 RightHandMiddle1
    Some(39), // 40 RightHandMiddle2
    Some(40), // 41 RightHandMiddle3
    Some(32), // 42 RightHandRing1
    Some(42), // 43 RightHandRing2
    Some(43), // 44 RightHandRing3
    Some(32), // 45 RightHandPinky1
    Some(45), // 46 RightHandPinky2
    Some(46), // 47 RightHandPinky3
    Some(1),  // 48 LeftUpLeg
    Some(48), // 49 LeftLeg
    Some(49), // 50 LeftFoot
    Some(50), // 51 LeftToeBase
    Some(51), // 52 LeftToe1
    Some(51), // 53 LeftToe2
    Some(51), // 54 LeftToe3
    Some(51), // 55 LeftToe4
    Some(51), // 56 LeftToe5
    Some(1),  // 57 RightUpLeg
    Some(57), // 58 RightLeg
    Some(58), // 59 RightFoot
    Some(59), // 60 RightToeBase
    Some(60), // 61 RightToe1
    Some(60), // 62 RightToe2
    Some(60), // 63 RightToe3
    Some(60), // 64 RightToe4
    Some(60), // 65 RightToe5
];

/// Canonical Mixamo-compatible bone names in binding order.
#[must_use]
pub const fn bone_names() -> [&'static str; BONE_COUNT] {
    BONE_NAMES
}

/// Canonical parent indices in binding order (always `< child index`).
#[must_use]
pub const fn bone_parents() -> [Option<usize>; BONE_COUNT] {
    BONE_PARENTS
}

/// Builds the unified 66-bone Mixamo rest skeleton for the given human parameters.
#[must_use]
pub fn build_skeleton(params: &HumanParams) -> SkeletonData {
    let proportions = HumanProportions::from_params(params);
    build_skeleton_from_proportions(&proportions)
}

/// Builds a skeleton from already-resolved proportions.
#[must_use]
pub fn build_skeleton_from_proportions(proportions: &HumanProportions) -> SkeletonData {
    let points = proportions.bone_points();
    build_skeleton_from_points(&points)
}

/// Builds a 66-bone Mixamo rest skeleton from exact anatomical joint positions
/// (used directly by the MakeHuman morphed mesh engine so every joint —
/// including all 30 finger bones and 10 toe bones — sits at its exact vertex landmark).
#[must_use]
pub fn build_skeleton_from_points(points: &[Vec3; BONE_COUNT]) -> SkeletonData {
    let mut bones = Vec::with_capacity(BONE_COUNT);
    let mut global_rest_matrices = Vec::with_capacity(BONE_COUNT);
    let mut inverse_bind_matrices = Vec::with_capacity(BONE_COUNT);

    for index in 0..BONE_COUNT {
        let parent = BONE_PARENTS[index];
        let point = points[index];
        let global = Mat4::from_translation(point);
        let local_translation = match parent {
            Some(parent_index) => point - points[parent_index],
            None => point,
        };
        bones.push(BoneData {
            name: BONE_NAMES[index].to_owned(),
            parent_index: parent,
            rest_local: Mat4::from_translation(local_translation),
        });
        global_rest_matrices.push(global);
        inverse_bind_matrices.push(global.inverse());
    }

    SkeletonData {
        bones,
        global_rest_matrices,
        inverse_bind_matrices,
    }
}
