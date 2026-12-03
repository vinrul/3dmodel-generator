use std::collections::HashMap;

use glam::Vec3;

use crate::quad_mesh::QuadMesh;

/// Applies Catmull-Clark subdivision for `levels` iterations.
///
/// Input and output are all-quad meshes. One level is used for the low-poly
/// organic preview; the face and vertex ordering is deterministic so identical
/// parameters always produce bit-identical geometry.
#[must_use]
pub fn catmull_clark_levels(mesh: &QuadMesh, levels: usize) -> QuadMesh {
    let mut result = mesh.clone();
    for _ in 0..levels {
        result = catmull_clark(&result);
    }
    result
}

/// One Catmull-Clark subdivision step.
#[must_use]
pub fn catmull_clark(mesh: &QuadMesh) -> QuadMesh {
    if mesh.positions.is_empty() || mesh.quads.is_empty() {
        return mesh.clone();
    }

    let original_vertices = mesh.positions.len();
    let face_count = mesh.quads.len();

    let mut face_points = Vec::with_capacity(face_count);
    for quad in &mesh.quads {
        let sum = quad.iter().fold(Vec3::ZERO, |acc, index| {
            acc + mesh.positions[*index as usize]
        });
        face_points.push(sum / 4.0);
    }

    let mut edge_faces: Vec<((u32, u32), Vec<usize>)> = Vec::new();
    let mut edge_lookup: HashMap<(u32, u32), usize> = HashMap::new();
    let mut vertex_faces: Vec<Vec<usize>> = vec![Vec::new(); original_vertices];
    let mut vertex_edges: Vec<Vec<usize>> = vec![Vec::new(); original_vertices];

    for (face_index, quad) in mesh.quads.iter().enumerate() {
        for corner in 0..4 {
            let vertex = quad[corner] as usize;
            if !vertex_faces[vertex].contains(&face_index) {
                vertex_faces[vertex].push(face_index);
            }

            let next = quad[(corner + 1) % 4];
            let key = edge_key(quad[corner], next);
            let edge_index = if let Some(index) = edge_lookup.get(&key) {
                let index = *index;
                edge_faces[index].1.push(face_index);
                index
            } else {
                let index = edge_faces.len();
                edge_faces.push((key, vec![face_index]));
                edge_lookup.insert(key, index);
                index
            };

            let a = key.0 as usize;
            let b = key.1 as usize;
            if !vertex_edges[a].contains(&edge_index) {
                vertex_edges[a].push(edge_index);
            }
            if !vertex_edges[b].contains(&edge_index) {
                vertex_edges[b].push(edge_index);
            }
        }
    }

    let mut edge_points = Vec::with_capacity(edge_faces.len());
    let mut boundary_edges: Vec<Vec<usize>> = vec![Vec::new(); original_vertices];
    for (edge_index, ((a, b), faces)) in edge_faces.iter().enumerate() {
        let pa = mesh.positions[*a as usize];
        let pb = mesh.positions[*b as usize];
        let midpoint = (pa + pb) * 0.5;

        let point = match faces.len() {
            2 => {
                let f0 = face_points[faces[0]];
                let f1 = face_points[faces[1]];
                (pa + pb + f0 + f1) * 0.25
            }
            1 => {
                boundary_edges[*a as usize].push(edge_index);
                boundary_edges[*b as usize].push(edge_index);
                midpoint
            }
            count if count > 2 => {
                let face_sum = faces.iter().fold(Vec3::ZERO, |acc, face| {
                    acc + face_points[*face]
                });
                (pa + pb + face_sum) / (2.0 + count as f32)
            }
            _ => midpoint,
        };
        edge_points.push(point);
    }

    let mut new_vertices = Vec::with_capacity(original_vertices);
    for (vertex_index, position) in mesh.positions.iter().enumerate() {
        let edges = &vertex_edges[vertex_index];
        let faces = &vertex_faces[vertex_index];

        let boundary = &boundary_edges[vertex_index];
        if boundary.len() == 2 {
            let first = edge_midpoint(&edge_faces, mesh, boundary[0]);
            let second = edge_midpoint(&edge_faces, mesh, boundary[1]);
            new_vertices.push((*position * 6.0 + first + second) / 8.0);
            continue;
        }

        if !boundary.is_empty() || faces.is_empty() || edges.is_empty() {
            new_vertices.push(*position);
            continue;
        }

        let n = edges.len() as f32;
        let face_average = faces.iter().fold(Vec3::ZERO, |acc, face| {
            acc + face_points[*face]
        }) / faces.len() as f32;
        let edge_average = edges
            .iter()
            .fold(Vec3::ZERO, |acc, edge| {
                acc + edge_midpoint(&edge_faces, mesh, *edge)
            })
            / n;

        new_vertices.push((face_average + edge_average * 2.0 + *position * (n - 3.0)) / n);
    }

    let mut positions = Vec::with_capacity(
        original_vertices + face_count + edge_faces.len(),
    );
    positions.extend(new_vertices);

    let face_offset = original_vertices;
    positions.extend(face_points.iter().copied());

    let edge_offset = original_vertices + face_count;
    positions.extend(edge_points.iter().copied());

    let mut quads = Vec::with_capacity(face_count * 4);
    for (face_index, quad) in mesh.quads.iter().enumerate() {
        for corner in 0..4 {
            let current = quad[corner];
            let next = quad[(corner + 1) % 4];
            let previous = quad[(corner + 3) % 4];

            let edge_next = *edge_lookup
                .get(&edge_key(current, next))
                .unwrap_or(&0) as u32;
            let edge_previous = *edge_lookup
                .get(&edge_key(previous, current))
                .unwrap_or(&0) as u32;

            quads.push([
                current,
                edge_offset as u32 + edge_next,
                (face_offset + face_index) as u32,
                edge_offset as u32 + edge_previous,
            ]);
        }
    }

    QuadMesh::new(positions, quads)
}

fn edge_key(a: u32, b: u32) -> (u32, u32) {
    if a < b {
        (a, b)
    } else {
        (b, a)
    }
}

fn edge_midpoint(
    edge_faces: &[((u32, u32), Vec<usize>)],
    mesh: &QuadMesh,
    edge_index: usize,
) -> Vec3 {
    let edge = &edge_faces[edge_index].0;
    (mesh.positions[edge.0 as usize] + mesh.positions[edge.1 as usize]) * 0.5
}
