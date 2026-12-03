use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use glam::{Vec2, Vec3};
use hf_rig::skeleton::BONE_HIPS;
use hf_rig::BONE_COUNT;

use crate::decimate::decimate_indices;

/// One sparse MakeHuman morph target: `(base_vertex_index, delta_meters)`.
pub type MorphTarget = Vec<(u32, Vec3)>;

/// Cached low-poly triangle topology for a [`ProxyAsset`] computed lazily once on first LowPoly build.
#[derive(Debug, Clone)]
pub struct LowPolyProxyLod {
    /// Surviving indices into `ProxyAsset::out_vert_src` / `out_uvs` / `out_joints` / `out_weights`.
    pub used_out_verts: Vec<u32>,
    /// Compact triangle indices referencing `0..used_out_verts.len()`.
    pub indices: Vec<u32>,
}

/// Loaded MakeHuman proxy asset with precomputed UV-split topology & Mixamo skin weights
/// so per-frame slider dragging does ZERO HashMap or skin-transfer work.
#[derive(Debug)]
pub struct ProxyAsset {
    pub id: String,
    pub quad_verts: Vec<[u32; 4]>,
    pub tmat_scale_idx: [u32; 6],
    pub tmat_scale: [f32; 3],
    pub ref_vidxs: Vec<[u32; 3]>,
    pub ref_weights: Vec<[f32; 3]>,
    pub offsets: Vec<Vec3>,
    pub delete_verts: Vec<u32>,
    pub texture_name: String,

    // Precomputed once at load time:
    pub out_vert_src: Vec<u32>,
    pub out_uvs: Vec<[f32; 2]>,
    pub out_joints: Vec<[u16; 4]>,
    pub out_weights: Vec<[f32; 4]>,
    pub quad_out_idx: Vec<[u32; 4]>,
    pub out_indices: Vec<u32>,

    // Lazily cached decimated LOD for MeshDetail::LowPoly (0 ms extra startup, <0.5 ms per drag)
    low_lod: OnceLock<LowPolyProxyLod>,
}

impl ProxyAsset {
    /// Returns (and lazily caches) the decimated low-poly topology for this proxy at `target_tris`.
    pub fn low_poly_lod(&self, base_verts: &[Vec3], target_tris: usize) -> &LowPolyProxyLod {
        self.low_lod.get_or_init(|| {
            // Fit proxy once onto canonical base_verts to run geometry-accurate QEM decimation
            let n = self.ref_vidxs.len();
            let mut base_pos = Vec::with_capacity(n);
            for i in 0..n {
                let r = self.ref_vidxs[i];
                let w = self.ref_weights[i];
                let p = base_verts[r[0] as usize] * w[0]
                    + base_verts[r[1] as usize] * w[1]
                    + base_verts[r[2] as usize] * w[2]
                    + self.offsets[i];
                base_pos.push(p);
            }
            let out_pos: Vec<Vec3> = self
                .out_vert_src
                .iter()
                .map(|&vi| base_pos[vi as usize])
                .collect();

            let dec_indices =
                decimate_indices(&out_pos, &self.out_uvs, &self.out_indices, target_tris);

            let mut remap = vec![u32::MAX; self.out_vert_src.len()];
            let mut used_out_verts = Vec::with_capacity(dec_indices.len() / 2);
            let mut compact_indices = Vec::with_capacity(dec_indices.len());
            for old_idx in dec_indices {
                let oi = old_idx as usize;
                let ni = if remap[oi] == u32::MAX {
                    let id = used_out_verts.len() as u32;
                    remap[oi] = id;
                    used_out_verts.push(old_idx);
                    id
                } else {
                    remap[oi]
                };
                compact_indices.push(ni);
            }
            LowPolyProxyLod {
                used_out_verts,
                indices: compact_indices,
            }
        })
    }
}

/// Self-contained MakeHuman base body, 66-bone Mixamo rig map, morph targets & proxies.
#[derive(Debug)]
pub struct MakeHumanAssets {
    pub base_verts: Vec<Vec3>,
    pub body_quads: Vec<[u32; 4]>,
    pub base_joints: Vec<[u16; 4]>,
    pub base_weights: Vec<[f32; 4]>,
    pub bone_head_verts: [Vec<u32>; BONE_COUNT],

    // Precomputed UV-split body topology (zero HashMap allocation during morphing!)
    pub body_out_vert_src: Vec<u32>,
    pub body_out_uvs: Vec<[f32; 2]>,
    pub body_quad_out_idx: Vec<[u32; 4]>,

    pub targets: HashMap<String, MorphTarget>,
    pub proxies: HashMap<String, ProxyAsset>,
    pub root_dir: PathBuf,
}

static ASSETS: OnceLock<Option<MakeHumanAssets>> = OnceLock::new();

impl MakeHumanAssets {
    /// Lazily loads and caches `assets/makehuman/` once per process.
    pub fn global() -> Option<&'static Self> {
        ASSETS.get_or_init(Self::load_from_disk).as_ref()
    }

    /// Resolves the `assets/makehuman` folder from CWD, executable path, or Cargo workspace.
    pub fn resolve_dir() -> Option<PathBuf> {
        let mut candidates = Vec::new();
        if let Ok(cwd) = std::env::current_dir() {
            candidates.push(cwd.join("assets").join("makehuman"));
            if let Some(p) = cwd.parent() {
                candidates.push(p.join("assets").join("makehuman"));
                if let Some(pp) = p.parent() {
                    candidates.push(pp.join("assets").join("makehuman"));
                }
            }
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("assets").join("makehuman"));
                if let Some(p) = dir.parent().and_then(Path::parent) {
                    candidates.push(p.join("assets").join("makehuman"));
                }
            }
        }
        let manifest_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("assets")
            .join("makehuman");
        candidates.push(manifest_root);

        candidates
            .into_iter()
            .find(|dir| dir.join("base_body.hmb").is_file() && dir.join("targets.hmt").is_file())
    }

    fn load_from_disk() -> Option<Self> {
        let root_dir = Self::resolve_dir()?;
        let base_bytes = fs::read(root_dir.join("base_body.hmb")).ok()?;
        let (base_verts, uvs, body_quads, body_uv_quads, base_joints, base_weights, bone_head_verts) =
            parse_base_body(&base_bytes)?;

        // Precompute UV-split body topology once at startup
        let (body_out_vert_src, body_out_uvs, body_quad_out_idx) =
            precompute_uv_split(&body_quads, &body_uv_quads, &uvs);

        let target_bytes = fs::read(root_dir.join("targets.hmt")).ok()?;
        let targets = parse_targets(&target_bytes)?;

        let mut proxies = HashMap::new();
        let proxy_dir = root_dir.join("proxies");
        if let Ok(entries) = fs::read_dir(&proxy_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("hmp") {
                    continue;
                }
                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                if let Ok(bytes) = fs::read(&path) {
                    if let Some(proxy) = parse_proxy(stem, &bytes, &base_joints, &base_weights) {
                        proxies.insert(stem.to_owned(), proxy);
                    }
                }
            }
        }

        Some(Self {
            base_verts,
            body_quads,
            base_joints,
            base_weights,
            bone_head_verts,
            body_out_vert_src,
            body_out_uvs,
            body_quad_out_idx,
            targets,
            proxies,
            root_dir,
        })
    }
}

fn precompute_uv_split(
    quads: &[[u32; 4]],
    uv_quads: &[[u32; 4]],
    uvs: &[Vec2],
) -> (Vec<u32>, Vec<[f32; 2]>, Vec<[u32; 4]>) {
    let mut pair_map: HashMap<(u32, u32), u32> = HashMap::with_capacity(quads.len() * 2);
    let mut out_vert_src = Vec::with_capacity(quads.len() * 2);
    let mut out_uvs = Vec::with_capacity(quads.len() * 2);
    let mut quad_out_idx = Vec::with_capacity(quads.len());

    for (q_idx, &qv) in quads.iter().enumerate() {
        let qu = uv_quads[q_idx];
        let mut out_q = [0_u32; 4];
        for c in 0..4 {
            let key = (qv[c], qu[c]);
            let id = *pair_map.entry(key).or_insert_with(|| {
                let new_id = out_vert_src.len() as u32;
                out_vert_src.push(qv[c]);
                let uv = uvs.get(qu[c] as usize).copied().unwrap_or(Vec2::ZERO);
                out_uvs.push(uv.to_array());
                new_id
            });
            out_q[c] = id;
        }
        quad_out_idx.push(out_q);
    }

    (out_vert_src, out_uvs, quad_out_idx)
}

fn transfer_skin_weights(
    refs: [u32; 3],
    ref_w: [f32; 3],
    base_joints: &[[u16; 4]],
    base_weights: &[[f32; 4]],
) -> ([u16; 4], [f32; 4]) {
    let mut accum = [0.0_f32; BONE_COUNT];
    for k in 0..3 {
        let bw = ref_w[k].max(0.0);
        if bw <= 1.0e-6 {
            continue;
        }
        let vi = refs[k] as usize;
        if vi >= base_joints.len() {
            continue;
        }
        for s in 0..4 {
            let j = base_joints[vi][s] as usize;
            let w = base_weights[vi][s];
            if j < BONE_COUNT && w > 0.0 {
                accum[j] += w * bw;
            }
        }
    }

    let mut top_j = [0_u16; 4];
    let mut top_w = [0.0_f32; 4];
    for slot in 0..4 {
        let mut best_idx = 0;
        let mut best_val = 0.0_f32;
        for (idx, &val) in accum.iter().enumerate() {
            if val > best_val {
                best_val = val;
                best_idx = idx;
            }
        }
        if best_val <= 1.0e-6 {
            break;
        }
        top_j[slot] = best_idx as u16;
        top_w[slot] = best_val;
        accum[best_idx] = 0.0;
    }

    let sum: f32 = top_w.iter().sum();
    if sum > 1.0e-6 {
        for w in &mut top_w {
            *w /= sum;
        }
    } else {
        top_j[0] = BONE_HIPS as u16;
        top_w[0] = 1.0;
    }
    (top_j, top_w)
}

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn read_bytes(&mut self, len: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(len)?;
        let slice = self.data.get(self.pos..end)?;
        self.pos = end;
        Some(slice)
    }

    fn u16(&mut self) -> Option<u16> {
        let b: [u8; 2] = self.read_bytes(2)?.try_into().ok()?;
        Some(u16::from_le_bytes(b))
    }

    fn u32(&mut self) -> Option<u32> {
        let b: [u8; 4] = self.read_bytes(4)?.try_into().ok()?;
        Some(u32::from_le_bytes(b))
    }

    fn i32(&mut self) -> Option<i32> {
        let b: [u8; 4] = self.read_bytes(4)?.try_into().ok()?;
        Some(i32::from_le_bytes(b))
    }

    fn f32(&mut self) -> Option<f32> {
        let b: [u8; 4] = self.read_bytes(4)?.try_into().ok()?;
        Some(f32::from_le_bytes(b))
    }

    fn string_u16(&mut self) -> Option<String> {
        let len = self.u16()? as usize;
        let bytes = self.read_bytes(len)?;
        String::from_utf8(bytes.to_vec()).ok()
    }

    fn vec3_list(&mut self, count: usize) -> Option<Vec<Vec3>> {
        let bytes = self.read_bytes(count.checked_mul(12)?)?;
        let mut out = Vec::with_capacity(count);
        for chunk in bytes.as_chunks::<12>().0 {
            let x = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            let y = f32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
            let z = f32::from_le_bytes([chunk[8], chunk[9], chunk[10], chunk[11]]);
            out.push(Vec3::new(x, y, z));
        }
        Some(out)
    }

    fn vec2_list(&mut self, count: usize) -> Option<Vec<Vec2>> {
        let bytes = self.read_bytes(count.checked_mul(8)?)?;
        let mut out = Vec::with_capacity(count);
        for chunk in bytes.as_chunks::<8>().0 {
            let u = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            let v = f32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
            out.push(Vec2::new(u, v));
        }
        Some(out)
    }

    fn u32x4_list(&mut self, count: usize) -> Option<Vec<[u32; 4]>> {
        let bytes = self.read_bytes(count.checked_mul(16)?)?;
        let mut out = Vec::with_capacity(count);
        for chunk in bytes.as_chunks::<16>().0 {
            out.push([
                u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]),
                u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]),
                u32::from_le_bytes([chunk[8], chunk[9], chunk[10], chunk[11]]),
                u32::from_le_bytes([chunk[12], chunk[13], chunk[14], chunk[15]]),
            ]);
        }
        Some(out)
    }

    fn u32x3_list(&mut self, count: usize) -> Option<Vec<[u32; 3]>> {
        let bytes = self.read_bytes(count.checked_mul(12)?)?;
        let mut out = Vec::with_capacity(count);
        for chunk in bytes.as_chunks::<12>().0 {
            out.push([
                u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]),
                u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]),
                u32::from_le_bytes([chunk[8], chunk[9], chunk[10], chunk[11]]),
            ]);
        }
        Some(out)
    }

    fn f32x3_list(&mut self, count: usize) -> Option<Vec<[f32; 3]>> {
        let bytes = self.read_bytes(count.checked_mul(12)?)?;
        let mut out = Vec::with_capacity(count);
        for chunk in bytes.as_chunks::<12>().0 {
            out.push([
                f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]),
                f32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]),
                f32::from_le_bytes([chunk[8], chunk[9], chunk[10], chunk[11]]),
            ]);
        }
        Some(out)
    }

    fn u16x4_list(&mut self, count: usize) -> Option<Vec<[u16; 4]>> {
        let bytes = self.read_bytes(count.checked_mul(8)?)?;
        let mut out = Vec::with_capacity(count);
        for chunk in bytes.as_chunks::<8>().0 {
            out.push([
                u16::from_le_bytes([chunk[0], chunk[1]]),
                u16::from_le_bytes([chunk[2], chunk[3]]),
                u16::from_le_bytes([chunk[4], chunk[5]]),
                u16::from_le_bytes([chunk[6], chunk[7]]),
            ]);
        }
        Some(out)
    }

    fn f32x4_list(&mut self, count: usize) -> Option<Vec<[f32; 4]>> {
        let bytes = self.read_bytes(count.checked_mul(16)?)?;
        let mut out = Vec::with_capacity(count);
        for chunk in bytes.as_chunks::<16>().0 {
            out.push([
                f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]),
                f32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]),
                f32::from_le_bytes([chunk[8], chunk[9], chunk[10], chunk[11]]),
                f32::from_le_bytes([chunk[12], chunk[13], chunk[14], chunk[15]]),
            ]);
        }
        Some(out)
    }

    fn u32_list(&mut self, count: usize) -> Option<Vec<u32>> {
        let bytes = self.read_bytes(count.checked_mul(4)?)?;
        let mut out = Vec::with_capacity(count);
        for chunk in bytes.as_chunks::<4>().0 {
            out.push(u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
        }
        Some(out)
    }
}

#[allow(clippy::type_complexity)]
fn parse_base_body(
    bytes: &[u8],
) -> Option<(
    Vec<Vec3>,
    Vec<Vec2>,
    Vec<[u32; 4]>,
    Vec<[u32; 4]>,
    Vec<[u16; 4]>,
    Vec<[f32; 4]>,
    [Vec<u32>; BONE_COUNT],
)> {
    let mut c = Cursor::new(bytes);
    if c.read_bytes(4)? != b"HFBM" || c.u32()? != 1 {
        return None;
    }
    let num_verts = c.u32()? as usize;
    let num_uvs = c.u32()? as usize;
    let num_quads = c.u32()? as usize;

    let base_verts = c.vec3_list(num_verts)?;
    let uvs = c.vec2_list(num_uvs)?;
    let body_quads = c.u32x4_list(num_quads)?;
    let body_uv_quads = c.u32x4_list(num_quads)?;
    let base_joints = c.u16x4_list(num_verts)?;
    let base_weights = c.f32x4_list(num_verts)?;

    let num_bones = c.u32()? as usize;
    if num_bones != BONE_COUNT {
        return None;
    }
    let mut bone_head_verts: [Vec<u32>; BONE_COUNT] = std::array::from_fn(|_| Vec::new());
    for slot in &mut bone_head_verts {
        let _name = c.string_u16()?;
        let _parent = c.i32()?;
        let count = c.u16()? as usize;
        *slot = c.u32_list(count)?;
    }

    Some((
        base_verts,
        uvs,
        body_quads,
        body_uv_quads,
        base_joints,
        base_weights,
        bone_head_verts,
    ))
}

fn parse_targets(bytes: &[u8]) -> Option<HashMap<String, MorphTarget>> {
    let mut c = Cursor::new(bytes);
    if c.read_bytes(4)? != b"HFMT" || c.u32()? != 1 {
        return None;
    }
    let count = c.u32()? as usize;
    let mut map = HashMap::with_capacity(count);
    for _ in 0..count {
        let name = c.string_u16()?;
        let n = c.u32()? as usize;
        let indices = c.u32_list(n)?;
        let deltas = c.vec3_list(n)?;
        let entries = indices.into_iter().zip(deltas).collect();
        map.insert(name, entries);
    }
    Some(map)
}

fn parse_proxy(
    id: &str,
    bytes: &[u8],
    base_joints: &[[u16; 4]],
    base_weights: &[[f32; 4]],
) -> Option<ProxyAsset> {
    let mut c = Cursor::new(bytes);
    if c.read_bytes(4)? != b"HFPM" || c.u32()? != 1 {
        return None;
    }
    let num_verts = c.u32()? as usize;
    let num_uvs = c.u32()? as usize;
    let num_quads = c.u32()? as usize;

    let uvs = c.vec2_list(num_uvs)?;
    let quad_verts = c.u32x4_list(num_quads)?;
    let quad_uvs = c.u32x4_list(num_quads)?;
    let tmat_scale_idx = [c.u32()?, c.u32()?, c.u32()?, c.u32()?, c.u32()?, c.u32()?];
    let tmat_scale = [c.f32()?, c.f32()?, c.f32()?];
    let ref_vidxs = c.u32x3_list(num_verts)?;
    let ref_weights = c.f32x3_list(num_verts)?;
    let offsets = c.vec3_list(num_verts)?;
    let del_count = c.u32()? as usize;
    let delete_verts = c.u32_list(del_count)?;
    let texture_name = c.string_u16()?;

    // Precompute UV-split topology, triangle indices & Mixamo skin weights ONCE!
    let (out_vert_src, out_uvs, quad_out_idx) = precompute_uv_split(&quad_verts, &quad_uvs, &uvs);
    let mut out_indices = Vec::with_capacity(quad_out_idx.len() * 6);
    for &q in &quad_out_idx {
        out_indices.extend_from_slice(&[q[0], q[1], q[2]]);
        if q[3] != q[2] && q[3] != q[0] {
            out_indices.extend_from_slice(&[q[0], q[2], q[3]]);
        }
    }

    let mut proxy_joints = Vec::with_capacity(num_verts);
    let mut proxy_weights = Vec::with_capacity(num_verts);
    for i in 0..num_verts {
        let (j, w) = transfer_skin_weights(ref_vidxs[i], ref_weights[i], base_joints, base_weights);
        proxy_joints.push(j);
        proxy_weights.push(w);
    }
    let out_joints: Vec<[u16; 4]> = out_vert_src
        .iter()
        .map(|&vi| proxy_joints[vi as usize])
        .collect();
    let out_weights: Vec<[f32; 4]> = out_vert_src
        .iter()
        .map(|&vi| proxy_weights[vi as usize])
        .collect();

    Some(ProxyAsset {
        id: id.to_owned(),
        quad_verts,
        tmat_scale_idx,
        tmat_scale,
        ref_vidxs,
        ref_weights,
        offsets,
        delete_verts,
        texture_name,
        out_vert_src,
        out_uvs,
        out_joints,
        out_weights,
        quad_out_idx,
        out_indices,
        low_lod: OnceLock::new(),
    })
}
