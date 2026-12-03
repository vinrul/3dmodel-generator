use glam::Vec3;

/// Splits each quad on its first diagonal.
#[must_use]
pub fn triangulate_quads(quads: &[[u32; 4]]) -> Vec<[u32; 3]> {
    let mut triangles = Vec::with_capacity(quads.len() * 2);
    for quad in quads {
        triangles.push([quad[0], quad[1], quad[2]]);
        triangles.push([quad[0], quad[2], quad[3]]);
    }
    triangles
}

/// Computes area-weighted smooth vertex normals.
///
/// Triangle cross products are accumulated without normalization, so larger
/// faces contribute proportionally more. Degenerate normals fall back to `+Y`
/// rather than producing NaN.
#[must_use]
pub fn area_weighted_normals(positions: &[Vec3], triangles: &[[u32; 3]]) -> Vec<Vec3> {
    let mut normals = vec![Vec3::ZERO; positions.len()];
    for triangle in triangles {
        let a = positions[triangle[0] as usize];
        let b = positions[triangle[1] as usize];
        let c = positions[triangle[2] as usize];
        let normal = (b - a).cross(c - a);
        if normal.is_finite() {
            normals[triangle[0] as usize] += normal;
            normals[triangle[1] as usize] += normal;
            normals[triangle[2] as usize] += normal;
        }
    }

    for normal in &mut normals {
        *normal = if normal.length_squared() > 1.0e-12 {
            normal.normalize()
        } else {
            Vec3::Y
        };
    }
    normals
}

/// Smooths positions with Taubin λ/μ passes, which round the cage without
/// collapsing its volume the way plain Laplacian smoothing does.
pub fn taubin_smooth(positions: &mut [Vec3], quads: &[[u32; 4]], iterations: usize) {
    for _ in 0..iterations {
        laplacian_pass(positions, quads, 0.50);
        laplacian_pass(positions, quads, -0.53);
    }
}

fn laplacian_pass(positions: &mut [Vec3], quads: &[[u32; 4]], factor: f32) {
    if positions.is_empty() || quads.is_empty() {
        return;
    }
    let mut sums = vec![Vec3::ZERO; positions.len()];
    let mut counts = vec![0_u32; positions.len()];
    for quad in quads {
        for corner in 0..4 {
            let a = quad[corner] as usize;
            let b = quad[(corner + 1) % 4] as usize;
            sums[a] += positions[b];
            counts[a] += 1;
            sums[b] += positions[a];
            counts[b] += 1;
        }
    }
    for (index, position) in positions.iter_mut().enumerate() {
        if counts[index] > 0 {
            let average = sums[index] / counts[index] as f32;
            *position += (average - *position) * factor;
        }
    }
}

/// Smooths positions with one Taubin-style relaxation pass.
///
/// Catmull-Clark already removes the voxel staircase; this optional pass is
/// used for secondary conforming shells such as hair where a lighter touch is
/// preferable to another subdivision level.
pub fn relax_positions(positions: &mut [Vec3], quads: &[[u32; 4]], strength: f32) {
    if positions.is_empty() || quads.is_empty() {
        return;
    }
    let mut accumulator = vec![Vec3::ZERO; positions.len()];
    let mut counts = vec![0_u32; positions.len()];

    for quad in quads {
        for corner in 0..4 {
            let a = quad[corner] as usize;
            let b = quad[(corner + 1) % 4] as usize;
            accumulator[a] += positions[b];
            counts[a] += 1;
            accumulator[b] += positions[a];
            counts[b] += 1;
        }
    }

    for (index, position) in positions.iter_mut().enumerate() {
        let count = counts[index];
        if count > 0 {
            let average = accumulator[index] / count as f32;
            *position += (average - *position) * strength.clamp(0.0, 1.0);
        }
    }
}
