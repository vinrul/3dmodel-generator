use std::f32::consts::TAU;

use glam::Vec3;
use hf_core::HumanParams;
pub(crate) use hf_rig::HumanProportions as BodyShape;

use crate::head_cage::add_head;
use crate::head_face;
use crate::quad_mesh::QuadMesh;
use crate::skinning::{subdivided_regions, RegionWeights, SkinRegion};
use crate::subdiv::catmull_clark;

pub(crate) type Ring<const N: usize> = [u32; N];
const TORSO_SIDES: usize = 16;
const LIMB_SIDES: usize = 12;

pub(crate) struct BodyBuild {
    pub mesh: QuadMesh,
    pub skin_regions: Vec<RegionWeights>,
    shape: BodyShape,
}

impl BodyBuild {
    pub fn world(&self, normalized: Vec3) -> Vec3 {
        self.shape.world_point(normalized)
    }

    pub fn height(&self) -> f32 {
        self.shape.height
    }

    pub fn shape(&self) -> &BodyShape {
        &self.shape
    }
}

/// Builds a single quad cage with shared boundaries at the neck, shoulders,
/// hips, wrists and ankles. All landmarks are in normalized body units.
pub(crate) fn build_body(params: &HumanParams) -> BodyBuild {
    let shape = BodyShape::from_params(params);
    let mut cage = Cage::default();
    let collar = add_torso(&mut cage, &shape);
    add_head(
        &mut cage,
        collar,
        &shape,
        params.face.ear_preset == "subtle_pointed",
    );
    let mut mesh = catmull_clark(&cage.mesh);
    let skin_regions = subdivided_regions(&mesh, &cage.vertex_regions);
    head_face::apply_anatomy(&mut mesh, params, &shape);
    for point in &mut mesh.positions {
        // Keep a small, flat contact patch below the heel and ball of each foot.
        if point.y < 0.004 {
            point.y = (point.y - 0.0015).max(0.0) * (0.004 / 0.0025);
        }
        *point = shape.world_point(*point);
    }
    BodyBuild {
        mesh,
        shape,
        skin_regions,
    }
}

#[derive(Default)]
pub(crate) struct Cage {
    pub mesh: QuadMesh,
    pub region: SkinRegion,
    vertex_regions: Vec<SkinRegion>,
}

impl Cage {
    pub fn point(&mut self, point: Vec3) -> u32 {
        let index = self.mesh.positions.len() as u32;
        self.mesh.positions.push(point);
        self.vertex_regions.push(self.region);
        index
    }

    pub fn ring<const N: usize>(&mut self, point: impl Fn(usize) -> Vec3) -> Ring<N> {
        std::array::from_fn(|index| self.point(point(index)))
    }

    pub fn join<const N: usize>(&mut self, a: Ring<N>, b: Ring<N>, skip: impl Fn(usize) -> bool) {
        for i in 0..N {
            if !skip(i) {
                let j = (i + 1) % N;
                self.mesh.quads.push([a[i], a[j], b[j], b[i]]);
            }
        }
    }

    pub fn cap<const N: usize>(&mut self, ring: Ring<N>, center: Vec3) {
        let pole = self.point(center);
        for i in (0..N).step_by(2) {
            self.mesh
                .quads
                .push([ring[i], ring[i + 1], ring[(i + 2) % N], pole]);
        }
    }
}

fn add_torso(cage: &mut Cage, body: &BodyShape) -> Ring<TORSO_SIDES> {
    let hip = body.hip_y;
    let shoulder = body.shoulder_y;
    let pelvic_width = body.hip_joint.x + body.leg_thickness * 0.72;
    let ribs = body.shoulder_x * 0.94;
    let waist = (ribs * 0.66 + pelvic_width * 0.16) * body.waist_width;
    let front = body.torso_front;
    let back = body.torso_back;
    let belly = body.belly;
    let glute = body.glute;
    let shoulder_drop = ((shoulder - hip) * 0.30).min(0.074);

    let pelvis = cage.ring(|i| {
        let (x, z) = circle::<TORSO_SIDES>(i);
        Vec3::new(
            x * pelvic_width * 0.91,
            hip - 0.016 - x.abs() * 0.017,
            if z >= 0.0 {
                z * front * 0.62
            } else {
                z * back * 0.98
            },
        )
    });
    add_legs(cage, body, pelvis);
    cage.region = SkinRegion::Torso;

    let sections = [
        (
            hip + 0.021,
            pelvic_width,
            front * (0.78 + belly * 0.15),
            back * (0.97 + glute * 0.13),
        ),
        (
            hip + (body.waist_y - hip) * 0.58,
            pelvic_width * 0.92,
            front * (0.79 + belly * 0.22),
            back * 0.79,
        ),
        (
            body.waist_y,
            waist,
            front * (0.80 + belly * 0.13),
            back * 0.78,
        ),
        (
            body.waist_y + (shoulder - body.waist_y) * 0.44,
            ribs * 0.93,
            front * 0.91,
            back * 0.89,
        ),
        (shoulder - shoulder_drop, ribs, front * 0.95, back * 0.93),
        (
            shoulder - shoulder_drop * 0.45,
            body.shoulder_x * 0.98,
            front * 0.84,
            back * 0.87,
        ),
        (
            shoulder + 0.001,
            body.shoulder_x * 0.95,
            front * 0.57,
            back * 0.65,
        ),
        (
            body.neck_base_y,
            body.neck_thickness * 1.37,
            front * 0.44,
            back * 0.52,
        ),
    ];
    let mut previous = pelvis;
    let mut ports = [[0; TORSO_SIDES]; 3];
    for (section, (y, width, front, back)) in sections.into_iter().enumerate() {
        let ring = std::array::from_fn(|i| {
            if section == 5 && ((3..6).contains(&i) || (11..14).contains(&i)) {
                return previous[i]; // Interior of the open shoulder port.
            }
            let (x, z) = circle::<TORSO_SIDES>(i);
            let pectoral = if (3..=5).contains(&section) && z > 0.0 {
                (x.abs() * 2.7).min(1.0) * z.powi(3) * (0.004 + body.chest_contour * 0.017)
            } else {
                0.0
            };
            let collar = if section >= 6 { -z * 0.007 } else { 0.0 };
            cage.point(Vec3::new(
                x * width,
                y + collar,
                z * if z > 0.0 { front } else { back } + pectoral,
            ))
        });
        cage.join(previous, ring, |i| {
            (section == 5 || section == 6) && ((2..6).contains(&i) || (10..14).contains(&i))
        });
        if (4..=6).contains(&section) {
            ports[section - 4] = ring;
        }
        previous = ring;
    }

    let [bottom, middle, top] = ports;
    for side in [1.0, -1.0] {
        let at = |i: usize| {
            if side > 0.0 {
                i
            } else {
                (TORSO_SIDES - i) % TORSO_SIDES
            }
        };
        let port = [
            top[at(2)],
            top[at(3)],
            top[at(4)],
            top[at(5)],
            top[at(6)],
            middle[at(6)],
            bottom[at(6)],
            bottom[at(5)],
            bottom[at(4)],
            bottom[at(3)],
            bottom[at(2)],
            middle[at(2)],
        ];
        add_arm(cage, body, port, side);
    }
    previous
}

fn add_arm(cage: &mut Cage, body: &BodyShape, port: Ring<LIMB_SIDES>, side: f32) {
    cage.region = if side > 0.0 {
        SkinRegion::LeftArm
    } else {
        SkinRegion::RightArm
    };
    let shoulder = Vec3::new(body.shoulder_x, body.shoulder_y, 0.0);
    let (elbow, wrist) = (body.elbow, body.wrist);
    let upper_axis = (elbow - shoulder).normalize_or_zero();
    let forearm_axis = (wrist - elbow).normalize_or_zero();
    let elbow_axis = (upper_axis + forearm_axis).normalize_or_zero();
    let arm = body.arm_thickness;
    let wrist_width = (arm * 0.44 + 0.0025).min(body.hand_width * 0.69);

    let sections = [
        (
            shoulder.lerp(elbow, 0.23),
            upper_axis,
            arm * 1.02,
            arm * 1.14,
        ),
        (
            shoulder.lerp(elbow, 0.47),
            upper_axis,
            arm * 0.86,
            arm * 1.01,
        ),
        (elbow, elbow_axis, arm * 0.60, arm * 0.72),
        (
            elbow.lerp(wrist, 0.27),
            forearm_axis,
            arm * 0.75,
            arm * 0.79,
        ),
        (wrist, forearm_axis, wrist_width, body.hand_width * 0.68),
        (
            wrist.lerp(body.hand_center, 0.42),
            forearm_axis,
            wrist_width * 1.04,
            body.hand_width * 0.91,
        ),
        (
            body.hand_center,
            forearm_axis,
            wrist_width * 0.92,
            body.hand_width,
        ),
        (
            body.hand_center + forearm_axis * body.hand_length * 0.22,
            forearm_axis,
            wrist_width * 0.73,
            body.hand_width * 0.96,
        ),
        (
            body.hand_center + forearm_axis * body.hand_length * 0.54,
            forearm_axis,
            wrist_width * 0.57,
            body.hand_width * 0.83,
        ),
    ];
    let mut previous = port;
    for (section, (center, axis, width, depth)) in sections.into_iter().enumerate() {
        let lateral = Vec3::new(-axis.y, axis.x, 0.0).normalize_or_zero();
        let forward = axis.cross(lateral).normalize_or_zero();
        let ring = cage.ring(|i| {
            let (x, z) = circle::<LIMB_SIDES>((i + 1) % LIMB_SIDES);
            let shorten = if section >= 7 {
                z * z * 0.005 - z * 0.003
            } else {
                0.0
            };
            let deltoid_lift = if section == 0 { x * 0.020 } else { 0.0 };
            mirror(
                center + lateral * (x * width) + forward * (z * depth) - axis * shorten
                    + Vec3::Y * deltoid_lift,
                side,
            )
        });
        let thumb_port = |i| section == 6 && (9..11).contains(&i);
        join_down(cage, previous, ring, side, thumb_port);
        if section == 6 {
            let port = [
                ring[11],
                ring[10],
                ring[9],
                previous[9],
                previous[10],
                previous[11],
            ];
            add_thumb(cage, port, center, body.hand_width, side);
        }
        previous = ring;
    }
    let tip = body.hand_center + forearm_axis * body.hand_length * 0.61;
    cap_down(cage, previous, mirror(tip, side), side);
}

fn add_thumb(cage: &mut Cage, port: Ring<6>, palm: Vec3, width: f32, side: f32) {
    let mut previous = port;
    // Extend the continuous palm border toward a relaxed thumb tip.
    let axis = Vec3::new(-0.20, -0.60, 0.78).normalize_or_zero();
    let base: [Vec3; 6] = port.map(|index| cage.mesh.positions[index as usize]);
    let center = base.iter().copied().sum::<Vec3>() / base.len() as f32;
    let delta = mirror(
        palm + Vec3::new(-width * 0.50, -width * 0.58, width * 1.78),
        side,
    ) - center;
    for (progress, taper) in [(0.48, 0.82), (0.90, 0.58)] {
        let ring = cage.ring(|i| center + delta * progress + (base[i] - center) * taper);
        join_down(cage, previous, ring, side, |_| false);
        previous = ring;
    }
    cap_down(
        cage,
        previous,
        center + delta + mirror(axis, side) * width * 0.08,
        side,
    );
}

fn add_legs(cage: &mut Cage, body: &BodyShape, pelvis: Ring<TORSO_SIDES>) {
    // A shared front-to-back crotch seam closes both thigh loops at the pelvis.
    let seam: Ring<3> = cage.ring(|i| {
        let t = (i + 1) as f32 / 4.0;
        let depth = 1.0 - (2.0 * t - 1.0).powi(2);
        Vec3::new(
            0.0,
            body.hip_y - 0.016 - depth * 0.032,
            (1.0 - t) * body.torso_front * 0.62 - t * body.torso_back * 0.98,
        )
    });
    for side in [1.0, -1.0] {
        let port = std::array::from_fn(|i| match i {
            0..=8 if side > 0.0 => pelvis[i],
            0..=8 => pelvis[(TORSO_SIDES - i) % TORSO_SIDES],
            _ => seam[LIMB_SIDES - 1 - i],
        });
        add_leg(cage, body, port, side);
    }
}

fn add_leg(cage: &mut Cage, body: &BodyShape, port: Ring<LIMB_SIDES>, side: f32) {
    cage.region = if side > 0.0 {
        SkinRegion::LeftLeg
    } else {
        SkinRegion::RightLeg
    };
    let (hip, knee, ankle) = (body.hip_joint, body.knee, body.ankle);
    let leg = body.leg_thickness;
    let thigh = |t: f32| hip.lerp(knee, t);
    let shin = |t: f32| knee.lerp(ankle, t);
    let foot_width = (leg * 0.33 + (body.toe.z - body.heel.z) * 0.071).clamp(0.023, 0.039);
    let foot_axis = body.toe.z - body.heel.z;
    let sole_y = 0.000;
    let sections = [
        (thigh(0.25) + Vec3::Z * 0.002, leg * 0.96, leg * 1.07),
        (thigh(0.78) + Vec3::Z * 0.005, leg * 0.71, leg * 0.76),
        (knee, leg * 0.60, leg * 0.69),
        (shin(0.33) - Vec3::Z * 0.013, leg * 0.73, leg * 0.84),
        (shin(0.68) - Vec3::Z * 0.004, leg * 0.54, leg * 0.58),
        (ankle, leg * 0.43, leg * 0.46),
    ];

    let mut previous = port;
    for (center, width, depth) in sections {
        let ring = cage.ring(|i| {
            let (x, z) = leg_circle(i);
            let medial_width = width.min(center.x - 0.004);
            let width = if x < 0.0 { medial_width } else { width };
            mirror(center + Vec3::new(x * width, 0.0, z * depth), side)
        });
        join_down(cage, previous, ring, side, |_| false);
        previous = ring;
    }

    for (y, size, length) in [
        (0.027, 0.94, 0.92),
        (0.010, 1.0, 1.0),
        (sole_y, 0.90, 0.94),
        (sole_y, 0.46, 0.51),
    ] {
        let ring = cage.ring(|i| {
            let (x, z) = leg_circle(i);
            let width = foot_width * (0.83 + z * 0.20);
            let center = body.foot_center.z + z * foot_axis * length * 0.56;
            let spread = (center - ankle.z) * 0.10;
            let arch = if y <= 0.010 && x < 0.0 {
                (1.0 - z * z) * 0.003
            } else {
                0.0
            };
            let instep = if y > 0.020 { -z.max(0.0) * 0.009 } else { 0.0 };
            mirror(
                Vec3::new(
                    ankle.x + spread + x * width * size,
                    y + arch + instep,
                    center,
                ),
                side,
            )
        });
        join_down(cage, previous, ring, side, |_| false);
        previous = ring;
    }
    cap_down(
        cage,
        previous,
        mirror(Vec3::new(ankle.x, sole_y, body.foot_center.z), side),
        side,
    );
}

pub(crate) fn circle<const N: usize>(index: usize) -> (f32, f32) {
    (TAU * index as f32 / N as f32).sin_cos()
}

pub(crate) fn mirror(point: Vec3, side: f32) -> Vec3 {
    Vec3::new(point.x * side, point.y, point.z)
}

fn leg_circle(i: usize) -> (f32, f32) {
    const DEGREES: [f32; LIMB_SIDES] = [
        -60.0, -24.0, 17.0, 54.0, 90.0, 126.0, 163.0, 204.0, 240.0, 255.0, 270.0, 285.0,
    ];
    DEGREES[i].to_radians().sin_cos()
}

fn join_down<const N: usize>(
    cage: &mut Cage,
    upper: Ring<N>,
    lower: Ring<N>,
    side: f32,
    skip: impl Fn(usize) -> bool,
) {
    if side > 0.0 {
        cage.join(lower, upper, skip);
    } else {
        cage.join(upper, lower, skip);
    }
}

fn cap_down<const N: usize>(cage: &mut Cage, ring: Ring<N>, center: Vec3, side: f32) {
    if side > 0.0 {
        cage.cap(std::array::from_fn::<_, N, _>(|i| ring[N - 1 - i]), center);
    } else {
        cage.cap(ring, center);
    }
}
