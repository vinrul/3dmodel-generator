# HumanForge — Phased Execution Prompts for DeepSeek 4.1

> **How to use this file**:  
> Run each Phase sequentially with **DeepSeek 4.1**. Do NOT move to the next Phase until the current Phase passes its Verification Gate (`cargo check`, `cargo test`, `cargo clippy`, AND visual verification via **`cargo run -p hf_app`**).  
> Every single Phase (starting from Phase 0!) produces a runnable desktop window so you can visually inspect progress at every step.

---

## Phase 0 — Workspace Scaffolding, Extensible Core (`hf_core`) & First Runnable Bevy Window

### Prompt for DeepSeek 4.1
```text
Read docs/ARCHITECTURE.md and docs/CONVENTIONS.md completely before writing any code.

Task (Phase 0 — Workspace Scaffolding, Multi-Generator Core & First Runnable Window):
1. Create the root Cargo.toml workspace in f:\generator with the exact pinned workspace dependencies (including base64 = "0.22") and dev profile specified in docs/CONVENTIONS.md.
2. Create the 7 crate skeletons under crates/:
   - hf_core (lib)
   - hf_rig (lib)
   - hf_mesh (lib)
   - hf_texture (lib)
   - hf_export (lib)
   - hf_ui (lib)
   - hf_app (bin)
3. Implement crates/hf_core in full:
   - Extensible Multi-Generator contracts: GeneratorKind (Human, ready for future Animal/Building/Prop), GeneratorPayload (tagged enum), ProjectFile (schema_version, project_name, timestamps, payload, embedded_assets: HashMap<String, EmbeddedAsset>, camera_bookmark), AppPersistentState (blender_path, recent_projects max 8, autosave settings).
   - HumanParams (alias CharacterParams), Gender, ProfileParams, BodyParams, FaceParams, HairParams, WardrobeParams, ClothPattern, DecalZone, DecalMode, LogoDecal (with asset_id referencing embedded_assets).
   - Atomic Save / Load project IO (project_io.rs): save_project_atomic(.hforge.json), load_project(.hforge.json), embed_image_bytes(), plus autosave write/read helpers.
   - DirtyFlags bitflags & HistoryStack (Undo/Redo up to 50 snapshots of GeneratorPayload).
   - Institution preset loader (JSON) + 5 built-in JSON files in assets/presets/:
     sipil_casual.json, asn_khaki.json, asn_korpri.json, tni_ad_pdl.json, polri_pdh.json.
   - Create assets/theme/theme.json matching docs/UI_DESIGN_SYSTEM.md.
4. Define the ModelGenerator trait & BuiltModel struct (with skeleton: Option<SkeletonData>) in hf_mesh so future static/rigged generators share one interface.
5. Make hf_app immediately runnable with Bevy 0.15 + bevy_egui 0.33:
   - Open a dark studio desktop window titled "HumanForge — Phase 0".
   - Render a clean 3D studio scene (3-point lighting, dark background, subtle floor grid at Y=0, and a gently rotating stylized low-poly test pedestal/figure placeholder).
   - Display a compact floating status card confirming loaded presets count & active generator ("Human").
6. Write unit tests in hf_core verifying atomic Save/Load round-trip of ProjectFile (including base64 embedded_assets), preset loading, age clamping (2.0..=85.0), and Undo/Redo edge cases.

Verification required before finishing:
- cargo check --workspace
- cargo test --workspace
- cargo clippy --workspace -- -D warnings
- cargo run -p hf_app (Window opens cleanly with lit 3D viewport & Phase 0 status card)
```

---

## Phase 1 — Custom Dark Studio Pro UI (`hf_ui`), Save/Load Project & Seamless Organic Base Figure

### Prompt for DeepSeek 4.1
```text
Read docs/ARCHITECTURE.md (updated Sections 3.2 & 5.2), docs/UI_DESIGN_SYSTEM.md, and docs/CONVENTIONS.md completely.

IMPORTANT UPDATE BEFORE STARTING PHASE 1:
- Sync hf_core structs (BodyParams, FaceParams, HairParams) with the updated Anatomy Preset fields in docs/ARCHITECTURE.md Section 3.2 (body_preset, neck_preset, arm_preset, leg_preset, head_preset, eye_preset, eyebrow_preset, nose_preset, nose_bridge, ear_preset, mouth_preset, style_preset, hair_length, hair_volume, curl_intensity, facial_hair_preset).
- HARD BAN ON ROBOT PRIMITIVES: Do NOT use Bevy primitives (Sphere, Capsule3d, Cylinder, Cuboid, Cone, Torus) to assemble the preview human! Delete the Phase 0 robot placeholder and replace it with a real single connected QuadMesh + Catmull-Clark subdivided smooth low-poly organic human base figure in hf_mesh!

Task (Phase 1 — Custom Studio UI Kit, Working Save/Load & Connected Organic Preview):
1. Implement crates/hf_ui completely according to docs/UI_DESIGN_SYSTEM.md:
   - theme.rs: ThemeTokens loaded from assets/theme/theme.json (with compiled fallback) + apply_theme(ctx, &tokens) configuring Inter/Segoe UI proportional font, JetBrains Mono/Consolas "mono" font, crisp dark visuals, and spacing.
   - icons.rs: Vector-painted crisp 16px-20px icons using egui::Painter (zero missing glyphs).
   - Custom widgets under src/widgets/ (STRICT: NO raw default egui sliders/dragvalues/comboboxes in panels):
     * hf_stepper: Numeric spinner with explicit ▲ and ▼ buttons on the right, auto-repeat on hold, Shift fine-step, inline text edit, mouse wheel, horizontal drag, and right-click reset.
     * hf_slider: Pro studio slider with label + inline editable monospace readout, thin rounded track, active accent fill (centered for bipolar -1..1 sliders), default tick, smooth glowing thumb.
     * hf_dropdown: Styled ComboBox with chevron, optional color swatch, rounded shadowed popup, search bar when >6 items, keyboard navigation.
     * hf_segmented: Pill segmented control.
     * hf_asset_card_grid: 2-3 column visual card selector with silhouette vector icons and GLB/Proc badges.
     * hf_color_swatch: Curated color chips + custom HSV/Hex popover.
     * hf_decal_canvas: Interactive 2D placement pad (drag X/Y, scroll scale) ready for Phase 4.
     * hf_section_card, hf_button (Primary/Secondary/Ghost/Danger), hf_toast.
   - Build the full 4-region studio layout in src/panels/:
     * Top Bar: Project title + unsaved dot (•), File Menu (New, Open, Recent Projects, Save, Save As, Settings), Generator Switcher ("Human", extensible), Preset Instansi dropdown, Save/Undo/Redo buttons, Export button.
     * Left Navigation Icon Rail (7 Human tabs, dynamically driven by active generator).
     * Right Contextual Inspector wired to HumanParams — include Preset selectors (hf_asset_card_grid / hf_dropdown) + fine-tune sliders for EVERY anatomy category (Rambut: lurus/gondrong/ikal/keriting/afro/cepak/bob/ponytail/hijab; Hidung: mancung/pesek/lurus/elang/lebar; Mata, Alis, Kuping, Bibir, Leher, Badan, Lengan, Kaki).
     * Bottom Animation Bar (shown whenever BuiltModel.skeleton.is_some()).
     * Floating Viewport HUD (Stats Pill + Solid/Wire/Bones & Camera focus toolbar).
     * Unsaved Changes Confirmation Modal & Startup Auto-Save Recovery Banner.
2. Build the Seamless Quad-Cage + Catmull-Clark Subdivision Foundation in crates/hf_mesh (quad_mesh.rs + subdiv.rs + basic connected human_body.rs):
   - Construct ONE continuous manifold quad cage where Pelvis branches into both Legs/Feet, Upper Torso branches into both Shoulders/Arms/Hands, and Chest tapers into Neck/Head with shared vertices (zero disconnected spheres/cylinders!).
   - Run 1 level of Catmull-Clark subdivision + area-weighted smooth normals so the Phase 1 figure already looks like a clean, organic Smooth Low-Poly Stylized human whose height, weight, and skin tone react live to UI sliders.
3. Wire Save / Load / Auto-Save / Undo / Redo end-to-end in hf_app:
   - Ctrl+S (Save), Ctrl+Shift+S (Save As via rfd .hforge.json), Ctrl+O (Open), Ctrl+N (New), Ctrl+Z / Ctrl+Y (Undo/Redo).
   - Background auto-save to autosave.hforge.json every 60s when dirty; on startup offer to resume last session if recovery exists.
   - Intercept window close when has_unsaved_changes == true to show Save/Discard/Cancel modal.
4. Upgrade hf_app 3D Viewport:
   - Smooth damped OrbitCamera (LMB orbit, RMB/MMB pan, scroll zoom, keys 1/2/3 for Full/Face/Torso focus, Turntable toggle), strictly blocked when egui wants pointer input.

Verification required:
- Unit test in hf_mesh asserting the base Skin submesh forms 1 single connected vertex component (no detached robot joints!).
- cargo check --workspace
- cargo test --workspace
- cargo clippy --workspace -- -D warnings
- cargo run -p hf_app (Verify the figure is a single smooth connected organic human silhouette — NOT a robot — test all custom widgets including ▲/▼ steppers, Save a .hforge.json file, close/reopen app, and Load it back!)
```

---

## Phase 2 — Full Organic Smooth Low-Poly Anatomy, Presets, Age (2–85) & Gender Engine (`hf_rig` + `hf_mesh`)

### Prompt for DeepSeek 4.1
```text
Read docs/ARCHITECTURE.md (Sections 3.2, 4 & 5.2) and docs/CONVENTIONS.md (especially Section 3 Rule #5: HARD BAN ON PRIMITIVE ROBOT MESHES).

Task (Phase 2 — Complete Seamless Organic Human Anatomy, All Presets, Age 2-85 & Gender):
1. Implement crates/hf_rig skeleton & proportion system:
   - Unified 26-bone humanoid skeleton (Root..Eye.R) in strict topological parent order with rest local transforms, global rest matrices, and inverseBindMatrices.
   - evaluate_age_profile(age: f32, gender: Gender) -> AgeProfile covering 2.0..=85.0 years smoothly (toddler 1:4.5 head ratio -> adult 1:7.5 -> elderly height shrinkage, spine slouch, cheek hollowing, auto grey hair factor).
   - build_skeleton(&HumanParams) -> SkeletonData applying height_scale, shoulder_width, hip_width, neck/arm/leg length, head_scale, and posture_slouch.
2. Expand HumanGenerator (impl ModelGenerator) in crates/hf_mesh — ZERO geometric primitives allowed:
   - Unified Seamless Connected Body+Neck+Head+Hands+Feet (quad_mesh.rs + subdiv.rs + human_body.rs + head_face.rs):
     * All body presets visibly reshape the connected organic quad cage: body_preset (athletic, slim, average, heavyset, muscular, broad_shoulder, pear_feminine), neck_preset (normal, slender_long, short, thick_muscular), arm_preset (with connected sculpted palm + thumb + fingers — NEVER sphere hands), leg_preset (thigh, knee, calf, ankle, sculpted foot with heel & toe arch).
     * Clear Male vs Female anatomical silhouette (clavicle/chest/waist/hip contour, jaw & brow ridge).
     * Integrated Sculpted Facial Topology extruded/shaped directly on the connected head mesh:
       - head_preset (oval, round, square, heart, oblong) + jaw_width + cheek_fullness.
       - nose_preset (straight, mancung_sharp, pesek_flat, aquiline, broad, petite) + nose_length, nose_width, nose_bridge (clear visible difference between mancung and pesek in profile view!).
       - ear_preset (normal, small, large, protruding_caplang, subtle_pointed) sculpted organically with outer rim contour.
       - mouth_preset (neutral, thin, full, gentle_smile, serious, wide) + mouth_width + lip_fullness sculpted with upper/lower lip contour.
       - eye_preset (almond, round_large, narrow_sharp, droopy, deep_set) with contoured eyelid sockets + nested stylized eyes (eye_size, eye_spacing, eye_tilt, eye_color).
       - eyebrow_preset (natural, thick, thin, arched, straight, angled) as contoured curved polygon strips hugging the brow ridge.
   - Sculpted Strand/Ribbon Hair Engine (hf_mesh/src/hair.rs — NEVER spheres, cones, or cylinders!):
     * Build conforming scalp shell + layered 3D Catmull-Rom/Bezier tapered polygonal hair ribbons/clumps with wave/helix curls driven by hair_length, hair_volume, curl_intensity, and age grey_blend.
     * Implement all Hair presets: bald, buzz_military, short_neat, side_part, straight_short, straight_long_gondrong, wavy_ikal, curly_keriting, curly_afro, bob, ponytail, bun, hijab + facial_hair_preset (none, stubble, mustache, goatee, full_beard).
   - Smooth area-weighted vertex normals + smooth 4-bone auto-skinning (JOINTS_0, WEIGHTS_0 summing to 1.0).
3. Connect full HumanGenerator to hf_app with DirtyFlags so changing any Preset or Slider (Age 2..85, Gender, Nose mancung/pesek, Hair keriting/lurus/gondrong, Body, Face) updates live in real time, and update floating HUD with live Tris/Verts/Bones count.
4. Implement viewport Shading modes: Solid, Wireframe overlay, and Skeleton Bone Gizmos overlay (drawing all 26 bones cleanly).

Verification required:
- Unit tests in hf_rig (age curve monotonicity, 26-bone topology, finite inverseBindMatrices).
- Unit tests in hf_mesh:
  * Connected component check proving MaterialSlot::Skin is 1 single connected vertex component (zero detached robot parts!).
  * Zero NaN/Inf, valid indices, normalized normals, weights sum to 1.0, low-poly triangle budget across ages 2, 12, 30, 80 (Male & Female) and multiple nose/hair/body presets.
- cargo test --workspace && cargo clippy --workspace -- -D warnings
- cargo run -p hf_app (Visually inspect Wireframe to confirm continuous connected topology, test hidung mancung vs pesek from side profile, test rambut keriting vs lurus vs gondrong, test umur 2 thn vs 30 thn vs 80 thn, and verify Save/Load preserves all presets!)
```

---

## Phase 3 — Skeletal Animation System (`hf_rig` + `hf_app`)

### Prompt for DeepSeek 4.1
```text
Read docs/ARCHITECTURE.md (Section 4.3) and docs/CONVENTIONS.md (Section 2: Real-Time Skinning Strategy).

Task (Phase 3 — Unified Humanoid Animations & Timeline Playback):
1. Extend crates/hf_rig with AnimationClipData and pose evaluator:
   - Implement smooth quaternion SLERP + normalized root hip-Y ratio evaluation:
     evaluate_pose(skeleton: &SkeletonData, clip: &AnimationClipData, time: f32, age_profile: &AgeProfile) -> Vec<Mat4>.
   - Implement 6 clean, expressive looping clips:
     * Idle (subtle breathing, weight shift, gentle arm sway)
     * Walk (full cycle, foot contact normalized to leg length, opposite arm swing)
     * Run (forward lean, higher knee lift, energetic arm pump)
     * Salute (crisp military/ceremonial right-hand salute — ideal for TNI/ASN/Polri)
     * Wave (friendly hand wave)
     * Sit (seated posture)
   - Apply subtle age motion modifiers (toddlers faster small steps; elderly gentler speed & slight slouch).
2. Implement fast Linear Blend Skinning preview in hf_app (triggered automatically whenever BuiltModel.skeleton.is_some()):
   - Cache rest BuiltModel vertices; each frame when playing or scrubbing, deform vertex positions & normals via the 26-bone skinning palette and update Bevy meshes + Bone Gizmo overlay in real time.
3. Wire the Bottom Animation Bar in hf_ui:
   - Play/Pause (Space shortcut), Stop/T-Pose reset, Clip hf_dropdown, Speed hf_stepper (0.1x..3.0x with ▲/▼), and interactive timeline scrubber + timecode.

Verification required:
- Unit tests verifying evaluate_pose produces finite matrices at t=0, t=0.5*duration, t=duration for all 6 clips across age 2, 30, and 80.
- cargo test --workspace && cargo clippy --workspace -- -D warnings
- cargo run -p hf_app (Visually play Idle, Walk, Run, Salute, Wave, Sit across toddler, adult, and elderly characters; verify timeline scrubbing & speed ▲/▼ stepper!)
```

---

## Phase 4 — Hybrid Wardrobe, Institution Presets & Custom Logo Baking (`hf_mesh` + `hf_texture` + `hf_ui`)

### Prompt for DeepSeek 4.1
```text
Read docs/ARCHITECTURE.md (Sections 5.3, 6 & 8), docs/UI_DESIGN_SYSTEM.md (Section 3.7), and docs/CONVENTIONS.md.

Task (Phase 4 — Hybrid Clothing, Instansi Presets & Custom Logo/Attribute Pipeline):
1. Implement procedural wardrobe generators in crates/hf_mesh:
   - Tops: tshirt, shirt_short, shirt_long, tactical_shirt, jacket_formal, batik_korpri — all mapped to the standardized UV Atlas Decal Zones (ChestLeft, ChestRight, BackCenter, SleeveLeft, SleeveRight) defined in docs/ARCHITECTURE.md Section 6.1.
   - Bottoms: jeans, trousers_formal, tactical_pants, skirt_knee, shorts.
   - Shoes: sneakers, formal_loafers, combat_boots, sandals.
   - Hats: none, cap, beret_tni, peci, field_hat, helmet (with HatFront UV zone).
   - Accessories: glasses_round, belt_tactical, epaulettes, nametag_plate.
   - Implement Hidden Body Culling so torso/legs under clothes never clip during Walk/Run animations.
   - Implement DecalMode::BadgeMesh3D optional embossed 3D badge quad attached to the bone of its DecalZone.
2. Implement Hybrid Modular .glb Loader in crates/hf_mesh/src/glb_loader.rs:
   - Scan assets/templates/<category>/ for *.glb + *.meta.json at startup.
   - Load mesh, normals, UVs, and auto-fit to the active character's skeleton (rigid_bone or skinned_auto), making external Blender assets appear automatically inside hf_asset_card_grid with a "GLB" badge.
3. Implement crates/hf_texture:
   - Generate 1024x1024 RGBA8 base textures with ClothPattern (Solid with subtle weave, CamoMilitary for TNI, BatikKorpri motif for ASN, Pinstripe).
   - Decode user-uploaded PNG/JPG/WebP logos from ProjectFile.embedded_assets (so logos survive Save/Load even if the original disk file is moved!) and alpha-composite them onto TopCloth and Hat textures using tiny-skia according to zone, offset_x/y, scale, rotation_deg, and opacity.
4. Wire hf_ui Wardrobe, Hat/Accessory, Institution Preset dropdown (Sipil, ASN Khaki, ASN Korpri, TNI AD PDL, Polri PDH), and Logo tabs:
   - Upload custom logos via rfd -> automatically stored into ProjectFile.embedded_assets with a stable asset_id.
   - Wire hf_decal_canvas 2D pad + precision hf_stepper/hf_slider controls so dragging a logo updates the 3D character texture instantaneously (DirtyFlags::TEXTURE only).

Verification required:
- Unit tests in hf_texture verifying compositing a test PNG from EmbeddedAsset bytes onto every DecalZone modifies target pixels safely.
- Unit tests in hf_mesh verifying wardrobe + hidden body culling + GLB loader fallback handling.
- cargo test --workspace && cargo clippy --workspace -- -D warnings
- cargo run -p hf_app (Switch between Sipil, TNI AD, ASN Khaki, ASN Korpri; upload a custom PNG logo, drag it on the 2D canvas, watch it move live on the 3D uniform, Save .hforge.json, restart app, Load project and confirm logo is still intact!)
```

---

## Phase 5 — Export Pipeline: Native `.glb` + Blender CLI `.fbx` & `.blend` (`hf_export`)

### Prompt for DeepSeek 4.1
```text
Read docs/ARCHITECTURE.md (Section 7) and docs/CONVENTIONS.md.

Task (Phase 5 — Generator-Agnostic 3D Export Pipeline):
1. Implement Native Pure-Rust .glb Writer in crates/hf_export/src/glb_writer.rs:
   - Accept generic BuiltModel + BakedTextureSet + selected AnimationClipData (works for rigged Human/Animal with skeleton: Some(...) AND future static Building/Props with skeleton: None!).
   - Export valid glTF 2.0 binary (.glb) with meshes (POSITION, NORMAL, TEXCOORD_0, and JOINTS_0/WEIGHTS_0 when rigged), skins (joints + inverseBindMatrices), PBR materials, embedded PNG textures (with baked custom logos!), and animations.
   - Ensure strict 4-byte alignment padding for every bufferView and GLB chunk.
2. Implement Blender Headless Bridge in crates/hf_export/src/blender_bridge.rs and assets/scripts/blender_convert.py:
   - Auto-detect Blender on Windows ("C:\Program Files\Blender Foundation\Blender *\blender.exe") and PATH, plus allow manual override stored in AppPersistentState.
   - Convert temp .glb -> .fbx (embedded textures, baked animations, Unity/Unreal compatible) or .blend (packed textures).
   - Return clean structured ExportError::BlenderNotFound / ExportError::ConversionFailed messages without panicking.
3. Implement Export Modal & Settings Dialog in hf_ui and connect to hf_app:
   - Choose format (.glb / .fbx / .blend), select animation clips, pick output file via rfd::FileDialog::save_file(), run export on a background thread so UI stays responsive, and show hf_toast with file size & status on completion.

Verification required:
- Unit tests in hf_export exporting BOTH a full rigged Human BuiltModel (with baked logo + animations) AND a static skeleton: None BuiltModel fixture, validating GLB header/length and parsing cleanly back via gltf::Gltf::from_slice(...).
- cargo test --workspace && cargo clippy --workspace -- -D warnings
- cargo run -p hf_app (Export a dressed character with custom logo & animations to .glb, and test .fbx/.blend if Blender is installed!)
```

---

## Phase 6 — Polish, Smart Randomize, Live Theme Reload & Standalone Release

### Prompt for DeepSeek 4.1
```text
Read docs/ARCHITECTURE.md and docs/UI_DESIGN_SYSTEM.md.

Task (Phase 6 — Production Polish & Release Readiness):
1. Polish Recent Projects list (clickable submenu in File + Quick Start card) and Auto-Save recovery UX.
2. Add Smart Randomize button (generates tasteful randomized stylized low-poly humans across ages 2..85, genders, hair, and outfits, pushing cleanly to Undo stack).
3. Polish Settings dialog: Blender executable auto-detect/browse, Auto-Save interval hf_stepper, and "Reload theme.json" button for instant CSS-like visual tweaking.
4. Polish all keyboard shortcuts (Ctrl+S, Ctrl+Shift+S, Ctrl+O, Ctrl+N, Ctrl+Z, Ctrl+Y, Space, 1/2/3 camera focus) ensuring shortcuts never fire while typing inside a text field.
5. Verify release build runs cleanly standalone alongside assets/.

Verification required:
- End-to-end integration test in tests/ building multiple presets (Sipil toddler age 4, TNI adult male age 28 with embedded custom logo saved & reloaded from .hforge.json, ASN elderly female age 70) and exporting valid .glb files for each.
- cargo test --workspace && cargo clippy --workspace -- -D warnings && cargo build --release -p hf_app
- cargo run --release -p hf_app (Full end-to-end interactive walkthrough of modeling, logo upload, animation, save/load, and export!)
```
