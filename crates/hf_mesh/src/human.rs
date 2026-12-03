use std::f32::consts::TAU;

use glam::{Vec2, Vec3};
use hf_core::{GeneratorKind, GeneratorPayload, HumanParams};
use hf_rig::{build_skeleton_from_proportions, builtin_animation_clips};

use crate::glb_loader::{TemplateCatalog, TemplateCategory};
use crate::head_face;
use crate::human_body::build_body;
use crate::model::{BuiltModel, MaterialSlot, MeshError, ModelGenerator, SubMesh, Vertex};
use crate::normals::{area_weighted_normals, triangulate_quads};
use crate::quad_mesh::QuadMesh;
use crate::skinning::{anatomical_skin_weights, bone_points, skin_weights};

/// Converts a subdivided quad cage into the generator-agnostic `SubMesh`.
pub fn quad_mesh_to_submesh(
    mesh: &QuadMesh,
    name: impl Into<String>,
    slot: MaterialSlot,
    bones: &[Vec3; hf_rig::BONE_COUNT],
    height: f32,
) -> SubMesh {
    convert_quad_mesh(mesh, name, slot, height, |_, position| {
        skin_weights(position, bones)
    })
}

fn convert_quad_mesh(
    mesh: &QuadMesh,
    name: impl Into<String>,
    slot: MaterialSlot,
    height: f32,
    weights_for: impl Fn(usize, Vec3) -> ([u16; 4], [f32; 4]),
) -> SubMesh {
    let triangles = triangulate_quads(&mesh.quads);
    let normals = area_weighted_normals(&mesh.positions, &triangles);
    let min_y = mesh
        .positions
        .iter()
        .map(|position| position.y)
        .fold(f32::INFINITY, f32::min);
    let safe_height = height.max(0.2);

    let mut vertices = Vec::with_capacity(mesh.positions.len());
    for (index, position) in mesh.positions.iter().enumerate() {
        let (joints, weights) = weights_for(index, *position);
        let u = 0.5 + position.x.atan2(position.z) / TAU;
        let v = ((position.y - min_y) / safe_height).clamp(0.0, 1.0);
        vertices.push(Vertex {
            position: position.to_array(),
            normal: normals[index].to_array(),
            uv: Vec2::new(u, v).to_array(),
            joints,
            weights,
        });
    }

    let indices = triangles
        .iter()
        .flat_map(|triangle| triangle.iter().copied())
        .collect();

    SubMesh {
        name: name.into(),
        material_slot: slot,
        vertices,
        indices,
    }
}

fn head_submesh(
    mesh: &QuadMesh,
    name: impl Into<String>,
    slot: MaterialSlot,
    height: f32,
) -> SubMesh {
    convert_quad_mesh(mesh, name, slot, height, |_, _| {
        ([6, 0, 0, 0], [1.0, 0.0, 0.0, 0.0])
    })
}

/// Builds the connected procedural human and its fitted 26-bone animation library.
pub fn build_human_model(params: &HumanParams) -> Result<BuiltModel, MeshError> {
    build_human_with_templates(params, &TemplateCatalog::default())
}

pub fn build_human_with_templates(
    params: &HumanParams,
    catalog: &TemplateCatalog,
) -> Result<BuiltModel, MeshError> {
    if let Some(result) = crate::makehuman::build_makehuman_model(params, catalog) {
        return result;
    }
    let body = build_body(params);
    let skeleton = build_skeleton_from_proportions(body.shape());
    let bones = bone_points(&skeleton);

    let mut submeshes = Vec::with_capacity(3);
    submeshes.push(convert_quad_mesh(
        &body.mesh,
        "Skin",
        MaterialSlot::Skin,
        body.height(),
        |index, position| anatomical_skin_weights(position, &bones, body.skin_regions[index]),
    ));

    let face_surface = head_face::FaceSurface::new(&body);
    let eye_shells = head_face::build_eye_quads(&body, params, &face_surface);
    for (index, sclera) in eye_shells.sclera.iter().enumerate() {
        submeshes.push(head_submesh(
            sclera,
            format!("EyeWhite.{}", index + 1),
            MaterialSlot::Generic("eye_white".to_owned()),
            body.height(),
        ));
    }
    for (index, iris) in eye_shells.iris.iter().enumerate() {
        submeshes.push(head_submesh(
            iris,
            format!("Eye.{}", index + 1),
            MaterialSlot::Eyes,
            body.height(),
        ));
    }
    submeshes.push(head_submesh(
        &head_face::build_mouth_quads(&body, params, &face_surface),
        "Lips",
        MaterialSlot::Generic("lips".to_owned()),
        body.height(),
    ));
    for (index, brow) in head_face::build_eyebrow_quads(&body, params, &face_surface)
        .iter()
        .enumerate()
    {
        submeshes.push(head_submesh(
            brow,
            format!("Eyebrow.{}", index + 1),
            MaterialSlot::Hair,
            body.height(),
        ));
    }

    let external_hair = catalog.fit(
        TemplateCategory::Hair,
        &params.hair.style_preset,
        &skeleton,
        body.height(),
    );
    if external_hair.is_empty() {
        if let Some(hair) = crate::hair::build_hair_quads(&body, params) {
            submeshes.push(head_submesh(
                &hair,
                "Hair",
                MaterialSlot::Hair,
                body.height(),
            ));
        }
    } else {
        submeshes.extend(external_hair);
    }
    if let Some(facial) = crate::hair::build_facial_hair_quads(&body, params) {
        submeshes.push(head_submesh(
            &facial,
            "FacialHair",
            MaterialSlot::Hair,
            body.height(),
        ));
    }

    let outfit = &params.wardrobe;
    let fit = |category, id| catalog.fit(category, id, &skeleton, body.height());
    let external = [
        fit(TemplateCategory::Top, &outfit.top_id),
        fit(TemplateCategory::Bottom, &outfit.bottom_id),
        fit(TemplateCategory::Shoes, &outfit.shoe_id),
    ];
    let [has_top, has_bottom, has_shoes] = external.each_ref().map(|meshes| !meshes.is_empty());
    let skin = &mut submeshes[0];
    let mut wardrobe =
        crate::wardrobe::build_shells(&body, skin, params, [has_top, has_bottom, has_shoes]);
    crate::wardrobe::mark_covered_by_templates(skin, &external, &mut wardrobe.covered);
    let mut index = 0;
    skin.indices.retain(|_| {
        let keep = !wardrobe.covered[index / 3];
        index += 1;
        keep
    });
    submeshes.extend(wardrobe.meshes);
    submeshes.extend(external.into_iter().flatten());
    let hat = fit(TemplateCategory::Hat, &outfit.hat_id);
    if hat.is_empty() {
        submeshes.extend(crate::wardrobe_details::hat(body.shape(), &outfit.hat_id));
    } else {
        submeshes.extend(hat);
    }
    for id in &outfit.accessories {
        let accessories = fit(TemplateCategory::Accessory, id);
        if accessories.is_empty() {
            let top = submeshes
                .iter()
                .find(|mesh| mesh.material_slot == MaterialSlot::TopCloth);
            let accessory = crate::wardrobe_details::accessory(body.shape(), id, top);
            submeshes.extend(accessory);
        } else {
            submeshes.extend(accessories);
        }
    }
    submeshes.extend(crate::wardrobe_details::badges(
        params,
        &submeshes,
        body.height(),
    ));
    let animations = builtin_animation_clips(&skeleton, &body.shape().age_profile);
    let model = BuiltModel::new(GeneratorKind::Human, Some(skeleton), submeshes, animations);
    model.validate()?;
    Ok(model)
}

/// Procedural human generator registered with `hf_app`.
#[derive(Debug, Clone, Copy, Default)]
pub struct HumanGenerator;

impl ModelGenerator for HumanGenerator {
    fn kind(&self) -> GeneratorKind {
        GeneratorKind::Human
    }

    fn display_name(&self) -> &'static str {
        "Human"
    }

    fn build_model(&self, payload: &GeneratorPayload) -> Result<BuiltModel, MeshError> {
        match payload {
            GeneratorPayload::Human(params) => build_human_model(params),
        }
    }
}
