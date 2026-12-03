use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use hf_core::project_io::{
    embed_image_bytes, embedded_asset_bytes, read_autosave_in, save_app_state, write_autosave_in,
};
use hf_core::{
    builtin_presets, clamp_age, find_preset, load_app_state, load_presets_from_dir, load_project,
    presets_dir, save_project_atomic, AppPersistentState, CameraBookmark, ClothPattern, CoreError,
    DecalMode, DecalZone, Gender, GeneratorKind, GeneratorPayload, HistoryStack, HumanParams,
    LogoDecal, ProfileParams, ProjectFile, CURRENT_SCHEMA_VERSION, MAX_AGE, MAX_RECENT_PROJECTS,
    MIN_AGE,
};

/// Valid 1x1 transparent PNG (also verifies magic-byte MIME detection).
const PNG_1X1: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
    0x42, 0x60, 0x82,
];

struct TestDir {
    path: PathBuf,
}

impl TestDir {
    fn new(label: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let sequence = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "humanforge_core_test_{label}_{}_{}",
            std::process::id(),
            sequence
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create test directory");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn sample_project(assets: HashMap<String, hf_core::EmbeddedAsset>) -> ProjectFile {
    let mut human = HumanParams {
        name: "Sersan Uji".to_owned(),
        ..HumanParams::default()
    };
    human.profile.gender = Gender::Female;
    human.profile.age = 42.5;
    human.profile.skin_tone = [0.81, 0.63, 0.50];
    human.wardrobe.top_pattern = ClothPattern::CamoMilitary;
    human.wardrobe.preset_id = Some("tni_ad_pdl".to_owned());
    human.decals.push(LogoDecal {
        id: 7,
        label: "Logo Instansi".to_owned(),
        asset_id: Some("img_test".to_owned()),
        source_path: Some(PathBuf::from("C:/assets/logo_instansi.png")),
        target_zone: DecalZone::ChestLeft,
        offset_x: 0.15,
        offset_y: -0.25,
        scale: 0.9,
        rotation_deg: 12.0,
        opacity: 0.85,
        mode: DecalMode::BakedTexture,
        visible: true,
    });

    ProjectFile {
        schema_version: CURRENT_SCHEMA_VERSION,
        project_name: "Uji Round Trip".to_owned(),
        created_at_unix: 1_700_000_000,
        updated_at_unix: 1_700_000_123,
        payload: GeneratorPayload::Human(human),
        embedded_assets: assets,
        camera_bookmark: Some(CameraBookmark {
            yaw: 0.65,
            pitch: -0.10,
            distance: 3.4,
            target: [0.0, 1.1, 0.0],
        }),
    }
}

#[test]
fn atomic_save_load_round_trip_preserves_everything() {
    let directory = TestDir::new("round_trip");
    let path = directory.path().join("character.hforge.json");

    let mut assets = HashMap::new();
    let asset = embed_image_bytes(&mut assets, "logo_instansi.png", PNG_1X1)
        .expect("PNG must be accepted");
    assert_eq!(asset.mime_type, "image/png");
    assert!(asset.asset_id.starts_with("img_"));

    let mut project = sample_project(assets);
    if let Some(human) = project.payload.as_human_mut() {
        human.decals[0].asset_id = Some(asset.asset_id.clone());
    }

    save_project_atomic(&path, &project).expect("atomic save must succeed");
    assert!(path.is_file());
    assert_eq!(
        fs::read_dir(directory.path())
            .expect("read test directory")
            .count(),
        1,
        "temporary save file must be renamed away"
    );

    let raw = fs::read_to_string(&path).expect("read saved JSON");
    let value: serde_json::Value = serde_json::from_str(&raw).expect("saved JSON must parse");
    assert_eq!(value["schema_version"], CURRENT_SCHEMA_VERSION);
    assert_eq!(value["payload"]["kind"], "Human");
    assert_eq!(
        value["embedded_assets"][asset.asset_id.as_str()]["data_base64"].as_str(),
        Some(asset.data_base64.as_str())
    );

    let loaded = load_project(&path).expect("load must succeed");
    assert_eq!(loaded, project);
    assert_eq!(loaded.payload.kind(), GeneratorKind::Human);

    let loaded_asset = loaded
        .embedded_asset(&asset.asset_id)
        .expect("embedded asset must survive save/load");
    assert_eq!(
        embedded_asset_bytes(loaded_asset).expect("base64 must decode"),
        PNG_1X1
    );
}

#[test]
fn preset_rich_human_round_trips_through_disk() {
    let directory = TestDir::new("preset_round_trip");
    let path = directory.path().join("presets.hforge.json");

    let mut human = HumanParams::default();
    human.profile.gender = Gender::Female;
    human.profile.age = 67.5;
    human.body.body_preset = "pear_feminine".to_owned();
    human.body.neck_preset = "slender_long".to_owned();
    human.body.arm_preset = "muscular".to_owned();
    human.body.leg_preset = "sturdy".to_owned();
    human.face.head_preset = "heart".to_owned();
    human.face.eye_preset = "narrow_sharp".to_owned();
    human.face.eyebrow_preset = "angled".to_owned();
    human.face.nose_preset = "mancung_sharp".to_owned();
    human.face.nose_bridge = 0.8;
    human.face.ear_preset = "protruding_caplang".to_owned();
    human.face.mouth_preset = "gentle_smile".to_owned();
    human.hair.style_preset = "curly_keriting".to_owned();
    human.hair.facial_hair_preset = "goatee".to_owned();
    human.hair.grey_blend = 0.72;

    let project = ProjectFile::new("Preset Rich", GeneratorPayload::Human(human));
    save_project_atomic(&path, &project).expect("save preset project");
    let loaded = load_project(&path).expect("load preset project");
    assert_eq!(loaded, project);
    let loaded_human = loaded.payload.as_human().expect("human payload");
    assert_eq!(loaded_human.body.body_preset, "pear_feminine");
    assert_eq!(loaded_human.face.nose_preset, "mancung_sharp");
    assert_eq!(loaded_human.hair.style_preset, "curly_keriting");
    assert_eq!(loaded_human.hair.facial_hair_preset, "goatee");
}

#[test]
fn loading_rejects_unsupported_schema_versions() {
    let directory = TestDir::new("schema_guard");
    let path = directory.path().join("future.hforge.json");

    let mut value = serde_json::to_value(sample_project(HashMap::new())).expect("serialize");
    value["schema_version"] = serde_json::json!(999);
    fs::write(&path, serde_json::to_vec(&value).expect("encode")).expect("write fixture");

    let error = load_project(&path).expect_err("future schema must be rejected");
    assert!(matches!(
        error,
        CoreError::UnsupportedSchemaVersion { found: 999, .. }
    ));

    let missing = load_project(directory.path().join("missing.hforge.json"))
        .expect_err("missing file must surface an IO error");
    assert!(matches!(missing, CoreError::Io { .. }));
}

#[test]
fn embed_image_rejects_unknown_binary_payloads() {
    let mut assets = HashMap::new();
    let error = embed_image_bytes(&mut assets, "notes.txt", b"this is not an image")
        .expect_err("unknown payload must be rejected");
    assert!(matches!(error, CoreError::UnsupportedImageFormat { .. }));
    assert!(assets.is_empty());
}

#[test]
fn builtin_and_disk_presets_match() {
    let builtin = builtin_presets().expect("built-in presets must parse");
    assert_eq!(builtin.len(), 5);

    let ids: Vec<&str> = builtin.iter().map(|preset| preset.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "sipil_casual",
            "asn_khaki",
            "asn_korpri",
            "tni_ad_pdl",
            "polri_pdh"
        ]
    );

    for preset in &builtin {
        assert!(!preset.display_name.is_empty());
        assert_eq!(
            preset.wardrobe.preset_id.as_deref(),
            Some(preset.id.as_str())
        );
        for color in [
            preset.wardrobe.top_primary_color,
            preset.wardrobe.top_secondary_color,
            preset.wardrobe.bottom_color,
            preset.wardrobe.shoe_color,
            preset.wardrobe.hat_color,
        ] {
            assert!(color.iter().all(|channel| (0.0..=1.0).contains(channel)));
        }
    }

    assert!(find_preset(&builtin, "tni_ad_pdl").is_some());
    assert!(find_preset(&builtin, "does_not_exist").is_none());

    let mut on_disk = load_presets_from_dir(&presets_dir()).expect("disk presets must load");
    assert_eq!(on_disk.len(), 5);
    on_disk.sort_by(|first, second| first.id.cmp(&second.id));

    let mut sorted_builtin = builtin.clone();
    sorted_builtin.sort_by(|first, second| first.id.cmp(&second.id));
    assert_eq!(on_disk, sorted_builtin);
}

#[test]
fn preset_application_replaces_wardrobe_and_marks_preset_id() {
    let presets = builtin_presets().expect("built-in presets must parse");
    let preset = find_preset(&presets, "asn_korpri").expect("korpri preset");
    let mut human = HumanParams::default();

    preset.apply_to(&mut human);

    assert_eq!(human.wardrobe, preset.wardrobe);
    assert_eq!(human.wardrobe.preset_id.as_deref(), Some("asn_korpri"));
    assert_eq!(human.wardrobe.top_pattern, ClothPattern::BatikKorpri);
    assert_eq!(human.name, HumanParams::default().name);
}

#[test]
fn broken_preset_directories_surface_clean_errors() {
    let empty = TestDir::new("empty_presets");
    let error = load_presets_from_dir(empty.path()).expect_err("empty directory must fail");
    assert!(matches!(error, CoreError::EmptyPresetDirectory(_)));

    let broken = TestDir::new("broken_preset");
    fs::write(
        broken.path().join("broken.json"),
        br#"{"id": "broken", "display_name": "Broken"}"#,
    )
    .expect("write broken preset");
    let error = load_presets_from_dir(broken.path()).expect_err("invalid JSON must fail");
    assert!(matches!(error, CoreError::Json { .. }));
}

#[test]
fn age_is_clamped_to_documented_bounds() {
    assert_eq!(clamp_age(-10.0), MIN_AGE);
    assert_eq!(clamp_age(0.0), MIN_AGE);
    assert_eq!(clamp_age(30.0), 30.0);
    assert_eq!(clamp_age(120.0), MAX_AGE);
    assert_eq!(clamp_age(f32::INFINITY), MAX_AGE);
    assert_eq!(clamp_age(f32::NEG_INFINITY), MIN_AGE);
    assert_eq!(clamp_age(f32::NAN), MIN_AGE);

    let mut profile = ProfileParams {
        age: 1.0,
        ..ProfileParams::default()
    };
    profile.set_age(1.0);
    assert_eq!(profile.age, MIN_AGE);
    profile.set_age(200.0);
    assert_eq!(profile.age, MAX_AGE);
    profile.set_age(64.0);
    assert_eq!(profile.age, 64.0);
    profile.set_age(f32::NAN);
    assert_eq!(profile.age, MIN_AGE);

    let mut human = HumanParams::default();
    human.profile.age = 500.0;
    human.body.height_scale = 99.0;
    human.face.eye_size = -5.0;
    human.wardrobe.top_primary_color = [2.0, -1.0, 0.5];
    human.decals.push(LogoDecal {
        offset_x: 20.0,
        scale: 0.0,
        opacity: 4.0,
        ..LogoDecal::default()
    });

    let normalized = human.normalized();
    assert_eq!(normalized.profile.age, MAX_AGE);
    assert_eq!(normalized.body.height_scale, 1.15);
    assert_eq!(normalized.face.eye_size, 0.7);
    assert_eq!(normalized.wardrobe.top_primary_color, [1.0, 0.0, 0.5]);
    assert_eq!(normalized.decals[0].offset_x, 1.0);
    assert_eq!(normalized.decals[0].scale, 0.1);
    assert_eq!(normalized.decals[0].opacity, 1.0);
}

fn payload_with_age(age: f32) -> GeneratorPayload {
    let mut human = HumanParams::default();
    human.profile.age = age;
    GeneratorPayload::Human(human)
}

#[test]
fn undo_redo_empty_stacks_are_noops() {
    let mut history = HistoryStack::new(MAX_RECENT_PROJECTS);
    let mut current = payload_with_age(30.0);

    assert!(!history.can_undo());
    assert!(!history.can_redo());
    assert!(!history.undo(&mut current));
    assert!(!history.redo(&mut current));
    assert_eq!(current, payload_with_age(30.0));
}

#[test]
fn undo_redo_round_trips_across_payload_variants() {
    let mut history = HistoryStack::default();
    let mut current = payload_with_age(30.0);

    history.record(&current);
    current = payload_with_age(31.0);
    history.record(&current);
    current = payload_with_age(32.0);

    assert!(history.can_undo());
    assert!(!history.can_redo());
    assert_eq!(history.undo_len(), 2);

    assert!(history.undo(&mut current));
    assert_eq!(current, payload_with_age(31.0));
    assert!(history.undo(&mut current));
    assert_eq!(current, payload_with_age(30.0));
    assert!(!history.undo(&mut current));
    assert_eq!(current, payload_with_age(30.0));

    assert!(history.can_redo());
    assert!(history.redo(&mut current));
    assert_eq!(current, payload_with_age(31.0));
    assert!(history.redo(&mut current));
    assert_eq!(current, payload_with_age(32.0));
    assert!(!history.redo(&mut current));
    assert_eq!(current, payload_with_age(32.0));
}

#[test]
fn new_commit_clears_redo_branch() {
    let mut history = HistoryStack::default();
    let mut current = payload_with_age(30.0);

    history.record(&current);
    current = payload_with_age(31.0);
    assert!(history.undo(&mut current));
    assert!(history.can_redo());

    // A new discrete edit discards the redo branch.
    history.record(&current);
    current = payload_with_age(40.0);
    assert!(!history.can_redo());
    assert!(history.undo(&mut current));
    assert_eq!(current, payload_with_age(30.0));
}

#[test]
fn history_is_bounded_to_fifty_snapshots() {
    let mut history = HistoryStack::default();
    let mut current = payload_with_age(0.0);

    for step in 0..60 {
        history.record(&current);
        current = payload_with_age(step as f32 + 1.0);
    }

    assert_eq!(history.undo_len(), 50);
    for _ in 0..50 {
        assert!(history.undo(&mut current));
    }
    assert_eq!(current, payload_with_age(10.0));
    assert!(!history.can_undo());
}

#[test]
fn history_capacity_cannot_be_zero() {
    let mut history = HistoryStack::new(0);
    assert_eq!(history.capacity(), 1);

    let mut current = payload_with_age(10.0);
    history.record(&current);
    current = payload_with_age(11.0);
    assert!(history.undo(&mut current));
    assert_eq!(current, payload_with_age(10.0));
}

#[test]
fn recent_projects_are_deduplicated_and_capped() {
    let mut state = AppPersistentState::default();
    assert_eq!(state.autosave_interval_secs, 60);

    for index in 0..10 {
        state.record_recent_project(PathBuf::from(format!("projects/{index}.hforge.json")));
    }
    assert_eq!(state.recent_projects.len(), MAX_RECENT_PROJECTS);
    assert_eq!(
        state.recent_projects[0],
        PathBuf::from("projects/9.hforge.json")
    );
    assert!(!state
        .recent_projects
        .contains(&PathBuf::from("projects/0.hforge.json")));

    state.record_recent_project(PathBuf::from("projects/5.hforge.json"));
    assert_eq!(
        state.recent_projects[0],
        PathBuf::from("projects/5.hforge.json")
    );
    assert_eq!(state.recent_projects.len(), MAX_RECENT_PROJECTS);

    state.recent_projects.push(PathBuf::from("overflow.hforge.json"));
    state.autosave_interval_secs = 0;
    state.normalize();
    assert_eq!(state.recent_projects.len(), MAX_RECENT_PROJECTS);
    assert_eq!(state.autosave_interval_secs, 60);
}

#[test]
fn autosave_round_trips_and_clears() {
    let directory = TestDir::new("autosave");
    let project = ProjectFile::new("Sesi Autosave", payload_with_age(27.0));

    let path = write_autosave_in(directory.path(), &project).expect("write autosave");
    assert_eq!(path, directory.path().join("autosave.hforge.json"));
    assert!(path.is_file());

    let recovered = read_autosave_in(directory.path())
        .expect("read autosave")
        .expect("autosave must exist");
    assert_eq!(recovered, project);

    hf_core::clear_autosave_in(directory.path()).expect("clear autosave");
    assert!(read_autosave_in(directory.path())
        .expect("read cleared autosave")
        .is_none());
}

#[test]
fn app_persistent_state_round_trips() {
    let directory = TestDir::new("app_state");
    let path = directory.path().join("app_state.json");

    let mut state = AppPersistentState {
        blender_path: Some(PathBuf::from("C:/Program Files/Blender/blender.exe")),
        last_autosave_path: Some(directory.path().join("autosave.hforge.json")),
        ..AppPersistentState::default()
    };
    for index in 0..5 {
        state.record_recent_project(PathBuf::from(format!("projects/{index}.hforge.json")));
    }

    save_app_state(&path, &state).expect("save app state");
    let loaded = load_app_state(&path).expect("load app state");
    assert_eq!(loaded, state);

    assert_eq!(
        load_app_state(&directory.path().join("absent.json")).expect("absent defaults"),
        AppPersistentState::default()
    );
}
