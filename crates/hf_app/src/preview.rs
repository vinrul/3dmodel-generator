use bevy::hierarchy::DespawnRecursiveExt;
use bevy::math::Mat4;
use bevy::pbr::wireframe::{Wireframe, WireframePlugin};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::render::{render_asset::RenderAssetUsages, view::NoFrustumCulling};
use hf_core::{DirtyFlags, HumanParams};
use hf_mesh::makehuman::build_makehuman_model_ex;
use hf_mesh::{
    build_human_with_templates, BuiltModel, HumanGenerator, MaterialSlot, ModelGenerator, SubMesh,
};
use hf_rig::{evaluate_age_profile, AgeProfile};
use hf_ui::ShadingMode;

use crate::animation::{apply_preview_pose, PreviewPose};
use crate::preview_materials::{preview_material, update_preview_textures, PreviewTextures};
use crate::scene::Turntable;
use crate::session::{ModularCatalog, UiSession};

#[derive(Resource)]
pub struct PreviewModel {
    pub model: BuiltModel,
    pub height: f32,
    pub age_profile: AgeProfile,
    pub revision: u64,
    pub clips_stale: bool,
}

impl PreviewModel {
    #[must_use]
    pub fn build(params: &HumanParams) -> Self {
        let model = HumanGenerator
            .build_model(&hf_core::GeneratorPayload::Human(params.clone()))
            .unwrap_or_else(|error| {
                warn!("Failed to build human preview: {error}");
                BuiltModel::new(hf_core::GeneratorKind::Human, None, Vec::new(), Vec::new())
            });
        let height = model
            .submeshes
            .iter()
            .filter(|submesh| submesh.material_slot == MaterialSlot::Skin)
            .flat_map(|submesh| submesh.vertices.iter())
            .map(|vertex| vertex.position[1])
            .fold(0.0_f32, f32::max)
            .max(1.0);
        Self {
            model,
            height,
            age_profile: evaluate_age_profile(params.profile.age, params.profile.gender),
            revision: 0,
            clips_stale: false,
        }
    }
}

#[derive(Component)]
pub struct ModelRoot;

#[derive(Component)]
pub struct ModelPart(pub usize);

pub struct PreviewPlugin;

impl Plugin for PreviewPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(WireframePlugin)
            .init_resource::<PreviewPose>()
            .init_resource::<PreviewTextures>()
            .add_systems(
                PostUpdate,
                (
                    update_preview_textures,
                    rebuild_preview,
                    sync_model_visibility,
                    apply_preview_pose,
                    draw_bone_overlay,
                )
                    .chain(),
            );
    }
}

#[allow(clippy::too_many_arguments)]
fn rebuild_preview(
    mut commands: Commands,
    mut session: ResMut<crate::session::Session>,
    mut preview: ResMut<PreviewModel>,
    ui: Res<UiSession>,
    catalog: Res<ModularCatalog>,
    textures: Res<PreviewTextures>,
    roots: Query<Entity, With<ModelRoot>>,
    parts: Query<(&ModelPart, &Mesh3d, &MeshMaterial3d<StandardMaterial>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    session.dirty.remove(DirtyFlags::ANIMATION);
    let dragging = session.drag_snapshot.is_some();
    if !session.dirty.intersects(DirtyFlags::RIG_AND_MESH) {
        // Refresh deferred animation clips once the user finishes dragging or selects a clip
        if preview.clips_stale && (!dragging || ui.state.selected_clip > 0) {
            if let Some(skeleton) = &preview.model.skeleton {
                preview.model.animations =
                    hf_rig::builtin_animation_clips(skeleton, &preview.age_profile);
                preview.clips_stale = false;
                preview.revision = preview.revision.wrapping_add(1);
            }
        }
        return;
    }
    let Some(root) = roots.iter().next() else {
        return;
    };
    let Some(params) = session.project.payload.as_human() else {
        return;
    };

    // Defer expensive 360-frame IK animation baking while actively dragging a slider in T-Pose
    let need_clips = !dragging || ui.state.selected_clip > 0 || preview.model.animations.is_empty();

    let mut model = match build_makehuman_model_ex(params, &catalog.0, need_clips) {
        Some(Ok(model)) => model,
        Some(Err(error)) => {
            warn!("MakeHuman mesh rebuild failed: {error}");
            session.dirty = DirtyFlags::NONE;
            return;
        }
        None => match build_human_with_templates(params, &catalog.0) {
            Ok(model) => model,
            Err(error) => {
                warn!("Human mesh rebuild failed: {error}");
                session.dirty = DirtyFlags::NONE;
                return;
            }
        },
    };
    if !need_clips {
        model.animations = std::mem::take(&mut preview.model.animations);
    }

    let height = model
        .submeshes
        .iter()
        .filter(|submesh| submesh.material_slot == MaterialSlot::Skin)
        .flat_map(|submesh| submesh.vertices.iter())
        .map(|vertex| vertex.position[1])
        .fold(0.0_f32, f32::max)
        .max(1.0);

    let age_profile = evaluate_age_profile(params.profile.age, params.profile.gender);

    // Fast path: if spawned entities match the new submesh layout (true on 100% of slider drags!),
    // update GPU Mesh positions/normals IN PLACE with zero entity despawn/respawn overhead!
    let drawable_indices: Vec<usize> = model
        .submeshes
        .iter()
        .enumerate()
        .filter(|(_, s)| !s.vertices.is_empty() && !s.indices.is_empty())
        .map(|(i, _)| i)
        .collect();
    let can_update_in_place = parts.iter().count() == drawable_indices.len()
        && parts.iter().all(|(part, mesh_handle, _)| {
            let Some(new_sub) = model.submeshes.get(part.0) else {
                return false;
            };
            let Some(old_sub) = preview.model.submeshes.get(part.0) else {
                return false;
            };
            let Some(gpu_mesh) = meshes.get(&mesh_handle.0) else {
                return false;
            };
            new_sub.material_slot == old_sub.material_slot
                && new_sub.vertices.len() == old_sub.vertices.len()
                && new_sub.indices.len() == old_sub.indices.len()
                && gpu_mesh.count_vertices() == new_sub.vertices.len()
        });

    if can_update_in_place {
        for (part, mesh_handle, mat_handle) in &parts {
            let submesh = &model.submeshes[part.0];
            if let Some(gpu_mesh) = meshes.get_mut(&mesh_handle.0) {
                if let Some(VertexAttributeValues::Float32x3(positions)) =
                    gpu_mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
                {
                    for (dst, v) in positions.iter_mut().zip(&submesh.vertices) {
                        *dst = v.position;
                    }
                }
                if let Some(VertexAttributeValues::Float32x3(normals)) =
                    gpu_mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL)
                {
                    for (dst, v) in normals.iter_mut().zip(&submesh.vertices) {
                        *dst = v.normal;
                    }
                }
            }
            if let Some(material) = materials.get_mut(&mat_handle.0) {
                *material = preview_material(&submesh.material_slot, params, &textures);
            }
        }
    } else {
        commands.entity(root).despawn_descendants();
        commands.entity(root).with_children(|parent| {
            for (index, submesh) in model.submeshes.iter().enumerate() {
                if submesh.vertices.is_empty() || submesh.indices.is_empty() {
                    continue;
                }
                let mesh = meshes.add(submesh_to_mesh(submesh));
                let material =
                    materials.add(preview_material(&submesh.material_slot, params, &textures));

                let mut entity = parent.spawn((
                    Mesh3d(mesh),
                    MeshMaterial3d(material),
                    Transform::default(),
                    Visibility::Inherited,
                    ModelPart(index),
                ));
                if model.skeleton.is_some() {
                    entity.insert(NoFrustumCulling);
                }
                if ui.state.shading == ShadingMode::Wire {
                    entity.insert(Wireframe);
                }
                if ui.state.shading == ShadingMode::Bones {
                    entity.insert(Visibility::Hidden);
                }
            }
        });
    }

    preview.model = model;
    preview.height = height;
    preview.age_profile = age_profile;
    preview.clips_stale = !need_clips;
    preview.revision = preview.revision.wrapping_add(1);
    session.dirty = DirtyFlags::NONE;
}

fn sync_model_visibility(
    mut commands: Commands,
    ui: Res<UiSession>,
    mut parts: Query<(Entity, &mut Visibility), With<ModelPart>>,
    mut applied: Local<Option<ShadingMode>>,
) {
    if applied.as_ref() == Some(&ui.state.shading) {
        return;
    }
    *applied = Some(ui.state.shading);
    for (entity, mut visibility) in &mut parts {
        match ui.state.shading {
            ShadingMode::Solid | ShadingMode::Wire => {
                commands.entity(entity).remove::<Wireframe>();
                *visibility = Visibility::Inherited;
                if ui.state.shading == ShadingMode::Wire {
                    commands.entity(entity).insert(Wireframe);
                }
            }
            ShadingMode::Bones => {
                commands.entity(entity).remove::<Wireframe>();
                *visibility = Visibility::Hidden;
            }
        }
    }
}

fn draw_bone_overlay(
    ui: Res<UiSession>,
    preview: Res<PreviewModel>,
    pose: Res<PreviewPose>,
    turntables: Query<&Transform, With<Turntable>>,
    mut gizmos: Gizmos,
) {
    if ui.state.shading != ShadingMode::Bones {
        return;
    }
    let Some(skeleton) = preview.model.skeleton.as_ref() else {
        return;
    };
    let root_matrix = turntables
        .iter()
        .next()
        .map_or(Mat4::IDENTITY, |transform| transform.compute_matrix());
    let globals = &pose.globals;

    let color = Color::srgb(0.32, 0.58, 1.0);
    let finger_toe_color = Color::srgb(0.38, 0.85, 0.68);
    for (index, global) in globals.iter().enumerate() {
        let is_detail = matches!(index, 14..=28 | 33..=47 | 52..=56 | 61..=65);
        let position = root_matrix.transform_point3(global.w_axis.truncate());
        if let Some(parent) = skeleton.bones[index].parent_index {
            if let Some(parent_global) = globals.get(parent) {
                let parent_position = root_matrix.transform_point3(parent_global.w_axis.truncate());
                gizmos.line(
                    parent_position,
                    position,
                    if is_detail { finger_toe_color } else { color },
                );
            }
        }
        let size = if is_detail { 0.0035 } else { 0.010 };
        let joint_color = if is_detail {
            Color::srgb(0.65, 0.96, 0.84)
        } else {
            Color::srgb(0.75, 0.88, 1.0)
        };
        gizmos.line(position - Vec3::X * size, position + Vec3::X * size, joint_color);
        gizmos.line(position - Vec3::Y * size, position + Vec3::Y * size, joint_color);
        gizmos.line(position - Vec3::Z * size, position + Vec3::Z * size, joint_color);
    }
}

fn submesh_to_mesh(submesh: &SubMesh) -> Mesh {
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_POSITION,
        submesh
            .vertices
            .iter()
            .map(|vertex| vertex.position)
            .collect::<Vec<_>>(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_NORMAL,
        submesh
            .vertices
            .iter()
            .map(|vertex| vertex.normal)
            .collect::<Vec<_>>(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_0,
        submesh
            .vertices
            .iter()
            .map(|vertex| vertex.uv)
            .collect::<Vec<_>>(),
    );
    mesh.insert_indices(Indices::U32(submesh.indices.clone()));
    mesh
}
