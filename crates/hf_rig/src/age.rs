use hf_core::{Gender, MAX_AGE, MIN_AGE};

/// Age range guaranteed by the rig and mesh proportion solver.
pub const MIN_RIG_AGE: f32 = MIN_AGE;
/// Age range guaranteed by the rig and mesh proportion solver.
pub const MAX_RIG_AGE: f32 = MAX_AGE;

/// Resolved age/gender growth profile.
///
/// Values follow the control knots documented in `ARCHITECTURE.md` §4.2 and
/// are interpolated with smoothstep so every slider step produces a continuous
/// silhouette change.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AgeProfile {
    pub age: f32,
    pub gender: Gender,
    /// Total standing height in meters (without the user height multiplier).
    pub total_height: f32,
    /// Head height divided by total height (toddler ≈ 0.22, adult ≈ 0.133).
    pub head_height_ratio: f32,
    pub shoulder_factor: f32,
    pub hip_factor: f32,
    pub spine_slouch_degrees: f32,
    /// Positive = chubby cheeks, negative = hollow elderly cheeks.
    pub cheek_chubbiness: f32,
    /// Age-suggested grey hair blend in `0.0..=1.0`.
    pub auto_grey: f32,
    /// Absolute head height in meters.
    pub head_height: f32,
    /// Hip-to-sole leg length in meters.
    pub leg_length: f32,
    /// Shoulder-to-wrist arm length in meters.
    pub arm_length: f32,
    /// Hip-to-sole length as a fraction of total height.
    pub leg_length_ratio: f32,
    /// Shoulder-to-wrist length as a fraction of total height.
    pub arm_length_ratio: f32,
}

impl AgeProfile {
    /// True for toddlers and young children (`age < 6`).
    #[must_use]
    pub fn is_toddler(self) -> bool {
        self.age < 6.0
    }

    /// True once age-related slouch and greying become visible (`age >= 55`).
    #[must_use]
    pub fn is_elderly(self) -> bool {
        self.age >= 55.0
    }

    /// Grey blend for rendering: user value wins when it is stronger than age.
    #[must_use]
    pub fn effective_grey(self, user_blend: f32) -> f32 {
        user_blend.clamp(0.0, 1.0).max(self.auto_grey)
    }
}

#[derive(Debug, Clone, Copy)]
struct AgeKnot {
    age: f32,
    height_male: f32,
    height_female: f32,
    head_ratio: f32,
    shoulder_male: f32,
    shoulder_female: f32,
    hip_male: f32,
    hip_female: f32,
    slouch_deg: f32,
    cheek: f32,
    grey: f32,
    leg_ratio: f32,
    arm_ratio: f32,
}

const KNOTS: [AgeKnot; 8] = [
    AgeKnot {
        age: 2.0,
        height_male: 0.86,
        height_female: 0.86,
        head_ratio: 0.220,
        shoulder_male: 0.78,
        shoulder_female: 0.78,
        hip_male: 0.88,
        hip_female: 0.88,
        slouch_deg: 0.0,
        cheek: 0.80,
        grey: 0.0,
        leg_ratio: 0.400,
        arm_ratio: 0.260,
    },
    AgeKnot {
        age: 6.0,
        height_male: 1.15,
        height_female: 1.15,
        head_ratio: 0.180,
        shoulder_male: 0.84,
        shoulder_female: 0.82,
        hip_male: 0.86,
        hip_female: 0.86,
        slouch_deg: 0.0,
        cheek: 0.40,
        grey: 0.0,
        leg_ratio: 0.430,
        arm_ratio: 0.275,
    },
    AgeKnot {
        age: 12.0,
        height_male: 1.48,
        height_female: 1.48,
        head_ratio: 0.160,
        shoulder_male: 0.90,
        shoulder_female: 0.87,
        hip_male: 0.88,
        hip_female: 0.90,
        slouch_deg: 0.0,
        cheek: 0.15,
        grey: 0.0,
        leg_ratio: 0.455,
        arm_ratio: 0.290,
    },
    AgeKnot {
        age: 18.0,
        height_male: 1.70,
        height_female: 1.60,
        head_ratio: 0.138,
        shoulder_male: 1.02,
        shoulder_female: 0.90,
        hip_male: 0.94,
        hip_female: 1.04,
        slouch_deg: 0.0,
        cheek: 0.00,
        grey: 0.0,
        leg_ratio: 0.485,
        arm_ratio: 0.298,
    },
    AgeKnot {
        age: 30.0,
        height_male: 1.74,
        height_female: 1.62,
        head_ratio: 0.133,
        shoulder_male: 1.06,
        shoulder_female: 0.92,
        hip_male: 0.96,
        hip_female: 1.06,
        slouch_deg: 0.0,
        cheek: 0.00,
        grey: 0.0,
        leg_ratio: 0.495,
        arm_ratio: 0.300,
    },
    AgeKnot {
        age: 55.0,
        height_male: 1.72,
        height_female: 1.60,
        head_ratio: 0.135,
        shoulder_male: 1.03,
        shoulder_female: 0.92,
        hip_male: 1.00,
        hip_female: 1.08,
        slouch_deg: 3.5,
        cheek: -0.10,
        grey: 0.25,
        leg_ratio: 0.490,
        arm_ratio: 0.297,
    },
    AgeKnot {
        age: 70.0,
        height_male: 1.67,
        height_female: 1.56,
        head_ratio: 0.138,
        shoulder_male: 0.98,
        shoulder_female: 0.89,
        hip_male: 0.98,
        hip_female: 1.05,
        slouch_deg: 8.5,
        cheek: -0.25,
        grey: 0.70,
        leg_ratio: 0.485,
        arm_ratio: 0.292,
    },
    AgeKnot {
        age: 85.0,
        height_male: 1.62,
        height_female: 1.51,
        head_ratio: 0.141,
        shoulder_male: 0.93,
        shoulder_female: 0.86,
        hip_male: 0.96,
        hip_female: 1.02,
        slouch_deg: 13.5,
        cheek: -0.40,
        grey: 0.95,
        leg_ratio: 0.480,
        arm_ratio: 0.288,
    },
];

/// Evaluates the smooth age/gender growth curve.
///
/// The age is clamped to `2.0..=85.0`. Values between the documented control
/// knots use smoothstep interpolation, so the resulting height and ratios are
/// C1-continuous at every knot.
#[must_use]
pub fn evaluate_age_profile(age: f32, gender: Gender) -> AgeProfile {
    let age = age.clamp(MIN_RIG_AGE, MAX_RIG_AGE);
    let male = gender == Gender::Male;
    let (first, second, t) = locate_knot(age);
    let t = smoothstep01(t);

    let height = gender_lerp(
        first.height_male,
        first.height_female,
        second.height_male,
        second.height_female,
        t,
        male,
    );
    let head_ratio = lerp(first.head_ratio, second.head_ratio, t);
    let shoulder = gender_lerp(
        first.shoulder_male,
        first.shoulder_female,
        second.shoulder_male,
        second.shoulder_female,
        t,
        male,
    );
    let hip = gender_lerp(
        first.hip_male,
        first.hip_female,
        second.hip_male,
        second.hip_female,
        t,
        male,
    );
    let slouch_deg = lerp(first.slouch_deg, second.slouch_deg, t);
    let cheek = lerp(first.cheek, second.cheek, t);
    let grey = lerp(first.grey, second.grey, t);
    let leg_ratio = lerp(first.leg_ratio, second.leg_ratio, t);
    let arm_ratio = lerp(first.arm_ratio, second.arm_ratio, t);

    AgeProfile {
        age,
        gender,
        total_height: height,
        head_height_ratio: head_ratio,
        shoulder_factor: shoulder,
        hip_factor: hip,
        spine_slouch_degrees: slouch_deg,
        cheek_chubbiness: cheek,
        auto_grey: grey.clamp(0.0, 1.0),
        head_height: height * head_ratio,
        leg_length: height * leg_ratio,
        arm_length: height * arm_ratio,
        leg_length_ratio: leg_ratio,
        arm_length_ratio: arm_ratio,
    }
}

fn locate_knot(age: f32) -> (AgeKnot, AgeKnot, f32) {
    for pair in KNOTS.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if age <= b.age {
            let span = (b.age - a.age).max(1.0e-4);
            return (a, b, ((age - a.age) / span).clamp(0.0, 1.0));
        }
    }
    let last = KNOTS[KNOTS.len() - 1];
    (last, last, 1.0)
}

fn gender_lerp(
    first_male: f32,
    first_female: f32,
    second_male: f32,
    second_female: f32,
    t: f32,
    male: bool,
) -> f32 {
    let first = if male { first_male } else { first_female };
    let second = if male { second_male } else { second_female };
    lerp(first, second, t)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smoothstep01(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
