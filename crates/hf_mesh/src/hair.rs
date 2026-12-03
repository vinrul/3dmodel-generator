use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use glam::Vec3;
use hf_core::HumanParams;

use crate::human_body::{BodyBuild, BodyShape};
use crate::quad_mesh::QuadMesh;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Special {
    None,
    Ponytail,
    Bun,
    Hijab,
}

#[derive(Debug, Clone, Copy)]
struct HairStyle {
    cap_offset: f32,
    strand_count: usize,
    segments: usize,
    length: f32,
    width: f32,
    curl: f32,
    back_bias: f32,
    side_bias: f32,
    special: Special,
}

fn hair_style(style: &str) -> HairStyle {
    match style {
        "buzz_military" => HairStyle {
            cap_offset: 0.0022,
            strand_count: 0,
            segments: 3,
            length: 0.020,
            width: 0.009,
            curl: 0.0,
            back_bias: 0.0,
            side_bias: 0.0,
            special: Special::None,
        },
        "short_neat" => HairStyle {
            cap_offset: 0.0052,
            strand_count: 10,
            segments: 4,
            length: 0.016,
            width: 0.009,
            curl: 0.02,
            back_bias: -0.05,
            side_bias: 0.0,
            special: Special::None,
        },
        "side_part" => HairStyle {
            cap_offset: 0.0050,
            strand_count: 17,
            segments: 5,
            length: 0.055,
            width: 0.014,
            curl: 0.12,
            back_bias: -0.04,
            side_bias: 0.24,
            special: Special::None,
        },
        "straight_short" => HairStyle {
            cap_offset: 0.0045,
            strand_count: 16,
            segments: 5,
            length: 0.050,
            width: 0.013,
            curl: 0.0,
            back_bias: -0.06,
            side_bias: 0.0,
            special: Special::None,
        },
        "straight_long_gondrong" => HairStyle {
            cap_offset: 0.0055,
            strand_count: 20,
            segments: 8,
            length: 0.185,
            width: 0.017,
            curl: 0.05,
            back_bias: -0.18,
            side_bias: 0.0,
            special: Special::None,
        },
        "wavy_ikal" => HairStyle {
            cap_offset: 0.0060,
            strand_count: 19,
            segments: 8,
            length: 0.115,
            width: 0.016,
            curl: 0.55,
            back_bias: -0.10,
            side_bias: 0.0,
            special: Special::None,
        },
        "braid" | "curly_keriting" => HairStyle {
            cap_offset: 0.0075,
            strand_count: 23,
            segments: 8,
            length: 0.090,
            width: 0.015,
            curl: 0.95,
            back_bias: -0.05,
            side_bias: 0.0,
            special: Special::None,
        },
        "curly_afro" => HairStyle {
            cap_offset: 0.0140,
            strand_count: 30,
            segments: 7,
            length: 0.062,
            width: 0.017,
            curl: 1.0,
            back_bias: 0.0,
            side_bias: 0.0,
            special: Special::None,
        },
        "bob" => HairStyle {
            cap_offset: 0.0052,
            strand_count: 18,
            segments: 7,
            length: 0.100,
            width: 0.017,
            curl: 0.08,
            back_bias: -0.08,
            side_bias: 0.0,
            special: Special::None,
        },
        "ponytail" => HairStyle {
            cap_offset: 0.0048,
            strand_count: 13,
            segments: 4,
            length: 0.040,
            width: 0.013,
            curl: 0.05,
            back_bias: -0.04,
            side_bias: 0.0,
            special: Special::Ponytail,
        },
        "bun" | "sangul" => HairStyle {
            cap_offset: 0.0048,
            strand_count: 13,
            segments: 4,
            length: 0.045,
            width: 0.013,
            curl: 0.05,
            back_bias: -0.04,
            side_bias: 0.0,
            special: Special::Bun,
        },
        "hijab" => HairStyle {
            cap_offset: 0.0100,
            strand_count: 0,
            segments: 0,
            length: 0.0,
            width: 0.0,
            curl: 0.0,
            back_bias: 0.0,
            side_bias: 0.0,
            special: Special::Hijab,
        },
        _ => HairStyle {
            cap_offset: 0.0045,
            strand_count: 14,
            segments: 4,
            length: 0.040,
            width: 0.013,
            curl: 0.0,
            back_bias: 0.0,
            side_bias: 0.0,
            special: Special::None,
        },
    }
}

/// Builds the complete conforming hair shell and its tapered 3D ribbons.
pub(crate) fn build_hair_quads(build: &BodyBuild, params: &HumanParams) -> Option<QuadMesh> {
    let style_name = params.hair.style_preset.as_str();
    if style_name.is_empty() || style_name == "bald" {
        return None;
    }
    let style = hair_style(style_name);
    let shape = build.shape();
    let height = shape.height.max(0.2);
    let volume = params.hair.hair_volume.clamp(0.5, 1.5);
    let length_mul = params.hair.hair_length.clamp(0.5, 1.5);
    let curl = (style.curl + params.hair.curl_intensity.clamp(0.0, 1.0) * 0.85).clamp(0.0, 1.6);

    let mut mesh = QuadMesh::new(Vec::new(), Vec::new());
    if style.special == Special::Hijab {
        add_hijab(&mut mesh, build, volume, length_mul);
        return Some(mesh);
    }

    let (mut cap, roots) = build_cap(build, style_name, style, volume);
    merge(&mut mesh, &mut cap);

    if style.strand_count > 0 && !roots.is_empty() {
        let strand_count = (style.strand_count as f32 * (0.75 + 0.5 * volume) / 1.6)
            .round()
            .max(4.0) as usize;
        let stride = (roots.len() / strand_count.max(1)).max(1);
        for (index, root) in roots.iter().enumerate().step_by(stride).take(strand_count) {
            add_strand(
                &mut mesh,
                StrandContext {
                    build,
                    height,
                    volume,
                    length_mul,
                    curl,
                },
                *root,
                style,
                index,
            );
        }
    }

    match style.special {
        Special::Ponytail => add_ponytail(&mut mesh, build, volume, length_mul),
        Special::Bun => add_bun(&mut mesh, build, volume),
        _ => {}
    }

    if mesh.quads.is_empty() {
        None
    } else {
        Some(mesh)
    }
}

/// Builds facial hair as conforming shells and small contour ribbons.
pub(crate) fn build_facial_hair_quads(build: &BodyBuild, params: &HumanParams) -> Option<QuadMesh> {
    let mode = params.hair.facial_hair_preset.as_str();
    if mode.is_empty() || mode == "none" {
        return None;
    }
    let shape = build.shape();
    let height = shape.height;
    let mut mesh = QuadMesh::new(Vec::new(), Vec::new());

    match mode {
        "stubble" => {
            let mut patch = face_shell(build, 0.0010 * height, |local| {
                lower_face(shape, local, 0.004) && (local.x.abs() > shape.head_radii.x * 0.10)
            });
            merge(&mut mesh, &mut patch);
        }
        "mustache" => add_mustache(&mut mesh, build),
        "goatee" => {
            let mut patch = face_shell(build, 0.0014 * height, |local| {
                lower_face(shape, local, -0.006)
                    && local.y < shape.mouth_y - shape.head_center.y
                    && local.x.abs() < shape.head_radii.x * 0.55
            });
            merge(&mut mesh, &mut patch);
            add_mustache(&mut mesh, build);
        }
        "full_beard" => {
            let mut patch = face_shell(build, 0.0018 * height, |local| {
                lower_face(shape, local, 0.014)
                    || (local.y > shape.chin_y - shape.head_center.y - 0.012
                        && local.y < shape.mouth_y - shape.head_center.y
                        && local.z > -shape.head_radii.z * 0.12
                        && local.x.abs() < shape.head_radii.x * 0.92)
            });
            merge(&mut mesh, &mut patch);
            add_mustache(&mut mesh, build);
            add_beard_chin(&mut mesh, build);
        }
        _ => {}
    }

    if mesh.quads.is_empty() {
        None
    } else {
        Some(mesh)
    }
}

fn lower_face(shape: &BodyShape, local: Vec3, margin: f32) -> bool {
    let front = local.z > shape.head_radii.z * 0.28;
    let below_mouth = local.y < shape.mouth_y - shape.head_center.y + margin;
    let above_chin = local.y > shape.chin_y - shape.head_center.y - 0.012;
    front && below_mouth && above_chin
}

fn face_shell<F>(build: &BodyBuild, offset: f32, include: F) -> QuadMesh
where
    F: Fn(Vec3) -> bool,
{
    let shape = build.shape();
    let height = shape.height.max(0.2);
    let head_center = build.world(shape.head_center);
    let mut mapping: HashMap<u32, u32> = HashMap::new();
    let mut positions = Vec::new();
    let mut quads = Vec::new();

    for quad in &build.mesh.quads {
        let mut selected = true;
        for corner in quad {
            let position = build.mesh.positions[*corner as usize];
            let mut local = position / height;
            local.z -= shape.slouch_offset(local.y);
            let local = local - shape.head_center;
            if !include(local) {
                selected = false;
            }
        }
        if !selected {
            continue;
        }
        let mut hair_quad = [0_u32; 4];
        for (slot, corner) in quad.iter().enumerate() {
            let index = *mapping.entry(*corner).or_insert_with(|| {
                let position = build.mesh.positions[*corner as usize];
                let direction = (position - head_center).normalize_or_zero();
                let next = positions.len() as u32;
                positions.push(position + direction * offset);
                next
            });
            hair_quad[slot] = index;
        }
        quads.push(hair_quad);
    }
    QuadMesh::new(positions, quads)
}

fn build_cap(
    build: &BodyBuild,
    style_name: &str,
    style: HairStyle,
    volume: f32,
) -> (QuadMesh, Vec<Vec3>) {
    let shape = build.shape();
    let height = shape.height.max(0.2);
    let head_center = build.world(shape.head_center);
    let head_y = shape.head_radii.y * height;
    let head_z = shape.head_radii.z * height;
    let rings = 6_u32;
    let segments = 24_u32;
    let top_y = head_center.y + head_y * 0.94;
    let bottom_factor = match style_name {
        "buzz_military" => 0.10,
        "short_neat" => 0.16,
        "side_part" | "straight_short" => 0.18,
        "curly_afro" => 0.22,
        "ponytail" | "bun" | "sangul" => 0.18,
        "bob" | "straight_long_gondrong" | "wavy_ikal" | "curly_keriting" => 0.43,
        _ => 0.20,
    };
    let bottom_y = head_center.y - head_y * bottom_factor;
    let front_hairline = build.world(Vec3::new(0.0, shape.brow_y, 0.0)).y
        + match style_name {
            "buzz_military" => head_y * 0.20,
            "bob" | "straight_long_gondrong" | "wavy_ikal" | "curly_keriting" => -head_y * 0.02,
            "side_part" => head_y * 0.06,
            _ => head_y * 0.12,
        };
    let offset = style.cap_offset * height * (0.82 + 0.30 * volume);
    let mut positions = Vec::new();

    for ring in 0..=rings {
        let t = ring as f32 / rings as f32;
        for segment in 0..segments {
            let angle = segment as f32 / segments as f32 * TAU;
            let (sin, cos) = angle.sin_cos();
            let blend = ((cos + 0.52) / 1.17).clamp(0.0, 1.0);
            let blend = blend * blend * (3.0 - 2.0 * blend);
            let temple = head_y * 0.10 * sin.powi(2) * blend;
            let part = if style_name == "side_part" {
                -head_y * sin * 0.12
            } else {
                0.0
            };
            let hairline = bottom_y + (front_hairline - bottom_y) * blend + temple + part;
            let local_y = top_y + (hairline - top_y) * t - head_center.y;
            let norm = local_y / head_y.max(1.0e-4);
            let radial = (1.0 - norm * norm).max(0.0).sqrt();
            let outward = Vec3::new(sin * radial, norm, cos * radial);
            let crown_shift = -head_z * 0.05 * norm.max(0.0);
            let sweep = 1.0 + 0.22 * (3.0 * angle + 2.4 * t).cos() * (1.0 - t);
            let position = build.world(
                shape.head_center
                    + Vec3::new(
                        sin * radial * shape.head_radii.x * 1.03,
                        local_y / height,
                        (cos * radial * head_z * 1.05 + crown_shift) / height,
                    ),
            ) + outward * (offset * sweep);
            positions.push(position);
        }
    }

    let mut quads = Vec::new();
    let crown = positions.len() as u32;
    positions.push(
        build.world(
            shape.head_center + Vec3::new(0.0, shape.head_radii.y, -shape.head_radii.z * 0.05),
        ) + Vec3::Y * offset,
    );
    for segment in (0..segments).step_by(2) {
        quads.push([segment, segment + 1, (segment + 2) % segments, crown]);
    }
    for ring in 0..rings {
        for segment in 0..segments {
            let a = ring * segments + segment;
            let b = ring * segments + (segment + 1) % segments;
            quads.push([a, a + segments, b + segments, b]);
        }
    }

    let mut roots = Vec::new();
    for ring in 3..=rings {
        for segment in (0..segments).step_by(2) {
            let position = positions[(ring * segments + segment) as usize];
            let front_limit = if style_name == "short_neat" {
                -0.25
            } else {
                0.22
            };
            if position.z - head_center.z <= head_z * front_limit {
                roots.push(position);
            }
        }
    }
    (QuadMesh::new(positions, quads), roots)
}

struct StrandContext<'a> {
    build: &'a BodyBuild,
    height: f32,
    volume: f32,
    length_mul: f32,
    curl: f32,
}

fn add_strand(
    mesh: &mut QuadMesh,
    context: StrandContext<'_>,
    root: Vec3,
    style: HairStyle,
    index: usize,
) {
    let build = context.build;
    let height = context.height;
    let volume = context.volume;
    let length_mul = context.length_mul;
    let curl = context.curl;
    let shape = build.shape();
    let head_center = build.world(shape.head_center);
    let outward = (root - head_center).normalize_or_zero();
    let outward = if outward.length_squared() > 0.5 {
        outward
    } else {
        Vec3::Y
    };
    let phase = index as f32 * 2.399_963_1;
    let length = style.length
        * height
        * length_mul
        * (0.82 + 0.28 * (phase.sin() * 0.5 + 0.5))
        * (0.90 + 0.10 * volume);
    let width = style.width * height * (0.86 + 0.22 * volume);
    let direction = match style.special {
        Special::Ponytail | Special::Bun => {
            Vec3::new(outward.x * 0.35, -0.85, outward.z * 0.42 - 0.12)
        }
        _ => Vec3::new(
            outward.x * (0.60 + style.side_bias)
                + style.side_bias * 0.45
                + if style.side_bias.abs() > 0.01 {
                    phase.sin() * 0.08
                } else {
                    0.0
                },
            -0.92,
            outward.z * 0.55 + style.back_bias,
        ),
    }
    .normalize_or_zero();
    let direction = if direction.length_squared() > 0.5 {
        direction
    } else {
        Vec3::NEG_Y
    };
    let mut width_axis = direction.cross(outward).normalize_or_zero();
    if width_axis.length_squared() < 0.5 {
        width_axis = Vec3::X;
    }
    let normal = direction.cross(width_axis).normalize_or_zero();
    let segments = style.segments.max(2);
    let base = mesh.positions.len() as u32;

    for step in 0..=segments {
        let t = step as f32 / segments as f32;
        let taper = 1.0 - 0.62 * t;
        let half = width * taper * 0.5;
        let bulge = (PI * t).sin() * style.cap_offset * height * (0.9 + 0.5 * volume);
        let wave = if curl > 0.02 {
            let amp = height * (0.003 + 0.012 * curl) * (0.35 + 0.65 * t);
            width_axis * ((t * TAU * 2.4 + phase).sin() * amp)
                + normal * ((t * TAU * 1.8 + phase * 1.7).cos() * amp * 0.55)
        } else {
            Vec3::ZERO
        };
        let center =
            root + direction * (length * t) + outward * (bulge + width * (1.0 - t) * 0.25) + wave;
        mesh.positions.push(center - width_axis * half);
        mesh.positions.push(center + width_axis * half);
    }

    for step in 0..segments as u32 {
        let a = base + step * 2;
        mesh.quads.push([a, a + 1, a + 3, a + 2]);
    }
}

fn add_ponytail(mesh: &mut QuadMesh, build: &BodyBuild, volume: f32, length_mul: f32) {
    let shape = build.shape();
    let height = shape.height;
    let head_center = build.world(shape.head_center);
    let gather = head_center
        + Vec3::new(
            0.0,
            shape.head_radii.y * height * 0.22,
            -shape.head_radii.z * height * 0.95,
        );
    let spread = 0.013 * height;
    for index in 0..7 {
        let angle = index as f32 / 7.0 * TAU;
        let root = gather + Vec3::new(angle.cos() * spread, angle.sin() * spread * 0.55, 0.0);
        let phase = index as f32 * 1.7;
        let direction = Vec3::new(
            angle.cos() * 0.12,
            -0.68 - 0.10 * (phase.sin() * 0.5 + 0.5),
            -0.72,
        )
        .normalize_or_zero();
        let width_axis = Vec3::new(-angle.sin(), 0.0, angle.cos() * 0.3).normalize_or_zero();
        let length = 0.20
            * height
            * length_mul
            * (0.86 + 0.20 * volume)
            * (0.85 + 0.20 * (phase.cos() * 0.5 + 0.5));
        let segments = 7_u32;
        let base = mesh.positions.len() as u32;
        for step in 0..=segments {
            let t = step as f32 / segments as f32;
            let taper = 1.0 - 0.66 * t;
            let half = 0.014 * height * taper * 0.5 * (0.85 + 0.25 * volume);
            let wave = width_axis * ((t * TAU * 1.8 + phase).sin() * 0.006 * height * (0.4 + t));
            let center = root + direction * (length * t) + wave;
            mesh.positions.push(center - width_axis * half);
            mesh.positions.push(center + width_axis * half);
        }
        for step in 0..segments {
            let a = base + step * 2;
            mesh.quads.push([a, a + 1, a + 3, a + 2]);
        }
    }
    // Tie band: a small sculpted ribbon ring around the gather.
    let band_axis = Vec3::new(0.0, -0.7, -0.7).normalize_or_zero();
    let (u, v) = basis(band_axis);
    let band_center = gather + band_axis * (0.024 * height);
    let segments = 10_u32;
    let base = mesh.positions.len() as u32;
    for step in 0..=segments {
        let angle = step as f32 / segments as f32 * TAU;
        let offset = u * angle.cos() + v * angle.sin();
        mesh.positions
            .push(band_center + offset * (0.018 * height) - band_axis * (0.004 * height));
        mesh.positions
            .push(band_center + offset * (0.018 * height) + band_axis * (0.004 * height));
    }
    for step in 0..segments {
        let a = base + step * 2;
        mesh.quads.push([a, a + 1, a + 3, a + 2]);
    }
}

fn add_bun(mesh: &mut QuadMesh, build: &BodyBuild, volume: f32) {
    let shape = build.shape();
    let height = shape.height;
    let head_center = build.world(shape.head_center);
    let center = head_center
        + Vec3::new(
            0.0,
            shape.head_radii.y * height * 0.55,
            -shape.head_radii.z * height * 0.92,
        );
    let segments = 12_u32;
    for layer in 0..3_u32 {
        let radius = (0.020 + 0.008 * layer as f32) * height * (0.85 + 0.20 * volume);
        let width = 0.008 * height;
        let depth = -0.007 * layer as f32 * height;
        let base = mesh.positions.len() as u32;
        for step in 0..=segments {
            let angle = step as f32 / segments as f32 * TAU;
            let dir = Vec3::new(angle.cos(), angle.sin() * 0.72, 0.0);
            mesh.positions.push(center + dir * radius + Vec3::Z * depth);
            mesh.positions
                .push(center + dir * (radius + width) + Vec3::Z * (depth + 0.002 * height));
        }
        for step in 0..segments {
            let a = base + step * 2;
            mesh.quads.push([a, a + 1, a + 3, a + 2]);
        }
    }
}

fn add_hijab(mesh: &mut QuadMesh, build: &BodyBuild, volume: f32, length_mul: f32) {
    let shape = build.shape();
    let height = shape.height;
    let head_center = build.world(shape.head_center);
    let head_x = shape.head_radii.x * height;
    let head_y = shape.head_radii.y * height;
    let head_z = shape.head_radii.z * height;
    let rings = 7_u32;
    let segments = 18_u32;
    let bottom_y = build.world(Vec3::new(0.0, shape.shoulder_y - 0.04, 0.0)).y;
    let top_y = head_center.y + head_y * 1.04;
    let bulge = 0.008 * height * (0.8 + 0.4 * volume);

    let mut grid = vec![u32::MAX; ((rings + 1) * (segments + 1)) as usize];
    for ring in 0..=rings {
        let t = ring as f32 / rings as f32;
        let y = top_y + (bottom_y - top_y) * t;
        let head_t = ((y - (head_center.y - head_y)) / (2.0 * head_y)).clamp(0.0, 1.0);
        let flare = if y < head_center.y - head_y * 0.7 {
            1.0 + (head_center.y - head_y * 0.7 - y) / (head_y * 2.2)
        } else {
            1.0
        };
        let radius_x = head_x * (1.02 + 0.22 * head_t) * flare + bulge;
        let radius_z = head_z * (1.02 + 0.22 * head_t) * flare + bulge;
        for segment in 0..=segments {
            let angle = segment as f32 / segments as f32 * TAU;
            let sin = angle.sin();
            let cos = angle.cos();
            let front = cos > 0.0;
            let face_window = front
                && (angle.abs() < 0.78 || (angle - TAU).abs() < 0.78)
                && y < build.world(Vec3::new(0.0, shape.brow_y, 0.0)).y
                && y > build.world(Vec3::new(0.0, shape.chin_y, 0.0)).y - height * 0.06;
            if face_window {
                continue;
            }
            let cloth_y = y + (head_center.y - y).min(0.0) * 0.10 * length_mul;
            grid[(ring * (segments + 1) + segment) as usize] = mesh.positions.len() as u32;
            mesh.positions.push(Vec3::new(
                head_center.x + sin * radius_x,
                cloth_y,
                head_center.z + cos * radius_z,
            ));
        }
    }

    for ring in 0..rings {
        for segment in 0..segments {
            let a = grid[(ring * (segments + 1) + segment) as usize];
            let b = grid[(ring * (segments + 1) + segment + 1) as usize];
            let c = grid[((ring + 1) * (segments + 1) + segment + 1) as usize];
            let d = grid[((ring + 1) * (segments + 1) + segment) as usize];
            if a != u32::MAX && b != u32::MAX && c != u32::MAX && d != u32::MAX {
                mesh.quads.push([a, b, c, d]);
            }
        }
    }
}

fn add_mustache(mesh: &mut QuadMesh, build: &BodyBuild) {
    let shape = build.shape();
    let height = shape.height;
    for side in [-1.0_f32, 1.0] {
        let target = build.world(Vec3::new(
            shape.head_radii.x * 0.16 * side,
            shape.mouth_y + shape.head_radii.y * 0.10,
            shape.eye_z,
        ));
        let center = nearest_vertex(&build.mesh, target).unwrap_or(target);
        let head_center = build.world(shape.head_center);
        let normal = (center - head_center).normalize_or_zero();
        let normal = if normal.length_squared() > 0.5 {
            normal
        } else {
            Vec3::Z
        };
        let (right, up) = basis(normal);
        let width = shape.head_radii.x * height * 0.34;
        let thickness = shape.head_radii.y * height * 0.020;
        let columns = 4_u32;
        let base = mesh.positions.len() as u32;
        for row in 0..2 {
            for column in 0..=columns {
                let t = column as f32 / columns as f32;
                let x = (t - 0.5) * width * side;
                let curl = (1.0 - (2.0 * t - 1.0).powi(2)) * thickness * 0.9;
                let y = (row as f32 - 0.5) * thickness + curl - t * thickness * 0.35;
                mesh.positions
                    .push(center + normal * (0.0020 * height) + right * x + up * y);
            }
        }
        for column in 0..columns {
            let a = base + column;
            mesh.quads
                .push([a, a + 1, columns + a + 2, columns + a + 1]);
        }
    }
}

fn add_beard_chin(mesh: &mut QuadMesh, build: &BodyBuild) {
    let shape = build.shape();
    let height = shape.height;
    let target = build.world(Vec3::new(0.0, shape.chin_y + 0.008, shape.nose_base_z));
    let center = nearest_vertex(&build.mesh, target).unwrap_or(target);
    let head_center = build.world(shape.head_center);
    let normal = (center - head_center).normalize_or_zero();
    let normal = if normal.length_squared() > 0.5 {
        normal
    } else {
        Vec3::Z
    };
    let (right, up) = basis(normal);
    let width = shape.head_radii.x * height * 0.52;
    let columns = 5_u32;
    let rows = 3_u32;
    let base = mesh.positions.len() as u32;
    for row in 0..=rows {
        let t = row as f32 / rows as f32;
        let grow = t * 0.035 * height;
        for column in 0..=columns {
            let u = column as f32 / columns as f32 - 0.5;
            let taper = 1.0 - u.abs() * 1.2;
            let x = u * width * (1.0 - t * 0.22);
            let y = -t * shape.head_radii.y * height * 0.34 + grow * taper;
            mesh.positions
                .push(center + normal * (0.0018 * height + grow * 0.40) + right * x + up * y);
        }
    }
    for row in 0..rows {
        for column in 0..columns {
            let a = base + row * (columns + 1) + column;
            mesh.quads
                .push([a, a + 1, a + columns + 2, a + columns + 1]);
        }
    }
}

fn merge(target: &mut QuadMesh, source: &mut QuadMesh) {
    let base = target.positions.len() as u32;
    target.positions.append(&mut source.positions);
    for quad in &source.quads {
        target.quads.push([
            quad[0] + base,
            quad[1] + base,
            quad[2] + base,
            quad[3] + base,
        ]);
    }
}

fn nearest_vertex(mesh: &QuadMesh, target: Vec3) -> Option<Vec3> {
    mesh.positions.iter().copied().min_by(|a, b| {
        a.distance_squared(target)
            .partial_cmp(&b.distance_squared(target))
            .unwrap_or(std::cmp::Ordering::Equal)
    })
}

fn basis(normal: Vec3) -> (Vec3, Vec3) {
    let up_guess = if normal.y.abs() > 0.9 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    let right = up_guess.cross(normal).normalize_or_zero();
    let right = if right.length_squared() > 0.5 {
        right
    } else {
        Vec3::X
    };
    let up = normal.cross(right).normalize_or_zero();
    let up = if up.length_squared() > 0.5 {
        up
    } else {
        Vec3::Y
    };
    (right, up)
}
