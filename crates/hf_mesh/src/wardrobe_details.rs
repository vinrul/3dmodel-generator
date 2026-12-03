use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3};
use hf_core::{DecalMode, DecalZone, HumanParams, LogoDecal};

use crate::human_body::BodyShape;
use crate::normals::area_weighted_normals;
use crate::wardrobe::{equipped, uv_surface};
use crate::{MaterialSlot, SubMesh, Vertex};

pub(crate) fn hat(shape: &BodyShape, id: &str) -> Option<SubMesh> {
    if !equipped(id) {
        return None;
    }
    // Each profile describes a hem, shaped crown, and the height of its top.
    let (profile, brim): (&[(f32, f32, f32)], f32) = match id {
        "beret_tni" => (
            &[
                (0.39, 0.92, 0.0),
                (0.57, 1.10, -0.11),
                (0.83, 1.14, -0.20),
                (1.12, 0.74, -0.24),
                (1.17, 0.14, -0.23),
            ],
            0.0,
        ),
        "peci" => (
            &[
                (0.54, 0.93, 0.0),
                (0.62, 0.94, 0.0),
                (1.24, 0.81, 0.0),
                (1.29, 0.69, 0.0),
                (1.31, 0.19, 0.0),
            ],
            0.0,
        ),
        "field_hat" => (
            &[
                (0.43, 1.02, 0.0),
                (0.51, 1.05, 0.0),
                (0.80, 0.99, 0.0),
                (1.14, 0.70, 0.0),
                (1.17, 0.16, 0.0),
            ],
            0.46,
        ),
        "helmet" => (
            &[
                (0.16, 1.13, 0.0),
                (0.37, 1.17, 0.0),
                (0.79, 1.08, 0.0),
                (1.12, 0.74, 0.0),
                (1.26, 0.20, 0.0),
            ],
            0.0,
        ),
        _ => (
            &[
                (0.48, 0.98, 0.0),
                (0.62, 1.03, 0.0),
                (0.85, 0.98, 0.0),
                (1.10, 0.64, 0.0),
                (1.16, 0.17, 0.0),
            ],
            0.54,
        ),
    };
    let mut mesh = mesh(id, MaterialSlot::Hat);
    let [left, top, right, bottom] = DecalZone::HatFront.uv_rect();
    let center = shape.head_center;
    let r = shape.head_radii;
    const SEGMENTS: usize = 24;
    let extent = profile[profile.len() - 1].0 - profile[0].0;
    for (ring, &(y, width, tilt)) in profile.iter().enumerate() {
        for i in 0..=SEGMENTS {
            let theta = (i as f32 / SEGMENTS as f32 * 2.0 - 1.0) * PI;
            let (sin, cos) = theta.sin_cos();
            let edge = if ring == 0 { 0.11 * cos.max(0.0) } else { 0.0 };
            let p = shape.world_point(
                center
                    + Vec3::new(
                        r.x * (sin * width + tilt),
                        r.y * (y + edge - tilt * sin * 0.22),
                        r.z * (cos * width + tilt.abs() * 0.10),
                    ),
            );
            let u = (left + (right - left) * (0.5 + theta / PI)).clamp(0.01, 0.99);
            let v = bottom - (y - profile[0].0) / extent * (bottom - top + 0.12);
            rigid_vertex(&mut mesh, p, Vec3::Y, [u, v], 6);
            if ring > 0 && i < SEGMENTS {
                let a = ((ring - 1) * (SEGMENTS + 1) + i) as u32;
                add_quad(
                    &mut mesh,
                    [a, a + 1, a + SEGMENTS as u32 + 2, a + SEGMENTS as u32 + 1],
                );
            }
        }
    }
    let cap = mesh.vertices.len() as u32;
    let y = profile[profile.len() - 1].0;
    rigid_vertex(
        &mut mesh,
        shape.world_point(center + Vec3::Y * (r.y * y)),
        Vec3::Y,
        [0.5, 0.09],
        6,
    );
    let ring = cap - (SEGMENTS as u32 + 1);
    for i in 0..SEGMENTS as u32 {
        mesh.indices.extend([ring + i, ring + i + 1, cap]);
    }
    if brim > 0.0 {
        let start = mesh.vertices.len() as u32;
        for i in 0..=12 {
            let theta = (i as f32 / 12.0 * 2.0 - 1.0) * 1.25;
            let (sin, cos) = theta.sin_cos();
            let extra = brim * cos.max(0.0).powf(0.55);
            for outer in [0.0, 1.0] {
                let y = profile[0].0 + 0.11 * cos - outer * 0.085;
                let p = center
                    + Vec3::new(
                        r.x * sin * (profile[0].1 + outer * extra * 0.42),
                        r.y * y,
                        r.z * cos * (profile[0].1 + outer * extra),
                    );
                rigid_vertex(
                    &mut mesh,
                    shape.world_point(p),
                    Vec3::Y,
                    [0.1 + i as f32 / 56.0, 0.81 + outer * 0.13],
                    6,
                );
            }
            if i < 12 {
                let a = start + i * 2;
                add_quad(&mut mesh, [a, a + 1, a + 3, a + 2]);
            }
        }
    }
    smooth_normals(&mut mesh);
    Some(mesh)
}

pub(crate) fn skirt(shape: &BodyShape, waist: f32, hem: f32) -> SubMesh {
    let mut skirt = mesh("skirt_knee", MaterialSlot::BottomCloth);
    let hip = shape.hip_joint.x + shape.leg_thickness * 0.9;
    for (ring, (y, width, depth, legs)) in [
        (hem, 1.28, 1.23, 0.55),
        (hem + 0.009, 1.25, 1.22, 0.52),
        (shape.hip_y - 0.04, 1.07, 1.11, 0.18),
        (waist, 0.95, 0.92, 0.0),
    ]
    .into_iter()
    .enumerate()
    {
        for i in 0..=24 {
            let a = i as f32 / 24.0 * TAU;
            let (sin, cos) = a.sin_cos();
            let pleat = 1.0 + 0.025 * (8.0 * a).cos() * (1.0 - ring as f32 / 3.0);
            let p = shape.world_point(Vec3::new(
                sin * hip * width * pleat,
                y,
                cos * depth
                    * if cos > 0.0 {
                        shape.torso_front
                    } else {
                        shape.torso_back
                    },
            ));
            skirt.vertices.push(Vertex::new(
                p.to_array(),
                Vec3::Y.to_array(),
                [i as f32 / 24.0, ring as f32 / 3.0],
                [1, 15, 19, 0],
                [
                    1.0 - legs,
                    legs * (0.5 + sin * 0.16),
                    legs * (0.5 - sin * 0.16),
                    0.0,
                ],
            ));
            if ring > 0 && i < 24 {
                let a = ((ring - 1) * 25 + i) as u32;
                add_quad(&mut skirt, [a, a + 1, a + 26, a + 25]);
            }
        }
    }
    smooth_normals(&mut skirt);
    skirt
}

pub(crate) fn accessory(shape: &BodyShape, id: &str, top: Option<&SubMesh>) -> Option<SubMesh> {
    let mut part = mesh(id, MaterialSlot::Accessory);
    let h = shape.height;
    match id {
        "glasses_round" => {
            let eye = shape.eye_half_spacing;
            let r = shape.head_radii.x * 0.34;
            let y = shape.eye_y;
            let z = shape.eye_z + shape.head_radii.z * 0.19;
            for sign in [-1.0, 1.0] {
                let start = part.vertices.len() as u32;
                for i in 0..=16 {
                    let angle = i as f32 / 16.0 * TAU;
                    for radius in [r * 0.88, r] {
                        let p = Vec3::new(
                            sign * eye + angle.cos() * radius,
                            y + angle.sin() * radius * 0.81,
                            z - (sign * angle.cos()).max(0.0) * r * 0.27,
                        );
                        rigid_vertex(&mut part, shape.world_point(p), Vec3::Z, [0.0, 0.0], 6);
                    }
                    if i < 16 {
                        let p = start + i * 2;
                        add_quad(&mut part, [p, p + 1, p + 3, p + 2]);
                    }
                }
            }
            let span = (eye - r * 0.88).max(0.003);
            patch(
                &mut part,
                shape.world_point(Vec3::new(0.0, y + r * 0.13, z + 0.001)),
                Vec3::X * span * h,
                Vec3::Y * r * h * 0.095,
                Vec3::Z,
                6,
            );
        }
        "belt_tactical" => {
            let rx = (shape.hip_joint.x + shape.leg_thickness * 0.78) * 1.03;
            let y = shape.hip_y + 0.04;
            for i in 0..=32 {
                let a = i as f32 / 32.0 * TAU;
                let (sin, cos) = a.sin_cos();
                let depth = if cos >= 0.0 {
                    shape.torso_front * 0.99
                } else {
                    shape.torso_back * 1.18
                };
                for offset in [-0.009, 0.009] {
                    rigid_vertex(
                        &mut part,
                        shape.world_point(Vec3::new(sin * rx, y + offset, cos * depth)),
                        Vec3::new(sin, 0.0, cos),
                        [0.0, 0.0],
                        1,
                    );
                }
                if i < 32 {
                    add_quad(&mut part, [i * 2, i * 2 + 2, i * 2 + 3, i * 2 + 1]);
                }
            }
            patch(
                &mut part,
                shape.world_point(Vec3::new(0.0, y, shape.torso_front * 1.02)),
                Vec3::X * h * 0.017,
                Vec3::Y * h * 0.010,
                Vec3::Z,
                1,
            );
        }
        "epaulettes" => {
            for (side, bone) in [(-1.0, 11), (1.0, 7)] {
                let y = shape.shoulder_y - 0.007;
                patch(
                    &mut part,
                    shape.world_point(Vec3::new(shape.shoulder_x * 0.71 * side, y, 0.0)),
                    Vec3::X * h * 0.022,
                    -Vec3::Z * h * 0.013,
                    Vec3::Y,
                    bone,
                );
            }
        }
        "nametag_plate" => {
            let (center, normal) = uv_surface(top?, Vec2::new(0.36, 0.275))?;
            let x = Vec3::Y.cross(normal).normalize_or_zero();
            patch(
                &mut part,
                center + normal * h * 0.0028,
                x * h * 0.022,
                normal.cross(x) * h * 0.0055,
                normal,
                4,
            );
        }
        _ => return None,
    }
    Some(part)
}

pub(crate) fn badges(params: &HumanParams, meshes: &[SubMesh], height: f32) -> Vec<SubMesh> {
    params
        .decals
        .iter()
        .filter(|layer| {
            layer.visible && layer.asset_id.is_some() && layer.mode == DecalMode::BadgeMesh3D
        })
        .filter_map(|layer| {
            let slot = if layer.target_zone == DecalZone::HatFront {
                MaterialSlot::Hat
            } else {
                MaterialSlot::TopCloth
            };
            meshes
                .iter()
                .filter(|mesh| mesh.material_slot == slot)
                .find_map(|source| badge(layer, source, height))
        })
        .collect()
}

fn badge(layer: &LogoDecal, source: &SubMesh, height: f32) -> Option<SubMesh> {
    let [l, t, r, b] = layer.target_zone.uv_rect();
    let ([cx, cy], [w, h]) = layer.layout(r - l, b - t, 1.0);
    let uv = Vec2::new(l + cx, t + cy);
    let middle = Vec2::new((r + l) * 0.5, (t + b) * 0.5);
    let (center, normal) =
        uv_surface(source, uv).or_else(|| uv_surface(source, uv.lerp(middle, 0.35)))?;
    let right = Vec3::Y.cross(normal).normalize_or_zero();
    if right == Vec3::ZERO {
        return None;
    }
    let up = normal.cross(right);
    let (sin, cos) = layer.rotation_deg.to_radians().sin_cos();
    let bone = match layer.target_zone {
        DecalZone::SleeveLeft => 8,
        DecalZone::SleeveRight => 12,
        DecalZone::HatFront => 6,
        _ => 4,
    };
    let shape = 0.16 * height;
    let x = (right * cos - up * sin) * w * shape;
    let y = (right * sin + up * cos) * h * shape;
    let mut result = mesh(&layer.label, MaterialSlot::Badge3D(layer.id));
    patch(
        &mut result,
        center + normal * height * 0.003,
        x,
        y,
        normal,
        bone,
    );
    let depth = normal * height * 0.002;
    for edge in 0..4 {
        let next = (edge + 1) % 4;
        let [a, b] = [result.vertices[edge], result.vertices[next]];
        let [p, q] = [a, b].map(|v| Vec3::from_array(v.position));
        let side = (q - p).cross(normal).normalize_or_zero();
        let start = result.vertices.len() as u32;
        for (pos, uv) in [(q, b.uv), (p, a.uv), (p - depth, a.uv), (q - depth, b.uv)] {
            rigid_vertex(&mut result, pos, side, uv, bone);
        }
        add_quad(&mut result, [start, start + 1, start + 2, start + 3]);
    }
    Some(result)
}

fn mesh(name: &str, material_slot: MaterialSlot) -> SubMesh {
    SubMesh {
        name: name.to_owned(),
        material_slot,
        vertices: Vec::new(),
        indices: Vec::new(),
    }
}

fn rigid_vertex(mesh: &mut SubMesh, pos: Vec3, normal: Vec3, uv: [f32; 2], bone: u16) {
    mesh.vertices.push(Vertex::new(
        pos.to_array(),
        normal.to_array(),
        uv,
        [bone, 0, 0, 0],
        [1.0, 0.0, 0.0, 0.0],
    ));
}

fn patch(mesh: &mut SubMesh, center: Vec3, x: Vec3, y: Vec3, normal: Vec3, bone: u16) {
    let start = mesh.vertices.len() as u32;
    for (position, uv) in [
        (-x - y, [0.0, 1.0]),
        (x - y, [1.0, 1.0]),
        (x + y, [1.0, 0.0]),
        (-x + y, [0.0, 0.0]),
    ] {
        rigid_vertex(mesh, center + position, normal, uv, bone);
    }
    add_quad(mesh, [start, start + 1, start + 2, start + 3]);
}

fn add_quad(mesh: &mut SubMesh, [a, b, c, d]: [u32; 4]) {
    mesh.indices.extend([a, b, c, a, c, d]);
}

fn smooth_normals(mesh: &mut SubMesh) {
    let positions: Vec<_> = mesh
        .vertices
        .iter()
        .map(|v| Vec3::from_array(v.position))
        .collect();
    let tri = mesh.indices.as_chunks::<3>().0;
    for (vertex, normal) in mesh
        .vertices
        .iter_mut()
        .zip(area_weighted_normals(&positions, tri))
    {
        vertex.normal = normal.to_array();
    }
}
