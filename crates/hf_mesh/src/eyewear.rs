use std::f32::consts::{PI, TAU};

use glam::{FloatExt, Vec3};
use hf_core::EyewearStyle;
use hf_rig::skeleton::BONE_HEAD;

use crate::{MaterialSlot, SubMesh, Vertex};

pub(crate) struct EarFit {
    pub seat: Vec3,
    pub behind: Vec3,
}

pub(crate) fn build(
    style: EyewearStyle,
    mut eyes: [Vec3; 2],
    ears: [EarFit; 2],
    meshes: &[SubMesh],
) -> [SubMesh; 2] {
    const SEGMENTS: usize = 24;
    const ANGLE_STEP: f32 = TAU / SEGMENTS as f32;
    let spacing = (eyes[0].x - eyes[1].x).abs().max(0.02);
    let (width, height, power, thickness) = match style {
        EyewearStyle::Round => (0.38, 0.35, 1.0, 0.022),
        EyewearStyle::White => (0.41, 0.29, 0.58, 0.032),
        EyewearStyle::Sunglasses => (0.44, 0.33, 0.72, 0.034),
    };
    let half_width = width * spacing;
    let half_height = height * spacing;
    let radius = thickness * spacing;
    let center_x = (eyes[0].x + eyes[1].x) * 0.5;
    let center_y = (eyes[0].y + eyes[1].y) * 0.5 - 0.025 * spacing;
    let bridge_y = center_y + half_height * 0.38;
    let z_at_eyes = eyes[0].z.max(eyes[1].z);
    let temple_z = z_at_eyes - spacing * 0.16;
    let mut front = z_at_eyes + 0.17 * spacing;
    let mut nose = z_at_eyes;
    let mut sides = ears.each_ref().map(|ear| (ear.seat.x - center_x).abs());
    let mut temples = eyes.map(|eye| (eye.x - center_x).abs() + half_width);
    let face = meshes.iter().filter(|mesh| {
        matches!(mesh.material_slot, MaterialSlot::Skin | MaterialSlot::Eyes)
            || mesh.name.starts_with("Eyebrow")
            || matches!(&mesh.material_slot, MaterialSlot::Generic(name) if name == "eye_white")
    });
    for point in face.flat_map(|mesh| mesh.vertices.iter().map(|v| Vec3::from_array(v.position))) {
        for (i, eye) in eyes.iter().enumerate() {
            let sign = (eye.x - center_x).signum();
            let x = ((point.x - eye.x) / (half_width + radius)).abs();
            let y = ((point.y - center_y) / (half_height + radius)).abs();
            if x <= 1.025 && y <= 1.025 && x.powf(2.0 / power) + y.powf(2.0 / power) <= 1.05 {
                front = front.max(point.z);
            }
            if (point.y - (center_y + 0.18 * half_height)).abs() <= spacing * 0.24 {
                let side_x = (point.x - center_x) * sign;
                if (point.z - temple_z).abs() < spacing * 0.15 {
                    temples[i] = temples[i].max(side_x);
                }
                if point.z > ears[i].seat.z + spacing * 0.18 && point.z < z_at_eyes {
                    sides[i] = sides[i].max(side_x);
                }
            }
        }
        if (point.x - center_x).abs() <= spacing * 0.075
            && (point.y - bridge_y).abs() <= spacing * 0.065
        {
            nose = nose.max(point.z);
        }
    }
    front = front.max(nose) + radius + spacing * 0.035;
    for eye in &mut eyes {
        *eye = Vec3::new(eye.x, center_y, front);
    }

    let offset = |angle: f32| {
        let (sin, cos) = angle.sin_cos();
        Vec3::new(
            cos.signum() * cos.abs().powf(power) * half_width,
            sin.signum() * sin.abs().powf(power) * half_height,
            0.0,
        )
    };
    // Attach the stems and bridge to the faceted rim itself.
    let rim_offset = |angle: f32| {
        let segment = angle / ANGLE_STEP;
        let start = segment.floor();
        offset(start * ANGLE_STEP).lerp(offset((start + 1.0) * ANGLE_STEP), segment - start)
    };
    let mut frame = submesh("Glasses Frame", MaterialSlot::EyewearFrame(style));
    let mut lenses = submesh("Glasses Lenses", MaterialSlot::EyewearLens(style));
    for (i, eye) in eyes.into_iter().enumerate() {
        let rim: Vec<_> = (0..SEGMENTS)
            .map(|j| eye + offset(j as f32 * ANGLE_STEP))
            .collect();
        tube(&mut frame, &rim, radius, Vec3::Z, true);

        let center = lenses.vertices.len() as u32;
        vertex(&mut lenses, eye + Vec3::Z * radius * 0.30, Vec3::Z);
        for &point in &rim {
            let normal = (Vec3::Z + (point - eye) * (radius / half_width.powi(2))).normalize();
            vertex(&mut lenses, point - Vec3::Z * radius * 0.35, normal);
        }
        for j in 0..SEGMENTS as u32 {
            lenses.indices.extend([
                center,
                center + 1 + j,
                center + 1 + (j + 1) % SEGMENTS as u32,
            ]);
        }

        let sign = (eye.x - center_x).signum();
        let hinge_angle = if sign > 0.0 { 0.33 } else { PI - 0.33 };
        let hinge = eye + rim_offset(hinge_angle);
        let ear = &ears[i];
        let arm_radius = radius * 0.85;
        let seat = ear.seat + Vec3::Y * (arm_radius + spacing * 0.010);
        let clearance = arm_radius + spacing * 0.025;
        let endpiece = hinge + Vec3::new(sign * spacing * 0.055, 0.0, -spacing * 0.035);
        let near_temple = Vec3::new(
            center_x + sign * (temples[i] + clearance),
            hinge.y.lerp(seat.y, 0.32),
            temple_z,
        );
        let approach = Vec3::new(
            center_x + sign * (sides[i] + clearance),
            hinge.y.lerp(seat.y, 0.78),
            seat.z + spacing * 0.23,
        );
        let hook = Vec3::new(
            seat.x,
            seat.y + spacing * 0.025,
            ear.behind.z + spacing * 0.16,
        );
        tube(
            &mut frame,
            &[
                hinge,
                endpiece,
                near_temple,
                approach,
                seat,
                hook,
                ear.behind,
            ],
            arm_radius,
            Vec3::Y,
            false,
        );
    }

    let bridge_end = |eye: Vec3| {
        let sign = (eye.x - center_x).signum();
        let angle = (0.38_f32.powf(1.0 / power)).asin();
        eye + rim_offset(if sign > 0.0 { PI - angle } else { angle })
    };
    let [a, b] = eyes.map(bridge_end);
    let bridge_center = Vec3::new(center_x, bridge_y + spacing * 0.035, nose + radius);
    tube(
        &mut frame,
        &[
            a,
            a.lerp(bridge_center, 0.65) + Vec3::Y * spacing * 0.014,
            bridge_center,
            b.lerp(bridge_center, 0.65) + Vec3::Y * spacing * 0.014,
            b,
        ],
        radius * 0.82,
        Vec3::Y,
        false,
    );

    [frame, lenses]
}

fn tube(mesh: &mut SubMesh, path: &[Vec3], radius: f32, up: Vec3, closed: bool) {
    const SIDES: u32 = 4;
    let base = mesh.vertices.len() as u32;
    let count = path.len();
    for (i, &point) in path.iter().enumerate() {
        let prev = if closed {
            (i + count - 1) % count
        } else {
            i.saturating_sub(1)
        };
        let next = if closed {
            (i + 1) % count
        } else {
            (i + 1).min(count - 1)
        };
        let tangent = (path[next] - path[prev]).normalize_or_zero();
        let side = up.cross(tangent).normalize_or_zero();
        let normal_up = tangent.cross(side);
        for normal in [side, normal_up, -side, -normal_up] {
            vertex(mesh, point + normal * radius, normal);
        }
        if closed || i + 1 < count {
            for j in 0..SIDES {
                let a = base + i as u32 * SIDES;
                let b = base + ((i + 1) % count) as u32 * SIDES;
                let k = (j + 1) % SIDES;
                mesh.indices
                    .extend([a + j, a + k, b + k, a + j, b + k, b + j]);
            }
        }
    }
    if !closed {
        let last = base + (count as u32 - 1) * SIDES;
        for j in 1..SIDES - 1 {
            mesh.indices
                .extend([base, base + j + 1, base + j, last, last + j, last + j + 1]);
        }
    }
}

fn submesh(name: &str, material_slot: MaterialSlot) -> SubMesh {
    SubMesh {
        name: name.to_owned(),
        material_slot,
        vertices: Vec::new(),
        indices: Vec::new(),
    }
}

fn vertex(mesh: &mut SubMesh, position: Vec3, normal: Vec3) {
    mesh.vertices.push(Vertex::new(
        position.to_array(),
        normal.to_array(),
        [0.0; 2],
        [BONE_HEAD as u16, 0, 0, 0],
        [1.0, 0.0, 0.0, 0.0],
    ));
}
