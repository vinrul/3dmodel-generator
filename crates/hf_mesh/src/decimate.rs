//! UV-, seam-, and boundary-aware Garland–Heckbert QEM half-edge collapse mesh decimator.
//!
//! Half-edge collapse (`u -> v`) always snaps onto an existing vertex `v`, which preserves
//! exact MakeHuman proxy vertex references (`ref_vIdxs`, `ref_weights`, `offsets`), UV islands,
//! and 66-bone Mixamo skinning weights without resampling attributes.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

use glam::{DVec3, Vec3};

use crate::model::{SubMesh, Vertex};

/// Symmetric 4×4 error quadric stored as 10 upper-triangular coefficients.
#[derive(Debug, Clone, Copy, Default)]
struct Quadric {
    a2: f64,
    ab: f64,
    ac: f64,
    ad: f64,
    b2: f64,
    bc: f64,
    bd: f64,
    c2: f64,
    cd: f64,
    d2: f64,
}

impl Quadric {
    fn from_plane(a: f64, b: f64, c: f64, d: f64, weight: f64) -> Self {
        Self {
            a2: a * a * weight,
            ab: a * b * weight,
            ac: a * c * weight,
            ad: a * d * weight,
            b2: b * b * weight,
            bc: b * c * weight,
            bd: b * d * weight,
            c2: c * c * weight,
            cd: c * d * weight,
            d2: d * d * weight,
        }
    }

    fn add_assign(&mut self, other: Self) {
        self.a2 += other.a2;
        self.ab += other.ab;
        self.ac += other.ac;
        self.ad += other.ad;
        self.b2 += other.b2;
        self.bc += other.bc;
        self.bd += other.bd;
        self.c2 += other.c2;
        self.cd += other.cd;
        self.d2 += other.d2;
    }

    fn evaluate(self, p: DVec3) -> f64 {
        let x = p.x;
        let y = p.y;
        let z = p.z;
        let err = self.a2 * x * x
            + 2.0 * self.ab * x * y
            + 2.0 * self.ac * x * z
            + 2.0 * self.ad * x
            + self.b2 * y * y
            + 2.0 * self.bc * y * z
            + 2.0 * self.bd * y
            + self.c2 * z * z
            + 2.0 * self.cd * z
            + self.d2;
        err.max(0.0)
    }
}

#[derive(Debug, Clone, Copy)]
struct CollapseCandidate {
    cost: f64,
    from: u32,
    to: u32,
    ver_from: u32,
    ver_to: u32,
}

impl PartialEq for CollapseCandidate {
    fn eq(&self, other: &Self) -> bool {
        self.cost.to_bits() == other.cost.to_bits()
            && self.from == other.from
            && self.to == other.to
    }
}

impl Eq for CollapseCandidate {}

impl PartialOrd for CollapseCandidate {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for CollapseCandidate {
    fn cmp(&self, other: &Self) -> Ordering {
        // Min-heap: lower cost pops first; tie-break deterministically by vertex indices.
        other
            .cost
            .total_cmp(&self.cost)
            .then_with(|| other.from.cmp(&self.from))
            .then_with(|| other.to.cmp(&self.to))
    }
}

#[derive(Debug, Clone, Copy)]
struct Tri {
    v: [u32; 3],
    alive: bool,
}

fn quantize_pos(p: Vec3) -> (i32, i32, i32) {
    (
        (p.x * 10_000.0).round() as i32,
        (p.y * 10_000.0).round() as i32,
        (p.z * 10_000.0).round() as i32,
    )
}

/// Decimates a triangle index buffer down to `<= target_tris` via UV- and boundary-aware
/// QEM half-edge collapse, returning indices that reference only surviving original vertices.
#[must_use]
pub fn decimate_indices(
    positions: &[Vec3],
    uvs: &[[f32; 2]],
    indices: &[u32],
    target_tris: usize,
) -> Vec<u32> {
    let raw_tris = indices.len() / 3;
    if raw_tris <= target_tris || positions.is_empty() {
        return indices.to_vec();
    }

    let nv = positions.len();
    let dpos: Vec<DVec3> = positions.iter().map(|p| p.as_dvec3()).collect();

    // Build triangle list & vertex-to-triangle adjacency
    let mut tris: Vec<Tri> = Vec::with_capacity(raw_tris);
    let mut v_tris: Vec<Vec<usize>> = vec![Vec::new(); nv];

    // Track coincident UV-seam vertices via quantized 3D position
    let mut pos_groups: HashMap<(i32, i32, i32), Vec<u32>> = HashMap::with_capacity(nv);
    for (vi, &p) in positions.iter().enumerate() {
        pos_groups.entry(quantize_pos(p)).or_default().push(vi as u32);
    }
    let mut is_seam = vec![false; nv];
    for group in pos_groups.values() {
        if group.len() > 1 {
            for &vi in group {
                is_seam[vi as usize] = true;
            }
        }
    }

    // Count edge incidence in index space (to detect open borders & UV seam borders)
    let mut edge_counts: HashMap<(u32, u32), u32> = HashMap::with_capacity(raw_tris * 2);
    for chunk in indices.as_chunks::<3>().0 {
        let a = chunk[0];
        let b = chunk[1];
        let c = chunk[2];
        if a == b || b == c || c == a {
            continue;
        }
        if (a as usize) >= nv || (b as usize) >= nv || (c as usize) >= nv {
            continue;
        }
        let tid = tris.len();
        tris.push(Tri {
            v: [a, b, c],
            alive: true,
        });
        v_tris[a as usize].push(tid);
        v_tris[b as usize].push(tid);
        v_tris[c as usize].push(tid);
        for (e0, e1) in [(a, b), (b, c), (c, a)] {
            let key = if e0 < e1 { (e0, e1) } else { (e1, e0) };
            *edge_counts.entry(key).or_insert(0) += 1;
        }
    }

    let mut live_tris = tris.len();
    if live_tris <= target_tris {
        return indices.to_vec();
    }

    // Identify open boundary edges (count == 1) and build per-vertex error quadrics
    let mut is_border = vec![false; nv];
    let mut quadrics = vec![Quadric::default(); nv];
    for tri in &tris {
        let [a, b, c] = tri.v;
        let pa = dpos[a as usize];
        let pb = dpos[b as usize];
        let pc = dpos[c as usize];
        let cross = (pb - pa).cross(pc - pa);
        let area2 = cross.length();
        if area2 <= 1.0e-12 {
            continue;
        }
        let n = cross / area2;
        let d = -n.dot(pa);
        let q = Quadric::from_plane(n.x, n.y, n.z, d, area2.max(1.0e-6));
        quadrics[a as usize].add_assign(q);
        quadrics[b as usize].add_assign(q);
        quadrics[c as usize].add_assign(q);

        // Add perpendicular border constraint planes on open/seam edges
        for (e0, e1) in [(a, b), (b, c), (c, a)] {
            let key = if e0 < e1 { (e0, e1) } else { (e1, e0) };
            if edge_counts.get(&key).copied().unwrap_or(0) == 1 {
                is_border[e0 as usize] = true;
                is_border[e1 as usize] = true;
                let pe0 = dpos[e0 as usize];
                let pe1 = dpos[e1 as usize];
                let edge = pe1 - pe0;
                let bn = edge.cross(n);
                let blen = bn.length();
                if blen > 1.0e-12 {
                    let bn = bn / blen;
                    let bd = -bn.dot(pe0);
                    let weight = edge.length() * 18.0;
                    let bq = Quadric::from_plane(bn.x, bn.y, bn.z, bd, weight);
                    quadrics[e0 as usize].add_assign(bq);
                    quadrics[e1 as usize].add_assign(bq);
                }
            }
        }
    }

    let edge_cost = |from: u32,
                     to: u32,
                     quadrics: &[Quadric],
                     dpos: &[DVec3],
                     uvs: &[[f32; 2]],
                     is_border: &[bool],
                     is_seam: &[bool]|
     -> Option<f64> {
        let fi = from as usize;
        let ti = to as usize;
        // Preserve UV seam topology cleanly: avoid collapsing seam vertices onto non-seam interior
        if is_seam[fi] && !is_seam[ti] {
            return None;
        }
        let uv_from = uvs.get(fi).copied().unwrap_or([0.0, 0.0]);
        let uv_to = uvs.get(ti).copied().unwrap_or([0.0, 0.0]);
        let du = f64::from(uv_from[0] - uv_to[0]);
        let dv = f64::from(uv_from[1] - uv_to[1]);
        let uv_dist_sq = du * du + dv * dv;
        if uv_dist_sq > 0.08 {
            return None;
        }

        let mut q = quadrics[fi];
        q.add_assign(quadrics[ti]);
        let mut cost = q.evaluate(dpos[ti]);
        let len_sq = dpos[fi].distance_squared(dpos[ti]);
        cost += len_sq * 1.0e-4 + uv_dist_sq * 2.5e-4;
        if is_border[fi] && !is_border[ti] {
            // Pulling an open silhouette border inward gets a heavy penalty
            cost = cost * 8.0 + len_sq * 0.25 + 1.0e-3;
        } else if is_border[fi] && is_border[ti] {
            // Sliding along an open border is fine if geometry stays collinear
            cost *= 2.5;
        }
        if cost.is_finite() {
            Some(cost)
        } else {
            None
        }
    };

    let mut versions = vec![0_u32; nv];
    let mut alive_vert = vec![true; nv];
    let mut heap: BinaryHeap<CollapseCandidate> = BinaryHeap::with_capacity(edge_counts.len() * 2);

    for &(a, b) in edge_counts.keys() {
        if let Some(cost) = edge_cost(a, b, &quadrics, &dpos, uvs, &is_border, &is_seam) {
            heap.push(CollapseCandidate {
                cost,
                from: a,
                to: b,
                ver_from: 0,
                ver_to: 0,
            });
        }
        if let Some(cost) = edge_cost(b, a, &quadrics, &dpos, uvs, &is_border, &is_seam) {
            heap.push(CollapseCandidate {
                cost,
                from: b,
                to: a,
                ver_from: 0,
                ver_to: 0,
            });
        }
    }

    let mut neighbors_buf: Vec<u32> = Vec::with_capacity(32);

    while live_tris > target_tris {
        let Some(cand) = heap.pop() else {
            break;
        };
        let u = cand.from;
        let v = cand.to;
        let ui = u as usize;
        let vi = v as usize;
        if u == v || !alive_vert[ui] || !alive_vert[vi] {
            continue;
        }
        if versions[ui] != cand.ver_from || versions[vi] != cand.ver_to {
            continue;
        }

        // Check orientation preservation on every live triangle around `u` not sharing `v`
        let mut flipped = false;
        let mut shared_tris = 0_usize;
        for &tid in &v_tris[ui] {
            let tri = tris[tid];
            if !tri.alive {
                continue;
            }
            if tri.v[0] == v || tri.v[1] == v || tri.v[2] == v {
                shared_tris += 1;
                continue;
            }
            let p0 = dpos[tri.v[0] as usize];
            let p1 = dpos[tri.v[1] as usize];
            let p2 = dpos[tri.v[2] as usize];
            let old_n = (p1 - p0).cross(p2 - p0);
            let old_len = old_n.length();
            if old_len <= 1.0e-12 {
                continue;
            }
            let np0 = if tri.v[0] == u { dpos[vi] } else { p0 };
            let np1 = if tri.v[1] == u { dpos[vi] } else { p1 };
            let np2 = if tri.v[2] == u { dpos[vi] } else { p2 };
            let new_n = (np1 - np0).cross(np2 - np0);
            let new_len = new_n.length();
            if new_len <= 1.0e-12 || (old_n.dot(new_n) / (old_len * new_len)) < 0.20 {
                flipped = true;
                break;
            }
        }
        if flipped || shared_tris == 0 {
            continue;
        }

        // Execute half-edge collapse `u -> v`
        alive_vert[ui] = false;
        let q_u = quadrics[ui];
        quadrics[vi].add_assign(q_u);
        is_border[vi] |= is_border[ui];
        is_seam[vi] |= is_seam[ui];
        versions[vi] = versions[vi].wrapping_add(1);

        let moved_tris = std::mem::take(&mut v_tris[ui]);
        for tid in moved_tris {
            let tri = &mut tris[tid];
            if !tri.alive {
                continue;
            }
            for corner in &mut tri.v {
                if *corner == u {
                    *corner = v;
                }
            }
            if tri.v[0] == tri.v[1] || tri.v[1] == tri.v[2] || tri.v[2] == tri.v[0] {
                tri.alive = false;
                live_tris = live_tris.saturating_sub(1);
            } else {
                v_tris[vi].push(tid);
            }
        }

        // Compact `v_tris[vi]` & collect surviving 1-ring neighbors to refresh candidate costs
        neighbors_buf.clear();
        v_tris[vi].retain(|&tid| {
            let tri = tris[tid];
            if !tri.alive {
                return false;
            }
            for c in tri.v {
                if c != v && alive_vert[c as usize] && !neighbors_buf.contains(&c) {
                    neighbors_buf.push(c);
                }
            }
            true
        });

        let ver_v = versions[vi];
        for &nb in &neighbors_buf {
            let ver_nb = versions[nb as usize];
            if let Some(cost) = edge_cost(v, nb, &quadrics, &dpos, uvs, &is_border, &is_seam) {
                heap.push(CollapseCandidate {
                    cost,
                    from: v,
                    to: nb,
                    ver_from: ver_v,
                    ver_to: ver_nb,
                });
            }
            if let Some(cost) = edge_cost(nb, v, &quadrics, &dpos, uvs, &is_border, &is_seam) {
                heap.push(CollapseCandidate {
                    cost,
                    from: nb,
                    to: v,
                    ver_from: ver_nb,
                    ver_to: ver_v,
                });
            }
        }
    }

    let mut out = Vec::with_capacity(live_tris * 3);
    for tri in &tris {
        if tri.alive {
            out.extend_from_slice(&tri.v);
        }
    }

    // Fallback for meshes composed of hundreds of tiny disconnected cards (e.g. afro/hair cards)
    // where edge collapse alone cannot drop below `target_tris`: keep main scalp/largest layers
    // and evenly thin only the smallest disconnected strips.
    if out.len() / 3 > target_tris {
        out = thin_disconnected_components(positions, &out, target_tris);
    }

    out
}

fn thin_disconnected_components(positions: &[Vec3], indices: &[u32], target_tris: usize) -> Vec<u32> {
    let n_tris = indices.len() / 3;
    if n_tris <= target_tris {
        return indices.to_vec();
    }
    let nv = positions.len();
    let mut parent: Vec<usize> = (0..nv).collect();
    let find = |parent: &mut [usize], mut x: usize| -> usize {
        while parent[x] != x {
            parent[x] = parent[parent[x]];
            x = parent[x];
        }
        x
    };
    for tri in indices.as_chunks::<3>().0 {
        let r0 = find(&mut parent, tri[0] as usize);
        let r1 = find(&mut parent, tri[1] as usize);
        let r2 = find(&mut parent, tri[2] as usize);
        if r1 != r0 {
            parent[r1] = r0;
        }
        if r2 != r0 {
            parent[r2] = r0;
        }
    }

    let mut comp_tris: HashMap<usize, Vec<[u32; 3]>> = HashMap::new();
    let mut comp_area: HashMap<usize, f32> = HashMap::new();
    for &tri in indices.as_chunks::<3>().0 {
        let root = find(&mut parent, tri[0] as usize);
        let p0 = positions[tri[0] as usize];
        let p1 = positions[tri[1] as usize];
        let p2 = positions[tri[2] as usize];
        let area = 0.5 * (p1 - p0).cross(p2 - p0).length();
        comp_tris.entry(root).or_default().push(tri);
        *comp_area.entry(root).or_insert(0.0) += area;
    }

    // Sort components largest-area first so main scalp/layers are always preserved first
    let mut ordered: Vec<(usize, f32, Vec<[u32; 3]>)> = comp_tris
        .into_iter()
        .map(|(root, list)| (root, comp_area.get(&root).copied().unwrap_or(0.0), list))
        .collect();
    ordered.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut out = Vec::with_capacity(target_tris * 3);
    let mut kept = 0_usize;
    for (_, _, list) in ordered {
        if kept + list.len() <= target_tris {
            for tri in &list {
                out.extend_from_slice(tri);
            }
            kept += list.len();
        } else if kept == 0 {
            // Single component exceeds target: keep first `target_tris` evenly strided
            let step = (list.len() as f32 / target_tris.max(1) as f32).max(1.0);
            let mut acc = 0.0_f32;
            while kept < target_tris {
                let idx = (acc as usize).min(list.len() - 1);
                out.extend_from_slice(&list[idx]);
                kept += 1;
                acc += step;
            }
            break;
        }
    }
    out
}

/// Decimates a [`SubMesh`] in place to `<= target_tris`, compacting unused vertices and
/// recomputing crisp smooth normals while preserving exact UVs and Mixamo skinning weights.
pub fn decimate_submesh(submesh: &mut SubMesh, target_tris: usize) {
    if submesh.triangle_count() <= target_tris || submesh.vertices.is_empty() {
        return;
    }
    let positions: Vec<Vec3> = submesh
        .vertices
        .iter()
        .map(|v| Vec3::from_array(v.position))
        .collect();
    let uvs: Vec<[f32; 2]> = submesh.vertices.iter().map(|v| v.uv).collect();
    let new_indices = decimate_indices(&positions, &uvs, &submesh.indices, target_tris);

    let mut remap = vec![u32::MAX; submesh.vertices.len()];
    let mut new_verts: Vec<Vertex> = Vec::with_capacity(new_indices.len() / 2);
    let mut compact_indices: Vec<u32> = Vec::with_capacity(new_indices.len());

    for old_idx in new_indices {
        let oi = old_idx as usize;
        let ni = if remap[oi] == u32::MAX {
            let id = new_verts.len() as u32;
            remap[oi] = id;
            new_verts.push(submesh.vertices[oi]);
            id
        } else {
            remap[oi]
        };
        compact_indices.push(ni);
    }

    // Recompute smooth vertex normals on the simplified mesh
    let mut normals = vec![Vec3::ZERO; new_verts.len()];
    for tri in compact_indices.as_chunks::<3>().0 {
        let a = tri[0] as usize;
        let b = tri[1] as usize;
        let c = tri[2] as usize;
        let pa = Vec3::from_array(new_verts[a].position);
        let pb = Vec3::from_array(new_verts[b].position);
        let pc = Vec3::from_array(new_verts[c].position);
        let n = (pb - pa).cross(pc - pa);
        normals[a] += n;
        normals[b] += n;
        normals[c] += n;
    }
    for (v, n) in new_verts.iter_mut().zip(normals) {
        if let Some(unit) = n.try_normalize() {
            v.normal = unit.to_array();
        }
    }

    submesh.vertices = new_verts;
    submesh.indices = compact_indices;
}
