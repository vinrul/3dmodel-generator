use std::fs;
use std::path::{Path, PathBuf};

use glam::{Mat4, Vec3};
use hf_core::{DecalZone, HumanParams};
use hf_rig::{bone_names, build_skeleton, SkeletonData};
use serde::Deserialize;
use thiserror::Error;

use crate::normals::area_weighted_normals;
use crate::skinning::{bone_points, skin_weights};
use crate::{MaterialSlot, SubMesh, Vertex};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TemplateCategory {
    #[serde(alias = "tops")]
    Top,
    #[serde(alias = "bottoms")]
    Bottom,
    #[serde(alias = "shoe")]
    Shoes,
    #[serde(alias = "hats")]
    Hat,
    #[serde(alias = "accessories")]
    Accessory,
    Hair,
}

impl TemplateCategory {
    pub const fn id(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Bottom => "bottom",
            Self::Shoes => "shoes",
            Self::Hat => "hat",
            Self::Accessory => "accessory",
            Self::Hair => "hair",
        }
    }

    fn from_dir(name: &str) -> Option<Self> {
        match name {
            "top" | "tops" => Some(Self::Top),
            "bottom" | "bottoms" => Some(Self::Bottom),
            "shoe" | "shoes" => Some(Self::Shoes),
            "hat" | "hats" => Some(Self::Hat),
            "accessory" | "accessories" => Some(Self::Accessory),
            "hair" => Some(Self::Hair),
            _ => None,
        }
    }

    fn slot(self) -> MaterialSlot {
        match self {
            Self::Top => MaterialSlot::TopCloth,
            Self::Bottom => MaterialSlot::BottomCloth,
            Self::Shoes => MaterialSlot::Shoes,
            Self::Hat => MaterialSlot::Hat,
            Self::Accessory => MaterialSlot::Accessory,
            Self::Hair => MaterialSlot::Hair,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum AttachMode {
    RigidBone,
    SkinnedAuto,
}

#[derive(Debug, Deserialize)]
pub struct TemplateMetadata {
    pub id: String,
    pub display_name: String,
    pub category: TemplateCategory,
    attach_mode: AttachMode,
    #[serde(default)]
    anchor_bone: String,
    reference_height_m: f32,
    #[serde(default)]
    material_slot: String,
    #[serde(default)]
    pub supports_decal_zones: Vec<DecalZone>,
}

#[derive(Debug)]
pub struct Template {
    pub metadata: TemplateMetadata,
    pub path: PathBuf,
    file: gltf::Gltf,
}

#[derive(Debug, Default)]
pub struct TemplateCatalog {
    pub entries: Vec<Template>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Error)]
pub enum TemplateError {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Gltf(#[from] gltf::Error),
    #[error("{0}")]
    Unsupported(&'static str),
}

impl TemplateCatalog {
    /// One bad template is reported independently and never blocks the procedural catalog.
    pub fn scan(root: &Path) -> Self {
        let mut catalog = Self::default();
        if !root.exists() {
            return catalog;
        }
        let directories = catalog.read_directory(root);
        for folder in directories {
            let Some(category) = folder
                .file_name()
                .and_then(|n| n.to_str())
                .and_then(TemplateCategory::from_dir)
            else {
                continue;
            };
            if !folder.is_dir() {
                continue;
            }
            for path in catalog.read_directory(&folder) {
                if !path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("glb"))
                {
                    continue;
                }
                match Template::open(&path, category) {
                    Ok(asset) if catalog.get(category, &asset.metadata.id).is_none() => {
                        catalog.entries.push(asset)
                    }
                    Ok(_) => catalog
                        .warnings
                        .push(format!("{}: duplicate template id", path.display())),
                    Err(error) => catalog
                        .warnings
                        .push(format!("{}: {error}", path.display())),
                }
            }
        }
        catalog
    }

    fn read_directory(&mut self, directory: &Path) -> Vec<PathBuf> {
        let mut entries: Vec<_> = match fs::read_dir(directory) {
            Ok(entries) => entries
                .filter_map(|entry| match entry {
                    Ok(entry) => Some(entry.path()),
                    Err(error) => {
                        self.warnings
                            .push(format!("{}: {error}", directory.display()));
                        None
                    }
                })
                .collect(),
            Err(error) => {
                self.warnings
                    .push(format!("{}: {error}", directory.display()));
                Vec::new()
            }
        };
        entries.sort();
        entries
    }

    pub fn get(&self, category: TemplateCategory, id: &str) -> Option<&Template> {
        self.entries
            .iter()
            .find(|entry| entry.metadata.category == category && entry.metadata.id == id)
    }

    pub fn fit(
        &self,
        category: TemplateCategory,
        id: &str,
        skeleton: &SkeletonData,
        height: f32,
    ) -> Vec<SubMesh> {
        self.get(category, id)
            .and_then(|asset| asset.fit(skeleton, height).ok())
            .unwrap_or_default()
    }
}

impl Template {
    fn open(path: &Path, category: TemplateCategory) -> Result<Self, TemplateError> {
        let metadata: TemplateMetadata =
            serde_json::from_slice(&fs::read(path.with_extension("meta.json"))?)?;
        let expected = category.slot().label().replace('_', "");
        if metadata.id.trim().is_empty()
            || metadata.display_name.trim().is_empty()
            || metadata.category != category
            || !metadata.reference_height_m.is_finite()
            || metadata.reference_height_m <= 0.0
            || (!metadata.material_slot.is_empty()
                && metadata.material_slot.replace('_', "").to_lowercase() != expected)
            || (matches!(metadata.attach_mode, AttachMode::RigidBone)
                && joint_index(&metadata.anchor_bone).is_none())
        {
            return Err(TemplateError::Unsupported("invalid template metadata"));
        }
        let file = gltf::Gltf::from_slice(&fs::read(path)?)?;
        if file.blob.is_none()
            || file
                .buffers()
                .any(|buffer| !matches!(buffer.source(), gltf::buffer::Source::Bin))
        {
            return Err(TemplateError::Unsupported(
                "the GLB must carry its own binary buffer",
            ));
        }
        Ok(Self {
            metadata,
            path: path.to_owned(),
            file,
        })
    }

    pub fn fit(&self, skeleton: &SkeletonData, height: f32) -> Result<Vec<SubMesh>, TemplateError> {
        let scene = self
            .file
            .default_scene()
            .or_else(|| self.file.scenes().next())
            .ok_or(TemplateError::Unsupported("GLB has no scene"))?;
        let mut nodes = vec![Mat4::IDENTITY; self.file.nodes().len()];
        let mut visible = Vec::new();
        let mut visited = vec![false; nodes.len()];
        let mut remaining: Vec<_> = scene.nodes().map(|node| (node, Mat4::IDENTITY)).collect();
        while let Some((node, parent)) = remaining.pop() {
            if std::mem::replace(&mut visited[node.index()], true) {
                continue;
            }
            let transform = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
            nodes[node.index()] = transform;
            remaining.extend(node.children().map(|child| (child, transform)));
            visible.push(node);
        }
        let source = bone_points(&build_skeleton(&HumanParams::default()));
        let known = bone_points(skeleton);
        let scale = height / self.metadata.reference_height_m;
        let reference = hf_rig::evaluate_age_profile(30.0, hf_core::Gender::Male).total_height;
        let reference_bones =
            source.map(|point| point * (self.metadata.reference_height_m / reference));
        let anchor = joint_index(&self.metadata.anchor_bone);
        let named_anchor = anchor.and_then(|index| {
            self.file
                .nodes()
                .find(|node| {
                    visited[node.index()] && node.name().and_then(joint_index) == Some(index)
                })
                .map(|node| nodes[node.index()].transform_point3(Vec3::ZERO))
        });
        let mut parts = Vec::new();
        for node in visible {
            let Some(mesh) = node.mesh() else {
                continue;
            };
            let matrix = nodes[node.index()];
            let normal_matrix = matrix.inverse().transpose();
            let joints: Vec<_> = node
                .skin()
                .into_iter()
                .flat_map(|skin| skin.joints())
                .map(|joint| {
                    (
                        joint.name().and_then(joint_index),
                        nodes[joint.index()].transform_point3(Vec3::ZERO),
                    )
                })
                .collect();
            for (part, primitive) in mesh.primitives().enumerate() {
                if primitive.mode() != gltf::mesh::Mode::Triangles {
                    continue;
                }
                let reader = primitive.reader(|_| self.file.blob.as_deref());
                let Some(data) = reader.read_positions() else {
                    continue;
                };
                let positions: Vec<Vec3> = data
                    .map(|p| matrix.transform_point3(Vec3::from_array(p)))
                    .collect();
                if positions.is_empty() {
                    continue;
                }
                let mut indices: Vec<u32> = reader
                    .read_indices()
                    .map(|i| i.into_u32().collect())
                    .unwrap_or_else(|| (0..positions.len() as u32).collect());
                if !indices.len().is_multiple_of(3)
                    || indices.iter().any(|i| *i as usize >= positions.len())
                {
                    continue;
                }
                if matrix.determinant() < 0.0 {
                    for triangle in indices.as_chunks_mut::<3>().0 {
                        triangle.swap(1, 2);
                    }
                }
                let normals: Vec<Vec3> = reader
                    .read_normals()
                    .map(|n| {
                        n.map(|n| {
                            normal_matrix
                                .transform_vector3(Vec3::from_array(n))
                                .normalize_or_zero()
                        })
                        .collect()
                    })
                    .unwrap_or_else(|| {
                        area_weighted_normals(
                            &positions,
                            indices.as_chunks::<3>().0,
                        )
                    });
                let uv: Vec<_> = reader
                    .read_tex_coords(0)
                    .map(|uv| uv.into_f32().collect())
                    .unwrap_or_default();
                let joint_data: Vec<_> = reader
                    .read_joints(0)
                    .map(|j| j.into_u16().collect())
                    .unwrap_or_default();
                let weight_data: Vec<_> = reader
                    .read_weights(0)
                    .map(|w| w.into_f32().collect())
                    .unwrap_or_default();
                let mid = positions.iter().copied().sum::<Vec3>() / positions.len() as f32;
                let rigid = if let (AttachMode::RigidBone, Some(bone)) =
                    (&self.metadata.attach_mode, anchor)
                {
                    let target = reference_bones[bone];
                    let origin = named_anchor.unwrap_or_else(|| {
                        if mid.length_squared() < mid.distance_squared(target) {
                            Vec3::ZERO
                        } else {
                            target
                        }
                    });
                    let size = if bone == 6 {
                        known[24].distance(known[25])
                            / reference_bones[24]
                                .distance(reference_bones[25])
                                .max(0.0001)
                    } else {
                        scale
                    };
                    Some((bone, origin, size))
                } else {
                    None
                };
                let vertices = positions
                    .into_iter()
                    .enumerate()
                    .map(|(i, source)| {
                        let (p, joints_out, weights) = if let Some((bone, origin, size)) = rigid {
                            (
                                known[bone] + (source - origin) * size,
                                [bone as u16, 0, 0, 0],
                                [1.0, 0.0, 0.0, 0.0],
                            )
                        } else {
                            retarget(
                                source,
                                joint_data.get(i).zip(weight_data.get(i)),
                                &joints,
                                &reference_bones,
                                &known,
                                scale,
                            )
                        };
                        Vertex::new(
                            p.to_array(),
                            normals
                                .get(i)
                                .copied()
                                .filter(|n| n.length_squared() > 0.1)
                                .unwrap_or(Vec3::Y)
                                .to_array(),
                            uv.get(i).copied().unwrap_or([0.0, 0.0]),
                            joints_out,
                            weights,
                        )
                    })
                    .collect();
                let submesh = SubMesh {
                    name: format!("{} / {part}", self.metadata.display_name),
                    material_slot: self.metadata.category.slot(),
                    vertices,
                    indices,
                };
                if submesh.validate().is_ok() && !submesh.indices.is_empty() {
                    parts.push(submesh);
                }
            }
        }
        if parts.is_empty() {
            return Err(TemplateError::Unsupported(
                "GLB contains no usable triangle mesh",
            ));
        }
        Ok(parts)
    }
}

fn joint_index(name: &str) -> Option<usize> {
    let stripped = name.rsplit(':').next().unwrap_or(name);
    bone_names().iter().position(|known| {
        let known_stripped = known.rsplit(':').next().unwrap_or(known);
        known.eq_ignore_ascii_case(name) || known_stripped.eq_ignore_ascii_case(stripped)
    })
}

fn retarget(
    source: Vec3,
    channels: Option<(&[u16; 4], &[f32; 4])>,
    joints: &[(Option<usize>, Vec3)],
    reference: &[Vec3; hf_rig::BONE_COUNT],
    target: &[Vec3; hf_rig::BONE_COUNT],
    scale: f32,
) -> (Vec3, [u16; 4], [f32; 4]) {
    let mut point = Vec3::ZERO;
    let mut mapped = [0; 4];
    let mut weights = [0.0; 4];
    if let Some((indices, values)) = channels {
        for i in 0..4 {
            if let Some(&(Some(joint), bind)) = joints.get(indices[i] as usize) {
                let weight = values[i].max(0.0);
                mapped[i] = joint as u16;
                weights[i] = weight;
                point += (target[joint] + (source - bind) * scale) * weight;
            }
        }
    }
    let sum: f32 = weights.iter().sum();
    if sum > 1.0e-6 {
        (point / sum, mapped, weights.map(|w| w / sum))
    } else {
        let (joints, weights) = skin_weights(source, reference);
        let fitted = joints
            .into_iter()
            .zip(weights)
            .map(|(joint, w)| {
                let joint = joint as usize;
                (target[joint] + (source - reference[joint]) * scale) * w
            })
            .sum();
        (fitted, joints, weights)
    }
}
