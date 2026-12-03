use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use glam::{Vec2, Vec3};
use hf_rig::BONE_COUNT;

/// One sparse MakeHuman morph target: `(base_vertex_index, delta_meters)`.
pub type MorphTarget = Vec<(u32, Vec3)>;

/// Loaded MakeHuman proxy asset (hair, clothes, shoes, hat, eyes, eyebrow).
#[derive(Debug, Clone)]
pub struct ProxyAsset {
    pub id: String,
    pub uvs: Vec<Vec2>,
    pub quad_verts: Vec<[u32; 4]>,
    pub quad_uvs: Vec<[u32; 4]>,
    pub tmat_scale_idx: [u32; 6],
    pub tmat_scale: [f32; 3],
    pub ref_vidxs: Vec<[u32; 3]>,
    pub ref_weights: Vec<[f32; 3]>,
    pub offsets: Vec<Vec3>,
    pub delete_verts: Vec<u32>,
    pub texture_name: String,
}

/// Self-contained MakeHuman base body, 66-bone Mixamo rig map, morph targets & proxies.
#[derive(Debug)]
pub struct MakeHumanAssets {
    pub base_verts: Vec<Vec3>,
    pub uvs: Vec<Vec2>,
    pub body_quads: Vec<[u32; 4]>,
    pub body_uv_quads: Vec<[u32; 4]>,
    pub base_joints: Vec<[u16; 4]>,
    pub base_weights: Vec<[f32; 4]>,
    pub bone_head_verts: [Vec<u32>; BONE_COUNT],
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
                    if let Some(proxy) = parse_proxy(stem, &bytes) {
                        proxies.insert(stem.to_owned(), proxy);
                    }
                }
            }
        }

        Some(Self {
            base_verts,
            uvs,
            body_quads,
            body_uv_quads,
            base_joints,
            base_weights,
            bone_head_verts,
            targets,
            proxies,
            root_dir,
        })
    }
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

fn parse_proxy(id: &str, bytes: &[u8]) -> Option<ProxyAsset> {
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

    Some(ProxyAsset {
        id: id.to_owned(),
        uvs,
        quad_verts,
        quad_uvs,
        tmat_scale_idx,
        tmat_scale,
        ref_vidxs,
        ref_weights,
        offsets,
        delete_verts,
        texture_name,
    })
}
