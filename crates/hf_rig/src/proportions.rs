use glam::Vec3;
use hf_core::{Gender, HumanParams};

use crate::age::{evaluate_age_profile, AgeProfile};

/// Resolved anatomical landmarks for one `HumanParams`.
///
/// All positions are stored in body units (`0.0` sole, around `1.0` crown) and
/// converted to world space by multiplying by [`Self::height`] and adding the
/// ground offset. Keeping the solver here lets the mesh builder, skeleton and
/// future exporter share exactly the same proportions.
#[derive(Debug, Clone)]
pub struct HumanProportions {
    pub height: f32,
    pub gender: Gender,
    pub age_profile: AgeProfile,
    pub head_center: Vec3,
    pub head_radii: Vec3,
    pub eye_half_spacing: f32,
    pub eye_y: f32,
    pub eye_z: f32,
    pub brow_y: f32,
    pub nose_y: f32,
    pub nose_base_z: f32,
    pub nose_protrusion: f32,
    pub nose_half_width: f32,
    pub nose_half_height: f32,
    pub mouth_y: f32,
    pub ear_y: f32,
    pub ear_x: f32,
    pub ear_scale: f32,
    pub ear_protrusion: f32,
    pub brow_ridge: f32,
    pub chin_y: f32,
    pub jaw_half_width: f32,
    pub shoulder_y: f32,
    pub chest_y: f32,
    pub waist_y: f32,
    pub hip_y: f32,
    pub neck_base_y: f32,
    pub shoulder_x: f32,
    pub elbow: Vec3,
    pub wrist: Vec3,
    pub hand_center: Vec3,
    pub hip_joint: Vec3,
    pub knee: Vec3,
    pub ankle: Vec3,
    pub toe: Vec3,
    pub heel: Vec3,
    pub foot_center: Vec3,
    pub arm_thickness: f32,
    pub leg_thickness: f32,
    pub neck_thickness: f32,
    pub torso_front: f32,
    pub torso_back: f32,
    pub waist_width: f32,
    pub belly: f32,
    pub glute: f32,
    pub chest_contour: f32,
    pub hand_length: f32,
    pub hand_width: f32,
    pub slouch: f32,
    pub auto_grey: f32,
}

#[derive(Debug, Clone, Copy)]
struct BodyPresetShape {
    shoulder: f32,
    hip: f32,
    waist: f32,
    limb: f32,
    arm: f32,
    leg: f32,
    belly: f32,
    glute: f32,
    chest: f32,
}

#[derive(Debug, Clone, Copy)]
struct NoseShape {
    protrusion: f32,
    width: f32,
    height: f32,
    bridge: f32,
}

impl HumanProportions {
    #[must_use]
    pub fn from_params(params: &HumanParams) -> Self {
        let body = &params.body;
        let face = &params.face;
        let gender = params.profile.gender;
        let profile = evaluate_age_profile(params.profile.age, gender);
        let preset = body_preset(&body.body_preset);

        let height = profile.total_height * body.height_scale.clamp(0.85, 1.15);
        let weight = body.weight.clamp(-1.0, 1.0);
        let muscle = body.muscle.clamp(0.0, 1.0);
        let weight_radius = 1.0 + 0.16 * weight;

        let shoulder_mul = profile.shoulder_factor
            * preset.shoulder
            * (1.0 + 0.15 * body.shoulder_width.clamp(-1.0, 1.0));
        let hip_mul =
            profile.hip_factor * preset.hip * (1.0 + 0.15 * body.hip_width.clamp(-1.0, 1.0));
        let waist_mul = preset.waist * weight_radius * (1.0 - 0.08 * muscle);
        let limb_mul = preset.limb * (1.0 + 0.12 * muscle) * (0.94 + 0.06 * weight_radius);

        let neck_shape = neck_preset(&body.neck_preset);
        let arm_shape = arm_preset(&body.arm_preset);
        let leg_shape = leg_preset(&body.leg_preset);
        let neck_len = (1.0 + 0.16 * body.neck_length.clamp(-1.0, 1.0)) * neck_shape.0;
        let arm_len = (1.0 + 0.10 * body.arm_length.clamp(-1.0, 1.0)) * arm_shape.0;
        let leg_len = (1.0 + 0.10 * body.leg_length.clamp(-1.0, 1.0)) * leg_shape.0;

        let head_scale = face.head_scale.clamp(0.85, 1.15);
        let head_preset = head_preset_radii(&face.head_preset);
        let head_half_y = 0.5 * profile.head_height_ratio * head_scale * head_preset.y;
        let head_half_x = 0.35 * profile.head_height_ratio * head_scale * head_preset.x;
        let head_half_z = 0.40 * profile.head_height_ratio * head_scale * head_preset.z;
        let head_center_y = 1.0 - head_half_y;
        let head_center = Vec3::new(0.0, head_center_y, 0.010);
        let head_radii = Vec3::new(head_half_x, head_half_y, head_half_z);
        let chin_y = head_center_y - head_half_y;

        let shoulder_y = 0.815_f32.min(chin_y - 0.039) - (neck_len - 1.0) * 0.043;
        let hip_y = (profile.leg_length_ratio * leg_len).clamp(0.30, 0.56);
        let waist_y = hip_y + (shoulder_y - hip_y) * 0.37;
        let chest_y = shoulder_y - (shoulder_y - hip_y) * 0.275;
        let neck_base_y = shoulder_y + (chin_y - shoulder_y) * 0.30;

        let shoulder_x = 0.103 * shoulder_mul;
        let hip_x = 0.057 * hip_mul;
        let age_feminine = smoothstep(10.0, 17.0, profile.age);
        let chest_contour = match gender {
            Gender::Female => (0.55 + 0.45 * age_feminine).min(1.0),
            Gender::Male => 0.10,
        } * if gender == Gender::Female { 0.85 } else { 1.0 };

        let torso_front =
            (0.061 + 0.013 * weight) * (0.91 + 0.09 * waist_mul) * (0.94 + 0.06 * preset.chest)
                + preset.belly.max(0.0) * 0.010;
        let torso_back = 0.053 + 0.010 * weight + 0.004 * preset.glute;
        let belly = (preset.belly + weight * 0.75 - muscle * 0.12).max(0.0);
        let glute = preset.glute + weight * 0.15 + body.hip_width.max(0.0) * 0.10;

        let arm_thickness = 0.026 * limb_mul * arm_shape.1 * preset.arm * (1.0 + 0.08 * weight);
        let leg_thickness = 0.048 * limb_mul * leg_shape.1 * preset.leg * (1.0 + 0.09 * weight);

        let arm_span = profile.arm_length_ratio * arm_len;
        let wrist_y = shoulder_y - arm_span;
        let elbow_y = shoulder_y - arm_span * 0.54;
        let elbow_x = (shoulder_x + 0.031).max(hip_x + leg_thickness * 0.78 + arm_thickness * 0.68);
        let wrist_x = elbow_x + 0.017;
        let hand_length = 0.103 + (profile.head_height_ratio - 0.133) * 0.10;
        let hand_center = Vec3::new(wrist_x + 0.002, wrist_y - hand_length * 0.35, 0.025);

        let ankle_y = 0.045;
        let knee_y = ankle_y + (hip_y - ankle_y) * 0.48;
        let thigh_x = hip_x + 0.006;
        let ankle_x = (hip_x * 0.94).max(0.047);

        let nose = nose_shape(&face.nose_preset);
        let bridge = face.nose_bridge.clamp(-1.0, 1.0);
        let nose_length = face.nose_length.clamp(0.7, 1.3);
        let nose_width = face.nose_width.clamp(0.7, 1.3);
        let nose_protrusion =
            ((0.014 + 0.007 * bridge + 0.002 * nose.bridge) * nose.protrusion * nose_length)
                .clamp(0.003, 0.025);
        let nose_base_z = head_center.z + head_half_z * 0.86;
        let nose_y = head_center_y - head_half_y * 0.24;
        let nose_half_width = (head_half_x * (0.15 + 0.08 * nose_width) * nose.width).max(0.004);
        let nose_half_height = (head_half_y * (0.15 + 0.07 * nose_length) * nose.height).max(0.006);

        let eye_half_spacing =
            head_half_x * 0.42 * (1.0 + 0.12 * face.eye_spacing.clamp(-1.0, 1.0));
        let eye_y = head_center_y + head_half_y * 0.06;
        let eye_z = head_center.z + head_half_z * 0.84;
        let brow_y = eye_y + head_half_y * 0.23;
        let mouth_y = head_center_y - head_half_y * 0.55;
        let jaw_gender = if gender == Gender::Male { 0.045 } else { 0.0 };
        let jaw_half_width =
            head_half_x * (0.74 + 0.10 * face.jaw_width.clamp(-1.0, 1.0) + jaw_gender);
        let ear_y = head_center_y - head_half_y * 0.03;
        let ear_x = head_half_x * 0.98;
        let ear_size_mul = match face.ear_preset.as_str() {
            "small" => 0.68,
            "large" => 1.30,
            "protruding_caplang" => 1.18,
            "subtle_pointed" => 1.05,
            _ => 1.0,
        };
        let ear_scale = face.ear_size.clamp(0.7, 1.3) * ear_size_mul;
        let ear_protrusion = face.ear_protrusion.clamp(0.0, 1.0);
        let brow_ridge = match gender {
            Gender::Male => 0.0042,
            Gender::Female => 0.0022,
        } * (0.65 + 0.35 * smoothstep(6.0, 18.0, profile.age));

        let age_slouch = (profile.spine_slouch_degrees / 20.0).clamp(0.0, 0.8);
        let slouch = (body.posture_slouch.clamp(0.0, 1.0) + age_slouch).min(1.0);

        Self {
            height,
            gender,
            age_profile: profile,
            head_center,
            head_radii,
            eye_half_spacing,
            eye_y,
            eye_z,
            brow_y,
            nose_y,
            nose_base_z,
            nose_protrusion,
            nose_half_width,
            nose_half_height,
            mouth_y,
            ear_y,
            ear_x,
            ear_scale,
            ear_protrusion,
            brow_ridge,
            chin_y,
            jaw_half_width,
            shoulder_y,
            chest_y,
            waist_y,
            hip_y,
            neck_base_y,
            shoulder_x,
            elbow: Vec3::new(elbow_x, elbow_y, -0.011),
            wrist: Vec3::new(wrist_x, wrist_y, 0.022),
            hand_center,
            hip_joint: Vec3::new(hip_x, hip_y, 0.0),
            knee: Vec3::new(thigh_x, knee_y, 0.014),
            ankle: Vec3::new(ankle_x, ankle_y, 0.002),
            toe: Vec3::new(ankle_x, 0.016, 0.109),
            heel: Vec3::new(ankle_x, 0.020, -0.032),
            foot_center: Vec3::new(ankle_x, 0.021, 0.038),
            arm_thickness,
            leg_thickness,
            neck_thickness: (head_half_x * 0.66 * neck_shape.1).clamp(0.022, 0.037),
            torso_front,
            torso_back,
            waist_width: waist_mul,
            belly,
            glute,
            chest_contour,
            hand_length,
            hand_width: (0.025 + (profile.head_height_ratio - 0.133) * 0.044)
                * (1.0 + 0.12 * (arm_shape.1 - 1.0)),
            slouch,
            auto_grey: profile.auto_grey,
        }
    }

    /// World-space transform for a normalized body-space point.
    #[must_use]
    pub fn world_point(&self, normalized: Vec3) -> Vec3 {
        (normalized + Vec3::Z * self.slouch_offset(normalized.y)) * self.height
    }

    /// Ground shift is zero because the sole cage is defined at Y=0.
    #[must_use]
    pub fn ground_offset(&self) -> f32 {
        0.0
    }

    /// Slave-space forward lean (adds +Z above the hips, matching the mesh).
    #[must_use]
    pub fn slouch_offset(&self, normalized_y: f32) -> f32 {
        let hip = self.hip_y;
        let t = ((normalized_y - hip) / (1.0 - hip).max(1.0e-4)).clamp(0.0, 1.0);
        t * t * 0.055 * self.slouch
    }

    /// The 66 Mixamo-compatible bone head positions in world space (including all fingers & toes).
    #[must_use]
    pub fn bone_points(&self) -> [Vec3; crate::BONE_COUNT] {
        let world = |normalized| self.world_point(normalized);
        let mirror = |point: Vec3| Vec3::new(-point.x, point.y, point.z);

        let shoulder_left = Vec3::new(self.shoulder_x, self.shoulder_y, 0.0);
        let elbow_left = Vec3::new(self.elbow.x, self.elbow.y, self.elbow.z);
        let wrist_left = Vec3::new(self.wrist.x, self.wrist.y, self.wrist.z);
        let hip_left = Vec3::new(self.hip_joint.x, self.hip_joint.y, 0.0);
        let knee_left = self.knee;
        let ankle_left = self.ankle;
        let toe_left = self.toe;
        let eye_left = Vec3::new(self.eye_half_spacing, self.eye_y, self.eye_z);
        let head_top = Vec3::new(0.0, self.head_center.y + self.head_radii.y, self.head_center.z);

        let hand_dir_l = (self.hand_center - wrist_left).normalize_or_zero();
        let hand_len = self.hand_length;

        let mut points = [Vec3::ZERO; crate::BONE_COUNT];
        points[0] = Vec3::ZERO;
        points[1] = world(Vec3::new(0.0, self.hip_y, 0.0));
        points[2] = world(Vec3::new(0.0, self.waist_y, 0.0));
        points[3] = world(Vec3::new(0.0, (self.waist_y + self.chest_y) * 0.5, 0.0));
        points[4] = world(Vec3::new(0.0, self.chest_y, 0.0));
        points[5] = world(Vec3::new(0.0, self.neck_base_y, 0.0));
        points[6] = world(self.head_center);
        points[7] = world(head_top);
        points[8] = world(eye_left);
        points[9] = world(mirror(eye_left));

        // Left arm + 15 finger bones
        points[10] = world(Vec3::new(self.shoulder_x * 0.32, self.shoulder_y + 0.012, 0.0));
        points[11] = world(shoulder_left);
        points[12] = world(elbow_left);
        points[13] = world(wrist_left);
        let finger_z_offsets = [0.022, 0.014, 0.004, -0.006, -0.016];
        let finger_lengths = [0.65, 0.95, 1.0, 0.92, 0.76];
        for (f_idx, (&z_off, &len_mul)) in finger_z_offsets.iter().zip(&finger_lengths).enumerate() {
            let base = 14 + f_idx * 3;
            let start = wrist_left + hand_dir_l * (hand_len * if f_idx == 0 { 0.25 } else { 0.52 }) + Vec3::new(0.0, 0.0, z_off);
            let seg = hand_len * 0.17 * len_mul;
            points[base] = world(start);
            points[base + 1] = world(start + hand_dir_l * seg);
            points[base + 2] = world(start + hand_dir_l * (seg * 2.0));
        }

        // Right arm + 15 finger bones (mirrored)
        points[29] = world(Vec3::new(-self.shoulder_x * 0.32, self.shoulder_y + 0.012, 0.0));
        points[30] = world(mirror(shoulder_left));
        points[31] = world(mirror(elbow_left));
        points[32] = world(mirror(wrist_left));
        for i in 0..15 {
            let lp = points[14 + i];
            points[33 + i] = Vec3::new(-lp.x, lp.y, lp.z);
        }

        // Left leg + foot + toe base + 5 toes
        points[48] = world(hip_left);
        points[49] = world(knee_left);
        points[50] = world(ankle_left);
        points[51] = world(toe_left);
        for t in 0..5 {
            let spread = (t as f32 - 2.0) * 0.009;
            points[52 + t] = world(toe_left + Vec3::new(spread, -0.002, 0.024 - t as f32 * 0.002));
        }

        // Right leg + foot + toe base + 5 toes (mirrored)
        points[57] = world(mirror(hip_left));
        points[58] = world(mirror(knee_left));
        points[59] = world(mirror(ankle_left));
        points[60] = world(mirror(toe_left));
        for t in 0..5 {
            let lp = points[52 + t];
            points[61 + t] = Vec3::new(-lp.x, lp.y, lp.z);
        }

        points
    }
}

struct NeckShape(f32, f32);
struct ArmShape(f32, f32);
struct LegShape(f32, f32);

fn neck_preset(id: &str) -> NeckShape {
    match id {
        "slender_long" => NeckShape(1.14, 0.86),
        "short" => NeckShape(0.84, 1.02),
        "thick_muscular" => NeckShape(0.96, 1.24),
        _ => NeckShape(1.0, 1.0),
    }
}

fn arm_preset(id: &str) -> ArmShape {
    match id {
        "slender" => ArmShape(1.0, 0.86),
        "muscular" => ArmShape(0.98, 1.18),
        "long" => ArmShape(1.10, 0.96),
        _ => ArmShape(1.0, 1.0),
    }
}

fn leg_preset(id: &str) -> LegShape {
    match id {
        "slender_long" => LegShape(1.08, 0.88),
        "athletic" => LegShape(1.02, 1.08),
        "sturdy" => LegShape(0.96, 1.18),
        _ => LegShape(1.0, 1.0),
    }
}

fn nose_shape(id: &str) -> NoseShape {
    match id {
        "mancung_sharp" => NoseShape {
            protrusion: 1.55,
            width: 0.86,
            height: 1.10,
            bridge: 1.0,
        },
        "pesek_flat" => NoseShape {
            protrusion: 0.26,
            width: 1.30,
            height: 0.80,
            bridge: -0.8,
        },
        "aquiline" => NoseShape {
            protrusion: 1.28,
            width: 0.92,
            height: 1.06,
            bridge: 0.9,
        },
        "broad" => NoseShape {
            protrusion: 0.98,
            width: 1.38,
            height: 1.0,
            bridge: 0.4,
        },
        "petite" => NoseShape {
            protrusion: 0.72,
            width: 0.90,
            height: 0.86,
            bridge: 0.3,
        },
        _ => NoseShape {
            protrusion: 1.0,
            width: 1.0,
            height: 1.0,
            bridge: 0.6,
        },
    }
}

fn body_preset(id: &str) -> BodyPresetShape {
    match id {
        "athletic" => BodyPresetShape {
            shoulder: 1.08,
            hip: 1.00,
            waist: 0.90,
            limb: 1.06,
            arm: 1.05,
            leg: 1.06,
            belly: -0.10,
            glute: 1.00,
            chest: 1.06,
        },
        "slim" => BodyPresetShape {
            shoulder: 0.94,
            hip: 0.94,
            waist: 0.84,
            limb: 0.86,
            arm: 0.88,
            leg: 0.90,
            belly: -0.18,
            glute: 0.94,
            chest: 0.94,
        },
        "heavyset" => BodyPresetShape {
            shoulder: 1.02,
            hip: 1.08,
            waist: 1.20,
            limb: 1.06,
            arm: 1.12,
            leg: 1.10,
            belly: 0.95,
            glute: 1.08,
            chest: 1.04,
        },
        "muscular" => BodyPresetShape {
            shoulder: 1.14,
            hip: 0.98,
            waist: 0.93,
            limb: 1.14,
            arm: 1.16,
            leg: 1.12,
            belly: -0.08,
            glute: 1.00,
            chest: 1.12,
        },
        "broad_shoulder" => BodyPresetShape {
            shoulder: 1.18,
            hip: 0.98,
            waist: 1.00,
            limb: 1.02,
            arm: 1.04,
            leg: 1.02,
            belly: 0.0,
            glute: 1.0,
            chest: 1.08,
        },
        "pear_feminine" => BodyPresetShape {
            shoulder: 0.92,
            hip: 1.16,
            waist: 0.98,
            limb: 0.98,
            arm: 0.98,
            leg: 1.0,
            belly: 0.02,
            glute: 1.16,
            chest: 0.98,
        },
        _ => BodyPresetShape {
            shoulder: 1.0,
            hip: 1.0,
            waist: 1.0,
            limb: 1.0,
            arm: 1.0,
            leg: 1.0,
            belly: 0.0,
            glute: 1.0,
            chest: 1.0,
        },
    }
}

fn head_preset_radii(id: &str) -> Vec3 {
    match id {
        "round" => Vec3::new(1.06, 0.96, 1.03),
        "square" => Vec3::new(1.04, 1.00, 0.99),
        "heart" => Vec3::new(0.98, 1.02, 1.00),
        "oblong" => Vec3::new(0.91, 1.13, 0.95),
        _ => Vec3::ONE,
    }
}

fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0).max(1.0e-5)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
