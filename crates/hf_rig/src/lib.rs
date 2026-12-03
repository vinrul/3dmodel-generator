#![forbid(unsafe_code)]
//! Humanoid skeleton, age curves and proportion solver for HumanForge.
//!
//! `hf_rig` is deliberately independent of `hf_mesh`: it turns `HumanParams`
//! into a world-space 26-bone rest skeleton, an [`AgeProfile`] and a set of
//! anatomical proportion landmarks. `hf_mesh` consumes those landmarks to
//! build the seamless organic mesh, and `hf_export` will later reuse the exact
//! same skeleton for glTF skins and animations.

pub mod age;
mod animation;
mod mixamo_clips;
pub mod proportions;
pub mod skeleton;

use glam::{Mat4, Quat};

pub use age::{evaluate_age_profile, AgeProfile, MAX_RIG_AGE, MIN_RIG_AGE};
pub use animation::evaluate_pose;
pub use mixamo_clips::{builtin_animation_clips, evaluate_t_pose};
pub use proportions::HumanProportions;
pub use skeleton::{
    bone_names, bone_parents, build_skeleton, build_skeleton_from_points,
    build_skeleton_from_proportions, BONE_COUNT,
};

/// One bone in a generator-agnostic skeleton hierarchy.
///
/// `parent_index` is always strictly smaller than the bone's own index, which
/// guarantees the flattened arrays are already in topological order.
#[derive(Debug, Clone, PartialEq)]
pub struct BoneData {
    pub name: String,
    pub parent_index: Option<usize>,
    pub rest_local: Mat4,
}

/// Shared skeleton payload attached to rigged [`hf_mesh::BuiltModel`]s.
///
/// Static generators (future `Building` / `Prop`) leave
/// `BuiltModel::skeleton` as `None` and simply omit this structure.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SkeletonData {
    pub bones: Vec<BoneData>,
    /// World-space rest matrix per bone, already in topological order.
    pub global_rest_matrices: Vec<Mat4>,
    /// Must have exactly one matrix per bone in `bones`.
    pub inverse_bind_matrices: Vec<Mat4>,
}

impl SkeletonData {
    #[must_use]
    pub fn bone_count(&self) -> usize {
        self.bones.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.bones.is_empty()
    }

    /// World-space rest head positions in the same order as `bones`.
    #[must_use]
    pub fn rest_positions(&self) -> Vec<glam::Vec3> {
        self.global_rest_matrices
            .iter()
            .map(|matrix| matrix.w_axis.truncate())
            .collect()
    }

    /// Validates bone count, parent ordering and matrix consistency.
    pub fn validate(&self) -> Result<(), SkeletonError> {
        if self.bones.len() != BONE_COUNT {
            return Err(SkeletonError::BoneCount {
                found: self.bones.len(),
            });
        }
        if self.global_rest_matrices.len() != self.bones.len()
            || self.inverse_bind_matrices.len() != self.bones.len()
        {
            return Err(SkeletonError::MatrixCount);
        }
        let expected_names = bone_names();
        let expected_parents = bone_parents();
        for (index, bone) in self.bones.iter().enumerate() {
            if bone.name != expected_names[index] {
                return Err(SkeletonError::BoneName {
                    index,
                    expected: expected_names[index].to_owned(),
                    found: bone.name.clone(),
                });
            }
            if bone.parent_index != expected_parents[index] {
                return Err(SkeletonError::ParentOrder {
                    index,
                    parent: bone.parent_index,
                });
            }
            if let Some(parent) = bone.parent_index {
                if parent >= index {
                    return Err(SkeletonError::ParentOrder {
                        index,
                        parent: Some(parent),
                    });
                }
            }
            if !matrix_is_finite(&self.global_rest_matrices[index])
                || !matrix_is_finite(&self.inverse_bind_matrices[index])
            {
                return Err(SkeletonError::NonFiniteMatrix { index });
            }
            let product = self.global_rest_matrices[index] * self.inverse_bind_matrices[index];
            if !matrix_is_finite(&product) || (product - Mat4::IDENTITY).to_cols_array().iter().any(|v| v.abs() > 1.0e-3) {
                return Err(SkeletonError::InvalidInverseBind { index });
            }
        }
        Ok(())
    }
}

fn matrix_is_finite(matrix: &Mat4) -> bool {
    matrix.to_cols_array().iter().all(|value| value.is_finite())
}

/// Error type for skeleton contract violations.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SkeletonError {
    #[error("skeleton has {found} bones, expected {expected}", expected = BONE_COUNT)]
    BoneCount { found: usize },

    #[error("skeleton matrix arrays do not match the bone count")]
    MatrixCount,

    #[error("bone {index} is named '{found}', expected '{expected}'")]
    BoneName {
        index: usize,
        expected: String,
        found: String,
    },

    #[error("bone {index} has invalid parent {parent:?}; parents must be strictly earlier")]
    ParentOrder {
        index: usize,
        parent: Option<usize>,
    },

    #[error("bone {index} has a non-finite rest or inverse-bind matrix")]
    NonFiniteMatrix { index: usize },

    #[error("bone {index} inverse-bind matrix is not the inverse of its global rest matrix")]
    InvalidInverseBind { index: usize },
}

/// Per-bone rotation keyframes, stored as `(time_seconds, local_rotation)`.
#[derive(Debug, Clone, PartialEq)]
pub struct BoneRotationTrack {
    pub bone_index: usize,
    pub rotations: Vec<(f32, Quat)>,
}

/// Rotation-only normalized animation clip.
#[derive(Debug, Clone, PartialEq)]
pub struct AnimationClipData {
    /// `Idle`, `Walk`, `Run`, `Salute`, `Wave`, `Sit`, ...
    pub name: String,
    /// Looping duration in seconds.
    pub duration: f32,
    pub tracks: Vec<BoneRotationTrack>,
    /// `(time_seconds, hips_y_offset_as_fraction_of_leg_length)`.
    pub hips_y_offset_ratio: Vec<(f32, f32)>,
}

