# HumanForge — Coding Conventions, Pinned Versions & Best Practices

> **Audience**: DeepSeek 4.1 (Code Executor).  
> Follow every rule in this file strictly to avoid version conflicts, deprecated Bevy APIs, slow Windows builds, and brittle UI or mesh bugs.

---

## 1. Pinned Workspace Dependencies (`Cargo.toml`)

All crates MUST inherit dependency versions from `[workspace.dependencies]` in the root `Cargo.toml`. Never introduce mismatched versions of `glam` or `egui`.

```toml
[workspace]
resolver = "2"
members = [
    "crates/hf_core",
    "crates/hf_rig",
    "crates/hf_mesh",
    "crates/hf_texture",
    "crates/hf_export",
    "crates/hf_ui",
    "crates/hf_app",
]

[workspace.package]
edition = "2021"
version = "0.1.0"
license = "MIT"

[workspace.dependencies]
# Core & Math (glam 0.29 matches Bevy 0.15 internally — ZERO conversion overhead)
glam = { version = "0.29", features = ["serde"] }
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
thiserror = "2.0"
bitflags = "2.6"
base64 = "0.22"

# Mesh, Texture & Export
gltf = "1.4"
gltf-json = "1.4"
image = { version = "0.25", default-features = false, features = ["png", "jpeg", "webp"] }
tiny-skia = "0.11"

# UI & Desktop Engine (Verified compatible matrix: Bevy 0.15 <-> bevy_egui 0.33 <-> egui 0.31)
egui = "0.31"
bevy = { version = "0.15", default-features = true }
bevy_egui = "0.33"
rfd = "0.15"

# Workspace Crates
hf_core = { path = "crates/hf_core" }
hf_rig = { path = "crates/hf_rig" }
hf_mesh = { path = "crates/hf_mesh" }
hf_texture = { path = "crates/hf_texture" }
hf_export = { path = "crates/hf_export" }
hf_ui = { path = "crates/hf_ui" }

# Fast & smooth dev performance on Windows (critical for Bevy 3D viewport & CPU texture baking)
[profile.dev]
opt-level = 1

[profile.dev.package."*"]
opt-level = 3
```

---

## 2. Bevy 0.15 + `bevy_egui` 0.33 API Cheat Sheet

> **WARNING**: Do NOT use deprecated Bevy 0.13/0.14 bundles (`PbrBundle`, `Camera3dBundle`, `DirectionalLightBundle`) and do NOT use Bevy 0.16-only schedules (`EguiPrimaryContextPass`). Use **Bevy 0.15 Required Components**:

### Spawning Camera, Lights & Meshes (Bevy 0.15)
```rust
// Camera
commands.spawn((
    Camera3d::default(),
    Transform::from_xyz(0.0, 1.35, 3.2).looking_at(Vec3::new(0.0, 0.95, 0.0), Vec3::Y),
    OrbitCamera::default(),
));

// Directional Key Light
commands.spawn((
    DirectionalLight {
        illuminance: 12_000.0,
        shadows_enabled: true,
        ..default()
    },
    Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.7, 0.6, 0.0)),
));

// Mesh + StandardMaterial
commands.spawn((
    Mesh3d(mesh_handle),
    MeshMaterial3d(material_handle),
    Transform::default(),
    CharacterSubMeshMarker,
));
```

### `bevy_egui` 0.33 Integration
```rust
use bevy_egui::{egui, EguiContexts, EguiPlugin};

// Register plugin in App::new()
app.add_plugins(EguiPlugin);

// System signature in Update
fn render_ui_system(
    mut contexts: EguiContexts,
    // ... resources
) {
    let ctx = contexts.ctx_mut();
    // Draw panels via hf_ui
}
```

### Preventing Viewport Camera Drag When Interacting With UI
Always guard camera orbit/pan/zoom input using:
```rust
let ctx = contexts.ctx_mut();
if ctx.wants_pointer_input() || ctx.is_pointer_over_area() {
    return;
}
```

### Constructing a Bevy `Mesh` From `hf_mesh::SubMesh`
```rust
use bevy::render::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::render::render_asset::RenderAssetUsages;

let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions); // Vec<[f32; 3]>
mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);     // Vec<[f32; 3]>
mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);           // Vec<[f32; 2]>
mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(joints));
mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, weights); // Vec<[f32; 4]>
mesh.insert_indices(Indices::U32(indices));
```

### Real-Time Skinning Strategy in Preview Viewport
Two valid approaches in `hf_app` (choose Option 1 for simplicity & guaranteed 1:1 fidelity with exported `.glb`, or Option 2 for GPU skinning):
- **Option 1 (Recommended for Phase 3 reliability — GPU `SkinnedMesh` OR fast CPU Linear Blend Skinning)**:
  - For a 2,500–4,500 triangle low-poly character, **CPU Linear Blend Skinning** updating vertex positions/normals per frame takes `< 0.3 ms` in Rust (`opt-level = 1`/`3`), has **zero** Bevy `SkinnedMesh` entity-hierarchy quirks, guarantees **100% identical bone transforms** between viewport preview and `.glb` export, and makes Bone Overlay Gizmos trivial to draw!
  - Even better: keep `joints` and `weights` stored cleanly on `hf_mesh::SubMesh` so `hf_export` writes full GPU `skins` + `inverseBindMatrices` + `animations` into `.glb`/`.fbx`/`.blend`, while `hf_app` can evaluate the exact same `hf_rig::evaluate_pose(skeleton, clip, time)` function!

---

## 3. Rust Coding Best Practices

1. **Zero `unwrap()` / `expect()` in Production Paths**:
   - Use `thiserror::Error` enums per crate (`CoreError`, `MeshError`, `TextureError`, `ExportError`).
   - File I/O (uploading a corrupted PNG logo, missing Blender path, malformed preset JSON) MUST surface a clean error to `hf_ui::toast` and NEVER panic/crash the desktop app.
2. **Deterministic Geometry & Math**:
   - No unseeded randomness inside `hf_mesh` or `hf_rig`. Every parameter combination must generate bit-identical output across runs.
   - Guard against `NaN` and zero-length vectors before calling `.normalize()` — always use `.normalize_or_zero()` or fallback to `Vec3::Y`.
3. **Color Space Consistency**:
   - Store all UI/JSON colors in `hf_core` as **sRGB `[f32; 3]` (`0.0..=1.0`)**.
   - Convert `sRGB -> Linear` ONLY at the boundary when building Bevy `Color::srgb(r, g, b)` or glTF `baseColorFactor`.
   - When painting textures in `hf_texture`, convert `f32` sRGB directly to `u8` (`(c.clamp(0.0, 1.0) * 255.0).round() as u8`) because PNG textures are sRGB.
4. **Asset Path Resolution**:
   - Resolve `assets/` relative to the executable or `CARGO_MANIFEST_DIR` fallback so `cargo run` works both from workspace root and from packaged release folder.
5. **HARD BAN ON PRIMITIVE ROBOT MESHES (`hf_mesh` & `hf_app`)**:
   - **FORBIDDEN** from Phase 1 onward: using Bevy geometric primitives (`Sphere`, `Capsule3d`, `Cylinder`, `Cuboid`, `Cone`, `Torus`) or disconnected primitive stacks to represent human body parts, joints, hands, feet, head, nose, ears, or hair.
   - The main human `Skin` body mesh (torso + shoulders + arms + hands/thumb + pelvis + legs + feet + neck + head + sculpted nose/jaw/mouth/ears) MUST be built as a **single continuous connected QuadMesh** subdivided via **Catmull-Clark Subdivision (`hf_mesh/src/subdiv.rs`)**.
   - Even separate-material parts (hair, eyebrows, clothing, hats) MUST use sculpted ribbon/strand curves or tailored anatomical edge-loop shells — never raw spheres, cones, cylinders, or boxes.
6. **Module Size & Clarity**:
   - Keep individual `.rs` files focused (target `< 400–500` lines). Split `hf_mesh` cleanly into `quad_mesh.rs`, `subdiv.rs`, `human_body.rs`, `head_face.rs`, `hair.rs`, `wardrobe.rs`, `glb_loader.rs`, `skinning.rs`, `normals.rs`.
   - Split `hf_ui` cleanly into `theme.rs`, `icons.rs`, `widgets/{stepper.rs, slider.rs, dropdown.rs, segmented.rs, asset_grid.rs, color_swatch.rs, decal_canvas.rs, section_card.rs, button.rs, toast.rs}`, and `panels/{topbar.rs, nav_rail.rs, inspector.rs, timeline.rs, export_modal.rs}`.

---

## 4. Mandatory Verification Gate (Every Phase)

Before declaring ANY phase complete, DeepSeek 4.1 MUST run and pass:

```powershell
cargo check --workspace
cargo test --workspace
cargo clippy --workspace -- -D warnings
cargo run -p hf_app   # Visual verification mandatory from Phase 0 through Phase 6!
```

### Mandatory Automated Invariant Tests
- **`hf_core`**:
  - Atomic save & load round-trip of `ProjectFile` (`.hforge.json`) including `GeneratorPayload::Human`, `CameraBookmark`, and Base64 `embedded_assets` (custom logo bytes preserved identically).
  - Auto-save recovery read/write & `AppPersistentState` recent projects list (capped at 8).
  - Undo/Redo stack boundaries on `GeneratorPayload`.
- **`hf_rig`**:
  - `AgeCurve` monotonicity & valid bounds across ages `[2.0, 6.0, 12.0, 18.0, 30.0, 55.0, 70.0, 85.0]` for both `Male` and `Female`.
  - Skeleton parent indices strictly `< child_index` (topological order guaranteed).
  - Every bone has finite non-degenerate `inverse_bind_matrix`.
- **`hf_mesh`**:
  - `ModelGenerator` trait returns valid `BuiltModel` (`skeleton: Some(...)` for Human, compatible with future `None` static models).
  - **Connected Topology Invariant (Anti-Robot Check)**: On an unclothed human build, the `MaterialSlot::Skin` submesh MUST form **1 single connected vertex component** (verified via BFS/Union-Find over triangle indices) — guaranteeing head, neck, torso, shoulders, arms, hands, pelvis, legs, and feet share welded vertices with zero detached ball/cylinder joints!
  - Zero `NaN` / `Inf` in `position`, `normal`, `uv`, `weights`.
  - Every `index < vertices.len()`.
  - When `skeleton.is_some()`, every vertex `weights` sums to `1.0 ± 1e-3` and all `joints[i] < bone_count`.
  - Triangle count remains within low-poly budget (`1200..=8000` tris for procedural builds).
- **`hf_texture`**:
  - Compositing a test RGBA logo (loaded from `EmbeddedAsset` bytes) over each `DecalZone` succeeds and modifies expected pixels without out-of-bounds panic.
- **`hf_export`**:
  - Generated `.glb` (both rigged `BuiltModel` and static `skeleton: None` test fixture!) starts with `b"glTF"`, version `2`, total length matches file size, JSON chunk parses cleanly with `gltf::Gltf::from_slice(...)`, and contains valid `meshes`, `skins` (when rigged), `images`, and `animations`.
