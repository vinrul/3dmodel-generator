#![forbid(unsafe_code)]
//! Generator-agnostic mesh contracts for HumanForge.
//!
//! `BuiltModel` is the single intermediate representation produced by every
//! generator (Human today, Animal/Building/Prop later) and consumed unchanged by
//! the viewport, texture baking and `.glb`/`.fbx`/`.blend` exporters.

mod eyewear;
mod hair;
mod head_cage;
mod head_face;
mod human_body;
mod mask;
mod model;
mod skinning;
mod wardrobe;
mod wardrobe_details;

#[path = "glb_loader_mixamo.rs"]
pub mod glb_loader;
pub mod decimate;
pub mod human;
pub mod makehuman;
pub mod normals;
pub mod quad_mesh;
pub mod subdiv;

pub use model::{
    BuiltModel, GeneratorRegistry, MaterialSlot, MeshError, MeshStats, ModelGenerator, SubMesh,
    Vertex, LOW_POLY_MAX_TRIANGLES, LOW_POLY_MIN_TRIANGLES,
};
pub use human::{build_human_model, build_human_with_templates, quad_mesh_to_submesh, HumanGenerator};
pub use quad_mesh::{connected_components, QuadMesh};
pub use subdiv::{catmull_clark, catmull_clark_levels};
