use std::f32::consts::TAU;

use glam::{FloatExt, Vec2, Vec3};
use hf_core::MaskStyle;
use hf_rig::skeleton::{BONE_HEAD, BONE_NECK};

use crate::normals::{area_weighted_normals, triangulate_quads};
use crate::{MaterialSlot, SubMesh, Vertex};

pub(crate) struct Fit {
    pub eyes: Vec3,
    pub chin: Vec3,
    pub neck: Vec3,
    pub ears: [Ear; 2],
}

pub(crate) struct Ear {
    pub root: Vec3,
    pub rim: [Vec3; 5],
}

pub(crate) fn build(style: MaskStyle, fit: &Fit, skin: &SubMesh) -> Vec<SubMesh> {
    let span = (fit.eyes.y - fit.chin.y).max(0.035);
    let shell: Vec<_> = skin
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|tri| tri.map(|i| Vec3::from_array(skin.vertices[i as usize].position)))
        .filter(|triangle| {
            triangle.iter().any(|p| p.y > fit.neck.y - span * 0.30)
                && triangle.iter().any(|p| p.y < fit.eyes.y)
        })
        .collect();
    match style {
        MaskStyle::Medical => medical(fit, span, &shell),
        MaskStyle::Tactical => vec![tactical(fit, span, &shell)],
    }
}

fn medical(fit: &Fit, span: f32, shell: &[[Vec3; 3]]) -> Vec<SubMesh> {
    const COLUMNS: [f32; 7] = [-1.0, -0.70, -0.34, 0.0, 0.34, 0.70, 1.0];
    // Each pleat gets a raised ridge and a recessed edge.
    const ROWS: [(f32, f32); 8] = [
        (0.0, 0.0),
        (0.22, 0.048),
        (0.29, 0.002),
        (0.47, 0.055),
        (0.54, 0.002),
        (0.72, 0.046),
        (0.79, 0.002),
        (1.0, 0.0),
    ];
    let center = fit.eyes.x;
    let width = (fit.ears[0].root.x - fit.ears[1].root.x).abs() * 0.44;
    let front_z =
        |x, y| surface(shell, Vec3::new(x, y, fit.neck.z), Vec3::Z).map(|d| fit.neck.z + d);
    let peak = [0.27, 0.34, 0.41]
        .into_iter()
        .filter_map(|drop| front_z(center, fit.eyes.y - drop * span))
        .fold(fit.eyes.z, f32::max);
    let mut points = Vec::new();
    for (row, pleat) in ROWS {
        for column in COLUMNS {
            let edge = column.abs();
            let x = center + column * width * (1.0 - 0.10 * row);
            let top = fit.eyes.y - span * (0.25 + 0.16 * edge);
            let bottom = fit.chin.y + span * (-0.015 + 0.19 * edge);
            let y = top.lerp(bottom, row);
            let shape_z = peak - span * (edge * 0.58 + row * 0.17);
            let z = front_z(x, y).unwrap_or(shape_z).max(shape_z)
                + span * (0.027 + pleat * (1.0 - 0.85 * edge));
            points.push(Vec3::new(x, y, z));
        }
    }
    let columns = COLUMNS.len();
    let quads: Vec<_> = (0..ROWS.len() - 1)
        .flat_map(|row| {
            (0..columns - 1).map(move |col| {
                let a = (row * columns + col) as u32;
                [a, a + columns as u32, a + columns as u32 + 1, a + 1]
            })
        })
        .collect();

    clear_skin(&mut points, &quads, shell, |_| Vec3::Z, span * 0.013);

    let mut straps = Vec::new();
    let mut strap_quads = Vec::new();
    for (column, ear) in [columns - 1, 0].into_iter().zip(&fit.ears) {
        let top = points[column];
        let bottom = points[(ROWS.len() - 1) * columns + column];
        let side = (ear.root.x - center).signum();
        let [upper, upper_rear, rear, lower_rear, lobe] = ear.rim;
        // Tuck the return path inward, between the helix and the scalp.
        let path = [
            top,
            upper + span * Vec3::new(-side * 0.032, 0.021, 0.007),
            upper_rear + span * Vec3::new(-side * 0.075, 0.016, -0.024),
            rear + span * Vec3::new(-side * 0.085, 0.006, -0.039),
            lower_rear + span * Vec3::new(-side * 0.042, -0.008, -0.026),
            lobe + span * Vec3::new(-side * 0.010, -0.020, 0.000),
            bottom,
        ];
        for (i, p) in path.into_iter().enumerate() {
            let tangent = path[(i + 1).min(path.len() - 1)] - path[i.saturating_sub(1)];
            let half_width = Vec3::X.cross(tangent).normalize_or_zero() * (span * 0.010);
            let a = straps.len() as u32;
            straps.extend([p - half_width, p + half_width]);
            if i + 1 < path.len() {
                strap_quads.push([a, a + 1, a + 3, a + 2]);
            }
        }
    }
    vec![
        mesh(
            "Medical Mask",
            MaterialSlot::MaskCloth(MaskStyle::Medical),
            points,
            &quads,
            |_| 1.0,
        ),
        mesh(
            "Mask Ear Loops",
            MaterialSlot::MaskElastic,
            straps,
            &strap_quads,
            |_| 1.0,
        ),
    ]
}

fn tactical(fit: &Fit, span: f32, shell: &[[Vec3; 3]]) -> SubMesh {
    const SIDES: usize = 16;
    let top = fit.eyes.y - span * 0.285;
    let bottom = fit.neck.y - span * 0.09;
    let rows = [
        (top, 1.0, 0.014),
        (fit.eyes.y - span * 0.40, 0.76, 0.041),
        (fit.chin.y + span * 0.30, 0.43, 0.027),
        (fit.chin.y + span * 0.02, 0.26, 0.047),
        (bottom.lerp(fit.chin.y, 0.62), 0.08, 0.029),
        (bottom.lerp(fit.chin.y, 0.28), 0.0, 0.056),
        (bottom, 0.0, 0.027),
    ];
    let mut points = Vec::new();
    let mut quads = Vec::new();
    let outward = |i: usize| {
        let (sin, cos) = (TAU * (i % SIDES) as f32 / SIDES as f32).sin_cos();
        Vec3::new(sin, 0.0, cos)
    };
    for (row, (y, drape, fold)) in rows.into_iter().enumerate() {
        for i in 0..SIDES {
            let direction = outward(i);
            let y = y - span * drape * (0.19 * direction.x.abs() + 0.24 * (-direction.z).max(0.0));
            let head =
                ((y - fit.neck.y) / (fit.chin.y - fit.neck.y).max(span * 0.5)).clamp(0.0, 1.0);
            let origin = Vec3::new(fit.eyes.x, y, fit.neck.z + span * (0.12 + 0.41 * head));
            let radius = surface(shell, origin, direction).unwrap_or(span * 0.40);
            let cloth = fold * (0.8 + 0.2 * (direction.x * 3.0 + row as f32).cos());
            points.push(origin + direction * (radius * 1.04 + span * (0.024 + cloth)));
            if row + 1 < rows.len() {
                let a = (row * SIDES + i) as u32;
                let b = (row * SIDES + (i + 1) % SIDES) as u32;
                quads.push([a, a + SIDES as u32, b + SIDES as u32, b]);
            }
        }
    }
    clear_skin(&mut points, &quads, shell, outward, span * 0.023);
    let transition = (fit.chin.y - bottom).max(span * 0.4);
    mesh(
        "Tactical Mask",
        MaterialSlot::MaskCloth(MaskStyle::Tactical),
        points,
        &quads,
        |y| ((y - bottom) / transition).clamp(0.0, 1.0),
    )
}

// Push broad panels outward where a skin vertex rises between their fitted corners.
fn clear_skin(
    points: &mut [Vec3],
    quads: &[[u32; 4]],
    shell: &[[Vec3; 3]],
    outward: impl Fn(usize) -> Vec3,
    margin: f32,
) {
    let mut lift = vec![0.0_f32; points.len()];
    for tri in triangulate_quads(quads) {
        let directions = tri.map(|i| outward(i as usize));
        let depth = (directions[0] + directions[1] + directions[2]).normalize();
        let right = Vec3::Y.cross(depth);
        let project = |p: Vec3| Vec3::new(p.dot(right), p.y, p.dot(depth));
        let [a, b, c] = tri.map(|i| project(points[i as usize]));
        let ab = (b - a).truncate();
        let ac = (c - a).truncate();
        let area = ab.perp_dot(ac);
        if area.abs() < 1e-9 {
            continue;
        }
        let min = a.min(b).min(c);
        let max = a.max(b).max(c);
        let mut needed = 0.0_f32;
        for &skin in shell.iter().flatten() {
            if skin.y < min.y || skin.y > max.y {
                continue;
            }
            let p = project(skin);
            if p.x < min.x || p.x > max.x || p.z < min.z - margin {
                continue;
            }
            let ap = (p - a).truncate();
            let u = ap.perp_dot(ac) / area;
            let v = ab.perp_dot(ap) / area;
            if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
                let depth_at_skin = a.z + u * (b.z - a.z) + v * (c.z - a.z);
                needed = needed.max(p.z + margin - depth_at_skin);
            }
        }
        for (i, direction) in tri.into_iter().zip(directions) {
            lift[i as usize] = lift[i as usize].max(needed / depth.dot(direction));
        }
    }
    for (i, (point, lift)) in points.iter_mut().zip(lift).enumerate() {
        *point += outward(i) * lift;
    }
}

// Furthest skin intersection along the fitting ray, including overhangs.
fn surface(shell: &[[Vec3; 3]], origin: Vec3, direction: Vec3) -> Option<f32> {
    shell
        .iter()
        .filter_map(|&[a, b, c]| {
            let ab = b - a;
            let ac = c - a;
            let h = direction.cross(ac);
            let det = ab.dot(h);
            if det.abs() < 1e-9 {
                return None;
            }
            let s = origin - a;
            let u = s.dot(h) / det;
            let q = s.cross(ab);
            let v = direction.dot(q) / det;
            let d = ac.dot(q) / det;
            (u >= -1e-5 && v >= -1e-5 && u + v <= 1.0 + 1e-5 && d > 0.0).then_some(d)
        })
        .reduce(f32::max)
}

fn mesh(
    name: &str,
    material_slot: MaterialSlot,
    points: Vec<Vec3>,
    quads: &[[u32; 4]],
    head_weight: impl Fn(f32) -> f32,
) -> SubMesh {
    let triangles = triangulate_quads(quads);
    let normals = area_weighted_normals(&points, &triangles);
    let vertices = points
        .into_iter()
        .zip(normals)
        .map(|(p, n)| {
            let head = head_weight(p.y);
            Vertex::new(
                p.to_array(),
                n.to_array(),
                Vec2::ZERO.to_array(),
                [BONE_HEAD as u16, BONE_NECK as u16, 0, 0],
                [head, 1.0 - head, 0.0, 0.0],
            )
        })
        .collect();
    SubMesh {
        name: name.to_owned(),
        material_slot,
        vertices,
        indices: triangles.into_iter().flatten().collect(),
    }
}
