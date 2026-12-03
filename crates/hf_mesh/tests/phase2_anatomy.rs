use hf_core::{Gender, HumanParams};
use hf_mesh::{
    build_human_model, MaterialSlot, SubMesh, LOW_POLY_MAX_TRIANGLES, LOW_POLY_MIN_TRIANGLES,
};
use hf_rig::BONE_COUNT;

const BODY_PRESETS: [&str; 7] = [
    "average",
    "athletic",
    "slim",
    "heavyset",
    "muscular",
    "broad_shoulder",
    "pear_feminine",
];
const NECK_PRESETS: [&str; 4] = ["normal", "slender_long", "short", "thick_muscular"];
const ARM_PRESETS: [&str; 4] = ["normal", "slender", "muscular", "long"];
const LEG_PRESETS: [&str; 4] = ["normal", "slender_long", "athletic", "sturdy"];
const HAIR_STYLES: [&str; 13] = [
    "bald",
    "buzz_military",
    "short_neat",
    "side_part",
    "straight_short",
    "straight_long_gondrong",
    "wavy_ikal",
    "curly_keriting",
    "curly_afro",
    "bob",
    "ponytail",
    "bun",
    "hijab",
];
const HEAD_PRESETS: [&str; 5] = ["oval", "round", "square", "heart", "oblong"];
const EYE_PRESETS: [&str; 5] = ["almond", "round_large", "narrow_sharp", "droopy", "deep_set"];
const EYEBROW_PRESETS: [&str; 6] = ["natural", "thick", "thin", "arched", "straight", "angled"];
const NOSE_PRESETS: [&str; 6] = [
    "straight",
    "mancung_sharp",
    "pesek_flat",
    "aquiline",
    "broad",
    "petite",
];
const EAR_PRESETS: [&str; 5] = [
    "normal",
    "small",
    "large",
    "protruding_caplang",
    "subtle_pointed",
];
const MOUTH_PRESETS: [&str; 6] = ["neutral", "thin", "full", "gentle_smile", "serious", "wide"];

fn assert_valid_human(params: &HumanParams, label: &str) {
    let model = build_human_model(params).unwrap_or_else(|error| panic!("{label}: {error}"));
    let skeleton = model.skeleton.as_ref().expect("human is rigged");
    assert_eq!(skeleton.bone_count(), BONE_COUNT, "{label}");
    skeleton
        .validate()
        .unwrap_or_else(|error| panic!("{label}: {error}"));

    let total_triangles: usize = model.submeshes.iter().map(SubMesh::triangle_count).sum();
    assert!(
        (LOW_POLY_MIN_TRIANGLES..=LOW_POLY_MAX_TRIANGLES).contains(&total_triangles),
        "{label}: triangle count {total_triangles} outside budget"
    );

    let skin = model
        .submeshes
        .iter()
        .find(|submesh| submesh.material_slot == MaterialSlot::Skin)
        .expect("skin submesh");
    assert!(!skin.vertices.is_empty(), "{label}");
    model
        .validate()
        .unwrap_or_else(|error| panic!("{label}: {error}"));
}

#[test]
fn every_body_neck_arm_and_leg_preset_builds_cleanly() {
    for gender in [Gender::Male, Gender::Female] {
        for age in [2.0_f32, 30.0, 80.0] {
            for preset in BODY_PRESETS {
                let mut params = HumanParams::default();
                params.profile.gender = gender;
                params.profile.age = age;
                params.body.body_preset = preset.to_owned();
                assert_valid_human(&params, &format!("body {preset} {gender:?} age {age}"));
            }
        }
    }
    for preset in NECK_PRESETS {
        let mut params = HumanParams::default();
        params.body.neck_preset = preset.to_owned();
        assert_valid_human(&params, &format!("neck {preset}"));
    }
    for preset in ARM_PRESETS {
        let mut params = HumanParams::default();
        params.body.arm_preset = preset.to_owned();
        assert_valid_human(&params, &format!("arm {preset}"));
    }
    for preset in LEG_PRESETS {
        let mut params = HumanParams::default();
        params.body.leg_preset = preset.to_owned();
        assert_valid_human(&params, &format!("leg {preset}"));
    }
}

#[test]
fn every_hair_and_facial_preset_builds_cleanly() {
    for style in HAIR_STYLES {
        let mut params = HumanParams::default();
        params.hair.style_preset = style.to_owned();
        assert_valid_human(&params, &format!("hair {style}"));
    }
    for preset in HEAD_PRESETS {
        let mut params = HumanParams::default();
        params.face.head_preset = preset.to_owned();
        assert_valid_human(&params, &format!("head {preset}"));
    }
    for preset in EYE_PRESETS {
        let mut params = HumanParams::default();
        params.face.eye_preset = preset.to_owned();
        assert_valid_human(&params, &format!("eye {preset}"));
    }
    for preset in EYEBROW_PRESETS {
        let mut params = HumanParams::default();
        params.face.eyebrow_preset = preset.to_owned();
        assert_valid_human(&params, &format!("eyebrow {preset}"));
    }
    for preset in NOSE_PRESETS {
        let mut params = HumanParams::default();
        params.face.nose_preset = preset.to_owned();
        assert_valid_human(&params, &format!("nose {preset}"));
    }
    for preset in EAR_PRESETS {
        let mut params = HumanParams::default();
        params.face.ear_preset = preset.to_owned();
        assert_valid_human(&params, &format!("ear {preset}"));
    }
    for preset in MOUTH_PRESETS {
        let mut params = HumanParams::default();
        params.face.mouth_preset = preset.to_owned();
        assert_valid_human(&params, &format!("mouth {preset}"));
    }
}

#[test]
fn age_and_gender_change_the_makehuman_silhouette() {
    let mut child = HumanParams::default();
    child.profile.age = 2.0;
    let mut adult = HumanParams::default();
    adult.profile.age = 30.0;
    let mut female = HumanParams::default();
    female.profile.gender = Gender::Female;
    female.profile.age = 30.0;

    let h = |p: &HumanParams| {
        let m = build_human_model(p).expect("human");
        m.skeleton.as_ref().unwrap().rest_positions()[hf_rig::skeleton::BONE_HEAD_TOP_END].y
    };
    assert!(h(&child) < h(&adult) - 0.5, "toddler shorter than adult");
    assert!(h(&adult) > h(&female), "adult male taller than female");
}
