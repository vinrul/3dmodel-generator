use glam::Vec3;

use crate::human_body::{circle, mirror, BodyShape, Cage, Ring};
use crate::skinning::SkinRegion;

const SIDES: usize = 16;

/// The jaw starts at the front of the neck while the rear contour rises into
/// the skull, giving the head a distinct chin and a natural nape in profile.
pub(crate) fn add_head(cage: &mut Cage, collar: Ring<SIDES>, body: &BodyShape, pointed_ears: bool) {
    cage.region = SkinRegion::Head;
    let center = body.head_center;
    let radii = body.head_radii;
    let neck = body.neck_thickness;
    let throat = body.chin_y - 0.012;
    let under_jaw = body.chin_y + radii.y * 0.12;
    let nose_tip_y = body.nose_y - body.nose_half_height * 0.28;
    let sections = [
        // Height, half-width, rear and front distance from the head axis, chin tilt.
        (
            (body.neck_base_y + (throat - body.neck_base_y) * 0.38),
            neck * 1.02,
            neck * 1.10,
            neck * 0.78,
            -0.004,
        ),
        (throat, neck * 0.94, neck * 1.11, neck * 0.75, -0.008),
        (
            under_jaw,
            body.jaw_half_width * 0.83,
            radii.z * 0.78,
            radii.z * 0.84,
            -radii.y * 0.18,
        ),
        (
            center.y - radii.y * 0.78,
            body.jaw_half_width,
            radii.z * 0.90,
            radii.z * 0.93,
            -radii.y * 0.10,
        ),
        (
            body.mouth_y,
            body.jaw_half_width * 1.10,
            radii.z * 0.98,
            radii.z * 0.96,
            0.0,
        ),
        (nose_tip_y, radii.x * 0.98, radii.z, radii.z * 0.97, 0.0),
        (body.eye_y, radii.x, radii.z, radii.z * 0.93, 0.0),
        (
            body.brow_y,
            radii.x * 0.96,
            radii.z * 0.98,
            radii.z * 0.94,
            0.0,
        ),
        (
            center.y + radii.y * 0.57,
            radii.x * 0.84,
            radii.z * 0.87,
            radii.z * 0.84,
            0.0,
        ),
        (
            center.y + radii.y * 0.81,
            radii.x * 0.61,
            radii.z * 0.65,
            radii.z * 0.59,
            0.0,
        ),
        (
            center.y + radii.y * 0.96,
            radii.x * 0.32,
            radii.z * 0.37,
            radii.z * 0.25,
            0.0,
        ),
    ];
    let mut previous = collar;
    let mut ear_rings = [[0; SIDES]; 3];
    for (section, (y, x_radius, back, front, tilt)) in sections.into_iter().enumerate() {
        let ring = std::array::from_fn(|i| {
            if section == 6 && (i == 4 || i == 12) {
                return previous[i]; // Interior of the open ear port.
            }
            let (x, z) = circle::<SIDES>(i);
            let contour = if z >= 0.0 && (3..=7).contains(&section) {
                z.powf(0.62)
            } else {
                z
            };
            let shift = if section < 2 { -0.006 } else { 0.0 };
            cage.point(Vec3::new(
                x * x_radius,
                y + z * tilt,
                center.z + shift + contour * if z > 0.0 { front } else { back },
            ))
        });
        cage.join(previous, ring, |i| {
            (section == 6 || section == 7) && ((3..5).contains(&i) || (11..13).contains(&i))
        });
        if (5..=7).contains(&section) {
            ear_rings[section - 5] = ring;
        }
        previous = ring;
    }

    let [bottom, middle, top] = ear_rings;
    for side in [1.0, -1.0] {
        let at = |i: usize| if side > 0.0 { i } else { SIDES - i };
        let port = [
            bottom[at(3)],
            bottom[at(4)],
            bottom[at(5)],
            middle[at(5)],
            top[at(5)],
            top[at(4)],
            top[at(3)],
            middle[at(3)],
        ];
        add_ear(cage, body, port, side, pointed_ears);
    }
    cage.cap(
        previous,
        center + Vec3::new(0.0, radii.y * 1.012, -radii.z * 0.05),
    );
}

fn add_ear(cage: &mut Cage, body: &BodyShape, port: Ring<8>, side: f32, pointed: bool) {
    let base: [Vec3; 8] = port.map(|index| cage.mesh.positions[index as usize]);
    let root = base.iter().copied().sum::<Vec3>() / base.len() as f32;
    let scale = body.ear_scale;
    let size = body.head_radii.y;
    let center = Vec3::new(
        side * (body.ear_x + size * (0.048 + 0.10 * body.ear_protrusion) * scale),
        body.ear_y + size * 0.08,
        root.z - size * 0.02,
    );
    let outline = [
        (-0.21, 0.11),
        (-0.28, -0.02),
        (-0.18, -0.12),
        (0.03, -0.18),
        (0.25, -0.17),
        (if pointed { 0.40 } else { 0.32 }, -0.08),
        (0.24, 0.06),
        (0.05, 0.13),
    ];
    let rim = cage.ring(|i| {
        let (y, z) = outline[i];
        center
            + mirror(
                Vec3::new(
                    size * (0.025 - z * 0.22) * scale,
                    size * y * scale,
                    size * z * scale,
                ),
                side,
            )
    });
    let rim_points = rim.map(|index| cage.mesh.positions[index as usize]);
    let ring =
        cage.ring(|i| (rim_points[i] - center) * 0.49 + center + Vec3::X * (-side * size * 0.085));
    join_ear(cage, port, rim, side);
    join_ear(cage, rim, ring, side);
    let inner = center - Vec3::X * (side * size * 0.13);
    if side > 0.0 {
        cage.cap(ring, inner);
    } else {
        cage.cap(std::array::from_fn::<_, 8, _>(|i| ring[7 - i]), inner);
    }
}

fn join_ear(cage: &mut Cage, a: Ring<8>, b: Ring<8>, side: f32) {
    if side > 0.0 {
        cage.join(a, b, |_| false);
    } else {
        cage.join(b, a, |_| false);
    }
}
