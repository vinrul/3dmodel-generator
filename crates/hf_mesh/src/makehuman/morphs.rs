use glam::Vec3;
use hf_core::{Gender, HumanParams};

use super::assets::MakeHumanAssets;

/// Evaluates all active MakeHuman morph targets for `params` and grounds the feet on `Y = 0.0`.
pub fn evaluate_morphed_verts(assets: &MakeHumanAssets, params: &HumanParams) -> Vec<Vec3> {
    let mut verts = assets.base_verts.clone();
    let gender = params.profile.gender;
    let g_str = match gender {
        Gender::Male => "male",
        Gender::Female => "female",
    };

    // 1. Macrodetails: Age (2..85) across baby / child / young / old
    let age = params.profile.age.clamp(2.0, 85.0);
    let age_weights = age_stage_weights(age);

    // Muscle (0..1 -> min / average / max) and Weight (-1..1 -> min / average / max)
    let muscle_norm = (params.body.muscle.clamp(0.0, 1.0) * 2.0 - 1.0).clamp(-1.0, 1.0);
    let weight_norm = params.body.weight.clamp(-1.0, 1.0);
    let m_weights = tri_weights(muscle_norm, "minmuscle", "averagemuscle", "maxmuscle");
    let w_weights = tri_weights(weight_norm, "minweight", "averageweight", "maxweight");

    for (stage, a_w) in &age_weights {
        if *a_w <= 1.0e-4 {
            continue;
        }
        for (m_tag, m_w) in &m_weights {
            if *m_w <= 1.0e-4 {
                continue;
            }
            for (w_tag, w_w) in &w_weights {
                let factor = a_w * m_w * w_w;
                if factor <= 1.0e-4 {
                    continue;
                }
                let name = format!("macrodetails/universal-{g_str}-{stage}-{m_tag}-{w_tag}");
                apply_target(assets, &mut verts, &name, factor);
            }
        }
        // Subtle balanced ethnicity base (Asian + Caucasian neutral blend for natural features)
        apply_target(
            assets,
            &mut verts,
            &format!("macrodetails/asian-{g_str}-{stage}"),
            a_w * 0.50,
        );
        apply_target(
            assets,
            &mut verts,
            &format!("macrodetails/caucasian-{g_str}-{stage}"),
            a_w * 0.50,
        );

        // Height macrodetails target
        let h_delta = ((params.body.height_scale - 1.0) / 0.15).clamp(-1.0, 1.0);
        if h_delta > 0.01 {
            apply_target(
                assets,
                &mut verts,
                &format!("macrodetails/height/{g_str}-{stage}-averagemuscle-averageweight-maxheight"),
                a_w * h_delta,
            );
        } else if h_delta < -0.01 {
            apply_target(
                assets,
                &mut verts,
                &format!("macrodetails/height/{g_str}-{stage}-averagemuscle-averageweight-minheight"),
                a_w * -h_delta,
            );
        }
    }

    // 2. Body presets & sliders
    apply_body_morphs(assets, &mut verts, params, gender);

    // 3. Head, Face, Eyes, Eyebrows, Nose, Ears, Mouth presets & sliders
    apply_face_morphs(assets, &mut verts, params);

    // 4. Posture slouch (age elderly + user slider)
    let age_slouch = ((age - 55.0) / 30.0).clamp(0.0, 1.0) * 0.45;
    let slouch = (params.body.posture_slouch.clamp(0.0, 1.0) + age_slouch).clamp(0.0, 1.0);
    if slouch > 1.0e-4 {
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for quad in &assets.body_quads {
            for &vi in quad {
                let y = verts[vi as usize].y;
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
        let span = (max_y - min_y).max(0.5);
        let hip_y = min_y + span * 0.52;
        for v in &mut verts {
            let t = ((v.y - hip_y) / (max_y - hip_y).max(0.2)).clamp(0.0, 1.0);
            v.z += t * t * 0.075 * slouch * span / 1.7;
            v.y -= t * t * 0.025 * slouch * span / 1.7;
        }
    }

    // 5. Ground the character cleanly so the lowest body sole vertex rests at Y = 0.0
    let mut min_y = f32::INFINITY;
    for quad in &assets.body_quads {
        for &vi in quad {
            min_y = min_y.min(verts[vi as usize].y);
        }
    }
    if min_y.is_finite() {
        for v in &mut verts {
            v.y -= min_y;
        }
    }

    verts
}

fn apply_body_morphs(
    assets: &MakeHumanAssets,
    verts: &mut [Vec3],
    params: &HumanParams,
    gender: Gender,
) {
    let body = &params.body;
    let is_male = gender == Gender::Male;
    match body.body_preset.as_str() {
        "athletic" => {
            apply_target(assets, verts, "torso/torso-vshape-incr", 0.55);
            apply_target(assets, verts, "torso/torso-muscle-pectoral-incr", 0.45);
            apply_target(assets, verts, "stomach/stomach-tone-incr", 0.45);
        }
        "slim" => {
            let t = if is_male {
                "bodyshapes/bodyshapes-elvs-man-lean-column"
            } else {
                "bodyshapes/bodyshapes-elvs-fem-lean-column"
            };
            apply_target(assets, verts, t, 0.70);
        }
        "heavyset" => {
            let t = if is_male {
                "bodyshapes/bodyshapes-elvs-man-apple"
            } else {
                "bodyshapes/bodyshapes-elvs-fem-apple"
            };
            apply_target(assets, verts, t, 0.75);
            apply_target(assets, verts, "stomach/stomach-tone-decr", 0.50);
        }
        "muscular" => {
            apply_target(assets, verts, "torso/torso-muscle-pectoral-incr", 0.85);
            apply_target(assets, verts, "torso/torso-muscle-dorsi-incr", 0.75);
            apply_lr(assets, verts, "armslegs/", "upperarm-muscle-incr", 0.75);
            apply_lr(assets, verts, "armslegs/", "upperleg-muscle-incr", 0.65);
        }
        "broad_shoulder" => {
            let t = if is_male {
                "bodyshapes/bodyshapes-elvs-man-invert-triangle"
            } else {
                "bodyshapes/bodyshapes-elvs-fem-invert-triangle"
            };
            apply_target(assets, verts, t, 0.80);
            apply_target(assets, verts, "torso/torso-vshape-incr", 0.65);
        }
        "pear_feminine" => {
            apply_target(assets, verts, "bodyshapes/bodyshapes-elvs-fem-triangle", 0.85);
            apply_target(assets, verts, "buttocks/buttocks-volume-incr", 0.55);
        }
        _ => {}
    }

    // Shoulder & hip width
    apply_bipolar(
        assets,
        verts,
        "torso/torso-scale-horiz-incr",
        "torso/torso-scale-horiz-decr",
        body.shoulder_width,
    );
    apply_bipolar(
        assets,
        verts,
        "hip/hip-scale-horiz-incr",
        "hip/hip-scale-horiz-decr",
        body.hip_width,
    );

    // Neck preset + length
    match body.neck_preset.as_str() {
        "slender_long" => {
            apply_target(assets, verts, "neck/neck-scale-vert-incr", 0.65);
            apply_target(assets, verts, "neck/neck-scale-horiz-decr", 0.55);
        }
        "short" => {
            apply_target(assets, verts, "neck/neck-scale-vert-decr", 0.70);
        }
        "thick_muscular" => {
            apply_target(assets, verts, "neck/neck-scale-horiz-incr", 0.75);
            apply_target(assets, verts, "neck/neck-scale-depth-incr", 0.55);
        }
        _ => {}
    }
    apply_bipolar(
        assets,
        verts,
        "neck/neck-scale-vert-incr",
        "neck/neck-scale-vert-decr",
        body.neck_length,
    );

    // Arm preset + length
    match body.arm_preset.as_str() {
        "slender" => {
            apply_lr(assets, verts, "armslegs/", "upperarm-fat-decr", 0.6);
            apply_lr(assets, verts, "armslegs/", "upperarm-muscle-decr", 0.5);
        }
        "muscular" => {
            apply_lr(assets, verts, "armslegs/", "upperarm-muscle-incr", 0.8);
        }
        "long" => {
            apply_lr(assets, verts, "armslegs/", "upperarm-scale-length-incr", 0.5);
            apply_lr(assets, verts, "armslegs/", "lowerarm-scale-length-incr", 0.5);
        }
        _ => {}
    }
    apply_bipolar_lr(
        assets,
        verts,
        "armslegs/",
        "upperarm-scale-length-incr",
        "upperarm-scale-length-decr",
        body.arm_length,
    );
    apply_bipolar_lr(
        assets,
        verts,
        "armslegs/",
        "lowerarm-scale-length-incr",
        "lowerarm-scale-length-decr",
        body.arm_length,
    );

    // Leg preset + length
    match body.leg_preset.as_str() {
        "slender_long" => {
            apply_lr(assets, verts, "armslegs/", "upperleg-fat-decr", 0.6);
            apply_lr(assets, verts, "armslegs/", "upperleg-scale-vert-incr", 0.45);
        }
        "athletic" => {
            apply_lr(assets, verts, "armslegs/", "upperleg-muscle-incr", 0.65);
            apply_lr(assets, verts, "armslegs/", "lowerleg-muscle-incr", 0.65);
        }
        "sturdy" => {
            apply_lr(assets, verts, "armslegs/", "upperleg-fat-incr", 0.55);
            apply_lr(assets, verts, "armslegs/", "upperleg-muscle-incr", 0.45);
        }
        _ => {}
    }
    apply_bipolar_lr(
        assets,
        verts,
        "armslegs/",
        "upperleg-scale-vert-incr",
        "upperleg-scale-vert-decr",
        body.leg_length,
    );
    apply_bipolar_lr(
        assets,
        verts,
        "armslegs/",
        "lowerleg-scale-vert-incr",
        "lowerleg-scale-vert-decr",
        body.leg_length,
    );
}

fn apply_face_morphs(assets: &MakeHumanAssets, verts: &mut [Vec3], params: &HumanParams) {
    let face = &params.face;

    // Head preset & scale
    match face.head_preset.as_str() {
        "oval" => apply_target(assets, verts, "head/head-oval", 0.65),
        "round" => apply_target(assets, verts, "head/head-round", 0.80),
        "square" => apply_target(assets, verts, "head/head-square", 0.80),
        "heart" => apply_target(assets, verts, "head/head-invertedtriangular", 0.75),
        "oblong" => apply_target(assets, verts, "head/head-rectangular", 0.75),
        _ => {}
    }
    let head_delta = ((face.head_scale - 1.0) / 0.15).clamp(-1.0, 1.0);
    apply_bipolar(
        assets,
        verts,
        "head/head-scale-horiz-incr",
        "head/head-scale-horiz-decr",
        head_delta * 0.65,
    );
    apply_bipolar(
        assets,
        verts,
        "head/head-scale-vert-incr",
        "head/head-scale-vert-decr",
        head_delta * 0.65,
    );
    apply_bipolar(
        assets,
        verts,
        "head/head-scale-depth-incr",
        "head/head-scale-depth-decr",
        head_delta * 0.65,
    );

    // Jaw & cheeks
    apply_bipolar(
        assets,
        verts,
        "chin/chin-width-incr",
        "chin/chin-width-decr",
        face.jaw_width,
    );
    apply_bipolar(
        assets,
        verts,
        "chin/chin-bones-incr",
        "chin/chin-bones-decr",
        face.jaw_width * 0.7,
    );
    apply_bipolar_lr(
        assets,
        verts,
        "cheek/",
        "cheek-volume-incr",
        "cheek-volume-decr",
        face.cheek_fullness,
    );

    // Nose presets (Mancung, Pesek, Elang, Lebar, Mungil, Lurus) + fine-tune sliders
    match face.nose_preset.as_str() {
        "mancung_sharp" => {
            apply_target(assets, verts, "nose/nose-scale-depth-incr", 0.90);
            apply_target(assets, verts, "nose/nose-greek-incr", 0.70);
            apply_target(assets, verts, "nose/nose-scale-horiz-decr", 0.35);
        }
        "pesek_flat" => {
            apply_target(assets, verts, "nose/nose-scale-depth-decr", 0.95);
            apply_target(assets, verts, "nose/nose-compression-compress", 0.65);
            apply_target(assets, verts, "nose/nose-nostrils-width-incr", 0.45);
        }
        "aquiline" => {
            apply_target(assets, verts, "nose/nose-hump-incr", 0.85);
            apply_target(assets, verts, "nose/nose-curve-convex", 0.70);
            apply_target(assets, verts, "nose/nose-point-down", 0.50);
        }
        "broad" => {
            apply_target(assets, verts, "nose/nose-scale-horiz-incr", 0.85);
            apply_target(assets, verts, "nose/nose-nostrils-width-incr", 0.75);
            apply_target(assets, verts, "nose/nose-flaring-incr", 0.55);
        }
        "petite" => {
            apply_target(assets, verts, "nose/nose-volume-decr", 0.75);
            apply_target(assets, verts, "nose/nose-scale-vert-decr", 0.45);
            apply_target(assets, verts, "nose/nose-point-up", 0.45);
        }
        _ => {}
    }
    let nose_len = ((face.nose_length - 1.0) / 0.3).clamp(-1.0, 1.0);
    let nose_wid = ((face.nose_width - 1.0) / 0.3).clamp(-1.0, 1.0);
    apply_bipolar(
        assets,
        verts,
        "nose/nose-scale-vert-incr",
        "nose/nose-scale-vert-decr",
        nose_len,
    );
    apply_bipolar(
        assets,
        verts,
        "nose/nose-scale-horiz-incr",
        "nose/nose-scale-horiz-decr",
        nose_wid,
    );
    apply_bipolar(
        assets,
        verts,
        "nose/nose-scale-depth-incr",
        "nose/nose-scale-depth-decr",
        face.nose_bridge,
    );

    // Eyes presets + sliders
    match face.eye_preset.as_str() {
        "round_large" => {
            apply_lr(assets, verts, "eyes/", "eye-scale-incr", 0.65);
            apply_lr(assets, verts, "eyes/", "eye-height2-incr", 0.60);
        }
        "narrow_sharp" => {
            apply_lr(assets, verts, "eyes/", "eye-epicanthus-in", 0.75);
            apply_lr(assets, verts, "eyes/", "eye-height2-decr", 0.60);
            apply_lr(assets, verts, "eyes/", "eye-corner2-up", 0.45);
        }
        "droopy" => {
            apply_lr(assets, verts, "eyes/", "eye-corner2-down", 0.75);
        }
        "deep_set" => {
            apply_lr(assets, verts, "eyes/", "eye-push1-in", 0.70);
            apply_lr(assets, verts, "eyes/", "eye-push2-in", 0.70);
        }
        _ => {}
    }
    let eye_sz = ((face.eye_size - 1.0) / 0.3).clamp(-1.0, 1.0);
    apply_bipolar_lr(assets, verts, "eyes/", "eye-scale-incr", "eye-scale-decr", eye_sz);
    apply_bipolar_lr(
        assets,
        verts,
        "eyes/",
        "eye-trans-out",
        "eye-trans-in",
        face.eye_spacing,
    );
    apply_bipolar_lr(
        assets,
        verts,
        "eyes/",
        "eye-corner2-up",
        "eye-corner2-down",
        face.eye_tilt,
    );

    // Eyebrow angle/position subtle support
    match face.eyebrow_preset.as_str() {
        "arched" => apply_target(assets, verts, "eyebrows/eyebrows-trans-up", 0.35),
        "angled" => apply_target(assets, verts, "eyebrows/eyebrows-angle-down", 0.55),
        _ => {}
    }

    // Ears presets + sliders
    match face.ear_preset.as_str() {
        "small" => apply_lr(assets, verts, "ears/", "ear-scale-decr", 0.75),
        "large" => apply_lr(assets, verts, "ears/", "ear-scale-incr", 0.75),
        "protruding_caplang" => {
            apply_lr(assets, verts, "ears/", "ear-flap-incr", 0.90);
            apply_lr(assets, verts, "ears/", "ear-wing-incr", 0.80);
        }
        "subtle_pointed" => apply_lr(assets, verts, "ears/", "ear-shape-pointed", 0.80),
        _ => {}
    }
    let ear_sz = ((face.ear_size - 1.0) / 0.3).clamp(-1.0, 1.0);
    apply_bipolar_lr(assets, verts, "ears/", "ear-scale-incr", "ear-scale-decr", ear_sz);
    let ear_prot = (face.ear_protrusion * 2.0 - 1.0).clamp(-1.0, 1.0);
    apply_bipolar_lr(
        assets,
        verts,
        "ears/",
        "ear-flap-incr",
        "ear-flap-decr",
        ear_prot * 0.7,
    );

    // Mouth & lips presets + sliders
    match face.mouth_preset.as_str() {
        "thin" => {
            apply_target(assets, verts, "mouth/mouth-upperlip-volume-decr", 0.75);
            apply_target(assets, verts, "mouth/mouth-lowerlip-volume-decr", 0.75);
        }
        "full" => {
            apply_target(assets, verts, "mouth/mouth-upperlip-volume-incr", 0.85);
            apply_target(assets, verts, "mouth/mouth-lowerlip-volume-incr", 0.85);
        }
        "gentle_smile" => {
            apply_target(assets, verts, "mouth/mouth-angles-up", 0.75);
            apply_target(assets, verts, "mouth/mouth-dimples-out", 0.45);
        }
        "serious" => {
            apply_target(assets, verts, "mouth/mouth-angles-down", 0.75);
        }
        "wide" => {
            apply_target(assets, verts, "mouth/mouth-scale-horiz-incr", 0.80);
        }
        _ => {}
    }
    let mouth_w = ((face.mouth_width - 1.0) / 0.3).clamp(-1.0, 1.0);
    let lip_f = ((face.lip_fullness - 1.0) / 0.5).clamp(-1.0, 1.0);
    apply_bipolar(
        assets,
        verts,
        "mouth/mouth-scale-horiz-incr",
        "mouth/mouth-scale-horiz-decr",
        mouth_w,
    );
    apply_bipolar(
        assets,
        verts,
        "mouth/mouth-upperlip-volume-incr",
        "mouth/mouth-upperlip-volume-decr",
        lip_f,
    );
    apply_bipolar(
        assets,
        verts,
        "mouth/mouth-lowerlip-volume-incr",
        "mouth/mouth-lowerlip-volume-decr",
        lip_f,
    );
}

fn age_stage_weights(age: f32) -> [(&'static str, f32); 4] {
    if age <= 2.0 {
        [("baby", 1.0), ("child", 0.0), ("young", 0.0), ("old", 0.0)]
    } else if age < 10.0 {
        let t = (age - 2.0) / 8.0;
        [
            ("baby", 1.0 - t),
            ("child", t),
            ("young", 0.0),
            ("old", 0.0),
        ]
    } else if age < 25.0 {
        let t = (age - 10.0) / 15.0;
        [
            ("baby", 0.0),
            ("child", 1.0 - t),
            ("young", t),
            ("old", 0.0),
        ]
    } else if age < 75.0 {
        let t = (age - 25.0) / 50.0;
        [
            ("baby", 0.0),
            ("child", 0.0),
            ("young", 1.0 - t),
            ("old", t),
        ]
    } else {
        let extra = ((age - 75.0) / 10.0).clamp(0.0, 1.0) * 0.15;
        [
            ("baby", 0.0),
            ("child", 0.0),
            ("young", 0.0),
            ("old", 1.0 + extra),
        ]
    }
}

fn tri_weights<'a>(
    v: f32,
    low: &'a str,
    mid: &'a str,
    high: &'a str,
) -> [(&'a str, f32); 3] {
    let v = v.clamp(-1.0, 1.0);
    if v < 0.0 {
        [(low, -v), (mid, 1.0 + v), (high, 0.0)]
    } else {
        [(low, 0.0), (mid, 1.0 - v), (high, v)]
    }
}

fn apply_target(assets: &MakeHumanAssets, verts: &mut [Vec3], name: &str, weight: f32) {
    if weight.abs() <= 1.0e-5 {
        return;
    }
    let Some(entries) = assets.targets.get(name) else {
        return;
    };
    for &(idx, delta) in entries {
        if let Some(v) = verts.get_mut(idx as usize) {
            *v += delta * weight;
        }
    }
}

fn apply_bipolar(
    assets: &MakeHumanAssets,
    verts: &mut [Vec3],
    pos_name: &str,
    neg_name: &str,
    value: f32,
) {
    let value = value.clamp(-1.0, 1.0);
    if value > 1.0e-4 {
        apply_target(assets, verts, pos_name, value);
    } else if value < -1.0e-4 {
        apply_target(assets, verts, neg_name, -value);
    }
}

fn apply_lr(
    assets: &MakeHumanAssets,
    verts: &mut [Vec3],
    prefix: &str,
    suffix: &str,
    weight: f32,
) {
    apply_target(assets, verts, &format!("{prefix}l-{suffix}"), weight);
    apply_target(assets, verts, &format!("{prefix}r-{suffix}"), weight);
}

fn apply_bipolar_lr(
    assets: &MakeHumanAssets,
    verts: &mut [Vec3],
    prefix: &str,
    pos_suffix: &str,
    neg_suffix: &str,
    value: f32,
) {
    let value = value.clamp(-1.0, 1.0);
    if value > 1.0e-4 {
        apply_lr(assets, verts, prefix, pos_suffix, value);
    } else if value < -1.0e-4 {
        apply_lr(assets, verts, prefix, neg_suffix, -value);
    }
}
