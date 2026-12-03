use std::collections::HashMap;

use glam::Vec3;

/// An all-quad control mesh. Every face is a four-vertex polygon.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct QuadMesh {
    pub positions: Vec<Vec3>,
    pub quads: Vec<[u32; 4]>,
}

impl QuadMesh {
    #[must_use]
    pub fn new(positions: Vec<Vec3>, quads: Vec<[u32; 4]>) -> Self {
        Self { positions, quads }
    }

    #[must_use]
    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    #[must_use]
    pub fn quad_count(&self) -> usize {
        self.quads.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.positions.is_empty() || self.quads.is_empty()
    }

    pub fn translate(&mut self, offset: Vec3) {
        for position in &mut self.positions {
            *position += offset;
        }
    }

    /// Welds vertices whose positions are within `epsilon` of each other.
    ///
    /// Useful when importing custom control cages; generated cages already weld
    /// by construction.
    pub fn weld(&mut self, epsilon: f32) {
        if self.positions.is_empty() {
            return;
        }
        let inv_epsilon = 1.0 / epsilon.max(1.0e-6);
        let mut buckets: HashMap<(i64, i64, i64), u32> = HashMap::new();
        let mut remap = Vec::with_capacity(self.positions.len());
        let mut positions = Vec::with_capacity(self.positions.len());

        for position in &self.positions {
            let key = (
                (position.x * inv_epsilon).round() as i64,
                (position.y * inv_epsilon).round() as i64,
                (position.z * inv_epsilon).round() as i64,
            );
            let index = *buckets.entry(key).or_insert_with(|| {
                let index = positions.len() as u32;
                positions.push(*position);
                index
            });
            remap.push(index);
        }

        for quad in &mut self.quads {
            for corner in quad {
                *corner = remap[*corner as usize];
            }
        }
        self.positions = positions;
    }

    /// Removes faces that reference out-of-range vertices.
    pub fn remove_invalid_quads(&mut self) {
        let vertex_count = self.positions.len() as u32;
        self.quads
            .retain(|quad| quad.iter().all(|index| *index < vertex_count));
    }

    #[must_use]
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let first = *self.positions.first()?;
        let mut min = first;
        let mut max = first;
        for position in &self.positions[1..] {
            min = min.min(*position);
            max = max.max(*position);
        }
        Some((min, max))
    }
}

/// Counts connected vertex components over quad edges.
///
/// Used by the anti-robot invariant test to prove the skin surface is one
/// welded mesh rather than a stack of detached primitives.
#[must_use]
pub fn connected_components(mesh: &QuadMesh) -> usize {
    if mesh.positions.is_empty() {
        return 0;
    }

    let mut adjacency = vec![Vec::new(); mesh.positions.len()];
    for quad in &mesh.quads {
        for index in 0..4 {
            let a = quad[index] as usize;
            let b = quad[(index + 1) % 4] as usize;
            if a < adjacency.len() && b < adjacency.len() {
                adjacency[a].push(b);
                adjacency[b].push(a);
            }
        }
    }

    let mut visited = vec![false; mesh.positions.len()];
    let mut components = 0;
    let mut stack = Vec::new();

    for start in 0..mesh.positions.len() {
        if visited[start] {
            continue;
        }
        components += 1;
        visited[start] = true;
        stack.push(start);
        while let Some(vertex) = stack.pop() {
            for &neighbor in &adjacency[vertex] {
                if !visited[neighbor] {
                    visited[neighbor] = true;
                    stack.push(neighbor);
                }
            }
        }
    }
    components
}
