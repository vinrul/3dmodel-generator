# HumanForge — System Architecture Specification

> **Role of this document**: Technical blueprint and module contract for the code executor (**DeepSeek 4.1**).  
> Every crate, data structure, pipeline stage, coordinate convention, and export contract in HumanForge MUST conform to this specification.

---

## 1. Architectural Principles

1. **Strict Core / Presentation Separation**:
   - Domain crates (`hf_core`, `hf_rig`, `hf_mesh`, `hf_texture`, `hf_export`) MUST have **zero dependency on `bevy` or `egui`**.
   - All domain computation uses pure Rust + `glam = "0.29"` (matching Bevy 0.15's internal math crate) so every mesh, skeleton, texture, and `.glb` export can be unit-tested headlessly via `cargo test`.
2. **Extensible Multi-Generator Architecture (Human Now -> Animal / Building / Props Later)**:
   - Even though v1 focuses exclusively on **Human**, the project wrapper (`ProjectFile`), output model (`BuiltModel`), viewport (`hf_app`), and exporter (`hf_export`) MUST be generator-agnostic.
   - `ProjectFile` wraps a tagged enum `GeneratorPayload` (`Human(HumanParams)`, ready for future `Animal(...)`, `Building(...)`, `Prop(...)`).
   - `BuiltModel` uses `skeleton: Option<SkeletonData>` so rigged organic models (Human, Animal) and static models (Building, Props) share the exact same viewport, texture baking, and `.glb`/`.fbx`/`.blend` export pipeline with zero refactoring later.
3. **Portable Save / Load & Crash-Safe Session Resume**:
   - Every modeling session can be saved to a self-contained `.hforge.json` file that includes `GeneratorPayload`, last viewport camera state, and **embedded Base64 bytes of uploaded custom logos** (so reopening the project days later or on another PC never breaks missing image paths).
   - Automatic background recovery save (`autosave.hforge.json`) plus an unsaved-changes confirmation guard before closing or switching projects.
4. **Single Source of Truth (`ProjectState`)**:
   - The entire active modeling state lives in `hf_core::ProjectFile` (currently containing `GeneratorPayload::Human(HumanParams)`).
   - Changing any UI control mutates the active payload, sets granular `DirtyFlags`, and marks `has_unsaved_changes = true`.
5. **Dirty-Flag Incremental Rebuild (60–120 FPS UI Responsiveness)**:
   - `DirtyFlags::TEXTURE` (color or logo change) -> rebuilds `hf_texture` only (~5–15 ms).
   - `DirtyFlags::RIG_AND_MESH` (age, gender, anatomy, wardrobe swap) -> rebuilds `hf_rig` + `hf_mesh` (~15–40 ms).
   - `DirtyFlags::ANIMATION` (clip switch, speed, playback) -> updates `hf_app` animation state only (<1 ms).
   - `DirtyFlags::ALL` (preset load, project load, undo/redo) -> full rebuild.
6. **Right-Handed Y-Up Metric Coordinate System (glTF 2.0 & Bevy Native)**:
   - `+Y` = Up, `+Z` = Forward (character faces `+Z`), `+X` = Character's Left.
   - `1.0 unit = 1.0 meter`. Models rest cleanly on `Y = 0.0`.
7. **Hybrid Smooth Low-Poly Pipeline**:
   - Ships with a complete built-in procedural smooth low-poly generator (zero external assets required to run).
   - Automatically discovers and loads modular `.glb` + `.meta.json` assets dropped into `assets/templates/`, auto-fitting them to the active model's rig.

---

## 2. Cargo Workspace Topology

```text
f:\generator\
├── Cargo.toml                      # Workspace root with pinned versions
├── docs/                           # Architecture, UI design system, conventions, phase prompts
├── crates/
│   ├── hf_core/                    # CharacterParams, Presets, DirtyFlags, Undo/Redo History
│   ├── hf_rig/                     # 26-Bone Humanoid Rig, AgeCurve (2..85), Animation Clips
│   ├── hf_mesh/                    # Procedural Smooth Low-Poly Builder, GLB Modular Loader, Skinning & Merge
│   ├── hf_texture/                 # Atlas Material Generator, Logo UV Baking (tiny-skia / image)
│   ├── hf_export/                  # Native Pure-Rust .glb Writer + Blender Headless CLI (.fbx / .blend)
│   ├── hf_ui/                      # Custom Dark Studio Pro Design System & Custom Widgets (depends on egui 0.31)
│   └── hf_app/                     # Bevy 0.15 Desktop App (3D Viewport, Orbit Camera, Lighting, Playback, Integration)
├── assets/
│   ├── fonts/                      # Inter, JetBrainsMono, Icon font
│   ├── theme/                      # theme.json (CSS-like design tokens)
│   ├── presets/                    # JSON institution presets (sipil, tni_ad, asn_khaki, asn_korpri, polri)
│   ├── templates/                  # Optional modular .glb + .meta.json (hair, tops, bottoms, shoes, hats, accessories)
│   └── scripts/
│       └── blender_convert.py      # Headless Blender script (.glb -> .fbx / .blend)
└── tests/                          # Workspace integration tests
```

### Allowed Crate Dependency Matrix (No Cycles Allowed)

| Crate | Allowed Internal Dependencies | Key External Crates |
| :--- | :--- | :--- |
| `hf_core` | *(none)* | `serde`, `serde_json`, `glam`, `thiserror`, `bitflags`, `base64` |
| `hf_rig` | `hf_core` | `glam`, `serde` |
| `hf_mesh` | `hf_core`, `hf_rig` | `glam`, `gltf`, `thiserror` |
| `hf_texture` | `hf_core` | `image`, `tiny-skia`, `thiserror` |
| `hf_export` | `hf_core`, `hf_rig`, `hf_mesh`, `hf_texture` | `gltf-json`, `glam`, `image`, `thiserror`, `serde_json` |
| `hf_ui` | `hf_core` | `egui = "0.31"`, `serde`, `serde_json`, `rfd` |
| `hf_app` | `hf_core`, `hf_rig`, `hf_mesh`, `hf_texture`, `hf_export`, `hf_ui` | `bevy = "0.15"`, `bevy_egui = "0.33"`, `rfd` |

---

## 3. Core Data Contracts (`hf_core`)

### 3.1 Extensible Project File, Save/Load & Multi-Generator Wrapper

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GeneratorKind {
    Human,
    // Future extensions (zero breaking changes to ProjectFile, Viewport, or Exporter):
    // Animal,
    // Building,
    // Prop,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "params")]
pub enum GeneratorPayload {
    Human(HumanParams),
    // Future: Animal(AnimalParams), Building(BuildingParams), Prop(PropParams)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CameraBookmark {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub target: [f32; 3],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EmbeddedAsset {
    pub asset_id: String,             // Stable UUID / hash key referenced by LogoDecal.asset_id
    pub original_filename: String,    // e.g. "logo_instansi.png"
    pub mime_type: String,            // "image/png" | "image/jpeg" | "image/webp"
    pub data_base64: String,          // Self-contained image bytes so saved projects never break
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectFile {
    pub schema_version: u32,          // Current: 1 (enables forward migrations later)
    pub project_name: String,
    pub created_at_unix: u64,
    pub updated_at_unix: u64,
    pub payload: GeneratorPayload,
    pub embedded_assets: HashMap<String, EmbeddedAsset>,
    pub camera_bookmark: Option<CameraBookmark>,
}

/// Persisted in user config directory (e.g. %APPDATA%/HumanForge/app_state.json)
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppPersistentState {
    pub blender_path: Option<PathBuf>,
    pub recent_projects: Vec<PathBuf>,   // Max 8 most recently opened/saved .hforge.json files
    pub last_autosave_path: Option<PathBuf>,
    pub autosave_interval_secs: u64,     // Default: 60
}
```

#### Save / Load & Auto-Save Contract (`hf_core::project_io`)
- **Save Project (`.hforge.json`)**: Writes atomically (`write temp file -> rename`) so a crash mid-save never corrupts an existing save file.
- **Load Project (`.hforge.json`)**: Validates `schema_version`, deserializes `ProjectFile`, restores `embedded_assets` (custom logos immediately reappear even if the original PNG was moved/deleted), and restores `camera_bookmark`.
- **Auto-Save & Resume Session**:
  - Whenever `has_unsaved_changes == true` and `autosave_interval_secs` has elapsed (or on graceful exit prompt), write recovery snapshot to `%LOCALAPPDATA%/HumanForge/autosave.hforge.json`.
  - On app startup, if an unsaved recovery file exists (or user clicks **"Lanjutkan Sesi Terakhir"**), offer one-click resume.
- **Generator Trait Contract (`hf_mesh` / `hf_rig`)**:
  ```rust
  pub trait ModelGenerator: Send + Sync {
      fn kind(&self) -> GeneratorKind;
      fn display_name(&self) -> &'static str;
      fn build_model(&self, payload: &GeneratorPayload) -> Result<BuiltModel, MeshError>;
  }
  ```
  Adding **Animal** or **Building** later only requires implementing `ModelGenerator`, registering a new `GeneratorPayload` variant, and adding its inspector UI tab — `ProjectFile`, Save/Load, Undo/Redo, Orbit Viewport, Texture Compositor, and `.glb`/`.fbx`/`.blend` Exporters work automatically!

### 3.2 `HumanParams` (Alias: `CharacterParams`)

```rust
pub type CharacterParams = HumanParams;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HumanParams {
    pub name: String,
    pub profile: ProfileParams,
    pub body: BodyParams,
    pub face: FaceParams,
    pub hair: HairParams,
    pub wardrobe: WardrobeParams,
    pub decals: Vec<LogoDecal>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gender {
    Male,
    Female,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfileParams {
    pub gender: Gender,
    pub age: f32,                     // Clamped 2.0..=85.0
    pub skin_tone: [f32; 3],          // Linear or sRGB [0..1] (document consistently: sRGB u8 or f32)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BodyParams {
    pub body_preset: String,          // "athletic", "slim", "average", "heavyset", "muscular", "broad_shoulder", "pear_feminine"
    pub neck_preset: String,          // "normal", "slender_long", "short", "thick_muscular"
    pub arm_preset: String,           // "normal", "slender", "muscular", "long"
    pub leg_preset: String,           // "normal", "slender_long", "athletic", "sturdy"
    pub height_scale: f32,            // 0.85..=1.15 (multiplier on top of AgeCurve height)
    pub weight: f32,                  // -1.0 (slim) ..= 1.0 (heavy)
    pub muscle: f32,                  // 0.0 ..= 1.0
    pub shoulder_width: f32,          // -1.0 ..= 1.0
    pub hip_width: f32,               // -1.0 ..= 1.0
    pub neck_length: f32,             // -1.0 ..= 1.0
    pub arm_length: f32,              // -1.0 ..= 1.0
    pub leg_length: f32,              // -1.0 ..= 1.0
    pub posture_slouch: f32,          // 0.0 ..= 1.0 (override/add to age slouch)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FaceParams {
    pub head_preset: String,          // "oval", "round", "square", "heart", "oblong"
    pub head_scale: f32,              // 0.85..=1.15
    pub jaw_width: f32,               // -1.0..=1.0
    pub cheek_fullness: f32,          // -1.0..=1.0
    pub eye_preset: String,           // "almond", "round_large", "narrow_sharp", "droopy", "deep_set"
    pub eye_size: f32,                // 0.7..=1.3
    pub eye_spacing: f32,             // -1.0..=1.0
    pub eye_tilt: f32,                // -1.0..=1.0
    pub eye_color: [f32; 3],
    pub eyebrow_preset: String,       // "natural", "thick", "thin", "arched", "straight", "angled"
    pub eyebrow_thickness: f32,       // 0.5..=1.5
    pub nose_preset: String,          // "straight", "mancung_sharp", "pesek_flat", "aquiline", "broad", "petite"
    pub nose_length: f32,             // 0.7..=1.3
    pub nose_width: f32,              // 0.7..=1.3
    pub nose_bridge: f32,             // -1.0 (pesek) ..= 1.0 (mancung)
    pub ear_preset: String,           // "normal", "small", "large", "protruding_caplang", "subtle_pointed"
    pub ear_size: f32,                // 0.7..=1.3
    pub ear_protrusion: f32,          // 0.0..=1.0
    pub mouth_preset: String,         // "neutral", "thin", "full", "gentle_smile", "serious", "wide"
    pub mouth_width: f32,             // 0.7..=1.3
    pub lip_fullness: f32,            // 0.5..=1.5
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HairParams {
    pub style_preset: String,         // "bald", "buzz_military", "short_neat", "side_part", "straight_short", "straight_long_gondrong", "wavy_ikal", "curly_keriting", "curly_afro", "bob", "ponytail", "bun", "hijab", or modular GLB ID
    pub hair_length: f32,             // 0.5..=1.5 fine-tune
    pub hair_volume: f32,             // 0.5..=1.5 fine-tune
    pub curl_intensity: f32,          // 0.0 (lurus) ..= 1.0 (keriting rapat)
    pub color: [f32; 3],
    pub grey_blend: f32,              // 0.0..=1.0 (auto-suggested by age >= 50, user overridable)
    pub facial_hair_preset: String,   // "none", "stubble", "mustache", "goatee", "full_beard"
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WardrobeParams {
    pub preset_id: Option<String>,    // "sipil_casual", "tni_ad_pdl", "asn_khaki", "asn_korpri", "polri", etc.
    pub top_id: String,               // "tshirt", "shirt_short", "shirt_long", "tactical_shirt", "jacket_formal", "batik_korpri", or GLB ID
    pub top_primary_color: [f32; 3],
    pub top_secondary_color: [f32; 3],
    pub top_pattern: ClothPattern,    // Solid, CamoTni, KorpriBatik, Stripes
    pub bottom_id: String,            // "jeans", "trousers_formal", "tactical_pants", "skirt_knee", "shorts", or GLB ID
    pub bottom_color: [f32; 3],
    pub shoe_id: String,              // "sneakers", "formal_loafers", "combat_boots", "sandals", or GLB ID
    pub shoe_color: [f32; 3],
    pub hat_id: String,               // "none", "cap", "beret_tni", "peci", "field_hat", "helmet", or GLB ID
    pub hat_color: [f32; 3],
    pub accessories: Vec<String>,     // e.g. ["glasses_round", "belt_tactical", "epaulettes", "nametag_plate"]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClothPattern {
    Solid,
    CamoMilitary,
    BatikKorpri,
    Pinstripe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DecalZone {
    ChestLeft,
    ChestRight,
    BackCenter,
    SleeveLeft,
    SleeveRight,
    HatFront,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DecalMode {
    BakedTexture,   // Alpha-blended directly onto clothing UV atlas (default, 100% portable)
    BadgeMesh3D,    // Thin curved/flat quad attached to corresponding bone with embossed border
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogoDecal {
    pub id: u64,
    pub label: String,
    pub asset_id: Option<String>,     // References ProjectFile.embedded_assets (portable across saves!)
    pub source_path: Option<PathBuf>, // Optional original path for display/reload
    pub target_zone: DecalZone,
    pub offset_x: f32,                // -1.0..=1.0 within zone
    pub offset_y: f32,                // -1.0..=1.0 within zone
    pub scale: f32,                   // 0.1..=2.0
    pub rotation_deg: f32,            // -180.0..=180.0
    pub opacity: f32,                 // 0.0..=1.0
    pub mode: DecalMode,
    pub visible: bool,
}
```

### 3.3 Undo / Redo & Dirty Flags (`hf_core`)

```rust
bitflags::bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct DirtyFlags: u32 {
        const NONE         = 0;
        const RIG          = 1 << 0;
        const MESH         = 1 << 1;
        const TEXTURE      = 1 << 2;
        const ANIMATION    = 1 << 3;
        const ALL          = Self::RIG.bits() | Self::MESH.bits() | Self::TEXTURE.bits() | Self::ANIMATION.bits();
    }
}
```

- `HistoryStack` holds `past: Vec<GeneratorPayload>` (max 50) and `future: Vec<GeneratorPayload>`, so Undo/Redo works identically for `Human` now and `Animal`/`Building` later.
- Push to `HistoryStack` ONLY on discrete commits (dropdown click, preset apply, button press, or `slider/stepper` interaction finish) — NEVER every drag frame.

---

## 4. Rigging, Age Curves & Animation (`hf_rig`)

### 4.1 Unified 26-Bone Humanoid Skeleton

Every generated and modular asset binds to the exact same bone index ordering (`0..26`):

| Index | Bone Name | Parent | Primary Role |
| :---: | :--- | :---: | :--- |
| 0 | `Root` | None | Ground origin `(0, 0, 0)` |
| 1 | `Hips` | 0 | Center of mass / pelvis |
| 2 | `Spine` | 1 | Lower torso |
| 3 | `Spine1` | 2 | Mid torso |
| 4 | `Chest` | 3 | Upper torso (ChestLeft/Right & Back decals follow this) |
| 5 | `Neck` | 4 | Neck pivot |
| 6 | `Head` | 5 | Head, face features, hair, hats (`HatFront` decal) |
| 7 | `Shoulder.L` | 4 | Left clavicle / epaulette |
| 8 | `UpperArm.L` | 7 | Left upper arm (`SleeveLeft` decal) |
| 9 | `LowerArm.L` | 8 | Left forearm |
| 10 | `Hand.L` | 9 | Left hand |
| 11 | `Shoulder.R` | 4 | Right clavicle / epaulette |
| 12 | `UpperArm.R` | 11 | Right upper arm (`SleeveRight` decal) |
| 13 | `LowerArm.R` | 12 | Right forearm |
| 14 | `Hand.R` | 13 | Right hand |
| 15 | `UpperLeg.L` | 1 | Left thigh |
| 16 | `LowerLeg.L` | 15 | Left shin |
| 17 | `Foot.L` | 16 | Left foot / shoe |
| 18 | `Toe.L` | 17 | Left toe |
| 19 | `UpperLeg.R` | 1 | Right thigh |
| 20 | `LowerLeg.R` | 19 | Right shin |
| 21 | `Foot.R` | 20 | Right foot / shoe |
| 22 | `Toe.R` | 21 | Right toe |
| 23 | `Jaw` | 6 | Optional mouth open / expression |
| 24 | `Eye.L` | 6 | Optional eye look |
| 25 | `Eye.R` | 6 | Optional eye look |

### 4.2 Age Interpolation Curves (`AgeProfile`, 2.0 – 85.0 Years)

`evaluate_age_profile(age: f32, gender: Gender) -> AgeProfile` interpolates smoothly across control knots:

| Age (yrs) | Total Height (m) | Head Height Ratio | Shoulder Factor (M / F) | Hip Factor (M / F) | Spine Slouch (deg) | Cheek Chubbiness | Auto Grey Hair |
| :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **2** | `0.86` | `0.22` (~1:4.5) | `0.78 / 0.78` | `0.88 / 0.88` | `0.0°` | `+0.80` | `0.0` |
| **6** | `1.15` | `0.18` (~1:5.5) | `0.84 / 0.82` | `0.86 / 0.86` | `0.0°` | `+0.40` | `0.0` |
| **12** | `1.48` | `0.16` (~1:6.2) | `0.90 / 0.87` | `0.88 / 0.90` | `0.0°` | `+0.15` | `0.0` |
| **18** | `1.70 (M) / 1.60 (F)` | `0.138` (~1:7.2) | `1.02 / 0.90` | `0.94 / 1.04` | `0.0°` | `0.00` | `0.0` |
| **30** | `1.74 (M) / 1.62 (F)` | `0.133` (~1:7.5) | `1.06 / 0.92` | `0.96 / 1.06` | `0.0°` | `0.00` | `0.0` |
| **55** | `1.72 (M) / 1.60 (F)` | `0.135` | `1.03 / 0.92` | `1.00 / 1.08` | `3.5°` | `-0.10` | `0.25` |
| **70** | `1.67 (M) / 1.56 (F)` | `0.138` | `0.98 / 0.89` | `0.98 / 1.05` | `8.5°` | `-0.25` | `0.70` |
| **85** | `1.62 (M) / 1.51 (F)` | `0.141` | `0.93 / 0.86` | `0.96 / 1.02` | `13.5°` | `-0.40` | `0.95` |

### 4.3 Rotation-Based Normalized Animations

All built-in clips are stored as `AnimationClipData` with:
- `name: String` (`"Idle"`, `"Walk"`, `"Run"`, `"Salute"`, `"Wave"`, `"Sit"`)
- `duration: f32` (seconds, looping)
- Per-bone keyframe tracks:
  - `rotations: Vec<(f32, Quat)>` (local bone rotations)
  - `hips_y_offset_ratio: Vec<(f32, f32)>` (fraction of `leg_length`, so toddlers and adults never float or sink through `Y = 0`)
- Age motion modifier scales stride speed/amplitude gently for toddlers (`age < 5`) and elderly (`age > 65`).

---

## 5. Hybrid Smooth Low-Poly Mesh Engine (`hf_mesh`)

### 5.1 Generator-Agnostic Intermediate Model Format (`BuiltModel`)

```rust
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub joints: [u16; 4],    // Max 4 bone indices (glTF 2.0 standard); [0,0,0,0] for static models
    pub weights: [f32; 4],   // Must sum to 1.0 (±1e-4) when rigged
}

pub enum MaterialSlot {
    Skin,
    Eyes,
    Hair,
    TopCloth,        // Uses UV-baked albedo with custom logos!
    BottomCloth,
    Shoes,
    Hat,             // Uses UV-baked albedo for HatFront decal!
    Accessory,
    Badge3D(u64),    // Optional 3D embossed decal quad
    Generic(String), // Future-ready for Animal fur, Building walls/roofs, Props
}

pub struct SubMesh {
    pub name: String,
    pub material_slot: MaterialSlot,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

/// Unified output for ALL generators (Human, and future Animal / Building / Props)
pub struct BuiltModel {
    pub kind: GeneratorKind,
    pub skeleton: Option<SkeletonData>,  // Some(...) for Human/Animal, None for static Buildings/Props
    pub submeshes: Vec<SubMesh>,
    pub animations: Vec<AnimationClipData>,
    pub stats: MeshStats,                // total_triangles, total_vertices, bone_count
}
```

### 5.2 Anti-Primitive Rule & Seamless Organic Smooth Low-Poly Topology

> **STRICT ARCHITECTURAL BAN**:  
> **NEVER** construct human anatomy (head, neck, torso, shoulders, arms, hands, hips, legs, feet, nose, ears, lips, or hair) by assembling disconnected geometric primitives (`Sphere`, `Capsule3d`, `Cylinder`, `Cuboid`, `Cone`, `Torus`). That produces a stiff toy-robot look and is strictly forbidden from Phase 1 onward.

Instead, `hf_mesh` MUST build genuine **Seamless Connected Organic Low-Poly Topology**:

1. **Unified Connected Body + Head + Limbs Mesh (Single Manifold Mesh)**:
   - Construct an anatomical **Quad Control Cage (`QuadMesh`)** where every major body part is **topologically bridged/extruded** with shared vertices (zero gaps, zero ball-joints):
     - **Torso-to-Pelvis Y-Junction**: Pelvis quad rings branch cleanly into `Left Thigh` and `Right Thigh` edge-loops -> Knee -> Calf -> Ankle -> sculpted Foot with heel & toe arch.
     - **Torso-to-Shoulder T-Junction**: Upper chest/deltoid side quad ports extrude continuously into `Left UpperArm` and `Right UpperArm` -> Elbow -> Forearm -> Wrist -> sculpted Palm + Thumb + grouped/individual Fingers (NEVER ball hands!).
     - **Torso-to-Neck-to-Head Continuous Flow**: Upper chest collar loop tapers cleanly into Neck -> Jawline -> Cheeks -> Forehead -> Cranium.
     - **Integrated Facial Sculpting**: Nose bridge/tip (`mancung`, `pesek`, `aquiline`, `broad`, `petite`), brow ridge, eye sockets, cheek bones, jawline, lips/mouth contour, and sculpted outer ears are displaced/extruded directly from the connected head topology!
   - **Catmull-Clark Subdivision Engine (`hf_mesh/src/subdiv.rs`)**:
     - Run **1 level of Catmull-Clark subdivision** on the anatomical `QuadMesh` control cage (pure Rust, ~120 lines), then apply fine anatomical morph offsets (from `AgeProfile`, `Gender`, `BodyPreset`, `FaceParams`) and triangulate cleanly.
     - Result: Silky, organic, anatomically believable **Smooth Low-Poly Stylized** silhouette (~1,800 – 4,200 triangles) with zero robotic seams!
2. **Non-Primitive Secondary Submeshes (When Separate Material Is Needed)**:
   - Even when a part uses a separate `MaterialSlot` (Hair, Eyebrows, Eyes, Teeth, Clothing, Hats), **NEVER use raw spheres, cones, cylinders, or boxes**:
     - **Hair (`hf_mesh/src/hair.rs`)**: Built from a **conforming contoured scalp cap + layered 3D Bezier/Catmull-Rom sculpted polygon hair ribbons/strands** with tapered tips, parting lines, and wave/helix displacement (`straight_short`, `straight_long_gondrong`, `wavy_ikal`, `curly_keriting`, `curly_afro`, `buzz_military`, `side_part`, `bob`, `ponytail`, `bun`, `hijab`).
     - **Eyebrows**: Contoured curved polygon strips hugging the brow ridge, shaped per `eyebrow_preset`.
     - **Eyes**: Stylized contoured eyeball/cornea nested cleanly inside the sculpted eyelid socket with upper/lower eyelid rim geometry.
3. **Smooth vs Crisp Shading**:
   - Compute area-weighted smooth vertex normals across all connected organic skin/body surfaces.
   - Use sharp-edge normal splits ONLY on intentional hard edges (shirt collar, belt buckle, shoe sole, hat brim).
4. **Hidden Body Culling & Auto-Skinning**:
   - When wearing clothes, cull interior body faces underneath sleeves/torso/pants to eliminate clipping during animations.
   - Assign smooth distance-blended 4-bone weights (`JOINTS_0`, `WEIGHTS_0`, sum == `1.0`) across seamless shoulder, elbow, hip, knee, and neck transitions.
5. **Hybrid Base Body Override**:
   - `hf_mesh` also supports loading an optional artist-sculpted `assets/templates/base_body.glb` as the starting control mesh when present, applying the exact same age/gender/anatomy deformations.

### 5.3 Modular `.glb` Template Contract (Hybrid Loader)
External Blender-made low-poly assets can be placed in `assets/templates/<category>/<asset_id>.glb` alongside `<asset_id>.meta.json`:

```json
{
  "id": "beret_tni_custom",
  "display_name": "Baret TNI Custom",
  "category": "hat",
  "attach_mode": "rigid_bone",
  "anchor_bone": "Head",
  "reference_height_m": 1.74,
  "material_slot": "Hat",
  "supports_decal_zones": ["HatFront"]
}
```
- `attach_mode`:
  - `"rigid_bone"`: Fits tightly to a single bone (hats, glasses, hair, shoes, badges) scaled proportionally to the character's bone size.
  - `"skinned_auto"`: Uses the `.glb`'s own joint names mapped to our 26-bone skeleton (or falls back to nearest-bone auto-skinning if unskinned).

---

## 6. Texture & Custom Logo Baking (`hf_texture`)

### 6.1 Standardized Clothing UV Atlas (`1024 × 1024`)

Both procedural clothing generators and modular `.glb` clothing templates map their UV coordinates to standardized normalized regions so custom logos work consistently across every shirt/uniform:

| Decal Zone | Normalized UV Rect `(u_min, v_min, u_max, v_max)` | Intended Use |
| :--- | :--- | :--- |
| `ChestLeft` | `(0.52, 0.22, 0.70, 0.40)` | Logo instansi / wing / Korpri |
| `ChestRight` | `(0.28, 0.22, 0.46, 0.40)` | Papan nama / atribut kanan |
| `BackCenter` | `(0.28, 0.54, 0.72, 0.86)` | Tulisan instansi / logo besar punggung |
| `SleeveLeft` | `(0.76, 0.22, 0.94, 0.42)` | Patch lengan kiri (Pemda / Satuan) |
| `SleeveRight` | `(0.04, 0.22, 0.22, 0.42)` | Patch lengan kanan (Bendera / Unit) |
| `HatFront` | `(0.30, 0.25, 0.70, 0.65)` *(on Hat texture)* | Lambang depan topi / baret / peci |

### 6.2 Compositing Pipeline
1. Generate base `1024×1024` RGBA8 image for `TopCloth` (fill with `top_primary_color` + procedural `ClothPattern`: solid, subtle fabric weave, TNI camo blobs, or Korpri batik motif, plus collar/pocket trim in `top_secondary_color`).
2. For each visible `LogoDecal` with `mode == DecalMode::BakedTexture`:
   - Decode user PNG/JPG/WebP (cached in memory by path + modified timestamp).
   - Compute transform matrix inside the zone's pixel rect using `(offset_x, offset_y, scale, rotation_deg)`.
   - Alpha-composite with `tiny-skia` (`FilterQuality::Bicubic`, `opacity`) onto the clothing texture.
3. Return `BakedTextureSet` (`HashMap<MaterialSlot, RgbaImage>`).
   - `hf_app` uploads directly to Bevy `Assets<Image>`.
   - `hf_export` encodes as PNG bytes embedded inside `.glb` (which Blender CLI also preserves into `.fbx` and `.blend`).

---

## 7. Export Pipeline Specification (`hf_export`)

### 7.1 Native Pure-Rust `.glb` Exporter
Constructs a valid **glTF 2.0 Binary (`.glb`)** file directly in memory:
- Header: `magic = b"glTF"`, `version = 2`, `total_length`.
- Chunk 0 (`JSON`): Complete glTF document containing `asset`, `scene`, `scenes`, `nodes` (skeleton hierarchy + mesh node), `meshes` (primitives per `MaterialSlot`), `skins` (joints + `inverseBindMatrices`), `materials` (PBR MetallicRoughness), `textures`, `images` (PNG bufferViews), `animations` (selected clips), `accessors`, `bufferViews`, `buffers`.
- Chunk 1 (`BIN`): Concatenated little-endian binary data, every `bufferView` and chunk padded to **4-byte alignment**.

### 7.2 Blender Headless CLI Bridge (`.fbx` & `.blend`)
1. Write character to a temporary `.glb` file in system temp directory.
2. Locate `blender` executable:
   - User-configured path in `AppSettings`, OR
   - Auto-detect common Windows install paths (`C:\Program Files\Blender Foundation\Blender *\blender.exe`) and system `PATH`.
3. Execute:
   ```text
   blender --background --factory-startup --python assets/scripts/blender_convert.py -- <input.glb> <output_path> <format: fbx|blend>
   ```
4. `assets/scripts/blender_convert.py` behavior:
   - Clears default scene (`Cube`, `Light`, `Camera`).
   - Imports `<input.glb>` via `bpy.ops.import_scene.gltf(filepath=input_glb)`.
   - Runs `bpy.ops.file.pack_all()` so baked logo textures are embedded.
   - If `format == "blend"`: saves via `bpy.ops.wm.save_as_mainfile(filepath=output_path)`.
   - If `format == "fbx"`: exports via `bpy.ops.export_scene.fbx(filepath=output_path, path_mode='COPY', embed_textures=True, add_leaf_bones=False, bake_anim=True, use_mesh_modifiers=True)`.
5. Clean up temp `.glb` and surface clear `ExportError::BlenderNotFound` or stderr output to the UI toast if failed.

---

## 8. Institution Presets (`assets/presets/*.json`)

Presets are pure data files loaded at runtime so users can add new institutions without recompiling:
- `sipil_casual.json` — Kaos/kemeja santai, celana jeans, sneakers, tanpa topi.
- `asn_khaki.json` — Seragam PDH ASN warna Khaki, celana senada, sepatu pantofel, peci opsional, placeholder slot logo Pemda & Korpri.
- `asn_korpri.json` — Baju Batik Korpri (biru bermotif), celana hitam formal, sepatu formal.
- `tni_ad_pdl.json` — Seragam loreng camo hijau TNI, celana taktis, sepatu boots PDL, baret hijau/topi lapangan, epaulette bahu.
- `polri_pdh.json` — Seragam cokelat keabu-abuan PDH, celana gelap, sepatu dinas, topi pet/baret.
