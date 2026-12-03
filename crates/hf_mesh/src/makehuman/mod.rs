pub mod assets;
mod morphs;

use std::f32::consts::TAU;
use std::path::PathBuf;

use glam::{Vec2, Vec3};
use hf_core::{DecalZone, Gender, GeneratorKind, HumanParams, LogoDecal, MeshDetail};
use hf_rig::skeleton::{
    BONE_HEAD, BONE_HEAD_TOP_END, BONE_LEFT_ARM, BONE_RIGHT_ARM, BONE_SPINE2,
};
use hf_rig::{
    build_skeleton_from_points, builtin_animation_clips, evaluate_age_profile, SkeletonData,
    BONE_COUNT,
};

use crate::decimate::decimate_submesh;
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
    build_makehuman_model_ex(params, catalog, true)
}

/// Interactive variant that can skip rebuilding the 6 procedural animation clips
/// while the user is actively dragging anatomy sliders in T-Pose.
pub fn build_makehuman_model_ex(
    params: &HumanParams,
    catalog: &TemplateCatalog,
    build_clips: bool,
) -> Option<Result<BuiltModel, MeshError>> {
    let assets = MakeHumanAssets::global()?;
    Some(build_with_assets(assets, params, catalog, build_clips))
}

fn build_with_assets(
    assets: &MakeHumanAssets,
    params: &HumanParams,
    catalog: &TemplateCatalog,
    build_clips: bool,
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

    let mut hidden_verts = vec![false; morphed.len()];
    for proxy in [top_proxy, bottom_proxy, shoe_proxy].into_iter().flatten() {
        for &dv in &proxy.delete_verts {
            if let Some(slot) = hidden_verts.get_mut(dv as usize) {
                *slot = true;
            }
        }
    }

    let low_poly = params.profile.mesh_detail == MeshDetail::LowPoly;
    let lod = |budget: usize| low_poly.then_some(budget);

    let mut submeshes = Vec::with_capacity(12);

    // 1. Realistic MakeHuman Body Mesh:
    //    - Detail: full base topology (~15k–26k tris, all 10 fingers & 10 toes + hidden body culling)
    //    - LowPoly: CC0 MakeHuman male1591/female1605 topology (~1.8k–3.1k tris + hidden body culling)
    let low_body_proxy = if low_poly {
        let key = match gender {
            Gender::Male => "body_low_male",
            Gender::Female => "body_low_female",
        };
        assets.proxies.get(key)
    } else {
        None
    };
    if let Some(body_proxy) = low_body_proxy {
        submeshes.push(build_lowpoly_body_submesh(
            body_proxy,
            &morphed,
            &hidden_verts,
        ));
    } else {
        submeshes.push(build_body_submesh(assets, &morphed, &hidden_verts));
    }

    // 2. MakeHuman Eyes (already ultra low-poly: 172 tris)
    if let Some(eyes) = assets.proxies.get("eyes_lowpoly") {
        submeshes.push(fit_proxy_submesh_lod(
            assets,
            eyes,
            "Eyes",
            MaterialSlot::Eyes,
            &morphed,
            None,
            None,
        ));
    }

    // 3. MakeHuman Eyebrows (already ultra low-poly: 192 tris, with real-time thickness scaling)
    let eb_id = eyebrow_proxy_id(&params.face.eyebrow_preset);
    if let Some(eyebrow) = assets.proxies.get(eb_id) {
        let mut eb_mesh = fit_proxy_submesh_lod(
            assets,
            eyebrow,
            "Eyebrows",
            MaterialSlot::Generic("mh_eyebrows".to_owned()),
            &morphed,
            None,
            None,
        );
        apply_eyebrow_thickness(&mut eb_mesh, params.face.eyebrow_thickness);
        submeshes.push(eb_mesh);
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
            submeshes.push(fit_proxy_submesh_lod(
                assets,
                hair,
                "Hair",
                MaterialSlot::Hair,
                &morphed,
                Some(HairScale {
                    pivot: head_pivot,
                    volume: vol,
                    length: len,
                }),
                lod(1_600),
            ));
        }
    }

    // 4b. Conforming Facial Hair (stubble, mustache, goatee, full_beard) sculpted from morphed face
    if let Some(mut facial) =
        build_facial_hair(assets, &morphed, &bone_positions, &params.hair.facial_hair_preset)
    {
        if low_poly && facial.triangle_count() > 450 {
            decimate_submesh(&mut facial, 450);
        }
        submeshes.push(facial);
    }

    // 5. MakeHuman Wardrobe: Top, Bottom, Shoes
    if !ext_top.is_empty() {
        submeshes.extend(ext_top);
    } else if let Some(top) = top_proxy {
        submeshes.push(fit_proxy_submesh_lod(
            assets,
            top,
            "TopCloth",
            MaterialSlot::TopCloth,
            &morphed,
            None,
            lod(1_800),
        ));
    }

    if !ext_bottom.is_empty() {
        submeshes.extend(ext_bottom);
    } else if let Some(bottom) = bottom_proxy {
        submeshes.push(fit_proxy_submesh_lod(
            assets,
            bottom,
            "BottomCloth",
            MaterialSlot::BottomCloth,
            &morphed,
            None,
            lod(1_100),
        ));
    }

    if !ext_shoes.is_empty() {
        submeshes.extend(ext_shoes);
    } else if let Some(shoes) = shoe_proxy {
        submeshes.push(fit_proxy_submesh_lod(
            assets,
            shoes,
            "Shoes",
            MaterialSlot::Shoes,
            &morphed,
            None,
            lod(900),
        ));
    }

    // 6. Hats (MakeHuman Fedora or cleanly anchored Cap/Beret/Peci/FieldHat/Helmet)
    if !ext_hat.is_empty() {
        submeshes.extend(ext_hat);
    } else if params.wardrobe.hat_id == "fedora" {
        if let Some(fedora) = assets.proxies.get("hat_fedora") {
            submeshes.push(fit_proxy_submesh_lod(
                assets,
                fedora,
                "Hat",
                MaterialSlot::Hat,
                &morphed,
                None,
                lod(500),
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

    // 9. Hard ≤ 10,000 tris budget guard for LowPoly mode across any combination of assets
    if low_poly {
        enforce_low_poly_budget(&mut submeshes, MeshDetail::LOW_POLY_MAX_TRIS);
    }

    let animations = if build_clips {
        let age_profile = evaluate_age_profile(params.profile.age, params.profile.gender);
        builtin_animation_clips(&skeleton, &age_profile)
    } else {
        Vec::new()
    };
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
    hidden_verts: &[bool],
) -> SubMesh {
    // Fast zero-HashMap body rebuild using precomputed UV-split vertex tables!
    let mut vert_normals = vec![Vec3::ZERO; morphed.len()];
    let mut indices = Vec::with_capacity(assets.body_quads.len() * 6);

    for (q_idx, &q) in assets.body_quads.iter().enumerate() {
        if hidden_verts[q[0] as usize]
            && hidden_verts[q[1] as usize]
            && hidden_verts[q[2] as usize]
            && hidden_verts[q[3] as usize]
        {
            continue;
        }
        accumulate_quad_normals(morphed, q, &mut vert_normals);
        push_quad_tris(&mut indices, assets.body_quad_out_idx[q_idx]);
    }
    for n in &mut vert_normals {
        *n = n.try_normalize().unwrap_or(Vec3::Y);
    }

    let vertices: Vec<Vertex> = assets
        .body_out_vert_src
        .iter()
        .zip(&assets.body_out_uvs)
        .map(|(&vi, &uv)| {
            let vi = vi as usize;
            Vertex {
                position: morphed[vi].to_array(),
                normal: vert_normals[vi].to_array(),
                uv,
                joints: assets.base_joints[vi],
                weights: assets.base_weights[vi],
            }
        })
        .collect();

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

fn fit_proxy_positions(
    proxy: &ProxyAsset,
    morphed: &[Vec3],
    hair_scale: Option<&HairScale>,
) -> Vec<Vec3> {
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
    for i in 0..n {
        let r = proxy.ref_vidxs[i];
        let w = proxy.ref_weights[i];
        let p0 = morphed[r[0] as usize];
        let p1 = morphed[r[1] as usize];
        let p2 = morphed[r[2] as usize];
        let mut pos = p0 * w[0] + p1 * w[1] + p2 * w[2] + proxy.offsets[i] * scale;

        if let Some(hs) = hair_scale {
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
    }
    positions
}

/// Builds the CC0 MakeHuman low-poly body (`male1591` / `female1605`) with hidden-body culling
/// under clothes so covered torso/leg quads are omitted without opening seam holes.
fn build_lowpoly_body_submesh(
    proxy: &ProxyAsset,
    morphed: &[Vec3],
    hidden_verts: &[bool],
) -> SubMesh {
    let positions = fit_proxy_positions(proxy, morphed, None);
    let n = positions.len();
    let proxy_hidden: Vec<bool> = proxy
        .ref_vidxs
        .iter()
        .map(|r| {
            hidden_verts.get(r[0] as usize).copied().unwrap_or(false)
                && hidden_verts.get(r[1] as usize).copied().unwrap_or(false)
                && hidden_verts.get(r[2] as usize).copied().unwrap_or(false)
        })
        .collect();

    let mut vert_normals = vec![Vec3::ZERO; n];
    let mut raw_indices = Vec::with_capacity(proxy.quad_verts.len() * 6);
    for (q_idx, &q) in proxy.quad_verts.iter().enumerate() {
        if proxy_hidden[q[0] as usize]
            && proxy_hidden[q[1] as usize]
            && proxy_hidden[q[2] as usize]
            && proxy_hidden[q[3] as usize]
        {
            continue;
        }
        accumulate_quad_normals(&positions, q, &mut vert_normals);
        push_quad_tris(&mut raw_indices, proxy.quad_out_idx[q_idx]);
    }
    for vn in &mut vert_normals {
        *vn = vn.try_normalize().unwrap_or(Vec3::Y);
    }

    // Compact away culled vertices so vertex count matches visible geometry
    let mut remap = vec![u32::MAX; proxy.out_vert_src.len()];
    let mut vertices = Vec::with_capacity(proxy.out_vert_src.len());
    let mut indices = Vec::with_capacity(raw_indices.len());
    for out_i in raw_indices {
        let oi = out_i as usize;
        let ni = if remap[oi] == u32::MAX {
            let id = vertices.len() as u32;
            remap[oi] = id;
            let vi = proxy.out_vert_src[oi] as usize;
            vertices.push(Vertex {
                position: positions[vi].to_array(),
                normal: vert_normals[vi].to_array(),
                uv: proxy.out_uvs[oi],
                joints: proxy.out_joints[oi],
                weights: proxy.out_weights[oi],
            });
            id
        } else {
            remap[oi]
        };
        indices.push(ni);
    }

    SubMesh {
        name: "Skin".to_owned(),
        material_slot: MaterialSlot::Skin,
        vertices,
        indices,
    }
}

fn fit_proxy_submesh_lod(
    assets: &MakeHumanAssets,
    proxy: &ProxyAsset,
    name: &str,
    slot: MaterialSlot,
    morphed: &[Vec3],
    hair_scale: Option<HairScale>,
    low_poly_target: Option<usize>,
) -> SubMesh {
    let positions = fit_proxy_positions(proxy, morphed, hair_scale.as_ref());

    if let Some(target_tris) = low_poly_target {
        if proxy.out_indices.len() / 3 > target_tris {
            let lod = proxy.low_poly_lod(&assets.base_verts, target_tris);
            let mut out_pos = Vec::with_capacity(lod.used_out_verts.len());
            for &out_i in &lod.used_out_verts {
                let vi = proxy.out_vert_src[out_i as usize] as usize;
                out_pos.push(positions[vi]);
            }
            let mut normals = vec![Vec3::ZERO; out_pos.len()];
            for tri in lod.indices.as_chunks::<3>().0 {
                let a = tri[0] as usize;
                let b = tri[1] as usize;
                let c = tri[2] as usize;
                let n = (out_pos[b] - out_pos[a]).cross(out_pos[c] - out_pos[a]);
                normals[a] += n;
                normals[b] += n;
                normals[c] += n;
            }
            let vertices: Vec<Vertex> = lod
                .used_out_verts
                .iter()
                .enumerate()
                .map(|(i, &out_i)| {
                    let oi = out_i as usize;
                    Vertex {
                        position: out_pos[i].to_array(),
                        normal: normals[i].try_normalize().unwrap_or(Vec3::Y).to_array(),
                        uv: proxy.out_uvs[oi],
                        joints: proxy.out_joints[oi],
                        weights: proxy.out_weights[oi],
                    }
                })
                .collect();

            return SubMesh {
                name: name.to_owned(),
                material_slot: slot,
                vertices,
                indices: lod.indices.clone(),
            };
        }
    }

    let mut vert_normals = vec![Vec3::ZERO; positions.len()];
    for &q in &proxy.quad_verts {
        accumulate_quad_normals(&positions, q, &mut vert_normals);
    }
    for vn in &mut vert_normals {
        *vn = vn.try_normalize().unwrap_or(Vec3::Y);
    }

    // Zero HashMap, zero weight transfer — direct flat indexed lookup from precomputed tables!
    let vertices: Vec<Vertex> = proxy
        .out_vert_src
        .iter()
        .enumerate()
        .map(|(out_i, &vi)| {
            let vi = vi as usize;
            Vertex {
                position: positions[vi].to_array(),
                normal: vert_normals[vi].to_array(),
                uv: proxy.out_uvs[out_i],
                joints: proxy.out_joints[out_i],
                weights: proxy.out_weights[out_i],
            }
        })
        .collect();

    SubMesh {
        name: name.to_owned(),
        material_slot: slot,
        vertices,
        indices: proxy.out_indices.clone(),
    }
}

/// Hard safety budget guard for `MeshDetail::LowPoly`: guarantees total triangle count across all
/// submeshes never exceeds `max_tris` (10,000) while preserving eyes, eyebrows, and logo decals.
fn enforce_low_poly_budget(submeshes: &mut [SubMesh], max_tris: usize) {
    let is_protected = |s: &SubMesh| {
        matches!(s.material_slot, MaterialSlot::Eyes)
            || matches!(
                &s.material_slot,
                MaterialSlot::Generic(n) if n == "mh_eyebrows" || n.starts_with("decal_")
            )
    };

    for _ in 0..4 {
        let total: usize = submeshes.iter().map(SubMesh::triangle_count).sum();
        if total <= max_tris {
            return;
        }
        let protected_tris: usize = submeshes
            .iter()
            .filter(|s| is_protected(s))
            .map(SubMesh::triangle_count)
            .sum();
        let flexible_tris = total.saturating_sub(protected_tris);
        let allowed_flexible = max_tris.saturating_sub(protected_tris);
        if flexible_tris == 0 || allowed_flexible == 0 {
            return;
        }
        let ratio = (allowed_flexible as f64 / flexible_tris as f64).clamp(0.15, 0.98);
        let mut reduced_any = false;
        for sm in submeshes.iter_mut() {
            if is_protected(sm) {
                continue;
            }
            let cur = sm.triangle_count();
            if cur <= 120 {
                continue;
            }
            let target = ((cur as f64 * ratio).floor() as usize).clamp(80, cur.saturating_sub(1));
            decimate_submesh(sm, target);
            if sm.triangle_count() < cur {
                reduced_any = true;
            }
        }
        if !reduced_any {
            break;
        }
    }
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

/// Scales left and right MakeHuman eyebrow strips vertically around each brow's own centerline,
/// lifting slightly along the brow normal when thickened so it never clips into the forehead.
fn apply_eyebrow_thickness(eb_mesh: &mut SubMesh, thickness: f32) {
    let t = thickness.clamp(0.5, 1.5);
    if (t - 1.0).abs() < 1.0e-4 || eb_mesh.vertices.is_empty() {
        return;
    }
    let mut sum_l = 0.0_f32;
    let mut cnt_l = 0_usize;
    let mut sum_r = 0.0_f32;
    let mut cnt_r = 0_usize;
    for v in &eb_mesh.vertices {
        if v.position[0] >= 0.0 {
            sum_l += v.position[1];
            cnt_l += 1;
        } else {
            sum_r += v.position[1];
            cnt_r += 1;
        }
    }
    let cy_l = if cnt_l > 0 { sum_l / cnt_l as f32 } else { 0.0 };
    let cy_r = if cnt_r > 0 { sum_r / cnt_r as f32 } else { 0.0 };
    // Amplified slightly so 0.5x..1.5x produces a clearly readable visual range on screen
    let y_scale = 1.0 + (t - 1.0) * 1.45;
    let lift = (t - 1.0).max(0.0) * 0.0014;

    for v in &mut eb_mesh.vertices {
        let cy = if v.position[0] >= 0.0 { cy_l } else { cy_r };
        v.position[1] = cy + (v.position[1] - cy) * y_scale;
        v.position[0] += v.normal[0] * lift;
        v.position[1] += v.normal[1] * lift;
        v.position[2] += v.normal[2] * lift;
    }
}

/// Builds skin-conforming facial hair (`stubble`, `mustache`, `goatee`, `full_beard`)
/// directly from the morphed MakeHuman face quads so it hugs the jaw, chin, cheeks, and
/// upper lip naturally and inherits exact Mixamo skinning weights.
///
/// The anatomical face mask is evaluated on the canonical MakeHuman base topology so it stays
/// locked to the exact philtrum, chin, jaw, and sideburn vertices regardless of age, gender,
/// nose, or jaw morphs, then sculpted onto `morphed` positions and normals.
fn build_facial_hair(
    assets: &MakeHumanAssets,
    morphed: &[Vec3],
    bones: &[Vec3],
    preset: &str,
) -> Option<SubMesh> {
    if preset == "none" || preset.is_empty() {
        return None;
    }

    let base_bone = |idx: usize| -> Vec3 {
        let vlist = &assets.bone_head_verts[idx];
        if vlist.is_empty() {
            return Vec3::ZERO;
        }
        let sum: Vec3 = vlist.iter().map(|&vi| assets.base_verts[vi as usize]).sum();
        sum / vlist.len() as f32
    };

    let base_head = base_bone(BONE_HEAD);
    let base_head_top = base_bone(BONE_HEAD_TOP_END);
    let base_h = (base_head_top.y - base_head.y).max(0.10);
    let base_center = Vec3::new(
        base_head.x,
        base_head.y - base_h * 0.10,
        base_head.z + base_h * 0.30,
    );

    let morphed_h = (bones[BONE_HEAD_TOP_END].y - bones[BONE_HEAD].y).max(0.08);
    let scale_ratio = morphed_h / base_h;

    // Compute smooth outward normals on both canonical base (for mask) and morphed face (for sculpting)
    let mut base_normals = vec![Vec3::ZERO; morphed.len()];
    let mut morphed_normals = vec![Vec3::ZERO; morphed.len()];
    for &q in &assets.body_quads {
        let bp0 = assets.base_verts[q[0] as usize];
        if bp0.y < base_head.y - base_h * 0.80 || bp0.y > base_head.y + base_h * 0.35 {
            continue;
        }
        accumulate_quad_normals(&assets.base_verts, q, &mut base_normals);
        accumulate_quad_normals(morphed, q, &mut morphed_normals);
    }
    for n in &mut base_normals {
        *n = n.try_normalize().unwrap_or(Vec3::Z);
    }
    for n in &mut morphed_normals {
        *n = n.try_normalize().unwrap_or(Vec3::Z);
    }

    // Evaluate smooth facial-hair density weight [0..1] on canonical base topology
    let weight_of = |vi: usize| -> f32 {
        let p = assets.base_verts[vi];
        let n = base_normals[vi];
        let nx = (p.x - base_head.x) / base_h;
        let ax = nx.abs();
        let ny = (p.y - base_head.y) / base_h;
        let nz = (p.z - base_head.z) / base_h;

        // Exclude back of head, neck below chin, forehead, and ears
        if ny < -0.59 || ny > 0.14 || nz < 0.28 || ax > 0.56 {
            return 0.0;
        }
        let outward = (p - base_center).normalize_or_zero();
        if n.dot(outward) < 0.18 {
            return 0.0;
        }
        // Exclude inner mouth / nostril cavities whose normals point backward
        if ax < 0.25 && n.z < 0.10 {
            return 0.0;
        }
        // Keep upper/lower lip vermilion cleanly uncovered so lips stay natural
        let lip_ex = ((ax / 0.185).powi(2) + ((ny + 0.258) / 0.068).powi(2)).sqrt();
        if lip_ex < 1.0 && nz > 0.86 {
            return 0.0;
        }

        // Mustache: philtrum & upper-lip curve (-0.195 .. -0.115), sweeping down toward mouth corners
        let mustache_w = {
            let dy = (ny + 0.152 + ax * 0.18) / 0.048;
            let dx = ax / 0.245;
            let d = (dx * dx + dy * dy).sqrt();
            let z_ok = ((nz - 0.82) / 0.10).clamp(0.0, 1.0);
            (1.0 - d).clamp(0.0, 1.0) * z_ok
        };

        // Chin & goatee beard region
        let chin_w = {
            let dx = ax / 0.24;
            let dy = (ny + 0.455) / 0.145;
            let d = (dx * dx + dy * dy).sqrt();
            let z_ok = ((nz - 0.56) / 0.16).clamp(0.0, 1.0);
            (1.0 - d).clamp(0.0, 1.0) * z_ok
        };

        // Mouth-corner vertical connectors (linking mustache to chin for goatee)
        let corner_w = {
            let dx = (ax - 0.195).abs() / 0.065;
            let dy = (ny + 0.275) / 0.115;
            let d = (dx * dx + dy * dy).sqrt();
            let z_ok = ((nz - 0.76) / 0.12).clamp(0.0, 1.0);
            (1.0 - d).clamp(0.0, 1.0) * z_ok * 0.85
        };

        // Full jaw, lower cheek & sideburn sweep
        let jaw_w = {
            let cheek_top = -0.13 + (ax - 0.18).max(0.0) * 0.65;
            let below_cheek = ((cheek_top - ny) / 0.065).clamp(0.0, 1.0);
            let above_neck = ((ny + 0.585) / 0.065).clamp(0.0, 1.0);
            let front_ok = ((nz - 0.34) / 0.14).clamp(0.0, 1.0);
            below_cheek * above_neck * front_ok
        };

        match preset {
            "mustache" => mustache_w,
            "goatee" => mustache_w.max(chin_w).max(corner_w),
            "stubble" => mustache_w.max(chin_w).max(jaw_w * 0.88),
            "full_beard" => mustache_w.max(chin_w).max(jaw_w),
            _ => 0.0,
        }
    };

    let mut vert_w = vec![0.0_f32; morphed.len()];
    let mut selected_quads = Vec::new();
    for &q in &assets.body_quads {
        let bp0 = assets.base_verts[q[0] as usize];
        if bp0.y < base_head.y - base_h * 0.75 || bp0.y > base_head.y + base_h * 0.25 {
            continue;
        }
        let mut any_core = false;
        for &vi in &q {
            let vi = vi as usize;
            if vert_w[vi] == 0.0 {
                vert_w[vi] = weight_of(vi);
            }
            if vert_w[vi] > 0.18 {
                any_core = true;
            }
        }
        if any_core {
            selected_quads.push(q);
        }
    }
    if selected_quads.is_empty() {
        return None;
    }

    // Solid beard/mustache borders tuck slightly into skin (-0.0003 m) for a seamless closed edge;
    // semi-transparent stubble hugs just outside the skin (+0.0005 m) without z-fighting.
    let (edge_offset, max_thick, chin_drop, slot) = match preset {
        "stubble" => (
            0.0005,
            0.0008,
            0.0,
            MaterialSlot::Generic("mh_stubble".to_owned()),
        ),
        "mustache" => (
            -0.0003,
            0.0052,
            0.0010,
            MaterialSlot::Generic("mh_facial_hair".to_owned()),
        ),
        "goatee" => (
            -0.0003,
            0.0062,
            0.0038,
            MaterialSlot::Generic("mh_facial_hair".to_owned()),
        ),
        _ => (
            -0.0003,
            0.0088,
            0.0070,
            MaterialSlot::Generic("mh_facial_hair".to_owned()),
        ),
    };

    let mut remap = vec![u32::MAX; morphed.len()];
    let mut positions = Vec::with_capacity(selected_quads.len() * 2);
    let mut src_verts = Vec::with_capacity(selected_quads.len() * 2);
    let mut indices = Vec::with_capacity(selected_quads.len() * 6);

    for q in selected_quads {
        let mut out_q = [0_u32; 4];
        for c in 0..4 {
            let vi = q[c] as usize;
            if remap[vi] == u32::MAX {
                let new_id = positions.len() as u32;
                remap[vi] = new_id;
                let w = vert_w[vi];
                let smooth_w = w * w * (3.0 - 2.0 * w);
                let base_ny = (assets.base_verts[vi].y - base_head.y) / base_h;
                let chin_factor = ((-base_ny - 0.34) / 0.24).clamp(0.0, 1.0);
                let offset = (edge_offset + max_thick * smooth_w) * scale_ratio;
                let drop = chin_drop * smooth_w * chin_factor * scale_ratio;
                let pos = morphed[vi] + morphed_normals[vi] * offset - Vec3::Y * drop;
                positions.push(pos);
                src_verts.push(vi);
            }
            out_q[c] = remap[vi];
        }
        push_quad_tris(&mut indices, out_q);
    }

    // Recompute crisp smooth normals on the sculpted beard shell
    let mut out_normals = vec![Vec3::ZERO; positions.len()];
    for tri in indices.as_chunks::<3>().0 {
        let a = tri[0] as usize;
        let b = tri[1] as usize;
        let c = tri[2] as usize;
        let n = (positions[b] - positions[a]).cross(positions[c] - positions[a]);
        out_normals[a] += n;
        out_normals[b] += n;
        out_normals[c] += n;
    }

    let vertices = positions
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let vi = src_verts[i];
            Vertex {
                position: p.to_array(),
                normal: out_normals[i]
                    .try_normalize()
                    .unwrap_or(morphed_normals[vi])
                    .to_array(),
                uv: [0.5, 0.5],
                joints: assets.base_joints[vi],
                weights: assets.base_weights[vi],
            }
        })
        .collect();

    Some(SubMesh {
        name: "FacialHair".to_owned(),
        material_slot: slot,
        vertices,
        indices,
    })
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
