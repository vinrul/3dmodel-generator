use hf_core::{EyewearStyle, GeneratorKind, GeneratorPayload, MaskStyle};
use hf_rig::{AnimationClipData, SkeletonData};
use thiserror::Error;

/// Inclusive lower bound of the human mesh triangle budget.
pub const LOW_POLY_MIN_TRIANGLES: usize = 1200;
/// Inclusive upper bound covering full MakeHuman anatomy + hair + wardrobe.
pub const LOW_POLY_MAX_TRIANGLES: usize = 80_000;

/// Material slot shared by procedural and modular geometry.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum MaterialSlot {
    Skin,
    Eyes,
    Hair,
    /// UV-baked albedo that carries custom logo decals.
    TopCloth,
    BottomCloth,
    Shoes,
    /// UV-baked albedo for the `HatFront` decal.
    Hat,
    Accessory,
    EyewearFrame(EyewearStyle),
    EyewearLens(EyewearStyle),
    MaskCloth(MaskStyle),
    MaskElastic,
    /// Optional embossed 3D badge quad (references `LogoDecal::id`).
    Badge3D(u64),
    /// Future-ready slot for Animal fur, Building walls/roofs, Prop surfaces.
    Generic(String),
}

impl MaterialSlot {
    #[must_use]
    pub fn label(&self) -> &'static str {
        match self {
            Self::Skin => "skin",
            Self::Eyes => "eyes",
            Self::Hair => "hair",
            Self::TopCloth => "top_cloth",
            Self::BottomCloth => "bottom_cloth",
            Self::Shoes => "shoes",
            Self::Hat => "hat",
            Self::Accessory => "accessory",
            Self::EyewearFrame(_) => "eyewear_frame",
            Self::EyewearLens(_) => "eyewear_lens",
            Self::MaskCloth(_) => "mask",
            Self::MaskElastic => "mask_elastic",
            Self::Badge3D(_) => "badge_3d",
            Self::Generic(_) => "generic",
        }
    }
}

/// One skinned or static vertex in the unified model format.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// Up to four bone indices; `[0, 0, 0, 0]` for static models.
    pub joints: [u16; 4],
    /// Must sum to `1.0` (+/- 1e-3) whenever the model is rigged.
    pub weights: [f32; 4],
}

impl Vertex {
    #[must_use]
    pub const fn new(
        position: [f32; 3],
        normal: [f32; 3],
        uv: [f32; 2],
        joints: [u16; 4],
        weights: [f32; 4],
    ) -> Self {
        Self {
            position,
            normal,
            uv,
            joints,
            weights,
        }
    }

    #[must_use]
    pub fn is_finite(&self) -> bool {
        self.position.iter().all(|value| value.is_finite())
            && self.normal.iter().all(|value| value.is_finite())
            && self.uv.iter().all(|value| value.is_finite())
            && self.weights.iter().all(|value| value.is_finite())
    }

    #[must_use]
    pub fn weight_sum(&self) -> f32 {
        self.weights.iter().sum()
    }
}

/// One drawable primitive grouped by material slot.
#[derive(Debug, Clone, PartialEq)]
pub struct SubMesh {
    pub name: String,
    pub material_slot: MaterialSlot,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl SubMesh {
    #[must_use]
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    /// Validates index bounds and finite vertex data.
    pub fn validate(&self) -> Result<(), MeshError> {
        if !self.indices.len().is_multiple_of(3) {
            return Err(MeshError::InvalidTopology {
                submesh: self.name.clone(),
                index_count: self.indices.len(),
            });
        }
        if !self.indices.is_empty() && self.vertices.is_empty() {
            return Err(MeshError::MissingVertices {
                submesh: self.name.clone(),
                index_count: self.indices.len(),
            });
        }
        for (vertex_index, vertex) in self.vertices.iter().enumerate() {
            if !vertex.is_finite() {
                return Err(MeshError::NonFiniteVertex {
                    submesh: self.name.clone(),
                    vertex: vertex_index,
                });
            }
        }
        for &index in &self.indices {
            if index as usize >= self.vertices.len() {
                return Err(MeshError::IndexOutOfBounds {
                    submesh: self.name.clone(),
                    index,
                    vertex_count: self.vertices.len(),
                });
            }
        }
        Ok(())
    }
}

/// Aggregate statistics displayed in the viewport HUD.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MeshStats {
    pub total_triangles: usize,
    pub total_vertices: usize,
    pub bone_count: usize,
}

impl MeshStats {
    #[must_use]
    pub fn within_low_poly_budget(&self) -> bool {
        (LOW_POLY_MIN_TRIANGLES..=LOW_POLY_MAX_TRIANGLES).contains(&self.total_triangles)
    }
}

/// Unified output for every generator, rigged or static.
#[derive(Debug, Clone, PartialEq)]
pub struct BuiltModel {
    pub kind: GeneratorKind,
    /// `Some` for Human/Animal, `None` for static Buildings/Props.
    pub skeleton: Option<SkeletonData>,
    pub submeshes: Vec<SubMesh>,
    pub animations: Vec<AnimationClipData>,
    pub stats: MeshStats,
}

impl BuiltModel {
    #[must_use]
    pub fn new(
        kind: GeneratorKind,
        skeleton: Option<SkeletonData>,
        submeshes: Vec<SubMesh>,
        animations: Vec<AnimationClipData>,
    ) -> Self {
        let mut model = Self {
            kind,
            skeleton,
            submeshes,
            animations,
            stats: MeshStats::default(),
        };
        model.recompute_stats();
        model
    }

    pub fn recompute_stats(&mut self) {
        self.stats = MeshStats {
            total_triangles: self.submeshes.iter().map(SubMesh::triangle_count).sum(),
            total_vertices: self.submeshes.iter().map(|mesh| mesh.vertices.len()).sum(),
            bone_count: self.skeleton.as_ref().map_or(0, SkeletonData::bone_count),
        };
    }

    /// Full structural validation, including skin weights for rigged models.
    pub fn validate(&self) -> Result<(), MeshError> {
        for submesh in &self.submeshes {
            submesh.validate()?;
        }

        let Some(skeleton) = &self.skeleton else {
            return Ok(());
        };
        let bone_count = skeleton.bone_count();

        for submesh in &self.submeshes {
            for (vertex_index, vertex) in submesh.vertices.iter().enumerate() {
                if (vertex.weight_sum() - 1.0).abs() > 1e-3 {
                    return Err(MeshError::InvalidSkinData {
                        submesh: submesh.name.clone(),
                        vertex: vertex_index,
                        reason: format!("weights sum to {} instead of 1.0", vertex.weight_sum()),
                    });
                }
                for &joint in &vertex.joints {
                    if joint as usize >= bone_count {
                        return Err(MeshError::InvalidSkinData {
                            submesh: submesh.name.clone(),
                            vertex: vertex_index,
                            reason: format!("joint index {joint} exceeds bone count {bone_count}"),
                        });
                    }
                }
            }
        }
        Ok(())
    }
}

/// Every generator (Human now, Animal/Building/Prop later) implements this.
pub trait ModelGenerator: Send + Sync {
    fn kind(&self) -> GeneratorKind;
    fn display_name(&self) -> &'static str;
    fn build_model(&self, payload: &GeneratorPayload) -> Result<BuiltModel, MeshError>;
}

/// Registry that keeps the viewport/exporter generator-agnostic.
#[derive(Default)]
pub struct GeneratorRegistry {
    generators: Vec<Box<dyn ModelGenerator>>,
}

impl GeneratorRegistry {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a generator, replacing any previous generator of the same kind.
    pub fn register<G: ModelGenerator + 'static>(&mut self, generator: G) {
        let kind = generator.kind();
        self.generators.retain(|existing| existing.kind() != kind);
        self.generators.push(Box::new(generator));
    }

    #[must_use]
    pub fn get(&self, kind: GeneratorKind) -> Option<&dyn ModelGenerator> {
        self.generators
            .iter()
            .find(|generator| generator.kind() == kind)
            .map(AsRef::as_ref)
    }

    pub fn kinds(&self) -> impl Iterator<Item = GeneratorKind> + '_ {
        self.generators.iter().map(|generator| generator.kind())
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.generators.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.generators.is_empty()
    }
}

#[derive(Debug, Error)]
pub enum MeshError {
    #[error("generator for {expected} received a {actual} payload")]
    PayloadMismatch {
        expected: GeneratorKind,
        actual: GeneratorKind,
    },

    #[error("submesh '{submesh}' index buffer length {index_count} is not divisible by three")]
    InvalidTopology { submesh: String, index_count: usize },

    #[error("submesh '{submesh}' has {index_count} indices but no vertices")]
    MissingVertices { submesh: String, index_count: usize },

    #[error("submesh '{submesh}' contains a non-finite vertex at index {vertex}")]
    NonFiniteVertex { submesh: String, vertex: usize },

    #[error("submesh '{submesh}' references index {index} but only has {vertex_count} vertices")]
    IndexOutOfBounds {
        submesh: String,
        index: u32,
        vertex_count: usize,
    },

    #[error("submesh '{submesh}' vertex {vertex} has invalid skin data: {reason}")]
    InvalidSkinData {
        submesh: String,
        vertex: usize,
        reason: String,
    },

    #[error("no generator is registered for {0}")]
    GeneratorNotRegistered(GeneratorKind),
}
