//! Native pure-Rust glTF 2.0 Binary (`.glb`) writer.
//!
//! Accepts any [`BuiltModel`] — rigged humans/animals with
//! `skeleton: Some(..)` and future static buildings/props with
//! `skeleton: None` — plus the baked texture set and the selected
//! animation clips, and emits a spec-conformant GLB with meshes, skins,
//! PBR materials, embedded PNG albedos and keyframe animations.

use std::collections::BTreeMap;
use std::io::Cursor;

use gltf_json::accessor::{self, ComponentType, GenericComponentType, Type};
use gltf_json::animation::{self as anim, Interpolation, Property};
use gltf_json::buffer::{self, Target};
use gltf_json::image as gj_image;
use gltf_json::material::{self as gj_material, AlphaMode};
use gltf_json::mesh::{self as gj_mesh, Semantic};
use gltf_json::scene::{Node as GjNode, Scene, UnitQuaternion};
use gltf_json::skin::{self as gj_skin, Skin};
use gltf_json::texture as gj_texture;
use gltf_json::validation::{Checked, USize64};
use gltf_json::{Asset, Index, Root};
use hf_mesh::{BuiltModel, SubMesh};
use hf_rig::{AnimationClipData, SkeletonData};
use image::ImageFormat;

use crate::{BakedMaterial, BakedTextureSet, ExportError, GLB_MAGIC};

/// The rig animates hips translation offsets for this bone index.
const HIPS_BONE: usize = 1;

/// Rest TRS extracted from one bone's `rest_local` matrix.
#[derive(Clone, Copy)]
struct BoneTransform {
    translation: [f32; 3],
    rotation: [f32; 4],
}

/// Writes the model to a complete `.glb` byte stream.
pub fn write_glb(
    model: &BuiltModel,
    textures: &BakedTextureSet,
    clips: &[&AnimationClipData],
) -> Result<Vec<u8>, ExportError> {
    model.validate()?;
    let skeleton = model.skeleton.as_ref();
    let mut doc = Document::new();
    write_model(&mut doc, model, textures, clips, skeleton)?;
    Ok(doc.finish())
}

fn write_model(
    doc: &mut Document,
    model: &BuiltModel,
    textures: &BakedTextureSet,
    clips: &[&AnimationClipData],
    skeleton: Option<&SkeletonData>,
) -> Result<(), ExportError> {
    let drawable: Vec<&SubMesh> = model
        .submeshes
        .iter()
        .filter(|mesh| !mesh.vertices.is_empty() && !mesh.indices.is_empty())
        .collect();
    if drawable.is_empty() {
        return Err(ExportError::InvalidModel(
            "model contains no drawable triangles".to_owned(),
        ));
    }

    // Materials (with embedded PNG albedos), one per unique slot in draw order.
    // Distinct `Badge3D` decals get distinct materials: each may carry its own
    // logo texture even though they share the generic `badge_3d` label.
    let mut materials: BTreeMap<String, Index<gj_material::Material>> = BTreeMap::new();
    for submesh in &drawable {
        let key = slot_key(&submesh.material_slot);
        if materials.contains_key(&key) {
            continue;
        }
        let baked = textures.get(&submesh.material_slot);
        let face_accessory = BakedMaterial::for_face_accessory(&submesh.material_slot);
        let material = doc.push_material(baked.or(face_accessory.as_ref()))?;
        materials.insert(key, material);
    }

    // One glTF mesh whose primitives mirror the submeshes 1:1.
    let primitives: Vec<_> = drawable
        .iter()
        .map(|submesh| {
            doc.push_primitive(
                submesh,
                skeleton.is_some(),
                materials[&slot_key(&submesh.material_slot)],
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mesh = doc.push_mesh(primitives, model.kind.display_name());

    // Bone nodes first (node index == bone index), then the mesh node.
    let bones = doc.push_bones(skeleton)?;
    let mesh_node = doc.push_node(
        Some(model.kind.display_name().to_owned()),
        Some(mesh),
        if skeleton.is_some() {
            Some(Index::new(0))
        } else {
            None
        },
    );

    let mut scene_nodes: Vec<Index<gltf_json::scene::Node>> = Vec::new();
    if let Some(skeleton) = skeleton {
        // The shared rig keeps a single parentless `Root` bone at index 0.
        scene_nodes.push(Index::new(0));
        scene_nodes.push(mesh_node);
        doc.push_skin(skeleton);
        for clip in clips {
            doc.push_animation(clip, &bones, skeleton);
        }
    } else {
        scene_nodes.push(mesh_node);
    }
    doc.root.scenes.push(Scene {
        extensions: None,
        extras: Default::default(),
        name: None,
        nodes: scene_nodes,
    });
    doc.root.scene = Some(Index::new(0));
    Ok(())
}

/// Unique material key: badges are discriminated by their decal id (each may
/// carry its own logo) and generic slots by their name (eye_white / lips / ...).
fn slot_key(slot: &hf_mesh::MaterialSlot) -> String {
    match slot {
        hf_mesh::MaterialSlot::Badge3D(id) => format!("badge_3d_{id}"),
        hf_mesh::MaterialSlot::Generic(name) => format!("generic_{name}"),
        hf_mesh::MaterialSlot::EyewearFrame(style) | hf_mesh::MaterialSlot::EyewearLens(style) => {
            format!("{}_{}", slot.label(), style.id())
        }
        hf_mesh::MaterialSlot::MaskCloth(style) => style.id().to_owned(),
        slot => slot.label().to_owned(),
    }
}

/// Converts an sRGB channel into the linear space glTF factors require.
fn srgb_to_linear(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn component_count(type_: Type) -> usize {
    match type_ {
        Type::Scalar => 1,
        Type::Vec2 => 2,
        Type::Vec3 => 3,
        Type::Vec4 | Type::Mat2 => 4,
        Type::Mat3 => 9,
        Type::Mat4 => 16,
    }
}

/// Sorts and de-duplicates keyframe times, guaranteeing at least two keys so
/// every animation sampler stays inside the glTF 2.0 spec.
fn sanitized_keys<T: Copy>(keys: &[(f32, T)], duration: f32) -> Vec<(f32, T)> {
    let mut sorted = keys.to_vec();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut merged: Vec<(f32, T)> = Vec::with_capacity(sorted.len());
    for (time, value) in sorted {
        if !time.is_finite() || time < 0.0 {
            continue;
        }
        match merged.last_mut() {
            Some(last) if (last.0 - time).abs() < 1.0e-6 => *last = (time, value),
            _ => merged.push((time, value)),
        }
    }
    if merged.len() == 1 {
        let (time, value) = merged[0];
        let span = if duration.is_finite() && duration > 0.0 {
            duration
        } else {
            1.0
        };
        merged.push((time + span, value));
    }
    merged
}

struct Document {
    root: Root,
    bin: Vec<u8>,
}

impl Document {
    fn new() -> Self {
        Self {
            root: Root {
                asset: Asset {
                    generator: Some("HumanForge 0.1".to_owned()),
                    ..Asset::default()
                },
                ..Root::default()
            },
            bin: Vec::new(),
        }
    }

    /// Appends bytes to the BIN chunk, aligned to the 4-byte boundary, and
    /// registers the covering buffer view.
    fn push_view(&mut self, bytes: &[u8], target: Option<Target>) -> Index<buffer::View> {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        let offset = self.bin.len() as u64;
        self.bin.extend_from_slice(bytes);
        self.root.buffer_views.push(buffer::View {
            buffer: Index::new(0),
            byte_length: USize64(bytes.len() as u64),
            byte_offset: Some(USize64(offset)),
            byte_stride: None,
            name: None,
            target: target.map(Checked::Valid),
            extensions: None,
            extras: Default::default(),
        });
        Index::new(self.root.buffer_views.len() as u32 - 1)
    }

    fn push_accessor(
        &mut self,
        view: Index<buffer::View>,
        count: usize,
        type_: Type,
        component: ComponentType,
        min: Option<serde_json::Value>,
        max: Option<serde_json::Value>,
    ) -> Index<accessor::Accessor> {
        self.root.accessors.push(accessor::Accessor {
            buffer_view: Some(view),
            byte_offset: None,
            count: USize64(count as u64),
            component_type: Checked::Valid(GenericComponentType(component)),
            extensions: None,
            extras: Default::default(),
            type_: Checked::Valid(type_),
            min,
            max,
            name: None,
            normalized: false,
            sparse: None,
        });
        Index::new(self.root.accessors.len() as u32 - 1)
    }

    /// Writes tightly packed float data (with optional min/max bounds).
    fn push_floats(
        &mut self,
        values: &[f32],
        type_: Type,
        min_max: bool,
    ) -> Index<accessor::Accessor> {
        let size = component_count(type_);
        let mut bytes = Vec::with_capacity(values.len() * 4);
        for value in values {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let (min, max) = if min_max {
            let mut lo = vec![f32::INFINITY; size];
            let mut hi = vec![f32::NEG_INFINITY; size];
            for chunk in values.chunks(size) {
                for (channel, value) in chunk.iter().enumerate() {
                    lo[channel] = lo[channel].min(*value);
                    hi[channel] = hi[channel].max(*value);
                }
            }
            (
                Some(serde_json::Value::Array(
                    lo.into_iter().map(serde_json::Value::from).collect(),
                )),
                Some(serde_json::Value::Array(
                    hi.into_iter().map(serde_json::Value::from).collect(),
                )),
            )
        } else {
            (None, None)
        };
        let view = self.push_view(&bytes, Some(Target::ArrayBuffer));
        self.push_accessor(
            view,
            values.len() / size,
            type_,
            ComponentType::F32,
            min,
            max,
        )
    }

    fn push_u16s(&mut self, values: &[u16], type_: Type) -> Index<accessor::Accessor> {
        let size = component_count(type_);
        let mut bytes = Vec::with_capacity(values.len() * 2);
        for value in values {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let view = self.push_view(&bytes, Some(Target::ArrayBuffer));
        self.push_accessor(
            view,
            values.len() / size,
            type_,
            ComponentType::U16,
            None,
            None,
        )
    }

    fn push_indices(&mut self, indices: &[u32]) -> Index<accessor::Accessor> {
        let mut bytes = Vec::with_capacity(indices.len() * 4);
        for index in indices {
            bytes.extend_from_slice(&index.to_le_bytes());
        }
        let view = self.push_view(&bytes, Some(Target::ElementArrayBuffer));
        self.push_accessor(
            view,
            indices.len(),
            Type::Scalar,
            ComponentType::U32,
            None,
            None,
        )
    }

    fn push_material(
        &mut self,
        baked: Option<&BakedMaterial>,
    ) -> Result<Index<gj_material::Material>, ExportError> {
        // Slots without baked inputs still export as a tasteful neutral grey.
        let fallback = BakedMaterial::opaque([0.55, 0.56, 0.58]);
        let material = baked.unwrap_or(&fallback);
        let [r, g, b, a] = material.base_color_factor;
        let factor = [srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b), a];
        let base_color_texture = material
            .albedo
            .as_ref()
            .map(|image| self.push_texture(image))
            .transpose()?;
        let alpha_mode = if material.alpha_blend {
            AlphaMode::Blend
        } else {
            AlphaMode::Opaque
        };
        self.root.materials.push(gj_material::Material {
            alpha_mode: Checked::Valid(alpha_mode),
            double_sided: material.double_sided || material.albedo.is_some(),
            name: None,
            pbr_metallic_roughness: gj_material::PbrMetallicRoughness {
                base_color_factor: gj_material::PbrBaseColorFactor(factor),
                base_color_texture: base_color_texture.map(|index| gj_texture::Info {
                    index,
                    tex_coord: 0,
                    extensions: None,
                    extras: Default::default(),
                }),
                metallic_factor: gj_material::StrengthFactor(material.metallic_factor),
                roughness_factor: gj_material::StrengthFactor(material.roughness_factor),
                ..Default::default()
            },
            ..Default::default()
        });
        Ok(Index::new(self.root.materials.len() as u32 - 1))
    }

    /// PNG-encodes one albedo atlas and registers its image + texture.
    fn push_texture(
        &mut self,
        albedo: &image::RgbaImage,
    ) -> Result<Index<gj_texture::Texture>, ExportError> {
        let mut png = Vec::new();
        albedo
            .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
            .map_err(|error| ExportError::Texture(error.to_string()))?;
        let view = self.push_view(&png, None);
        self.root.images.push(gj_image::Image {
            buffer_view: Some(view),
            mime_type: Some(gj_image::MimeType("image/png".to_owned())),
            name: None,
            uri: None,
            extensions: None,
            extras: Default::default(),
        });
        let source = Index::new(self.root.images.len() as u32 - 1);
        self.root.textures.push(gj_texture::Texture {
            name: None,
            sampler: None,
            source,
            extensions: None,
            extras: Default::default(),
        });
        Ok(Index::new(self.root.textures.len() as u32 - 1))
    }

    fn push_primitive(
        &mut self,
        submesh: &SubMesh,
        rigged: bool,
        material: Index<gj_material::Material>,
    ) -> Result<gj_mesh::Primitive, ExportError> {
        let vertices = &submesh.vertices;
        let mut attributes = BTreeMap::new();

        let positions: Vec<f32> = vertices.iter().flat_map(|v| v.position).collect();
        let accessor = self.push_floats(&positions, Type::Vec3, true);
        attributes.insert(Checked::Valid(Semantic::Positions), accessor);

        let normals: Vec<f32> = vertices.iter().flat_map(|v| v.normal).collect();
        let accessor = self.push_floats(&normals, Type::Vec3, false);
        attributes.insert(Checked::Valid(Semantic::Normals), accessor);

        let uvs: Vec<f32> = vertices.iter().flat_map(|v| v.uv).collect();
        let accessor = self.push_floats(&uvs, Type::Vec2, false);
        attributes.insert(Checked::Valid(Semantic::TexCoords(0)), accessor);

        if rigged {
            let joints: Vec<u16> = vertices.iter().flat_map(|v| v.joints).collect();
            let accessor = self.push_u16s(&joints, Type::Vec4);
            attributes.insert(Checked::Valid(Semantic::Joints(0)), accessor);

            let weights: Vec<f32> = vertices.iter().flat_map(|v| v.weights).collect();
            let accessor = self.push_floats(&weights, Type::Vec4, false);
            attributes.insert(Checked::Valid(Semantic::Weights(0)), accessor);
        }

        let indices = self.push_indices(&submesh.indices);
        Ok(gj_mesh::Primitive {
            attributes,
            extensions: None,
            extras: Default::default(),
            indices: Some(indices),
            material: Some(material),
            mode: Checked::Valid(gj_mesh::Mode::Triangles),
            targets: None,
        })
    }

    fn push_mesh(
        &mut self,
        primitives: Vec<gj_mesh::Primitive>,
        name: &str,
    ) -> Index<gj_mesh::Mesh> {
        self.root.meshes.push(gj_mesh::Mesh {
            primitives,
            name: Some(name.to_owned()),
            weights: None,
            extensions: None,
            extras: Default::default(),
        });
        Index::new(self.root.meshes.len() as u32 - 1)
    }

    fn push_node(
        &mut self,
        name: Option<String>,
        mesh: Option<Index<gj_mesh::Mesh>>,
        skin: Option<Index<gj_skin::Skin>>,
    ) -> Index<gltf_json::scene::Node> {
        self.root.nodes.push(GjNode {
            name,
            mesh,
            skin,
            ..Default::default()
        });
        Index::new(self.root.nodes.len() as u32 - 1)
    }

    /// Creates the joint node hierarchy (node index == bone index) and
    /// returns the decomposed rest TRS used by animation baking.
    fn push_bones(
        &mut self,
        skeleton: Option<&SkeletonData>,
    ) -> Result<Vec<BoneTransform>, ExportError> {
        let mut transforms = Vec::new();
        let Some(skeleton) = skeleton else {
            return Ok(transforms);
        };
        if skeleton.bones.is_empty() {
            return Err(ExportError::InvalidModel(
                "rigged model has no bones".to_owned(),
            ));
        }
        let mut children: Vec<Vec<Index<gltf_json::scene::Node>>> =
            vec![Vec::new(); skeleton.bones.len()];
        for (index, bone) in skeleton.bones.iter().enumerate() {
            if let Some(parent) = bone.parent_index {
                children[parent].push(Index::new(index as u32));
            }
        }
        for (index, bone) in skeleton.bones.iter().enumerate() {
            let (scale, rotation, translation) = bone.rest_local.to_scale_rotation_translation();
            if !scale.x.is_finite()
                || !rotation.w.is_finite()
                || !translation.x.is_finite()
                || (bone.rest_local.determinant().abs() < 1.0e-8)
            {
                return Err(ExportError::InvalidModel(format!(
                    "bone '{}' has a degenerate rest matrix",
                    bone.name
                )));
            }
            transforms.push(BoneTransform {
                translation: translation.to_array(),
                rotation: rotation.to_array(),
            });
            self.root.nodes.push(GjNode {
                children: Some(std::mem::take(&mut children[index])),
                name: Some(bone.name.clone()),
                rotation: Some(UnitQuaternion(rotation.to_array())),
                translation: Some(translation.to_array()),
                scale: Some(scale.to_array()),
                ..Default::default()
            });
        }
        Ok(transforms)
    }

    fn push_skin(&mut self, skeleton: &SkeletonData) {
        let mut bytes = Vec::with_capacity(skeleton.bones.len() * 64);
        for matrix in &skeleton.inverse_bind_matrices {
            bytes.extend(
                matrix
                    .to_cols_array()
                    .into_iter()
                    .flat_map(f32::to_le_bytes),
            );
        }
        let view = self.push_view(&bytes, None);
        let inverse_bind_matrices = self.push_accessor(
            view,
            skeleton.bones.len(),
            Type::Mat4,
            ComponentType::F32,
            None,
            None,
        );
        self.root.skins.push(Skin {
            inverse_bind_matrices: Some(inverse_bind_matrices),
            joints: (0..skeleton.bones.len() as u32).map(Index::new).collect(),
            skeleton: Some(Index::new(0)),
            name: Some("HumanForge skeleton".to_owned()),
            extensions: None,
            extras: Default::default(),
        });
    }

    /// Bakes one rotation-only clip into glTF translation/rotation channels.
    ///
    /// Our rig applies clip rotations *after* the rest transform
    /// (`rest_local * R(clip)`), so an animated node rotation is
    /// `q_rest * q_clip`. Hips vertical bobbing pre-multiplies a world-space
    /// Y offset onto the rest translation (mirroring `evaluate_pose`).
    fn push_animation(
        &mut self,
        clip: &AnimationClipData,
        bones: &[BoneTransform],
        skeleton: &SkeletonData,
    ) {
        let mut samplers = Vec::new();
        let mut channels = Vec::new();

        for track in &clip.tracks {
            let Some(bone) = bones.get(track.bone_index) else {
                continue;
            };
            if track.rotations.is_empty() {
                continue;
            }
            let keys = sanitized_keys(&track.rotations, clip.duration);
            let times: Vec<f32> = keys.iter().map(|key| key.0).collect();
            let quats: Vec<f32> = keys
                .iter()
                .flat_map(|key| {
                    let animated = glam::Quat::from_array(bone.rotation) * key.1;
                    animated.normalize().to_array()
                })
                .collect();
            let input = self.push_floats(&times, Type::Scalar, false);
            let output = self.push_floats(&quats, Type::Vec4, false);
            let sampler = anim::Sampler {
                input,
                interpolation: Checked::Valid(Interpolation::Linear),
                output,
                extensions: None,
                extras: Default::default(),
            };
            samplers.push(sampler);
            channels.push(anim::Channel {
                sampler: Index::new(samplers.len() as u32 - 1),
                target: anim::Target {
                    node: Index::new(track.bone_index as u32),
                    path: Checked::Valid(Property::Rotation),
                    extensions: None,
                    extras: Default::default(),
                },
                extensions: None,
                extras: Default::default(),
            });
        }

        if let (Some(bone), Some(hips)) = (
            bones.get(HIPS_BONE),
            skeleton.global_rest_matrices.get(HIPS_BONE),
        ) {
            if !clip.hips_y_offset_ratio.is_empty() {
                // `leg_length` mirrors `hf_rig::animation::leg_length`.
                let leg_length = hips.w_axis.y;
                let keys = sanitized_keys(&clip.hips_y_offset_ratio, clip.duration);
                let times: Vec<f32> = keys.iter().map(|key| key.0).collect();
                let offsets: Vec<f32> = keys
                    .iter()
                    .flat_map(|key| {
                        let bob = glam::Vec3::Y * key.1 * leg_length;
                        (glam::Vec3::from_array(bone.translation) + bob).to_array()
                    })
                    .collect();
                let input = self.push_floats(&times, Type::Scalar, false);
                let output = self.push_floats(&offsets, Type::Vec3, false);
                samplers.push(anim::Sampler {
                    input,
                    interpolation: Checked::Valid(Interpolation::Linear),
                    output,
                    extensions: None,
                    extras: Default::default(),
                });
                channels.push(anim::Channel {
                    sampler: Index::new(samplers.len() as u32 - 1),
                    target: anim::Target {
                        node: Index::new(HIPS_BONE as u32),
                        path: Checked::Valid(Property::Translation),
                        extensions: None,
                        extras: Default::default(),
                    },
                    extensions: None,
                    extras: Default::default(),
                });
            }
        }

        if channels.is_empty() {
            return;
        }
        self.root.animations.push(anim::Animation {
            channels,
            samplers,
            name: Some(clip.name.clone()),
            extensions: None,
            extras: Default::default(),
        });
    }

    /// Serializes the JSON document and returns the finished GLB stream.
    fn finish(mut self) -> Vec<u8> {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        let bin_len = self.bin.len() as u64;
        self.root.buffers.push(buffer::Buffer {
            byte_length: USize64(bin_len),
            name: None,
            uri: None,
            extensions: None,
            extras: Default::default(),
        });

        let mut json = serde_json::to_vec(&self.root)
            .map_err(|error| ExportError::Serialization(error.to_string()))
            .expect("gltf-json structs always serialize");
        while !json.len().is_multiple_of(4) {
            json.push(b' ');
        }
        let total = 12 + 8 + json.len() + 8 + self.bin.len();
        let mut glb = Vec::with_capacity(total);
        glb.extend_from_slice(&GLB_MAGIC);
        glb.extend_from_slice(&2_u32.to_le_bytes());
        glb.extend_from_slice(&(total as u32).to_le_bytes());
        glb.extend_from_slice(&(json.len() as u32).to_le_bytes());
        glb.extend_from_slice(b"JSON");
        glb.extend_from_slice(&json);
        glb.extend_from_slice(&(bin_len as u32).to_le_bytes());
        glb.extend_from_slice(b"BIN\0");
        glb.extend_from_slice(&self.bin);
        glb
    }
}
