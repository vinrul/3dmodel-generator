use bevy::prelude::*;
use bevy::render::mesh::VertexAttributeValues;
use hf_rig::{evaluate_pose, evaluate_t_pose};

use crate::preview::{ModelPart, PreviewModel};
use crate::session::UiSession;

#[derive(Resource, Default)]
pub(crate) struct PreviewPose {
    pub globals: Vec<Mat4>,
    palette: Vec<Mat4>,
    applied: Option<(u64, usize, f32)>,
}

pub(crate) fn advance_playback(
    time: Res<Time>,
    preview: Res<PreviewModel>,
    mut ui: ResMut<UiSession>,
) {
    let state = &mut ui.state;
    if !state.playing {
        return;
    }
    let Some(clip) = state
        .selected_clip
        .checked_sub(1)
        .and_then(|index| preview.model.animations.get(index))
    else {
        state.stop_playback();
        return;
    };
    let delta = time.delta_secs() * state.playback_speed;
    state.timeline_time = (state.timeline_time + delta).rem_euclid(clip.duration);
}

pub(crate) fn apply_preview_pose(
    preview: Res<PreviewModel>,
    mut pose: ResMut<PreviewPose>,
    ui: Res<UiSession>,
    parts: Query<(&Mesh3d, &ModelPart)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(skeleton) = &preview.model.skeleton else {
        pose.globals.clear();
        pose.applied = None;
        return;
    };
    let state = &ui.state;
    let key = (preview.revision, state.selected_clip, state.timeline_time);
    if pose.applied == Some(key) {
        return;
    }

    let globals = state
        .selected_clip
        .checked_sub(1)
        .and_then(|index| preview.model.animations.get(index))
        .map_or_else(
            || evaluate_t_pose(skeleton),
            |clip| evaluate_pose(skeleton, clip, state.timeline_time, &preview.age_profile),
        );
    pose.palette.clear();
    pose.palette.extend(
        globals
            .iter()
            .zip(&skeleton.inverse_bind_matrices)
            .map(|(global, inverse_bind)| *global * *inverse_bind),
    );

    // BuiltModel owns the immutable rest vertices. Only position and normal
    // attributes in the render assets change as the timeline moves.
    for (handle, part) in &parts {
        let Some(mesh) = meshes.get_mut(handle) else {
            continue;
        };
        let rest = &preview.model.submeshes[part.0].vertices;

        if let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
        {
            for (position, vertex) in positions.iter_mut().zip(rest) {
                let point = Vec3::from_array(vertex.position);
                *position = blend_skin(vertex, &pose.palette, |matrix| {
                    matrix.transform_point3(point)
                })
                .to_array();
            }
        }
        if let Some(VertexAttributeValues::Float32x3(normals)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL)
        {
            for (normal, vertex) in normals.iter_mut().zip(rest) {
                let original = Vec3::from_array(vertex.normal);
                let blended = blend_skin(vertex, &pose.palette, |matrix| {
                    matrix.transform_vector3(original)
                });
                *normal = blended.try_normalize().unwrap_or(original).to_array();
            }
        }
    }

    pose.globals = globals;
    pose.applied = Some(key);
}

#[inline]
fn blend_skin(
    vertex: &hf_mesh::Vertex,
    palette: &[Mat4],
    transform: impl Fn(Mat4) -> Vec3,
) -> Vec3 {
    vertex
        .joints
        .into_iter()
        .zip(vertex.weights)
        .map(|(joint, weight)| transform(palette[usize::from(joint)]) * weight)
        .sum()
}
