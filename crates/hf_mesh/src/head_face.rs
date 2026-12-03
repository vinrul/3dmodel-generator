use glam::Vec3;
use hf_core::{FaceParams, HumanParams};

use crate::human_body::{BodyBuild, BodyShape};
use crate::quad_mesh::QuadMesh;

/// Nested eye layers: an off-white sclera shell and a coloured iris shell.
pub(crate) struct EyeShells {
    pub sclera: Vec<QuadMesh>,
    pub iris: Vec<QuadMesh>,
}

/// Sculpts facial anatomy directly into the connected head region.
///
/// All offsets are applied to vertices of the single Skin mesh. No facial
/// feature is a detached primitive. The eye, eyebrow and lip materials are
/// applied with contoured patches over this surface.
pub(crate) fn apply_anatomy(mesh: &mut QuadMesh, params: &HumanParams, shape: &BodyShape) {
    let face = &params.face;
    for position in &mut mesh.positions {
        let local = *position - shape.head_center;
        if position.y < shape.chin_y - shape.head_radii.y * 0.14 {
            continue;
        }
        let front = smoothstep(
            shape.head_radii.z * 0.30,
            shape.head_radii.z * 0.90,
            local.z,
        );
        let mut offset = Vec3::ZERO;
        offset += nose_offset(face, shape, local, front);
        offset += eye_socket_offset(face, shape, local, front);
        offset += brow_offset(face, shape, local, front);
        offset += cheek_offset(face, shape, local, front);
        offset += jaw_offset(face, shape, local, front);
        offset += mouth_offset(face, shape, local, front);

        if offset.is_finite() {
            *position += offset;
        }
    }
}

fn nose_offset(face: &FaceParams, shape: &BodyShape, local: Vec3, front: f32) -> Vec3 {
    let tip_y = shape.nose_y - shape.head_center.y - shape.nose_half_height * 0.26;
    let bridge_y = (shape.eye_y + shape.nose_y) * 0.5 - shape.head_center.y;
    let width = shape.nose_half_width;
    let height = shape.nose_half_height;
    let x = local.x.abs();
    let ridge = gaussian2(x / (width * 0.66), (local.y - bridge_y) / (height * 1.35));
    let tip = gaussian2(x / (width * 0.77), (local.y - tip_y) / (height * 0.69));
    let wing = gaussian2(
        (x - width * 0.75) / (width * 0.47),
        (local.y - tip_y + height * 0.23) / (height * 0.50),
    );
    let nostril = gaussian2(
        (x - width * 0.54) / (width * 0.22),
        (local.y - tip_y + height * 0.47) / (height * 0.23),
    );
    let bridge = 0.41
        + face.nose_bridge.clamp(-1.0, 1.0) * 0.18
        + if face.nose_preset == "aquiline" {
            0.20
        } else {
            0.0
        };
    Vec3::Z
        * shape.nose_protrusion
        * front
        * (bridge * ridge + 0.82 * tip + 0.30 * wing - 0.14 * nostril)
}

fn eye_socket_offset(face: &FaceParams, shape: &BodyShape, local: Vec3, front: f32) -> Vec3 {
    if front <= 0.0 {
        return Vec3::ZERO;
    }
    let depth_mul = match face.eye_preset.as_str() {
        "deep_set" => 1.55,
        "narrow_sharp" => 1.15,
        "round_large" => 0.72,
        "droopy" => 1.10,
        _ => 1.0,
    };
    let size = face.eye_size.clamp(0.7, 1.3);
    let half_width = shape.head_radii.x * 0.23 * size;
    let half_height = shape.head_radii.y * 0.12 * size;
    let mut offset = Vec3::ZERO;
    for side in [-1.0_f32, 1.0] {
        let dx = (local.x - shape.eye_half_spacing * side) / half_width.max(1.0e-4);
        let dy = (local.y - (shape.eye_y - shape.head_center.y)) / half_height.max(1.0e-4);

        let socket = gaussian2(dx * 0.82, dy * 1.20);
        let upper_lid = (-((dy - 1.08).powi(2) / 0.18 + dx * dx * 0.75)).exp();
        let lower_lid = (-((dy + 1.02).powi(2) / 0.22 + dx * dx * 0.85)).exp();
        let outer_corner =
            (-(((dx.abs() - 1.15).powi(2)) / 0.16 + (dy - 0.15).powi(2) / 0.35)).exp();

        let lid = 0.0022 * depth_mul;
        offset.z += (-0.0048 * socket
            + lid * upper_lid * 0.90
            + lid * 0.62 * lower_lid
            + 0.0012 * outer_corner)
            * front;
        offset.x += side * 0.0008 * socket * front;
    }
    offset
}

fn brow_offset(face: &FaceParams, shape: &BodyShape, local: Vec3, front: f32) -> Vec3 {
    if front <= 0.0 {
        return Vec3::ZERO;
    }
    let thickness = face.eyebrow_thickness.clamp(0.5, 1.5);
    let mut offset = Vec3::ZERO;
    for side in [-1.0_f32, 1.0] {
        let dx =
            (local.x - shape.eye_half_spacing * side) / (shape.head_radii.x * 0.34 * thickness);
        let dy = (local.y - (shape.brow_y - shape.head_center.y)) / (shape.head_radii.y * 0.16);
        let falloff = gaussian2(dx, dy);
        offset.z += (shape.brow_ridge + 0.0015 * thickness) * falloff * front;
    }
    // Glabella: subtle bridge between the brows.
    let glabella = gaussian2(
        local.x / (shape.head_radii.x * 0.18),
        (local.y - (shape.brow_y - shape.head_center.y + 0.006)) / (shape.head_radii.y * 0.12),
    );
    offset.z += shape.brow_ridge * 0.45 * glabella * front;
    offset
}

fn cheek_offset(face: &FaceParams, shape: &BodyShape, local: Vec3, front: f32) -> Vec3 {
    let fullness = (face.cheek_fullness.clamp(-1.0, 1.0)
        + shape.age_profile.cheek_chubbiness * 0.9)
        .clamp(-1.3, 1.3);
    let mut offset = Vec3::ZERO;
    for side in [-1.0_f32, 1.0] {
        let dx = (local.x - shape.jaw_half_width * 1.02 * side) / (shape.head_radii.x * 0.55);
        let dy =
            (local.y - (shape.mouth_y + 0.014 - shape.head_center.y)) / (shape.head_radii.y * 0.42);
        let falloff = gaussian2(dx, dy);
        let amount = (0.008 * fullness + 0.0025) * falloff;
        offset.x += side * amount;
        offset.z += amount * front * 0.55;
    }
    // Cheekbone accent for adults/elderly, faded for toddlers.
    let bone = smoothstep(10.0, 20.0, shape.age_profile.age) * (1.0 - fullness.max(0.0) * 0.4);
    for side in [-1.0_f32, 1.0] {
        let dx = (local.x - shape.jaw_half_width * 1.16 * side) / (shape.head_radii.x * 0.34);
        let dy =
            (local.y - (shape.mouth_y + 0.020 - shape.head_center.y)) / (shape.head_radii.y * 0.22);
        offset.z += 0.0022 * bone * gaussian2(dx, dy) * front;
    }
    offset
}

fn jaw_offset(face: &FaceParams, shape: &BodyShape, local: Vec3, front: f32) -> Vec3 {
    let head_center = shape.head_center;
    let lower = 1.0
        - smoothstep(
            head_center.y - shape.head_radii.y * 0.92,
            head_center.y - shape.head_radii.y * 0.28,
            local.y + head_center.y,
        );
    if lower <= 0.0 {
        return Vec3::ZERO;
    }
    let jaw = face.jaw_width.clamp(-1.0, 1.0);
    let preset = match face.head_preset.as_str() {
        "square" => 0.009,
        "heart" => -0.005,
        "round" => 0.006,
        "oblong" => 0.002,
        _ => 0.0,
    };
    let chin = (local.x / (shape.head_radii.x * 0.30)).powi(2)
        + ((local.y - (shape.chin_y - head_center.y)) / (shape.head_radii.y * 0.20)).powi(2);
    let chin_falloff = (-chin).exp();
    let gender_jaw = if shape.gender == hf_core::Gender::Male {
        0.003
    } else {
        0.0
    };
    Vec3::new(
        (local.x / (shape.head_radii.x * 0.55)).clamp(-1.0, 1.0)
            * (0.005 * jaw + preset + gender_jaw)
            * lower,
        0.0,
        (0.006 * jaw + 0.003) * lower * (0.4 + 0.6 * front)
            + 0.0065 * chin_falloff
            + 0.0015 * smoothstep(10.0, 20.0, shape.age_profile.age) * chin_falloff,
    )
}

fn mouth_shape(face: &FaceParams) -> (f32, f32, f32) {
    match face.mouth_preset.as_str() {
        "thin" => (0.92, 0.55, 0.0),
        "full" => (1.0, 1.45, 0.0),
        "gentle_smile" => (1.05, 1.10, 0.78),
        "serious" => (0.98, 0.80, -0.56),
        "wide" => (1.22, 1.0, 0.0),
        _ => (1.0, 1.0, 0.0),
    }
}

fn mouth_offset(face: &FaceParams, shape: &BodyShape, local: Vec3, front: f32) -> Vec3 {
    let (width, fullness, _) = mouth_shape(face);
    let half_width = shape.head_radii.x * 0.32 * face.mouth_width.clamp(0.7, 1.3) * width;
    let lips_y = shape.mouth_y - shape.head_center.y;
    let half_height =
        shape.head_radii.y * (0.090 + 0.065 * fullness * face.lip_fullness.clamp(0.5, 1.5));
    let muzzle = gaussian2(
        local.x / (half_width * 1.35),
        (local.y - lips_y) / (half_height * 1.75),
    );
    let lip_ridge = gaussian2(local.x / half_width, (local.y - lips_y) / half_height);
    let sulcus = gaussian2(
        local.x / half_width,
        (local.y - lips_y + half_height * 1.46) / (half_height * 0.61),
    );
    Vec3::Z * front * (0.0020 * muzzle + 0.0027 * lip_ridge - 0.0022 * sulcus)
}

/// Samples the subdivided skin in front view so details keep their exact
/// landmarks when proportions change and sit flush on the curved face.
pub(crate) struct FaceSurface {
    triangles: Vec<[Vec3; 3]>,
}

impl FaceSurface {
    pub fn new(body: &BodyBuild) -> Self {
        let head = body.world(body.shape().head_center);
        let min_y = body.world(Vec3::Y * body.shape().chin_y).y;
        let triangles = crate::normals::triangulate_quads(&body.mesh.quads)
            .into_iter()
            .map(|triangle| triangle.map(|index| body.mesh.positions[index as usize]))
            .filter(|triangle| {
                triangle.iter().any(|p| p.y > min_y)
                    && triangle.iter().any(|p| p.z > head.z)
                    && (triangle[1] - triangle[0])
                        .cross(triangle[2] - triangle[0])
                        .z
                        > 1.0e-9
            })
            .collect();
        Self { triangles }
    }

    fn project(&self, mut point: Vec3, clearance: f32) -> Vec3 {
        let mut front = f32::NEG_INFINITY;
        for [a, b, c] in self.triangles.iter().copied() {
            let ab = b - a;
            let ac = c - a;
            let ap = point - a;
            let det = ab.x * ac.y - ab.y * ac.x;
            let u = (ap.x * ac.y - ap.y * ac.x) / det;
            let v = (ab.x * ap.y - ab.y * ap.x) / det;
            if u >= -0.0001 && v >= -0.0001 && u + v <= 1.0001 {
                front = front.max(a.z + u * ab.z + v * ac.z);
            }
        }
        if front.is_finite() {
            point.z = front;
        }
        point.z += clearance;
        point
    }
}

/// Builds nested sclera and iris shells in the sculpted eye sockets.
pub(crate) fn build_eye_quads(
    build: &BodyBuild,
    params: &HumanParams,
    surface: &FaceSurface,
) -> EyeShells {
    let face = &params.face;
    let shape = build.shape();
    let scale = build.height();
    let (width_mul, height_mul, droop) = match face.eye_preset.as_str() {
        "round_large" => (1.08, 1.24, 0.0),
        "narrow_sharp" => (1.14, 0.68, 0.0),
        "droopy" => (1.00, 0.88, 0.48),
        "deep_set" => (0.95, 0.86, 0.0),
        _ => (1.0, 1.0, 0.0),
    };
    let size = face.eye_size.clamp(0.7, 1.3);
    let width = shape.head_radii.x * scale * 0.196 * width_mul * size;
    let height = shape.head_radii.y * scale * 0.071 * height_mul * size;
    let mut sclera = Vec::new();
    let mut iris = Vec::new();

    for side in [-1.0, 1.0] {
        let center = build.world(Vec3::new(
            shape.eye_half_spacing * side,
            shape.eye_y,
            shape.eye_z,
        ));
        let angle = side * (0.055 + face.eye_tilt.clamp(-1.0, 1.0) * 0.30);
        let (sin, cos) = angle.sin_cos();
        let vertex = |x: f32, y: f32, inset: f32| {
            let point = center + Vec3::new(x * cos - y * sin, x * sin + y * cos, 0.0);
            let bulb = (1.0 - (x / width).powi(2)).max(0.0);
            surface.project(point, scale * (0.00045 + 0.00075 * bulb + inset))
        };
        sclera.push(face_patch(8, 2, |u, v| {
            let lid = (1.0 - u * u).max(0.005).sqrt() * (1.0 - 0.25 * u.abs());
            let bend = (0.10 - droop * (u * side).max(0.0).powi(2)) * height;
            vertex(width * u, (2.0 * v - 1.0) * height * lid + bend, 0.0)
        }));
        iris.push(face_patch(6, 2, |u, v| {
            let round = (1.0 - u * u).max(0.025).sqrt();
            let radius = (height * 1.18).min(width * 0.46);
            vertex(u * radius, (2.0 * v - 1.0) * height * 0.90 * round, 0.00055)
        }));
    }
    EyeShells { sclera, iris }
}

pub(crate) fn build_mouth_quads(
    build: &BodyBuild,
    params: &HumanParams,
    surface: &FaceSurface,
) -> QuadMesh {
    let face = &params.face;
    let shape = build.shape();
    let (width_mul, fullness, expression) = mouth_shape(face);
    let scale = build.height();
    let center = build.world(Vec3::new(0.0, shape.mouth_y, shape.eye_z));
    let width = shape.head_radii.x * scale * 0.32 * face.mouth_width.clamp(0.7, 1.3) * width_mul;
    let height = shape.head_radii.y * scale * 0.033 * fullness * face.lip_fullness.clamp(0.5, 1.5);
    face_patch(10, 4, |u, v| {
        let taper = (1.0 - u * u).max(0.004);
        let bow = 0.84 + 0.28 * gaussian2((u.abs() - 0.27) / 0.21, 0.0);
        let contour = if v < 0.5 { 1.33 } else { bow };
        let y = (2.0 * v - 1.0) * height * taper * contour + expression * height * u * u;
        surface.project(
            center + Vec3::new(width * u, y, 0.0),
            scale * (0.00035 + 0.0007 * taper),
        )
    })
}

pub(crate) fn build_eyebrow_quads(
    build: &BodyBuild,
    params: &HumanParams,
    surface: &FaceSurface,
) -> Vec<QuadMesh> {
    let face = &params.face;
    let shape = build.shape();
    let height = build.height();
    let (thickness, width_mul, arch, slope) = match face.eyebrow_preset.as_str() {
        "thick" => (1.45, 1.05, 0.0040, 0.002),
        "thin" => (0.55, 0.94, 0.0030, 0.002),
        "arched" => (1.0, 1.0, 0.0060, 0.001),
        "straight" => (0.90, 1.02, 0.0008, 0.000),
        "angled" => (1.0, 1.04, 0.0015, 0.006),
        _ => (1.0, 1.0, 0.0038, 0.002),
    };
    let width = shape.head_radii.x * height * 0.28 * width_mul;
    let half_height =
        shape.head_radii.y * height * 0.020 * thickness * face.eyebrow_thickness.clamp(0.5, 1.5);
    [-1.0, 1.0]
        .into_iter()
        .map(|side| {
            let center = build.world(Vec3::new(
                side * shape.eye_half_spacing,
                shape.brow_y,
                shape.eye_z,
            ));
            face_patch(8, 1, |u, v| {
                let outer = side * u;
                let taper = ((1.0 - u * u).max(0.015) * (1.0 - outer * 0.55)).sqrt();
                let y = height * (arch * (1.0 - u * u) + slope * outer)
                    + (2.0 * v - 1.0) * half_height * taper;
                surface.project(center + Vec3::new(width * u, y, 0.0), height * 0.0005)
            })
        })
        .collect()
}

fn face_patch(columns: u32, rows: u32, point: impl Fn(f32, f32) -> Vec3) -> QuadMesh {
    let mut positions = Vec::new();
    let mut quads = Vec::new();
    for row in 0..=rows {
        for column in 0..=columns {
            positions.push(point(
                2.0 * column as f32 / columns as f32 - 1.0,
                row as f32 / rows as f32,
            ));
            if row < rows && column < columns {
                let a = row * (columns + 1) + column;
                quads.push([a, a + 1, a + columns + 2, a + columns + 1]);
            }
        }
    }
    QuadMesh::new(positions, quads)
}

fn gaussian2(x: f32, y: f32) -> f32 {
    (-(x * x + y * y)).exp()
}

fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let denominator = (edge1 - edge0).max(1.0e-6);
    let t = ((value - edge0) / denominator).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
