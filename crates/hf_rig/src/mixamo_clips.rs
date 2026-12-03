use std::f32::consts::{PI, TAU};

use glam::{EulerRot, Mat4, Quat, Vec2, Vec3};

use crate::animation::{global_pose, leg_length};
use crate::skeleton::{
    BONE_HEAD, BONE_LEFT_ARM, BONE_LEFT_FOOT, BONE_LEFT_FOREARM, BONE_LEFT_HAND,
    BONE_LEFT_INDEX1, BONE_LEFT_LEG, BONE_LEFT_MIDDLE1, BONE_LEFT_PINKY1, BONE_LEFT_RING1,
    BONE_LEFT_THUMB1, BONE_LEFT_TOEBASE, BONE_LEFT_UPLEG, BONE_RIGHT_ARM, BONE_RIGHT_EYE,
    BONE_RIGHT_FOOT, BONE_RIGHT_FOREARM, BONE_RIGHT_HAND, BONE_RIGHT_INDEX1, BONE_RIGHT_LEG,
    BONE_RIGHT_MIDDLE1, BONE_RIGHT_PINKY1, BONE_RIGHT_RING1, BONE_RIGHT_THUMB1,
    BONE_RIGHT_TOEBASE, BONE_RIGHT_UPLEG, BONE_SPINE, BONE_SPINE2,
};
use crate::{AgeProfile, AnimationClipData, BoneRotationTrack, SkeletonData, BONE_COUNT};

const LEFT_ARM: [usize; 3] = [BONE_LEFT_ARM, BONE_LEFT_FOREARM, BONE_LEFT_HAND];
const RIGHT_ARM: [usize; 3] = [BONE_RIGHT_ARM, BONE_RIGHT_FOREARM, BONE_RIGHT_HAND];
const LEFT_LEG: [usize; 3] = [BONE_LEFT_UPLEG, BONE_LEFT_LEG, BONE_LEFT_FOOT];
const RIGHT_LEG: [usize; 3] = [BONE_RIGHT_UPLEG, BONE_RIGHT_LEG, BONE_RIGHT_FOOT];

const LEFT_FINGERS: [usize; 4] = [
    BONE_LEFT_INDEX1,
    BONE_LEFT_MIDDLE1,
    BONE_LEFT_RING1,
    BONE_LEFT_PINKY1,
];
const RIGHT_FINGERS: [usize; 4] = [
    BONE_RIGHT_INDEX1,
    BONE_RIGHT_MIDDLE1,
    BONE_RIGHT_RING1,
    BONE_RIGHT_PINKY1,
];

/// Generates normalized, model-local clips fitted to the supplied 66-bone Mixamo rest rig.
#[must_use]
pub fn builtin_animation_clips(
    skeleton: &SkeletonData,
    age: &AgeProfile,
) -> Vec<AnimationClipData> {
    let Ok(points) = <[Vec3; BONE_COUNT]>::try_from(skeleton.rest_positions()) else {
        return Vec::new();
    };
    let Some(leg_length) = leg_length(skeleton) else {
        return Vec::new();
    };
    let child = 1.0 - smooth(2.0, 5.0, age.age);
    let elder = smooth(65.0, 85.0, age.age);
    let cadence = 1.0 + 0.18 * child - 0.22 * elder;
    let body = Performer {
        points,
        leg_length,
        child,
        elder,
    };
    vec![
        clip("Idle", 3.2, |t| body.idle(t)),
        clip("Walk", 1.12 / cadence, |t| body.gait(t, Gait::WALK)),
        clip("Run", 0.72 / cadence, |t| body.gait(t, Gait::RUN)),
        clip("Salute", 2.8, |t| body.salute(t)),
        clip("Wave", 3.0, |t| body.wave(t)),
        clip("Sit", 4.0, |t| body.sit(t)),
    ]
}

/// Returns the clean rest A-pose or horizontal T-pose for the Mixamo rest rig.
/// Note: MakeHuman binds in a natural A-pose; `evaluate_t_pose` brings both arms
/// cleanly horizontal for inspection & Mixamo T-pose reference.
#[must_use]
pub fn evaluate_t_pose(skeleton: &SkeletonData) -> Vec<Mat4> {
    let Ok(points) = <[Vec3; BONE_COUNT]>::try_from(skeleton.rest_positions()) else {
        return skeleton.global_rest_matrices.clone();
    };
    let mut pose = Frame::default();
    for (arm, direction) in [(LEFT_ARM, Vec3::X), (RIGHT_ARM, Vec3::NEG_X)] {
        let [shoulder, elbow, wrist] = arm;
        let upper = aim(points[elbow] - points[shoulder], direction);
        let lower = aim(points[wrist] - points[elbow], direction);
        pose.rotations[shoulder] = upper;
        pose.rotations[elbow] = upper.inverse() * lower;
        let middle_bone = if shoulder == BONE_LEFT_ARM {
            BONE_LEFT_MIDDLE1
        } else {
            BONE_RIGHT_MIDDLE1
        };
        let hand_vec = (points[middle_bone] - points[wrist]).normalize_or_zero();
        let hand_dir = if hand_vec.length_squared() > 1.0e-5 {
            hand_vec
        } else {
            Vec3::new(direction.x * 0.5, -0.8, 0.2)
        };
        pose.rotations[wrist] = lower.inverse() * aim(hand_dir, direction);
    }
    global_pose(skeleton, &pose.rotations, 0.0)
}

struct Frame {
    rotations: [Quat; BONE_COUNT],
    hip_ratio: f32,
}

impl Default for Frame {
    fn default() -> Self {
        Self {
            rotations: [Quat::IDENTITY; BONE_COUNT],
            hip_ratio: 0.0,
        }
    }
}

impl Frame {
    fn degrees(&mut self, bone: usize, x: f32, y: f32, z: f32) {
        self.rotations[bone] = Quat::from_euler(
            EulerRot::XYZ,
            x.to_radians(),
            y.to_radians(),
            z.to_radians(),
        );
    }

    fn curl_hand(&mut self, left: bool, amount_deg: f32) {
        let side = if left { 1.0 } else { -1.0 };
        let fingers = if left { LEFT_FINGERS } else { RIGHT_FINGERS };
        let thumb = if left {
            BONE_LEFT_THUMB1
        } else {
            BONE_RIGHT_THUMB1
        };
        for base in fingers {
            self.degrees(base, 0.0, 0.0, -side * amount_deg * 0.75);
            self.degrees(base + 1, 0.0, 0.0, -side * amount_deg);
            self.degrees(base + 2, 0.0, 0.0, -side * amount_deg * 0.85);
        }
        self.degrees(thumb, amount_deg * 0.25, side * amount_deg * 0.35, 0.0);
        self.degrees(thumb + 1, amount_deg * 0.2, 0.0, -side * amount_deg * 0.35);
    }
}

fn clip(name: &str, duration: f32, pose_at: impl Fn(f32) -> Frame) -> AnimationClipData {
    const SAMPLES: usize = 60;
    let frames: Vec<_> = (0..SAMPLES)
        .map(|n| pose_at(n as f32 / SAMPLES as f32))
        .collect();
    let keyframes = || {
        frames
            .iter()
            .chain(frames.first())
            .enumerate()
            .map(|(i, frame)| (i as f32 / SAMPLES as f32 * duration, frame))
    };
    let tracks = (0..BONE_COUNT)
        .filter(|&index| {
            frames
                .iter()
                .any(|frame| frame.rotations[index] != Quat::IDENTITY)
        })
        .map(|bone_index| {
            let mut previous = Quat::IDENTITY;
            let rotations = keyframes()
                .map(|(t, frame)| {
                    let rotation = frame.rotations[bone_index].normalize();
                    previous = if previous.dot(rotation) < 0.0 {
                        -rotation
                    } else {
                        rotation
                    };
                    (t, previous)
                })
                .collect();
            BoneRotationTrack {
                bone_index,
                rotations,
            }
        })
        .collect();
    let hips_y_offset_ratio = keyframes().map(|(t, frame)| (t, frame.hip_ratio)).collect();
    AnimationClipData {
        name: name.to_owned(),
        duration,
        tracks,
        hips_y_offset_ratio,
    }
}

#[derive(Clone, Copy)]
struct Gait {
    stance: f32,
    reach: f32,
    lift: f32,
    arm_swing: f32,
    arm_bend: f32,
    lean: f32,
}

impl Gait {
    const WALK: Self = Self {
        stance: 0.63,
        reach: 0.24,
        lift: 0.17,
        arm_swing: 21.0,
        arm_bend: 16.0,
        lean: 2.0,
    };
    const RUN: Self = Self {
        stance: 0.39,
        reach: 0.36,
        lift: 0.42,
        arm_swing: 42.0,
        arm_bend: 78.0,
        lean: 11.0,
    };
}

struct Performer {
    points: [Vec3; BONE_COUNT],
    leg_length: f32,
    child: f32,
    elder: f32,
}

impl Performer {
    fn arm_relax_z(&self, arm: [usize; 3], side: f32) -> f32 {
        let v = (self.points[arm[1]] - self.points[arm[0]]).normalize_or_zero();
        let angle_from_down = (v.x * side).atan2(-v.y).to_degrees().max(0.0);
        (angle_from_down - 11.0).clamp(0.0, 38.0)
    }

    fn idle(&self, phase: f32) -> Frame {
        let angle = phase * TAU;
        let breath = angle.sin();
        let sway = (angle - 0.6).sin();
        let mut pose = Frame {
            hip_ratio: -0.004 + 0.0018 * breath,
            ..Frame::default()
        };
        pose.degrees(
            BONE_SPINE,
            0.8 * breath + 1.4 * self.elder,
            0.7 * sway,
            1.8 * sway,
        );
        pose.degrees(
            BONE_SPINE2,
            1.4 * breath + 0.8 * self.elder,
            1.2 * sway,
            -0.8 * sway,
        );
        pose.degrees(BONE_HEAD, -0.9 * breath, -1.5 * sway, 0.4 * sway);

        let relax_l = self.arm_relax_z(LEFT_ARM, 1.0);
        let relax_r = self.arm_relax_z(RIGHT_ARM, -1.0);
        pose.degrees(BONE_LEFT_ARM, 2.6 * sway, 0.0, -relax_l + 0.8 * breath);
        pose.degrees(BONE_RIGHT_ARM, -2.6 * sway, 0.0, relax_r - 0.8 * breath);
        pose.degrees(BONE_LEFT_FOREARM, -6.0, 0.0, 0.0);
        pose.degrees(BONE_RIGHT_FOREARM, -6.0, 0.0, 0.0);
        pose.curl_hand(true, 16.0 + 2.0 * breath);
        pose.curl_hand(false, 16.0 + 2.0 * breath);

        self.leg(&mut pose, LEFT_LEG, 0.0, 0.0, 0.0);
        self.leg(&mut pose, RIGHT_LEG, 0.0, 0.0, 0.0);
        pose
    }

    fn gait(&self, phase: f32, gait: Gait) -> Frame {
        let motion = 1.0 - 0.26 * self.child - 0.24 * self.elder;
        let angle = phase * TAU;
        let sway = angle.sin();
        let stride = gait.reach * motion;
        let height = gait.lift * (1.0 - 0.18 * self.child - 0.26 * self.elder);
        let ankles = [
            foot_path(phase, gait.stance, stride, height),
            foot_path((phase + 0.5).fract(), gait.stance, stride, height),
        ];
        let flight = if gait.stance < 0.5 {
            let t = ((phase % 0.5) - gait.stance).max(0.0) / (0.5 - gait.stance);
            (PI * t).sin().powi(2) * 0.10 * motion
        } else {
            0.0
        };
        let reach = ankles
            .iter()
            .map(|foot| foot.z.abs() * (1.0 - (foot.y / height).min(1.0)))
            .fold(0.0_f32, f32::max);
        let mut pose = Frame {
            hip_ratio: -0.013 - 0.72 * reach.powi(2) + flight,
            ..Frame::default()
        };
        pose.degrees(
            BONE_SPINE,
            gait.lean * 0.63 + 2.1 * self.elder,
            -3.8 * sway * motion,
            1.7 * sway,
        );
        pose.degrees(
            BONE_SPINE2,
            gait.lean * 0.37,
            -3.6 * sway * motion,
            -0.9 * sway,
        );
        pose.degrees(BONE_HEAD, -gait.lean * 0.52, 1.6 * sway, 0.0);

        let is_run = gait.arm_bend > 40.0;
        let finger_curl = if is_run { 48.0 } else { 20.0 };
        pose.curl_hand(true, finger_curl);
        pose.curl_hand(false, finger_curl);

        for ((leg, arm, toe_base), (side, foot)) in [
            (LEFT_LEG, LEFT_ARM, BONE_LEFT_TOEBASE),
            (RIGHT_LEG, RIGHT_ARM, BONE_RIGHT_TOEBASE),
        ]
        .into_iter()
        .zip([1.0, -1.0].into_iter().zip(ankles))
        {
            let relax = self.arm_relax_z(arm, side);
            let arm_swing = (angle.cos() * side) * gait.arm_swing * motion;
            pose.degrees(arm[0], arm_swing, -2.0 * side, -side * (relax - 2.0));
            pose.degrees(
                arm[1],
                -gait.arm_bend * (0.82 - 0.18 * angle.cos() * side),
                0.0,
                0.0,
            );
            self.leg(&mut pose, leg, foot.y, foot.z, foot.pitch);
            pose.degrees(toe_base, -foot.pitch.to_degrees() * 0.35, 0.0, 0.0);
        }
        pose
    }

    fn salute(&self, phase: f32) -> Frame {
        let mut pose = self.idle(phase);
        let raised = gesture(phase, 0.08, 0.24, 0.66, 0.82);
        let arm = RIGHT_ARM;
        let hand_length = self.arm_length(arm) * 0.32;
        let brow = self.points[BONE_RIGHT_EYE] + Vec3::new(-0.02, 0.047, 0.025) * self.leg_length;
        let fingers = Vec3::new(0.88, 0.28, -0.14).normalize();
        let wrist = brow - fingers * hand_length;
        pose.degrees(BONE_SPINE2, -2.0 * raised, 0.0, 0.0);
        pose.curl_hand(false, 16.0 * (1.0 - raised));
        self.gesture_arm(
            &mut pose,
            wrist,
            Vec3::new(-1.0, -0.12, -0.45),
            self.orient_hand(fingers, Vec3::new(0.0, -1.0, 0.3)),
            raised,
        );
        pose
    }

    fn wave(&self, phase: f32) -> Frame {
        let mut pose = self.idle(phase);
        let raised = gesture(phase, 0.04, 0.24, 0.74, 0.94);
        let wave = (TAU * phase * 5.0).sin();
        let arm_length = self.arm_length(RIGHT_ARM);
        let shoulder = self.points[RIGHT_ARM[0]];
        let wrist = shoulder + Vec3::new(-0.52 + 0.09 * wave, 0.43, 0.30) * arm_length;
        let fingers = Vec3::new(0.26 * wave - 0.12, 1.0, 0.15).normalize();
        pose.degrees(BONE_SPINE2, -1.5 * raised, -4.0 * raised, 2.0 * raised);
        pose.degrees(BONE_HEAD, 0.0, 4.0 * raised, -5.0 * raised);
        pose.curl_hand(false, 16.0 * (1.0 - raised));
        self.gesture_arm(
            &mut pose,
            wrist,
            Vec3::new(-0.75, -1.0, -0.1),
            self.orient_hand(fingers, Vec3::Z),
            raised,
        );
        pose
    }

    fn sit(&self, phase: f32) -> Frame {
        let mut pose = self.idle(phase);
        let seated = gesture(phase, 0.04, 0.33, 0.72, 0.97);
        pose.hip_ratio -= 0.46 * seated;
        let forward_lean = 6.0 * seated + 13.0 * (4.0 * seated * (1.0 - seated));
        pose.degrees(BONE_SPINE, forward_lean, 0.0, 0.0);
        pose.degrees(BONE_SPINE2, -4.0 * seated, 0.0, 0.0);
        pose.degrees(BONE_HEAD, -forward_lean * 0.40, 0.0, 0.0);
        for (leg, arm, side) in [(LEFT_LEG, LEFT_ARM, 1.0), (RIGHT_LEG, RIGHT_ARM, -1.0)] {
            self.leg(&mut pose, leg, 0.0, 0.43 * seated, 0.0);
            let relax = self.arm_relax_z(arm, side);
            pose.degrees(arm[0], -16.0 * seated, 0.0, -side * (relax + 8.0 * seated));
            pose.degrees(arm[1], -52.0 * seated, 0.0, 0.0);
        }
        pose
    }

    fn leg(
        &self,
        pose: &mut Frame,
        [thigh, knee, ankle]: [usize; 3],
        up: f32,
        forward: f32,
        pitch: f32,
    ) {
        let yz = |p: Vec3| Vec2::new(p.y, p.z);
        let upper = yz(self.points[knee] - self.points[thigh]);
        let lower = yz(self.points[ankle] - self.points[knee]);
        let target = upper + lower + self.leg_length * Vec2::new(up - pose.hip_ratio, forward);
        let (along, bend) = chain_lengths(upper.length(), lower.length(), target.length());
        let axis = target.normalize_or_zero();
        let bent_upper = axis * along + Vec2::new(axis.y, -axis.x) * bend;
        let bent_lower = axis
            * target
                .length()
                .min(upper.length() + lower.length() - 0.00001)
            - bent_upper;
        let angle = |p: Vec2| p.y.atan2(p.x);
        let upper_angle = angle(bent_upper) - angle(upper);
        let lower_angle = angle(bent_lower) - angle(lower);
        pose.rotations[thigh] = Quat::from_rotation_x(upper_angle);
        pose.rotations[knee] = Quat::from_rotation_x(lower_angle - upper_angle);
        pose.rotations[ankle] = Quat::from_rotation_x(pitch - lower_angle);
    }

    fn arm_length(&self, [shoulder, elbow, wrist]: [usize; 3]) -> f32 {
        self.points[shoulder].distance(self.points[elbow])
            + self.points[elbow].distance(self.points[wrist])
    }

    fn orient_hand(&self, fingers: Vec3, palm: Vec3) -> Quat {
        let rest_dir = (self.points[BONE_RIGHT_MIDDLE1] - self.points[BONE_RIGHT_HAND])
            .try_normalize()
            .unwrap_or(Vec3::new(-0.05, -1.0, 0.14).normalize());
        let align = aim(rest_dir, fingers);
        let across = |v: Vec3| (v - fingers * fingers.dot(v)).normalize_or_zero();
        let original = across(align * Vec3::X);
        let desired = across(palm);
        let twist = fingers
            .dot(original.cross(desired))
            .atan2(original.dot(desired));
        Quat::from_axis_angle(fingers, twist) * align
    }

    fn gesture_arm(
        &self,
        pose: &mut Frame,
        wrist_target: Vec3,
        pole: Vec3,
        hand_rotation: Quat,
        blend: f32,
    ) {
        let [shoulder, elbow, wrist] = RIGHT_ARM;
        let upper = self.points[elbow] - self.points[shoulder];
        let lower = self.points[wrist] - self.points[elbow];
        let target = wrist_target - self.points[shoulder];
        let axis = target.normalize_or_zero();
        let bend_axis = (pole - axis * pole.dot(axis)).normalize_or_zero();
        let (along, bend) = chain_lengths(upper.length(), lower.length(), target.length());
        let upper_target = axis * along + bend_axis * bend;
        let upper_rotation = aim(upper, upper_target);
        let lower_rotation = aim(lower, target - upper_target);
        for (bone, rotation) in [
            (shoulder, upper_rotation),
            (elbow, upper_rotation.inverse() * lower_rotation),
            (wrist, lower_rotation.inverse() * hand_rotation),
        ] {
            pose.rotations[bone] = pose.rotations[bone].slerp(rotation, blend);
        }
    }
}

struct Foot {
    y: f32,
    z: f32,
    pitch: f32,
}

fn foot_path(phase: f32, stance: f32, reach: f32, lift: f32) -> Foot {
    if phase < stance {
        Foot {
            y: 0.0,
            z: reach * (1.0 - 2.0 * phase / stance),
            pitch: 0.0,
        }
    } else {
        let t = (phase - stance) / (1.0 - stance);
        let eased = smooth(0.0, 1.0, t);
        let arc = (PI * t).sin();
        let endpoint_speed = -2.0 * reach * (1.0 - stance) / stance;
        let drift = endpoint_speed * t * (1.0 - t) * (1.0 - 2.0 * t);
        Foot {
            y: lift * arc.powi(2) * (1.12 - 0.38 * t),
            z: reach * (2.0 * eased - 1.0) + drift,
            pitch: arc * (0.38 - t * 0.85),
        }
    }
}

fn chain_lengths(first: f32, second: f32, target: f32) -> (f32, f32) {
    let distance = target.clamp((first - second).abs() + 0.00001, first + second - 0.00001);
    let along = (distance * distance + first * first - second * second) / (2.0 * distance);
    (along, (first * first - along * along).max(0.0).sqrt())
}

fn aim(from: Vec3, to: Vec3) -> Quat {
    match (from.try_normalize(), to.try_normalize()) {
        (Some(from), Some(to)) => Quat::from_rotation_arc(from, to),
        _ => Quat::IDENTITY,
    }
}

fn gesture(t: f32, start: f32, raised: f32, release: f32, end: f32) -> f32 {
    smooth(start, raised, t) * (1.0 - smooth(release, end, t))
}

fn smooth(start: f32, end: f32, t: f32) -> f32 {
    let t = ((t - start) / (end - start)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
