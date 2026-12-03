pub mod assets;
mod morphs;

use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;
use std::path::PathBuf;

use glam::{Vec2, Vec3};
use hf_core::{DecalZone, Gender, GeneratorKind, HumanParams, LogoDecal};
use hf_rig::skeleton::{
    BONE_HEAD, BONE_HEAD_TOP_END, BONE_HIPS, BONE_LEFT_ARM, BONE_RIGHT_ARM, BONE_SPINE2,
};
use hf_rig::{
    build_skeleton_from_points, builtin_animation_clips, evaluate_age_profile, SkeletonData,
    BONE_COUNT,
};

use crate::glb_loader::{TemplateCatalog, TemplateCategory};
use crate::model::{BuiltModel, MaterialSlot, MeshError, SubMesh, Vertex};
use assets::{MakeHumanAssets, ProxyAsset};

/// Returns the resolved `assets/makehuman` directory if installed.
pub fn makehuman_assets_dir() -> Option<PathBuf> {
    MakeHumanAssets::global().map(|a| a.root_dir.clone())
}

/// Returns the best matching MakeHuman skin diffuse texture filename for age & gender.
#[must_use]
pub fn skin_texture_filename(age: f32, gender: Gender) -> &'static str {
    match (gender, age) {
        (Gender::Male, a) if a < 42.0 => "skin_young_male.png",
        (Gender::Female, a) if a < 42.0 => "skin_young_female.png",
        (Gender::Male, a) if a < 62.0 => "skin_middle_male.png",
        (Gender::Female, a) if a < 62.0 => "skin_middle_female.png",
        (Gender::Male, _) => "skin_old_male.png",
        (Gender::Female, _) => "skin_old_female.png",
    }
}

#[must_use]
pub fn eye_texture_filename() -> &'static str {
    "eye_grey.png"
}

#[must_use]
pub fn eyebrow_proxy_id(eyebrow_preset: &str) -> &'static str {
    match eyebrow_preset {
        "thick" => "eyebrow002",
        "thin" => "eyebrow003",
        "arched" => "eyebrow004",
        "straight" => "eyebrow005",
        "angled" => "eyebrow006",
        _ => "eyebrow001",
    }
}

#[must_use]
pub fn eyebrow_texture_filename(eyebrow_preset: &str) -> &'static str {
    match eyebrow_preset {
        "thick" => "eyebrow002.png",
        "thin" => "eyebrow003.png",
        "arched" => "eyebrow004.png",
        "straight" => "eyebrow005.png",
        "angled" => "eyebrow006.png",
        _ => "eyebrow001.png",
    }
}

#[must_use]
pub fn hair_proxy_id(style_preset: &str) -> Option<&'static str> {
    match style_preset {
        "bald" | "none" | "hijab" => None,
        "buzz_military" => Some("hair_short04"),
        "short_neat" => Some("hair_short02"),
        "side_part" => Some("hair_short01"),
        "straight_short" => Some("hair_short03"),
        "straight_long_gondrong" => Some("hair_long01"),
        "wavy_ikal" => Some("hair_braid01"),
        "curly_keriting" => Some("hair_bob02"),
        "curly_afro" => Some("hair_afro01"),
        "bob" => Some("hair_bob01"),
        "ponytail" => Some("hair_ponytail01"),
        "bun" => Some("hair_bob02"),
        _ => Some("hair_short02"),
    }
}

#[must_use]
pub fn hair_texture_filename(style_preset: &str) -> Option<&'static str> {
    let proxy_id = hair_proxy_id(style_preset)?;
    MakeHumanAssets::global()
        .and_then(|a| a.proxies.get(proxy_id))
        .map(|p| p.texture_name.as_str())
        .filter(|s| !s.is_empty())
}

#[must_use]
pub fn top_proxy_id(top_id: &str, gender: Gender) -> Option<&'static str> {
    match top_id {
        "none" => None,
        "tshirt" => Some(if gender == Gender::Female {
            "top_shirt_short"
        } else {
            "top_tshirt"
        }),
        "shirt_short" => Some("top_shirt_short"),
        "shirt_long" => Some("top_shirt_long"),
        "tactical_shirt" => Some("top_tactical"),
        "jacket_formal" => Some(if gender == Gender::Female {
            "top_blouse"
        } else {
            "top_jacket_formal"
        }),
        "batik_korpri" => Some("top_batik_korpri"),
        "vest_shirt" => Some("top_vest_shirt"),
        "blouse" => Some("top_blouse"),
        "sport_top" => Some("top_sport"),
        _ => Some("top_tshirt"),
    }
}

#[must_use]
pub fn top_texture_filename(top_id: &str, gender: Gender) -> Option<&'static str> {
    let pid = top_proxy_id(top_id, gender)?;
    MakeHumanAssets::global()
        .and_then(|a| a.proxies.get(pid))
        .map(|p| p.texture_name.as_str())
        .filter(|s| !s.is_empty())
}

#[must_use]
pub fn bottom_proxy_id(bottom_id: &str) -> Option<&'static str> {
    match bottom_id {
        "none" => None,
        "jeans" => Some("bottom_jeans"),
        "trousers_formal" => Some("bottom_trousers_formal"),
        "tactical_pants" => Some("bottom_tactical"),
        "skirt_knee" => Some("bottom_skirt_knee"),
        "shorts" => Some("bottom_shorts"),
        "leggings" => Some("bottom_leggings"),
        _ => Some("bottom_jeans"),
    }
}

#[must_use]
pub fn bottom_texture_filename(bottom_id: &str) -> Option<&'static str> {
    let pid = bottom_proxy_id(bottom_id)?;
    MakeHumanAssets::global()
        .and_then(|a| a.proxies.get(pid))
        .map(|p| p.texture_name.as_str())
        .filter(|s| !s.is_empty())
}

#[must_use]
pub fn shoe_proxy_id(shoe_id: &str) -> Option<&'static str> {
    match shoe_id {
        "none" => None,
        "sneakers" => Some("shoes03"),
        "formal_loafers" => Some("shoes01"),
        "combat_boots" => Some("shoes02"),
        "sandals" => Some("shoes04"),
        "shoes05" => Some("shoes05"),
        "shoes06" => Some("shoes06"),
        _ => Some("shoes03"),
    }
}

#[must_use]
pub fn shoe_texture_filename(shoe_id: &str) -> Option<&'static str> {
    let pid = shoe_proxy_id(shoe_id)?;
    MakeHumanAssets::global()
        .and_then(|a| a.proxies.get(pid))
        .map(|p| p.texture_name.as_str())
        .filter(|s| !s.is_empty())
}

#[must_use]
pub fn hat_texture_filename(hat_id: &str) -> Option<&'static str> {
    if hat_id == "fedora" {
        return MakeHumanAssets::global()
            .and_then(|a| a.proxies.get("hat_fedora"))
            .map(|p| p.texture_name.as_str())
            .filter(|s| !s.is_empty());
    }
    None
}

/// Builds a complete MakeHuman realistic human + 66-bone Mixamo rig + animations.
/// Returns `None` only if `assets/makehuman/` is unavailable on disk.
pub fn build_makehuman_model(
    params: &HumanParams,
    catalog: &TemplateCatalog,
) -> Option<Result<BuiltModel, MeshError>> {
    let assets = MakeHumanAssets::global()?;
    Some(build_with_assets(assets, params, catalog))
}

fn build_with_assets(
    assets: &MakeHumanAssets,
    params: &HumanParams,
    catalog: &TemplateCatalog,
) -> Result<BuiltModel, MeshError> {
    let morphed = morphs::evaluate_morphed_verts(assets, params);
    let skeleton = build_mixamo_skeleton(assets, &morphed);
    let bone_positions = skeleton.rest_positions();
    let height = bone_positions[BONE_HEAD_TOP_END].y.max(0.7);
    let gender = params.profile.gender;

    // External modular GLB templates override matching categories if user installed any
    let fit_ext = |cat, id: &str| catalog.fit(cat, id, &skeleton, height);
    let ext_hair = fit_ext(TemplateCategory::Hair, &params.hair.style_preset);
    let ext_top = fit_ext(TemplateCategory::Top, &params.wardrobe.top_id);
    let ext_bottom = fit_ext(TemplateCategory::Bottom, &params.wardrobe.bottom_id);
    let ext_shoes = fit_ext(TemplateCategory::Shoes, &params.wardrobe.shoe_id);
    let ext_hat = fit_ext(TemplateCategory::Hat, &params.wardrobe.hat_id);

    // Resolve active MakeHuman proxies for clothes/shoes so we collect deleteVerts masks
    let top_proxy = if ext_top.is_empty() {
        top_proxy_id(&params.wardrobe.top_id, gender).and_then(|id| assets.proxies.get(id))
    } else {
        None
    };
    let bottom_proxy = if ext_bottom.is_empty() {
        bottom_proxy_id(&params.wardrobe.bottom_id).and_then(|id| assets.proxies.get(id))
    } else {
        None
    };
    let shoe_proxy = if ext_shoes.is_empty() {
        shoe_proxy_id(&params.wardrobe.shoe_id).and_then(|id| assets.proxies.get(id))
    } else {
        None
    };

    let mut hidden_verts = HashSet::new();
    for proxy in [top_proxy, bottom_proxy, shoe_proxy].into_iter().flatten() {
        hidden_verts.extend(proxy.delete_verts.iter().copied());
    }

    let mut submeshes = Vec::with_capacity(12);

    // 1. Realistic MakeHuman Body Mesh (with all 10 fingers & 10 toes + hidden body culling)
    submeshes.push(build_body_submesh(assets, &morphed, &hidden_verts));

    // 2. MakeHuman Eyes
    if let Some(eyes) = assets.proxies.get("eyes_lowpoly") {
        submeshes.push(fit_proxy_submesh(
            eyes,
            "Eyes",
            MaterialSlot::Eyes,
            &morphed,
            &assets.base_joints,
            &assets.base_weights,
            None,
        ));
    }

    // 3. MakeHuman Eyebrows
    let eb_id = eyebrow_proxy_id(&params.face.eyebrow_preset);
    if let Some(eyebrow) = assets.proxies.get(eb_id) {
        submeshes.push(fit_proxy_submesh(
            eyebrow,
            "Eyebrows",
            MaterialSlot::Generic("mh_eyebrows".to_owned()),
            &morphed,
            &assets.base_joints,
            &assets.base_weights,
            None,
        ));
    }

    // 4. MakeHuman Hair (or Hijab / external GLB)
    if !ext_hair.is_empty() {
        submeshes.extend(ext_hair);
    } else if params.hair.style_preset == "hijab" {
        submeshes.push(build_fitted_hijab(&bone_positions));
    } else if let Some(pid) = hair_proxy_id(&params.hair.style_preset) {
        if let Some(hair) = assets.proxies.get(pid) {
            let head_pivot = bone_positions[BONE_HEAD];
            let vol = params.hair.hair_volume.clamp(0.5, 1.5);
            let len = params.hair.hair_length.clamp(0.5, 1.5);
            submeshes.push(fit_proxy_submesh(
                hair,
                "Hair",
                MaterialSlot::Hair,
                &morphed,
                &assets.base_joints,
                &assets.base_weights,
                Some(HairScale {
                    pivot: head_pivot,
                    volume: vol,
                    length: len,
                }),
            ));
        }
    }

    // 5. MakeHuman Wardrobe: Top, Bottom, Shoes
    if !ext_top.is_empty() {
        submeshes.extend(ext_top);
    } else if let Some(top) = top_proxy {
        submeshes.push(fit_proxy_submesh(
            top,
            "TopCloth",
            MaterialSlot::TopCloth,
            &morphed,
            &assets.base_joints,
            &assets.base_weights,
            None,
        ));
    }

    if !ext_bottom.is_empty() {
        submeshes.extend(ext_bottom);
    } else if let Some(bottom) = bottom_proxy {
        submeshes.push(fit_proxy_submesh(
            bottom,
            "BottomCloth",
            MaterialSlot::BottomCloth,
            &morphed,
            &assets.base_joints,
            &assets.base_weights,
            None,
        ));
    }

    if !ext_shoes.is_empty() {
        submeshes.extend(ext_shoes);
    } else if let Some(shoes) = shoe_proxy {
        submeshes.push(fit_proxy_submesh(
            shoes,
            "Shoes",
            MaterialSlot::Shoes,
            &morphed,
            &assets.base_joints,
            &assets.base_weights,
            None,
        ));
    }

    // 6. Hats (MakeHuman Fedora or cleanly anchored Cap/Beret/Peci/FieldHat/Helmet)
    if !ext_hat.is_empty() {
        submeshes.extend(ext_hat);
    } else if params.wardrobe.hat_id == "fedora" {
        if let Some(fedora) = assets.proxies.get("hat_fedora") {
            submeshes.push(fit_proxy_submesh(
                fedora,
                "Hat",
                MaterialSlot::Hat,
                &morphed,
                &assets.base_joints,
                &assets.base_weights,
                None,
            ));
        }
    } else if params.wardrobe.hat_id != "none" {
        if let Some(hat) = build_fitted_hat(&params.wardrobe.hat_id, &bone_positions) {
            submeshes.push(hat);
        }
    }

    // 7. Accessories anchored to exact MakeHuman bones
    for acc_id in &params.wardrobe.accessories {
        let ext_acc = fit_ext(TemplateCategory::Accessory, acc_id);
        if !ext_acc.is_empty() {
            submeshes.extend(ext_acc);
        } else if let Some(acc) = build_fitted_accessory(acc_id, &bone_positions) {
            submeshes.push(acc);
        }
    }

    // 8. Custom Logo Decals projected cleanly onto fitted TopCloth / Hat surfaces
    let decal_meshes = build_projected_decals(params, &submeshes, &bone_positions);
    submeshes.extend(decal_meshes);

    let age_profile = evaluate_age_profile(params.profile.age, params.profile.gender);
    let animations = builtin_animation_clips(&skeleton, &age_profile);
    let model = BuiltModel::new(GeneratorKind::Human, Some(skeleton), submeshes, animations);
    model.validate()?;
    Ok(model)
}

fn build_mixamo_skeleton(assets: &MakeHumanAssets, morphed: &[Vec3]) -> SkeletonData {
    let mut points = [Vec3::ZERO; BONE_COUNT];
    for (idx, vlist) in assets.bone_head_verts.iter().enumerate() {
        if idx == 0 || vlist.is_empty() {
            points[idx] = Vec3::ZERO;
            continue;
        }
        let mut sum = Vec3::ZERO;
        for &vi in vlist {
            sum += morphed[vi as usize];
        }
        points[idx] = sum / vlist.len() as f32;
    }
    build_skeleton_from_points(&points)
}

fn build_body_submesh(
    assets: &MakeHumanAssets,
    morphed: &[Vec3],
    hidden_verts: &HashSet<u32>,
) -> SubMesh {
    // Compute smooth area-weighted normals on shared 3D vertex positions FIRST
    // so UV seams never create visible hard shading lines!
    let mut vert_normals = vec![Vec3::ZERO; morphed.len()];
    let mut active_quads = Vec::with_capacity(assets.body_quads.len());
    for (q_idx, &q) in assets.body_quads.iter().enumerate() {
        // Hide quad if all 4 vertices are covered by clothing/shoes
        if !hidden_verts.is_empty() && q.iter().all(|v| hidden_verts.contains(v)) {
            continue;
        }
        active_quads.push(q_idx);
        accumulate_quad_normals(morphed, q, &mut vert_normals);
    }
    for n in &mut vert_normals {
        *n = n.try_normalize().unwrap_or(Vec3::Y);
    }

    // Deduplicate (pos_idx, uv_idx) pairs for clean UV seam rendering
    let mut pair_map: HashMap<(u32, u32), u32> = HashMap::with_capacity(morphed.len());
    let mut vertices = Vec::with_capacity(morphed.len());
    let mut indices = Vec::with_capacity(active_quads.len() * 6);

    for q_idx in active_quads {
        let qv = assets.body_quads[q_idx];
        let qu = assets.body_uv_quads[q_idx];
        let mut out_idx = [0_u32; 4];
        for c in 0..4 {
            let key = (qv[c], qu[c]);
            let id = *pair_map.entry(key).or_insert_with(|| {
                let new_id = vertices.len() as u32;
                let vi = qv[c] as usize;
                let ui = qu[c] as usize;
                let uv = assets.uvs.get(ui).copied().unwrap_or(Vec2::ZERO);
                vertices.push(Vertex {
                    position: morphed[vi].to_array(),
                    normal: vert_normals[vi].to_array(),
                    uv: uv.to_array(),
                    joints: assets.base_joints[vi],
                    weights: assets.base_weights[vi],
                });
                new_id
            });
            out_idx[c] = id;
        }
        push_quad_tris(&mut indices, out_idx);
    }

    SubMesh {
        name: "Skin".to_owned(),
        material_slot: MaterialSlot::Skin,
        vertices,
        indices,
    }
}

struct HairScale {
    pivot: Vec3,
    volume: f32,
    length: f32,
}

fn fit_proxy_submesh(
    proxy: &ProxyAsset,
    name: &str,
    slot: MaterialSlot,
    morphed: &[Vec3],
    base_joints: &[[u16; 4]],
    base_weights: &[[f32; 4]],
    hair_scale: Option<HairScale>,
) -> SubMesh {
    // MakeHuman exact diagonal tmatrix scale
    let mut scale = Vec3::ONE;
    for axis in 0..3 {
        let den = proxy.tmat_scale[axis];
        if den.abs() > 1.0e-5 {
            let v1 = proxy.tmat_scale_idx[axis * 2] as usize;
            let v2 = proxy.tmat_scale_idx[axis * 2 + 1] as usize;
            if v1 < morphed.len() && v2 < morphed.len() {
                let num = (morphed[v1][axis] - morphed[v2][axis]).abs();
                scale[axis] = (num / den).clamp(0.45, 2.2);
            }
        }
    }

    let n = proxy.ref_vidxs.len();
    let mut positions = Vec::with_capacity(n);
    let mut joints = Vec::with_capacity(n);
    let mut weights = Vec::with_capacity(n);

    for i in 0..n {
        let r = proxy.ref_vidxs[i];
        let w = proxy.ref_weights[i];
        let p0 = morphed[r[0] as usize];
        let p1 = morphed[r[1] as usize];
        let p2 = morphed[r[2] as usize];
        let mut pos = p0 * w[0] + p1 * w[1] + p2 * w[2] + proxy.offsets[i] * scale;

        if let Some(hs) = &hair_scale {
            let rel = pos - hs.pivot;
            let xz_scale = 1.0 + (hs.volume - 1.0) * 0.22;
            let y_scale = if rel.y < 0.0 {
                1.0 + (hs.length - 1.0) * 0.45
            } else {
                1.0 + (hs.volume - 1.0) * 0.16
            };
            pos = hs.pivot + Vec3::new(rel.x * xz_scale, rel.y * y_scale, rel.z * xz_scale);
        }

        positions.push(pos);
        let (j, wt) = transfer_skin_weights(r, w, base_joints, base_weights);
        joints.push(j);
        weights.push(wt);
    }

    let mut vert_normals = vec![Vec3::ZERO; n];
    for &q in &proxy.quad_verts {
        accumulate_quad_normals(&positions, q, &mut vert_normals);
    }
    for vn in &mut vert_normals {
        *vn = vn.try_normalize().unwrap_or(Vec3::Y);
    }

    let mut pair_map: HashMap<(u32, u32), u32> = HashMap::with_capacity(n);
    let mut vertices = Vec::with_capacity(n);
    let mut indices = Vec::with_capacity(proxy.quad_verts.len() * 6);

    for (q_idx, &qv) in proxy.quad_verts.iter().enumerate() {
        let qu = proxy.quad_uvs[q_idx];
        let mut out_idx = [0_u32; 4];
        for c in 0..4 {
            let key = (qv[c], qu[c]);
            let id = *pair_map.entry(key).or_insert_with(|| {
                let new_id = vertices.len() as u32;
                let vi = qv[c] as usize;
                let ui = qu[c] as usize;
                let uv = proxy.uvs.get(ui).copied().unwrap_or(Vec2::ZERO);
                vertices.push(Vertex {
                    position: positions[vi].to_array(),
                    normal: vert_normals[vi].to_array(),
                    uv: uv.to_array(),
                    joints: joints[vi],
                    weights: weights[vi],
                });
                new_id
            });
            out_idx[c] = id;
        }
        push_quad_tris(&mut indices, out_idx);
    }

    SubMesh {
        name: name.to_owned(),
        material_slot: slot,
        vertices,
        indices,
    }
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

fn accumulate_quad_normals(positions: &[Vec3], q: [u32; 4], normals: &mut [Vec3]) {
    let a = q[0] as usize;
    let b = q[1] as usize;
    let c = q[2] as usize;
    let d = q[3] as usize;
    if a >= positions.len() || b >= positions.len() || c >= positions.len() || d >= positions.len()
    {
        return;
    }
    let pa = positions[a];
    let pb = positions[b];
    let pc = positions[c];
    let n1 = (pb - pa).cross(pc - pa);
    normals[a] += n1;
    normals[b] += n1;
    normals[c] += n1;
    if d != c && d != a {
        let pd = positions[d];
        let n2 = (pc - pa).cross(pd - pa);
        normals[a] += n2;
        normals[c] += n2;
        normals[d] += n2;
    }
}

fn push_quad_tris(indices: &mut Vec<u32>, q: [u32; 4]) {
    indices.extend_from_slice(&[q[0], q[1], q[2]]);
    if q[3] != q[2] && q[3] != q[0] {
        indices.extend_from_slice(&[q[0], q[2], q[3]]);
    }
}

/// Projects every visible custom LogoDecal cleanly onto the fitted MakeHuman garment/hat surface.
fn build_projected_decals(
    params: &HumanParams,
    submeshes: &[SubMesh],
    bones: &[Vec3],
) -> Vec<SubMesh> {
    let mut out = Vec::new();
    let top = submeshes
        .iter()
        .find(|m| m.material_slot == MaterialSlot::TopCloth);
    let hat = submeshes.iter().find(|m| m.material_slot == MaterialSlot::Hat);
    let skin = submeshes
        .iter()
        .find(|m| m.material_slot == MaterialSlot::Skin);

    for decal in params
        .decals
        .iter()
        .filter(|d| d.visible && d.asset_id.is_some())
    {
        let target_mesh = match decal.target_zone {
            DecalZone::HatFront => hat.or(skin),
            _ => top.or(skin),
        };
        let Some(host) = target_mesh else {
            continue;
        };
        if let Some(patch) = project_decal_patch(decal, host, bones) {
            out.push(patch);
        }
    }
    out
}

fn project_decal_patch(decal: &LogoDecal, host: &SubMesh, bones: &[Vec3]) -> Option<SubMesh> {
    let chest = bones[BONE_SPINE2];
    let head = bones[BONE_HEAD];
    let head_top = bones[BONE_HEAD_TOP_END];
    let shoulder_l = bones[BONE_LEFT_ARM];
    let shoulder_r = bones[BONE_RIGHT_ARM];
    let shoulder_span = (shoulder_l.x - shoulder_r.x).abs().max(0.2);

    let (approx_center, dir, right_axis, up_axis, base_size, fallback_bone) =
        match decal.target_zone {
            DecalZone::ChestLeft => (
                chest + Vec3::new(shoulder_span * 0.24, 0.04, 0.14),
                Vec3::Z,
                Vec3::NEG_X,
                Vec3::Y,
                shoulder_span * 0.24,
                BONE_SPINE2,
            ),
            DecalZone::ChestRight => (
                chest + Vec3::new(-shoulder_span * 0.24, 0.04, 0.14),
                Vec3::Z,
                Vec3::NEG_X,
                Vec3::Y,
                shoulder_span * 0.24,
                BONE_SPINE2,
            ),
            DecalZone::BackCenter => (
                chest + Vec3::new(0.0, 0.03, -0.14),
                Vec3::NEG_Z,
                Vec3::X,
                Vec3::Y,
                shoulder_span * 0.45,
                BONE_SPINE2,
            ),
            DecalZone::SleeveLeft => (
                shoulder_l + Vec3::new(0.08, -0.05, 0.0),
                Vec3::X,
                Vec3::Z,
                Vec3::Y,
                shoulder_span * 0.20,
                BONE_LEFT_ARM,
            ),
            DecalZone::SleeveRight => (
                shoulder_r + Vec3::new(-0.08, -0.05, 0.0),
                Vec3::NEG_X,
                Vec3::NEG_Z,
                Vec3::Y,
                shoulder_span * 0.20,
                BONE_RIGHT_ARM,
            ),
            DecalZone::HatFront => (
                head.lerp(head_top, 0.65) + Vec3::new(0.0, 0.0, 0.12),
                Vec3::Z,
                Vec3::NEG_X,
                Vec3::Y,
                (head_top.y - head.y).max(0.12) * 0.35,
                BONE_HEAD,
            ),
        };

    let zone_shift = right_axis * (decal.offset_x * base_size * 0.55)
        + up_axis * (-decal.offset_y * base_size * 0.55);
    let query = approx_center + zone_shift;

    // Snap center to nearest outward-facing vertex on the fitted cloth/hat submesh
    let best = host
        .vertices
        .iter()
        .filter(|v| Vec3::from_array(v.normal).dot(dir) > 0.15)
        .min_by(|a, b| {
            let da = Vec3::from_array(a.position).distance_squared(query);
            let db = Vec3::from_array(b.position).distance_squared(query);
            da.total_cmp(&db)
        })?;

    let center = Vec3::from_array(best.position);
    let normal = Vec3::from_array(best.normal)
        .try_normalize()
        .unwrap_or(dir);
    let u_base = up_axis.cross(normal).try_normalize().unwrap_or(right_axis);
    let v_base = normal.cross(u_base).try_normalize().unwrap_or(up_axis);

    let rot = decal.rotation_deg.to_radians();
    let (sr, cr) = rot.sin_cos();
    let u_axis = u_base * cr + v_base * sr;
    let v_axis = -u_base * sr + v_base * cr;

    let half = base_size * 0.5 * decal.scale.clamp(0.1, 2.0);
    let lift = 0.0025;

    // Build a 3x3 curved surface-conforming decal grid so it hugs chest/sleeve curvature smoothly
    let mut vertices = Vec::with_capacity(9);
    let mut indices = Vec::with_capacity(24);
    for iy in 0..3 {
        let fv = iy as f32 * 0.5; // 0.0..=1.0 (top to bottom)
        let dy = (0.5 - fv) * 2.0 * half;
        for ix in 0..3 {
            let fu = ix as f32 * 0.5;
            let dx = (fu - 0.5) * 2.0 * half;
            let sample_p = center + u_axis * dx + v_axis * dy;
            // Gently project each grid vertex onto nearest host surface point
            let nearest = host
                .vertices
                .iter()
                .min_by(|a, b| {
                    let da = Vec3::from_array(a.position).distance_squared(sample_p);
                    let db = Vec3::from_array(b.position).distance_squared(sample_p);
                    da.total_cmp(&db)
                })
                .unwrap_or(best);
            let np = Vec3::from_array(nearest.position);
            let nn = Vec3::from_array(nearest.normal)
                .try_normalize()
                .unwrap_or(normal);
            // Blend projected height along normal to keep decal square & flat-smooth without jaggedness
            let depth = (np - sample_p).dot(normal);
            let pos = sample_p + normal * (depth.clamp(-0.015, 0.015) + lift);
            let joints = if nearest.weight_sum() > 0.5 {
                nearest.joints
            } else {
                [fallback_bone as u16, 0, 0, 0]
            };
            let weights = if nearest.weight_sum() > 0.5 {
                nearest.weights
            } else {
                [1.0, 0.0, 0.0, 0.0]
            };
            vertices.push(Vertex {
                position: pos.to_array(),
                normal: nn.to_array(),
                uv: [fu, fv],
                joints,
                weights,
            });
        }
    }
    for iy in 0..2 {
        for ix in 0..2 {
            let i0 = (iy * 3 + ix) as u32;
            let i1 = i0 + 1;
            let i2 = i0 + 4;
            let i3 = i0 + 3;
            indices.extend_from_slice(&[i0, i3, i2, i0, i2, i1]);
        }
    }

    Some(SubMesh {
        name: format!("LogoDecal.{}", decal.id),
        material_slot: MaterialSlot::Badge3D(decal.id),
        vertices,
        indices,
    })
}

/// Fitted smooth low-poly headwear anchored to the exact MakeHuman Head/HeadTop_End landmarks.
fn build_fitted_hat(hat_id: &str, bones: &[Vec3]) -> Option<SubMesh> {
    let head = bones[BONE_HEAD];
    let top = bones[BONE_HEAD_TOP_END];
    let head_h = (top.y - head.y).max(0.14);
    let r = head_h * 0.44;
    let center = Vec3::new(head.x, top.y - head_h * 0.22, head.z + r * 0.08);

    let (rings, brim) = match hat_id {
        "cap" => (
            vec![
                (0.00, r * 1.04, r * 1.14),
                (head_h * 0.14, r * 1.03, r * 1.12),
                (head_h * 0.25, r * 0.88, r * 0.94),
                (head_h * 0.31, r * 0.35, r * 0.38),
                (head_h * 0.32, 0.002, 0.002),
            ],
            Some((r * 1.05, r * 1.65, -0.006, true)),
        ),
        "beret_tni" => (
            vec![
                (-head_h * 0.02, r * 1.03, r * 1.10),
                (head_h * 0.08, r * 1.18, r * 1.24),
                (head_h * 0.22, r * 1.15, r * 1.20),
                (head_h * 0.28, r * 0.65, r * 0.68),
                (head_h * 0.29, 0.002, 0.002),
            ],
            None,
        ),
        "peci" => (
            vec![
                (0.00, r * 1.02, r * 1.18),
                (head_h * 0.22, r * 0.98, r * 1.16),
                (head_h * 0.34, r * 0.90, r * 1.10),
                (head_h * 0.36, 0.002, 0.002),
            ],
            None,
        ),
        "field_hat" => (
            vec![
                (0.00, r * 1.04, r * 1.12),
                (head_h * 0.18, r * 0.98, r * 1.06),
                (head_h * 0.30, r * 0.84, r * 0.92),
                (head_h * 0.32, 0.002, 0.002),
            ],
            Some((r * 1.04, r * 1.62, -0.012, false)),
        ),
        "helmet" => (
            vec![
                (-head_h * 0.12, r * 1.16, r * 1.26),
                (head_h * 0.06, r * 1.18, r * 1.28),
                (head_h * 0.22, r * 1.06, r * 1.14),
                (head_h * 0.34, r * 0.62, r * 0.66),
                (head_h * 0.38, 0.002, 0.002),
            ],
            None,
        ),
        _ => return None,
    };

    let segs = 20_usize;
    let mut positions = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();

    for (ri, &(dy, rx, rz)) in rings.iter().enumerate() {
        let v = 1.0 - ri as f32 / (rings.len() - 1).max(1) as f32;
        for si in 0..=segs {
            let u = si as f32 / segs as f32;
            let a = u * TAU;
            let tilt = if hat_id == "beret_tni" {
                (a.cos() * 0.14 + 0.06) * dy
            } else {
                0.0
            };
            let p = center + Vec3::new(a.sin() * rx + tilt, dy - tilt * 0.4, a.cos() * rz);
            positions.push(p);
            uvs.push(Vec2::new(u, v));
        }
    }

    let stride = segs + 1;
    for ri in 0..(rings.len() - 1) {
        for si in 0..segs {
            let a = (ri * stride + si) as u32;
            let b = a + 1;
            let c = ((ri + 1) * stride + si + 1) as u32;
            let d = ((ri + 1) * stride + si) as u32;
            indices.extend_from_slice(&[a, b, c, a, c, d]);
        }
    }

    if let Some((inner_r, outer_r, drop_y, front_only)) = brim {
        let base_idx = positions.len() as u32;
        let arc_segs = 14_usize;
        for si in 0..=arc_segs {
            let t = si as f32 / arc_segs as f32;
            let a = if front_only {
                (t - 0.5) * std::f32::consts::PI * 0.72
            } else {
                t * TAU
            };
            let p_in = center + Vec3::new(a.sin() * inner_r, 0.0, a.cos() * inner_r * 1.08);
            let p_out = center + Vec3::new(a.sin() * outer_r, drop_y, a.cos() * outer_r * 1.08);
            positions.push(p_in);
            uvs.push(Vec2::new(t, 0.9));
            positions.push(p_out);
            uvs.push(Vec2::new(t, 1.0));
        }
        for si in 0..arc_segs {
            let i0 = base_idx + (si * 2) as u32;
            let i1 = i0 + 1;
            let i2 = i0 + 3;
            let i3 = i0 + 2;
            indices.extend_from_slice(&[i0, i1, i2, i0, i2, i3]);
        }
    }

    Some(build_rigid_submesh(
        "Hat",
        MaterialSlot::Hat,
        &positions,
        &uvs,
        &indices,
        BONE_HEAD as u16,
    ))
}

fn build_fitted_hijab(bones: &[Vec3]) -> SubMesh {
    let head = bones[BONE_HEAD];
    let top = bones[BONE_HEAD_TOP_END];
    let chest = bones[BONE_SPINE2];
    let head_h = (top.y - head.y).max(0.14);
    let r = head_h * 0.48;
    let center = Vec3::new(head.x, head.y + head_h * 0.42, head.z - r * 0.04);

    let rings = [
        (chest.y - center.y + 0.04, r * 1.55, r * 1.30),
        (head.y - center.y - head_h * 0.08, r * 1.18, r * 1.16),
        (head.y - center.y + head_h * 0.25, r * 1.06, r * 1.12),
        (top.y - center.y - head_h * 0.04, r * 0.92, r * 0.98),
        (top.y - center.y + head_h * 0.05, 0.002, 0.002),
    ];

    let segs = 20_usize;
    let mut positions = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();
    for (ri, &(dy, rx, rz)) in rings.iter().enumerate() {
        let v = ri as f32 / (rings.len() - 1) as f32;
        for si in 0..=segs {
            let u = si as f32 / segs as f32;
            let a = u * TAU;
            // Open front face region smoothly on mid-head rings
            let mut z = a.cos() * rz;
            if ri == 2 && a.cos() > 0.35 {
                z *= 0.72;
            }
            positions.push(center + Vec3::new(a.sin() * rx, dy, z));
            uvs.push(Vec2::new(u, v));
        }
    }
    let stride = segs + 1;
    for ri in 0..(rings.len() - 1) {
        for si in 0..segs {
            // Leave face opening clean on the front middle ring
            let a_mid = (si as f32 + 0.5) / segs as f32 * TAU;
            if ri == 1 && a_mid.cos() > 0.55 {
                continue;
            }
            let a = (ri * stride + si) as u32;
            let b = a + 1;
            let c = ((ri + 1) * stride + si + 1) as u32;
            let d = ((ri + 1) * stride + si) as u32;
            indices.extend_from_slice(&[a, b, c, a, c, d]);
        }
    }
    build_rigid_submesh(
        "Hijab",
        MaterialSlot::Hair,
        &positions,
        &uvs,
        &indices,
        BONE_HEAD as u16,
    )
}

fn build_fitted_accessory(id: &str, bones: &[Vec3]) -> Option<SubMesh> {
    match id {
        "glasses_round" => {
            let eye_l = bones[hf_rig::skeleton::BONE_LEFT_EYE];
            let eye_r = bones[hf_rig::skeleton::BONE_RIGHT_EYE];
            let sep = (eye_l.x - eye_r.x).abs().max(0.05);
            let r = sep * 0.34;
            let mut pos = Vec::new();
            let mut uvs = Vec::new();
            let mut idx = Vec::new();
            for eye in [eye_l, eye_r] {
                let c = eye + Vec3::new(0.0, 0.0, r * 1.15);
                let base = pos.len() as u32;
                let segs = 16_usize;
                for s in 0..=segs {
                    let a = s as f32 / segs as f32 * TAU;
                    let dir = Vec3::new(a.cos(), a.sin(), 0.0);
                    pos.push(c + dir * (r * 0.84));
                    uvs.push(Vec2::ZERO);
                    pos.push(c + dir * r);
                    uvs.push(Vec2::ONE);
                }
                for s in 0..segs {
                    let i0 = base + (s * 2) as u32;
                    idx.extend_from_slice(&[i0, i0 + 1, i0 + 3, i0, i0 + 3, i0 + 2]);
                }
            }
            Some(build_rigid_submesh(
                "Glasses",
                MaterialSlot::Accessory,
                &pos,
                &uvs,
                &idx,
                BONE_HEAD as u16,
            ))
        }
        "nametag_plate" => {
            let chest = bones[BONE_SPINE2];
            let sh = (bones[BONE_LEFT_ARM].x - bones[BONE_RIGHT_ARM].x).abs().max(0.2);
            let c = chest + Vec3::new(-sh * 0.25, 0.03, 0.13);
            let hw = sh * 0.11;
            let hh = hw * 0.32;
            let pos = vec![
                c + Vec3::new(-hw, -hh, 0.0),
                c + Vec3::new(hw, -hh, 0.0),
                c + Vec3::new(hw, hh, 0.0),
                c + Vec3::new(-hw, hh, 0.0),
            ];
            let uvs = vec![
                Vec2::new(0.0, 1.0),
                Vec2::new(1.0, 1.0),
                Vec2::new(1.0, 0.0),
                Vec2::new(0.0, 0.0),
            ];
            let idx = vec![0, 1, 2, 0, 2, 3];
            Some(build_rigid_submesh(
                "Nametag",
                MaterialSlot::Accessory,
                &pos,
                &uvs,
                &idx,
                BONE_SPINE2 as u16,
            ))
        }
        _ => None,
    }
}

fn build_rigid_submesh(
    name: &str,
    slot: MaterialSlot,
    positions: &[Vec3],
    uvs: &[Vec2],
    indices: &[u32],
    bone: u16,
) -> SubMesh {
    let mut normals = vec![Vec3::ZERO; positions.len()];
    for tri in indices.as_chunks::<3>().0 {
        let a = tri[0] as usize;
        let b = tri[1] as usize;
        let c = tri[2] as usize;
        let n = (positions[b] - positions[a]).cross(positions[c] - positions[a]);
        normals[a] += n;
        normals[b] += n;
        normals[c] += n;
    }
    let vertices = positions
        .iter()
        .enumerate()
        .map(|(i, p)| Vertex {
            position: p.to_array(),
            normal: normals[i].try_normalize().unwrap_or(Vec3::Y).to_array(),
            uv: uvs.get(i).copied().unwrap_or(Vec2::ZERO).to_array(),
            joints: [bone, 0, 0, 0],
            weights: [1.0, 0.0, 0.0, 0.0],
        })
        .collect();
    SubMesh {
        name: name.to_owned(),
        material_slot: slot,
        vertices,
        indices: indices.to_vec(),
    }
}
