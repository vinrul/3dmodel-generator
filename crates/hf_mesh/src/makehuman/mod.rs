pub mod assets;
mod morphs;

use std::f32::consts::{PI, TAU};
use std::path::PathBuf;

use glam::{Vec2, Vec3};
use hf_core::{DecalZone, EyewearStyle, Gender, GeneratorKind, HumanParams, LogoDecal, MaskStyle, MeshDetail};
use hf_rig::skeleton::{
    BONE_HEAD, BONE_HEAD_TOP_END, BONE_LEFT_ARM, BONE_LEFT_EYE, BONE_NECK, BONE_RIGHT_ARM,
    BONE_RIGHT_EYE, BONE_SPINE2,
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
        "wavy_ikal" => Some("hair_bob02"),
        "braid" | "curly_keriting" => Some("hair_braid01"),
        "curly_afro" => Some("hair_afro01"),
        "bob" => Some("hair_bob01"),
        "ponytail" => Some("hair_ponytail01"),
        "bun" | "sanggul" | "sangul" => Some("hair_ponytail01"),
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

    // Pre-build TopCloth submesh when hijab is active so the hijab shawl can conform
    // smoothly onto the exact chest, back, and shoulder surface of the worn garment.
    let fitted_top_submesh: Option<SubMesh> = if ext_top.is_empty() {
        top_proxy.map(|top| {
            fit_proxy_submesh_lod(
                assets,
                top,
                "TopCloth",
                MaterialSlot::TopCloth,
                &morphed,
                None,
                lod(1_800),
            )
        })
    } else {
        None
    };

    // 4. MakeHuman Hair (or sculpted Sanggul Bun / Hijab / external GLB)
    let hair_vol = params.hair.hair_volume.clamp(0.5, 1.5);
    let hair_len = params.hair.hair_length.clamp(0.5, 1.5);
    if !ext_hair.is_empty() {
        submeshes.extend(ext_hair);
    } else if params.hair.style_preset == "hijab" {
        let mut garment_pts: Vec<Vec3> = Vec::new();
        if !ext_top.is_empty() {
            for sm in &ext_top {
                garment_pts.extend(sm.vertices.iter().map(|v| Vec3::from_array(v.position)));
            }
        } else if let Some(ref top_sm) = fitted_top_submesh {
            garment_pts.extend(top_sm.vertices.iter().map(|v| Vec3::from_array(v.position)));
        }
        let mut hijab =
            build_fitted_hijab(&morphed, &garment_pts, &bone_positions, hair_vol, hair_len);
        if low_poly && hijab.triangle_count() > 1_400 {
            decimate_submesh(&mut hijab, 1_400);
        }
        submeshes.push(hijab);
    } else if matches!(
        params.hair.style_preset.as_str(),
        "bun" | "sanggul" | "sangul"
    ) {
        if let Some(mut bun) = build_fitted_bun(
            assets,
            &morphed,
            &bone_positions,
            hair_vol,
            hair_len,
        ) {
            if low_poly && bun.triangle_count() > 1_600 {
                decimate_submesh(&mut bun, 1_600);
            }
            submeshes.push(bun);
        }
    } else if let Some(pid) = hair_proxy_id(&params.hair.style_preset) {
        if let Some(hair) = assets.proxies.get(pid) {
            let head_pivot = bone_positions[BONE_HEAD];
            let mut hair_mesh = fit_proxy_submesh_lod(
                assets,
                hair,
                "Hair",
                MaterialSlot::Hair,
                &morphed,
                Some(HairScale {
                    pivot: head_pivot,
                    volume: hair_vol,
                    length: hair_len,
                }),
                lod(1_600),
            );
            if params.hair.style_preset == "wavy_ikal" {
                apply_wavy_hair_deformation(&mut hair_mesh, &bone_positions);
            }
            submeshes.push(hair_mesh);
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
    } else if let Some(top_sm) = fitted_top_submesh {
        submeshes.push(top_sm);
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
    let accessories = &params.wardrobe.accessories;
    let eyewear_index = accessories.iter().rposition(|id| EyewearStyle::from_id(id).is_some());
    let mask_index = accessories.iter().rposition(|id| MaskStyle::from_id(id).is_some());
    for (index, acc_id) in accessories.iter().enumerate() {
        let eyewear = EyewearStyle::from_id(acc_id);
        let mask = MaskStyle::from_id(acc_id);
        if (eyewear.is_some() && Some(index) != eyewear_index)
            || (mask.is_some() && Some(index) != mask_index)
        {
            continue;
        }
        let ext_acc = fit_ext(TemplateCategory::Accessory, acc_id);
        if !ext_acc.is_empty() {
            submeshes.extend(ext_acc);
        } else if let Some(style) = eyewear {
            let eyes = [bone_positions[BONE_LEFT_EYE], bone_positions[BONE_RIGHT_EYE]];
            let spacing = (eyes[0].x - eyes[1].x).abs();
            // Upper ear root and rear helix landmarks in the bundled MakeHuman topology.
            let ears = [(12024, 12018, 1.0), (5425, 5419, -1.0)].map(|(seat, rear, side)| {
                crate::eyewear::EarFit {
                    seat: morphed[seat] + Vec3::X * (side * spacing * 0.022),
                    behind: morphed[rear] - Vec3::new(side * 0.08, 0.09, 0.115) * spacing,
                }
            });
            let parts = crate::eyewear::build(style, eyes, ears, &submeshes);
            submeshes.extend(parts);
        } else if let Some(style) = mask {
            let fit = crate::mask::Fit {
                eyes: (bone_positions[BONE_LEFT_EYE] + bone_positions[BONE_RIGHT_EYE]) * 0.5,
                chin: morphed[5211],
                neck: bone_positions[BONE_NECK],
                // Each loop follows the upper helix, rear edge and underside of the lobe.
                ears: [
                    (12024, [12014, 12015, 12018, 12030, 12027]),
                    (5425, [5415, 5416, 5419, 5431, 5428]),
                ].map(|(root, rim)| crate::mask::Ear {
                    root: morphed[root],
                    rim: rim.map(|vertex| morphed[vertex]),
                }),
            };
            let parts = crate::mask::build(style, &fit, &submeshes[0]);
            submeshes.extend(parts);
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
        matches!(s.material_slot, MaterialSlot::Eyes | MaterialSlot::EyewearFrame(_) | MaterialSlot::EyewearLens(_) | MaterialSlot::MaskCloth(_) | MaterialSlot::MaskElastic)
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

struct HeadLandmarks {
    head: Vec3,
    neck: Vec3,
    chest: Vec3,
    head_h: f32,
    eye_y: f32,
    crown_y: f32,
    chin_y: f32,
    chin_z: f32,
    skull_min_z: f32,
    skull_center_y: f32,
    skull_center_z: f32,
    skull_ry: f32,
    skull_rz: f32,
    skull_side_x: f32,
    ear_max_x: f32,
    shoulder_half_x: f32,
}

fn measure_head_landmarks(morphed: &[Vec3], bones: &[Vec3]) -> HeadLandmarks {
    let head = bones[BONE_HEAD];
    let top = bones[BONE_HEAD_TOP_END];
    let neck = bones[BONE_NECK];
    let chest = bones[BONE_SPINE2];
    let head_h = (top.y - head.y).max(0.08);
    let eye_y = 0.5 * (bones[BONE_LEFT_EYE].y + bones[BONE_RIGHT_EYE].y);
    let shoulder_half_x = ((bones[BONE_LEFT_ARM].x - bones[BONE_RIGHT_ARM].x).abs() * 0.5)
        .max(head_h * 1.05);

    let mut crown_y = top.y + head_h * 0.05;
    let mut skull_min_z = f32::INFINITY;
    let mut forehead_max_z = f32::NEG_INFINITY;
    let mut ear_max_x = head_h * 0.62;
    let mut skull_side_x = head_h * 0.56;
    let mut chin_y = f32::INFINITY;
    let mut chin_z = head.z + head_h * 0.90;

    for &p in morphed {
        let ax = (p.x - head.x).abs();
        if p.y >= neck.y - head_h * 0.20 && ax < head_h * 1.45 {
            if p.y > crown_y {
                crown_y = p.y;
            }
            if p.y >= neck.y + head_h * 0.20 {
                if p.z < skull_min_z {
                    skull_min_z = p.z;
                }
                if ax > ear_max_x {
                    ear_max_x = ax;
                }
            }
            if p.y >= eye_y + head_h * 0.16 && ax > skull_side_x {
                skull_side_x = ax;
            }
            if p.y >= eye_y + head_h * 0.22 && ax < head_h * 0.35 && p.z > forehead_max_z {
                forehead_max_z = p.z;
            }
            if p.y >= neck.y - head_h * 0.15
                && p.y <= eye_y - head_h * 0.35
                && p.z > head.z + head_h * 0.50
                && ax < head_h * 0.24
                && p.y < chin_y
            {
                chin_y = p.y;
                chin_z = p.z;
            }
        }
    }

    if !skull_min_z.is_finite() {
        skull_min_z = head.z - head_h * 0.48;
    }
    if !forehead_max_z.is_finite() {
        forehead_max_z = head.z + head_h * 0.95;
    }
    if !chin_y.is_finite() {
        chin_y = head.y - head_h * 0.58;
    }

    let skull_center_z = 0.5 * (skull_min_z + forehead_max_z);
    let skull_rz = (0.5 * (forehead_max_z - skull_min_z)).max(head_h * 0.55);
    let skull_center_y = 0.5 * (chin_y + crown_y) + head_h * 0.10;
    let skull_ry = (crown_y - skull_center_y).max(head_h * 0.55);

    HeadLandmarks {
        head,
        neck,
        chest,
        head_h,
        eye_y,
        crown_y,
        chin_y,
        chin_z,
        skull_min_z,
        skull_center_y,
        skull_center_z,
        skull_ry,
        skull_rz,
        skull_side_x,
        ear_max_x,
        shoulder_half_x,
    }
}

/// Applies natural S-wave ripples along the hanging mid-to-lower strands of `wavy_ikal` hair
/// while keeping the scalp crown flush with the head.
fn apply_wavy_hair_deformation(hair_mesh: &mut SubMesh, bones: &[Vec3]) {
    if hair_mesh.vertices.is_empty() {
        return;
    }
    let head = bones[BONE_HEAD];
    let top = bones[BONE_HEAD_TOP_END];
    let head_h = (top.y - head.y).max(0.10);
    let wave_start_y = head.y + head_h * 0.42;
    let scale = head_h / 0.1429;

    for v in &mut hair_mesh.vertices {
        let p = Vec3::from_array(v.position);
        let drop = (wave_start_y - p.y).max(0.0);
        if drop <= 1.0e-4 {
            continue;
        }
        let fade = (drop / (head_h * 0.55)).clamp(0.0, 1.0);
        let fade = fade * fade * (3.0 - 2.0 * fade);
        let dx = p.x - head.x;
        let dz = p.z - (head.z + head_h * 0.25);
        let angle = dx.atan2(dz);
        let radial = Vec3::new(dx, 0.0, dz).normalize_or_zero();
        let tangent = Vec3::new(-radial.z, 0.0, radial.x);
        let freq = 26.0 / scale.max(0.4);
        let wave_r = (drop * freq + angle * 2.0).sin() * 0.0085 * scale * fade;
        let wave_t = (drop * freq * 0.85 + angle * 3.0).cos() * 0.0055 * scale * fade;
        let shifted = p + radial * wave_r + tangent * wave_t;
        v.position = shifted.to_array();
    }
    recompute_submesh_normals(hair_mesh);
}

fn recompute_submesh_normals(mesh: &mut SubMesh) {
    let mut normals = vec![Vec3::ZERO; mesh.vertices.len()];
    for tri in mesh.indices.as_chunks::<3>().0 {
        let a = tri[0] as usize;
        let b = tri[1] as usize;
        let c = tri[2] as usize;
        if a >= mesh.vertices.len() || b >= mesh.vertices.len() || c >= mesh.vertices.len() {
            continue;
        }
        let pa = Vec3::from_array(mesh.vertices[a].position);
        let pb = Vec3::from_array(mesh.vertices[b].position);
        let pc = Vec3::from_array(mesh.vertices[c].position);
        let n = (pb - pa).cross(pc - pa);
        normals[a] += n;
        normals[b] += n;
        normals[c] += n;
    }
    for (v, n) in mesh.vertices.iter_mut().zip(normals) {
        v.normal = n.try_normalize().unwrap_or(Vec3::Y).to_array();
    }
}

/// Builds a sleek pulled-back Sanggul (high-back donut bun with a 3-strand braided ring
/// around its base) using the MakeHuman pulled-back ponytail scalp cap + sculpted 3D donut
/// torus and interwoven braided base ring sharing `hair_ponytail01.png`.
fn build_fitted_bun(
    assets: &MakeHumanAssets,
    morphed: &[Vec3],
    bones: &[Vec3],
    volume: f32,
    length: f32,
) -> Option<SubMesh> {
    let proxy = assets.proxies.get("hair_ponytail01")?;
    let lm = measure_head_landmarks(morphed, bones);
    let s = lm.head_h / 0.1429;
    let bun_mul = (0.78 + 0.22 * volume) * (0.88 + 0.12 * length);

    // 1. Separate pulled-back scalp cap components from the hanging ponytail tail on canonical base
    let base_bone = |idx: usize| -> Vec3 {
        let vlist = &assets.bone_head_verts[idx];
        if vlist.is_empty() {
            return Vec3::ZERO;
        }
        let sum: Vec3 = vlist.iter().map(|&vi| assets.base_verts[vi as usize]).sum();
        sum / vlist.len() as f32
    };
    let base_head = base_bone(BONE_HEAD);
    let base_top = base_bone(BONE_HEAD_TOP_END);
    let base_h = (base_top.y - base_head.y).max(0.10);

    let base_proxy_pos = fit_proxy_positions(proxy, &assets.base_verts, None);
    let n = base_proxy_pos.len();
    let mut uf_parent: Vec<usize> = (0..n).collect();
    let find = |parents: &mut [usize], mut a: usize| -> usize {
        while parents[a] != a {
            parents[a] = parents[parents[a]];
            a = parents[a];
        }
        a
    };
    for &q in &proxy.quad_verts {
        let r0 = find(&mut uf_parent, q[0] as usize);
        for &c in &q[1..] {
            let rc = find(&mut uf_parent, c as usize);
            if rc != r0 {
                uf_parent[rc] = r0;
            }
        }
    }
    let mut comp_min_y = vec![f32::INFINITY; n];
    let mut comp_max_z = vec![f32::NEG_INFINITY; n];
    for (i, &p) in base_proxy_pos.iter().enumerate() {
        let r = find(&mut uf_parent, i);
        if p.y < comp_min_y[r] {
            comp_min_y[r] = p.y;
        }
        if p.z > comp_max_z[r] {
            comp_max_z[r] = p.z;
        }
    }

    // Fit scalp cap onto morphed head with subtle scalp volume scaling
    let mut positions = fit_proxy_positions(
        proxy,
        morphed,
        Some(&HairScale {
            pivot: lm.head,
            volume: 1.0 + (volume - 1.0) * 0.45,
            length: 1.0,
        }),
    );

    // Anchor donut bun on the upper-back of the skull (tilted ~30 deg upward from horizontal)
    let bun_axis = Vec3::new(0.0, 0.50, -0.866).normalize();
    let u_dir = Vec3::NEG_X;
    let v_raw = bun_axis.cross(Vec3::X).normalize();
    let v_dir = if u_dir.cross(v_raw).dot(bun_axis) >= 0.0 {
        v_raw
    } else {
        -v_raw
    };
    let skull_c = Vec3::new(lm.head.x, lm.skull_center_y, lm.skull_center_z);
    // Seat deeply against the actual curved back-of-skull surface so there is zero air gap
    let exit = skull_c
        + Vec3::new(0.0, lm.skull_ry * bun_axis.y, lm.skull_rz * bun_axis.z)
        - bun_axis * (0.011 * s);

    // Tuck only the extreme rear ponytail knot tip cleanly outside skull skin, inside the bun
    let tuck_z = lm.skull_min_z - 0.005 * s;
    for p in &mut positions {
        if p.z < tuck_z {
            p.z = tuck_z;
        }
    }

    let mut vert_normals = vec![Vec3::ZERO; n];
    let mut kept_quads = Vec::with_capacity(proxy.quad_verts.len() / 2);
    for (q_idx, &q) in proxy.quad_verts.iter().enumerate() {
        let r = find(&mut uf_parent, q[0] as usize);
        if comp_max_z[r] > base_head.z - 0.025 && comp_min_y[r] > base_head.y - base_h * 0.45 {
            accumulate_quad_normals(&positions, q, &mut vert_normals);
            kept_quads.push(q_idx);
        }
    }
    for vn in &mut vert_normals {
        *vn = vn.try_normalize().unwrap_or(Vec3::Y);
    }

    let mut remap = vec![u32::MAX; proxy.out_vert_src.len()];
    let mut vertices = Vec::with_capacity(proxy.out_vert_src.len() / 2 + 1_800);
    let mut indices = Vec::with_capacity(kept_quads.len() * 6 + 6_000);
    for q_idx in kept_quads {
        let q_out = proxy.quad_out_idx[q_idx];
        let mut mapped = [0_u32; 4];
        for c in 0..4 {
            let oi = q_out[c] as usize;
            if remap[oi] == u32::MAX {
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
            }
            mapped[c] = remap[oi];
        }
        push_quad_tris(&mut indices, mapped);
    }

    // Close the tiny native ponytail-exit gap on the back of hair_ponytail01's scalp cap
    // by adding a subtle conforming rear hair patch behind the skull under the bun base.
    {
        let patch_rows = 4_usize;
        let patch_cols = 6_usize;
        let mut p_pos = Vec::with_capacity((patch_rows + 1) * (patch_cols + 1));
        let mut p_uv = Vec::with_capacity((patch_rows + 1) * (patch_cols + 1));
        let mut p_idx = Vec::with_capacity(patch_rows * patch_cols * 6);
        for ri in 0..=patch_rows {
            let tv = ri as f32 / patch_rows as f32;
            let elev = (-0.08 + 0.48 * tv) * PI * 0.5;
            let r_pad = (0.0005 + 0.0035 * tv) * s;
            for ci in 0..=patch_cols {
                let tu = ci as f32 / patch_cols as f32;
                let az = (tu - 0.5) * 0.44;
                let nx = az.sin() * elev.cos();
                let ny = elev.sin();
                let nz = -az.cos() * elev.cos();
                let pt = skull_c
                    + Vec3::new(
                        nx * (lm.skull_side_x + r_pad),
                        ny * (lm.skull_ry + r_pad),
                        nz * (lm.skull_rz + r_pad),
                    );
                p_pos.push(pt);
                p_uv.push(Vec2::new(0.20 + 0.12 * tu, 0.25 + 0.10 * tv));
            }
        }
        let c_stride = patch_cols + 1;
        for ri in 0..patch_rows {
            for ci in 0..patch_cols {
                let a = (ri * c_stride + ci) as u32;
                let b = a + 1;
                let c = ((ri + 1) * c_stride + ci + 1) as u32;
                let d = ((ri + 1) * c_stride + ci) as u32;
                p_idx.extend_from_slice(&[a, d, c, a, c, b]);
            }
        }
        append_rigid_part(
            &mut vertices,
            &mut indices,
            &p_pos,
            &p_uv,
            &p_idx,
            BONE_HEAD as u16,
        );
    }

    // 2. Sculpted Plump Donut Bun (Torus with deep wrapped dimple & silky radial strand texture)
    let head_bone = BONE_HEAD as u16;
    let donut_c = exit + bun_axis * (0.021 * s * bun_mul);
    let r_maj = 0.030 * s * bun_mul;
    let r_rad = 0.027 * s * bun_mul;
    let r_ax = 0.031 * s * bun_mul;
    let u_segs = 32_usize;
    let v_segs = 22_usize;

    let mut bun_pos = Vec::with_capacity((u_segs + 1) * (v_segs + 1) + 2);
    let mut bun_uv = Vec::with_capacity((u_segs + 1) * (v_segs + 1) + 2);
    let mut bun_idx = Vec::with_capacity(u_segs * v_segs * 6 + u_segs * 6);

    for ui in 0..=u_segs {
        let tu = ui as f32 / u_segs as f32;
        let theta = tu * TAU;
        let radial = u_dir * theta.cos() + v_dir * theta.sin();
        for vi in 0..=v_segs {
            let tv = vi as f32 / v_segs as f32;
            let phi = tv * TAU;
            let groove = 1.0
                + 0.022 * (14.0 * theta + 0.35 * phi.sin()).sin()
                + 0.012 * (26.0 * theta).cos();
            let local_r = (r_maj + r_rad * phi.cos() * groove).max(0.0025 * s * bun_mul);
            let ax_flatten = if phi.sin() < 0.0 { 0.84 } else { 1.0 };
            let local_w = r_ax * phi.sin() * ax_flatten * groove;
            let pos = donut_c + radial * local_r + bun_axis * local_w;
            bun_pos.push(pos);
            // Sample opaque silky combed hair patch of hair_ponytail01.png (u in 0.16..0.34, v in 0.22..0.38)
            let tex_u = 0.17 + 0.16 * (0.5 + 0.5 * phi.cos());
            let tex_v = 0.23 + 0.14 * (0.5 + 0.5 * (theta * 2.0).sin());
            bun_uv.push(Vec2::new(tex_u, tex_v));
        }
    }
    let v_stride = v_segs + 1;
    for ui in 0..u_segs {
        for vi in 0..v_segs {
            let a = (ui * v_stride + vi) as u32;
            let b = ((ui + 1) * v_stride + vi) as u32;
            let c = ((ui + 1) * v_stride + vi + 1) as u32;
            let d = (ui * v_stride + vi + 1) as u32;
            bun_idx.extend_from_slice(&[a, b, c, a, c, d]);
        }
    }
    // Close inner central dimple so there is zero pinhole gap in the donut center
    let dimple_center_idx = bun_pos.len() as u32;
    bun_pos.push(donut_c - bun_axis * (0.004 * s * bun_mul));
    bun_uv.push(Vec2::new(0.26, 0.30));
    let inner_vi = v_segs / 2;
    for ui in 0..u_segs {
        let a = (ui * v_stride + inner_vi) as u32;
        let b = ((ui + 1) * v_stride + inner_vi) as u32;
        bun_idx.extend_from_slice(&[dimple_center_idx, a, b]);
    }

    append_rigid_part(
        &mut vertices,
        &mut indices,
        &bun_pos,
        &bun_uv,
        &bun_idx,
        head_bone,
    );

    // 3. Three-Strand Interwoven Braided Collar Ring nestled tightly between the skull & donut bun
    let braid_c = exit + bun_axis * (0.003 * s * bun_mul);
    let r_ring = 0.046 * s * bun_mul;
    let cycles = 11.0_f32;
    let steps = 66_usize;
    let tube_segs = 7_usize;
    let amp_r = 0.0056 * s * bun_mul;
    let amp_ax = 0.0072 * s * bun_mul;
    let tube_r_rad = 0.0086 * s * bun_mul;
    let tube_r_ax = 0.0076 * s * bun_mul;

    for strand in 0..3_usize {
        let ph = strand as f32 * (TAU / 3.0);
        let mut centers = Vec::with_capacity(steps + 1);
        let mut radials = Vec::with_capacity(steps + 1);
        for si in 0..=steps {
            let theta = si as f32 / steps as f32 * TAU;
            let radial = u_dir * theta.cos() + v_dir * theta.sin();
            let off_r = amp_r * (cycles * theta + ph).sin();
            let off_ax = amp_ax * (2.0 * cycles * theta + 2.0 * ph).cos();
            // Curve the braid ring slightly inward along the skull contour for a flush wrap
            let skull_hug = -0.0045 * s * bun_mul;
            centers.push(braid_c + radial * (r_ring + off_r) + bun_axis * (off_ax + skull_hug));
            radials.push(radial);
        }

        let mut s_pos = Vec::with_capacity((steps + 1) * (tube_segs + 1));
        let mut s_uv = Vec::with_capacity((steps + 1) * (tube_segs + 1));
        let mut s_idx = Vec::with_capacity(steps * tube_segs * 6);

        for si in 0..=steps {
            let prev = centers[if si == 0 { steps - 1 } else { si - 1 }];
            let next = centers[if si == steps { 1 } else { si + 1 }];
            let t_hat = (next - prev).try_normalize().unwrap_or(v_dir);
            let n_raw = radials[si] - t_hat * radials[si].dot(t_hat);
            let n_hat = n_raw.try_normalize().unwrap_or(radials[si]);
            // b_hat = n_hat x t_hat guarantees t_hat x b_hat == +n_hat (outward normal)
            let b_hat = n_hat.cross(t_hat).try_normalize().unwrap_or(bun_axis);
            let c = centers[si];
            let tv = 0.24 + 0.12 * ((si as f32 / steps as f32 * 4.0 * PI).sin() * 0.5 + 0.5);
            for pi in 0..=tube_segs {
                let psi = pi as f32 / tube_segs as f32 * TAU;
                let offset =
                    n_hat * (psi.cos() * tube_r_rad) + b_hat * (psi.sin() * tube_r_ax);
                s_pos.push(c + offset);
                let tu = 0.23 + 0.11 * (0.5 + 0.5 * psi.cos());
                s_uv.push(Vec2::new(tu, tv));
            }
        }
        let p_stride = tube_segs + 1;
        for si in 0..steps {
            for pi in 0..tube_segs {
                let a = (si * p_stride + pi) as u32;
                let b = ((si + 1) * p_stride + pi) as u32;
                let c = ((si + 1) * p_stride + pi + 1) as u32;
                let d = (si * p_stride + pi + 1) as u32;
                s_idx.extend_from_slice(&[a, b, c, a, c, d]);
            }
        }
        append_rigid_part(
            &mut vertices,
            &mut indices,
            &s_pos,
            &s_uv,
            &s_idx,
            head_bone,
        );
    }

    Some(SubMesh {
        name: "Hair".to_owned(),
        material_slot: MaterialSlot::Hair,
        vertices,
        indices,
    })
}

fn append_rigid_part(
    dst_verts: &mut Vec<Vertex>,
    dst_indices: &mut Vec<u32>,
    positions: &[Vec3],
    uvs: &[Vec2],
    indices: &[u32],
    bone: u16,
) {
    let base = dst_verts.len() as u32;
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
    for (i, p) in positions.iter().enumerate() {
        dst_verts.push(Vertex {
            position: p.to_array(),
            normal: normals[i].try_normalize().unwrap_or(Vec3::Y).to_array(),
            uv: uvs.get(i).copied().unwrap_or(Vec2::ZERO).to_array(),
            joints: [bone, 0, 0, 0],
            weights: [1.0, 0.0, 0.0, 0.0],
        });
    }
    dst_indices.extend(indices.iter().map(|&idx| base + idx));
}

/// Builds a sleek, surface-conforming Indonesian instant/bergo hijab:
/// - Smooth, close-fitting rounded cranium dome covering 100% of scalp hair & both ears
/// - Face-hugging arched/oval opening seated directly onto the morphed forehead, cheeks,
///   jawline, and under-chin contour (no floating hollow gap)
/// - Flowing front & back U-shaped drape that conforms naturally onto the actual chest,
///   back, and shoulder surface of the worn top garment (or body when shirtless).
fn build_fitted_hijab(
    morphed: &[Vec3],
    garment_pts: &[Vec3],
    bones: &[Vec3],
    volume: f32,
    length: f32,
) -> SubMesh {
    let lm = measure_head_landmarks(morphed, bones);
    let s = lm.head_h / 0.1429;
    let vol_mul = 0.96 + 0.08 * volume.clamp(0.5, 1.5);
    let len_mul = length.clamp(0.5, 1.5);

    // 1. Sleek, close-fitting rounded cranium dome (covers 100% of hair & ears without hood bulk)
    let dome_cy = lm.eye_y + lm.head_h * 0.08;
    let dome_cz = lm.skull_center_z;
    let crown_rx = (lm.skull_side_x + 0.008 * s) * vol_mul;
    let ear_rx = (lm.ear_max_x + 0.009 * s).max(crown_rx + 0.004 * s) * vol_mul;
    let dome_rz = (lm.skull_rz + 0.008 * s) * vol_mul;
    let dome_ry = (lm.crown_y - dome_cy + 0.011 * s) * vol_mul;

    // 2. Face-hugging arched oval opening (forehead below hairline, cheeks inside ears, tight under chin)
    let face_top_y = lm.eye_y + (lm.crown_y - lm.eye_y) * 0.54;
    let face_bot_y = lm.chin_y - 0.002 * s;
    let face_cy = 0.5 * (face_top_y + face_bot_y);
    let face_ry = (0.5 * (face_top_y - face_bot_y)).max(lm.head_h * 0.35);
    let face_rx = (lm.skull_side_x * 0.80).clamp(lm.head_h * 0.40, lm.head_h * 0.49);

    let face_rx_at = |oy: f32| -> f32 {
        let top_taper = if oy > 0.0 {
            1.0 - 0.14 * oy * oy
        } else {
            1.0 - 0.08 * oy * oy
        };
        face_rx * top_taper.max(0.76)
    };

    // Vertical layout from bottom curved U-hem (ri = 0) up to exact rounded crown apex (ri = rows)
    let drape_rows = 20_usize; // 0..=20: chest/back conforming drape from ear level down to curved U-hem
    let dome_rows = 16_usize;  // 20..=36: 16 smooth spherical latitude rings up to crown apex
    let rows = drape_rows + dome_rows;
    let segs = 60_usize;

    let phi_max = PI * 0.50;
    let y_dome_base = dome_cy + dome_ry * phi_max.cos();
    let shoulder_y = 0.5 * (bones[BONE_LEFT_ARM].y + bones[BONE_RIGHT_ARM].y);
    // Keep side shoulder arch cleanly over the top shoulder cap (fits both A-pose and T-pose arms!)
    let y_hem_side = (shoulder_y + 0.034 * s).min(lm.neck.y - 0.010 * s);
    let chest_span = (lm.neck.y - lm.chest.y).max(0.24 * s);
    let y_hem_front = lm.neck.y - chest_span * (0.78 + 0.36 * len_mul);
    let y_hem_back = lm.neck.y - chest_span * (0.70 + 0.32 * len_mul);

    // 3. Exact face surface lookup (from morphed head vertices) so the face rim & cheek collar
    //    literally cling to the actual forehead, cheeks, jawline, and under-chin with ZERO gap!
    let face_pts: Vec<Vec3> = morphed
        .iter()
        .copied()
        .filter(|p| {
            p.y >= lm.chin_y - 0.028 * s
                && p.y <= lm.crown_y + 0.01 * s
                && (p.x - lm.head.x).abs() < lm.ear_max_x + 0.02 * s
                && p.z > dome_cz - 0.015 * s
        })
        .collect();

    let query_face_z = |qx: f32, qy: f32| -> Option<f32> {
        let r_max2 = (0.022 * s).powi(2);
        let r_tight2 = (0.009 * s).powi(2);
        let inv_2sig2 = 1.0 / (2.0 * (0.0085 * s).powi(2));
        let mut w_sum = 0.0_f32;
        let mut z_sum = 0.0_f32;
        let mut local_max = f32::NEG_INFINITY;
        let mut nearest_d2 = f32::INFINITY;
        let mut nearest_z = 0.0_f32;
        for &fp in &face_pts {
            let dx = fp.x - qx;
            let dy = fp.y - qy;
            let d2 = dx * dx + dy * dy;
            if d2 < nearest_d2 {
                nearest_d2 = d2;
                nearest_z = fp.z;
            }
            if d2 < r_max2 {
                let w = (-d2 * inv_2sig2).exp();
                w_sum += w;
                z_sum += fp.z * w;
                if d2 < r_tight2 && fp.z > local_max {
                    local_max = fp.z;
                }
            }
        }
        if w_sum > 1.0e-5 {
            let avg = z_sum / w_sum;
            Some(if local_max.is_finite() {
                avg.max(local_max)
            } else {
                avg
            })
        } else if nearest_d2 < (0.05 * s).powi(2) {
            Some(nearest_z)
        } else {
            None
        }
    };

    // 4. Exact front & back torso/shirt surface heightfields (combining worn TopCloth + morphed body)
    //    so the front hijab panel hugs the chest/shirt and the back panel hugs the back/shirt!
    let gx = 48_usize;
    let gy = 40_usize;
    let grid_hw = lm.shoulder_half_x + 0.065 * s;
    let grid_x0 = lm.head.x - grid_hw;
    let grid_dx = 2.0 * grid_hw;
    let grid_y0 = y_hem_front.min(y_hem_back) - 0.04 * s;
    let grid_y1 = lm.chin_y + 0.025 * s;
    let grid_dy = (grid_y1 - grid_y0).max(0.10);
    let spine_z = 0.5 * (lm.chest.z + lm.neck.z);

    let mut front_grid = vec![f32::NEG_INFINITY; gy * gx];
    let mut back_grid = vec![f32::INFINITY; gy * gx];
    let mut feed_torso_point = |p: Vec3| {
        if p.y < grid_y0 || p.y > grid_y1 || (p.x - lm.head.x).abs() > grid_hw {
            return;
        }
        let ix = (((p.x - grid_x0) / grid_dx) * (gx - 1) as f32)
            .round()
            .clamp(0.0, (gx - 1) as f32) as usize;
        let iy = (((p.y - grid_y0) / grid_dy) * (gy - 1) as f32)
            .round()
            .clamp(0.0, (gy - 1) as f32) as usize;
        let idx = iy * gx + ix;
        if p.z >= spine_z - 0.025 * s && p.z > front_grid[idx] {
            front_grid[idx] = p.z;
        }
        if p.z <= spine_z + 0.025 * s && p.z < back_grid[idx] {
            back_grid[idx] = p.z;
        }
    };
    for &p in morphed {
        feed_torso_point(p);
    }
    for &p in garment_pts {
        feed_torso_point(p);
    }

    // Fill empty cells cleanly from horizontal/vertical neighbors
    for _ in 0..8 {
        let prev_f = front_grid.clone();
        let prev_b = back_grid.clone();
        for iy in 0..gy {
            for ix in 0..gx {
                let idx = iy * gx + ix;
                if !prev_f[idx].is_finite() {
                    let mut sum = 0.0_f32;
                    let mut cnt = 0.0_f32;
                    for (dyi, dxi) in [(-1_isize, 0_isize), (1, 0), (0, -1), (0, 1)] {
                        let yy = iy as isize + dyi;
                        let xx = ix as isize + dxi;
                        if yy >= 0 && yy < gy as isize && xx >= 0 && xx < gx as isize {
                            let val = prev_f[yy as usize * gx + xx as usize];
                            if val.is_finite() {
                                sum += val;
                                cnt += 1.0;
                            }
                        }
                    }
                    if cnt > 0.0 {
                        front_grid[idx] = sum / cnt;
                    }
                }
                if !prev_b[idx].is_finite() {
                    let mut sum = 0.0_f32;
                    let mut cnt = 0.0_f32;
                    for (dyi, dxi) in [(-1_isize, 0_isize), (1, 0), (0, -1), (0, 1)] {
                        let yy = iy as isize + dyi;
                        let xx = ix as isize + dxi;
                        if yy >= 0 && yy < gy as isize && xx >= 0 && xx < gx as isize {
                            let val = prev_b[yy as usize * gx + xx as usize];
                            if val.is_finite() {
                                sum += val;
                                cnt += 1.0;
                            }
                        }
                    }
                    if cnt > 0.0 {
                        back_grid[idx] = sum / cnt;
                    }
                }
            }
        }
    }
    for v in &mut front_grid {
        if !v.is_finite() {
            *v = spine_z + 0.08 * s;
        }
    }
    for v in &mut back_grid {
        if !v.is_finite() {
            *v = spine_z - 0.08 * s;
        }
    }

    // Smooth heightfields while preserving outer surface envelope (never sinks into shirt!)
    let orig_front = front_grid.clone();
    let orig_back = back_grid.clone();
    for _ in 0..3 {
        let pf = front_grid.clone();
        let pb = back_grid.clone();
        for iy in 0..gy {
            for ix in 0..gx {
                let mut sf = 0.0_f32;
                let mut sb = 0.0_f32;
                let mut ws = 0.0_f32;
                for dyi in -1_isize..=1 {
                    let yy = (iy as isize + dyi).clamp(0, (gy - 1) as isize) as usize;
                    for dxi in -1_isize..=1 {
                        let xx = (ix as isize + dxi).clamp(0, (gx - 1) as isize) as usize;
                        let w = if dyi == 0 && dxi == 0 { 4.0 } else { 1.0 };
                        sf += pf[yy * gx + xx] * w;
                        sb += pb[yy * gx + xx] * w;
                        ws += w;
                    }
                }
                let idx = iy * gx + ix;
                front_grid[idx] = (sf / ws).max(orig_front[idx]);
                back_grid[idx] = (sb / ws).min(orig_back[idx]);
            }
        }
    }

    // Apply gentle downward fabric-gravity drape under bust/neck hollows so cloth flows smoothly
    // over the chest & back contours without sucking sharply into deep under-bust/throat creases
    let step_y = grid_dy / (gy - 1).max(1) as f32;
    let max_inward_slope_front = 0.42 * step_y;
    let max_inward_slope_back = 0.42 * step_y;
    for ix in 0..gx {
        for iy in (0..(gy - 1)).rev() {
            let above = (iy + 1) * gx + ix;
            let cur = iy * gx + ix;
            let y_cur = grid_y0 + (iy as f32 / (gy - 1) as f32) * grid_dy;
            // Below collarbone, gently allow cloth to drape softly off bust crest while staying close to shirt
            if y_cur < lm.neck.y - 0.02 * s {
                front_grid[cur] = front_grid[cur].max(front_grid[above] - max_inward_slope_front);
                back_grid[cur] = back_grid[cur].min(back_grid[above] + max_inward_slope_back);
            }
        }
    }

    let sample_grid = |grid: &[f32], x: f32, y: f32| -> f32 {
        let fx = (((x - grid_x0) / grid_dx) * (gx - 1) as f32).clamp(0.0, (gx - 1) as f32);
        let fy = (((y - grid_y0) / grid_dy) * (gy - 1) as f32).clamp(0.0, (gy - 1) as f32);
        let x0 = fx.floor() as usize;
        let x1 = (x0 + 1).min(gx - 1);
        let y0 = fy.floor() as usize;
        let y1 = (y0 + 1).min(gy - 1);
        let tx = fx - x0 as f32;
        let ty = fy - y0 as f32;
        let v00 = grid[y0 * gx + x0];
        let v01 = grid[y0 * gx + x1];
        let v10 = grid[y1 * gx + x0];
        let v11 = grid[y1 * gx + x1];
        let v0 = v00 + (v01 - v00) * tx;
        let v1 = v10 + (v11 - v10) * tx;
        v0 + (v1 - v0) * ty
    };

    // Radii at the dome base and flowing A-line shoulder width
    let base_rx = ear_rx;
    let base_rz = dome_rz;
    // Keep horizontal width neatly across the collarbone/chest/back without jutting into T-pose sleeves
    let sh_rx = lm.shoulder_half_x * 1.00 + 0.022 * s;
    let stride = segs + 1;
    let mut positions = Vec::with_capacity((rows + 1) * stride);
    let mut uvs = Vec::with_capacity((rows + 1) * stride);

    for ri in 0..=rows {
        let v = ri as f32 / rows as f32;
        for si in 0..=segs {
            let u = si as f32 / segs as f32;
            let a = u * TAU;
            let (sin_a, cos_a) = a.sin_cos();

            let mut p = if ri == rows {
                Vec3::new(lm.head.x, dome_cy + dome_ry, dome_cz)
            } else if ri >= drape_rows {
                // Smooth 16-ring spherical dome closely following cranium & covering both ears
                let td = (ri - drape_rows) as f32 / dome_rows as f32;
                let phi = (1.0 - td) * phi_max;
                let sin_p = phi.sin();
                let cos_p = phi.cos();
                // Widen smoothly ONLY over the lateral ear zone (|sin_a| large, not on front forehead/temples!)
                let ear_lat = ((phi - PI * 0.22) / (PI * 0.28)).clamp(0.0, 1.0);
                let ear_lat = ear_lat * ear_lat * (3.0 - 2.0 * ear_lat);
                let ear_az = ((0.55 - cos_a) / 0.65).clamp(0.0, 1.0);
                let rx_base = crown_rx + (ear_rx - crown_rx) * ear_lat * ear_az;
                let back_full = (-cos_a).max(0.0).powi(2)
                    * (0.011 * s * volume)
                    * (phi / phi_max).powf(1.4);
                let rx = rx_base * sin_p;
                let rz = dome_rz * sin_p + back_full;
                let y = dome_cy + dome_ry * cos_p;
                Vec3::new(lm.head.x + sin_a * rx, y, dome_cz + cos_a * rz)
            } else {
                // Flowing A-line shawl whose front & back panels conform directly onto the chest & back shirt!
                let t = 1.0 - ri as f32 / drape_rows as f32;
                let front_u = cos_a.max(0.0).powf(1.55);
                let back_u = (-cos_a).max(0.0).powf(1.55);
                let hem_y = y_hem_side
                    - (y_hem_side - y_hem_front) * front_u
                    - (y_hem_side - y_hem_back) * back_u;
                let y = y_dome_base + (hem_y - y_dome_base) * t;

                let side_flare = t.powf(1.25);
                let tip_taper = 1.0 - 0.16 * (front_u + back_u) * t * t;
                let rx = (base_rx + (sh_rx - base_rx) * side_flare) * tip_taper;
                let x = lm.head.x + sin_a * rx;

                // Soft vertical cloth folds
                let fold_env = (t * 1.15).clamp(0.0, 1.0).powf(1.5);
                let fold = ((4.0 * a).cos() * 0.0034 + (7.0 * a + 0.5).sin() * 0.0018) * s * fold_env;
                let vol_pad = (0.0065 + 0.004 * (volume - 0.5)) * s;

                // Blend smoothly from head/ear wrap at t=0 onto actual front/back shirt surface for t > 0.12
                let head_z = dome_cz
                    + cos_a
                        * (base_rz
                            + (-cos_a).max(0.0).powi(2) * (0.011 * s * volume) * (1.0 - t * 0.5));
                let body_blend = ((y_dome_base - y) / (0.11 * s)).clamp(0.0, 1.0);
                let body_blend = body_blend * body_blend * (3.0 - 2.0 * body_blend);

                let z = if cos_a >= 0.0 {
                    // Front chest drape: bridges softly from chin onto chest, then hugs the front shirt!
                    let fz = sample_grid(&front_grid, x, y);
                    // Bridge smoothly across neck hollow between chin and upper chest
                    let neck_bridge =
                        ((y - (lm.neck.y - 0.03 * s)) / (lm.chin_y - (lm.neck.y - 0.03 * s)).max(0.04))
                            .clamp(0.0, 1.0);
                    let upper_chest_z = sample_grid(&front_grid, x, lm.neck.y - 0.04 * s);
                    let bridge_z = upper_chest_z + (lm.chin_z - upper_chest_z) * neck_bridge;
                    let surface_z = fz.max(bridge_z * (0.35 + 0.65 * cos_a));
                    let target_z = surface_z + vol_pad + fold;
                    // Blend smoothly toward side profile near cos_a -> 0
                    let side_z = dome_cz + cos_a * (base_rz * 0.85);
                    let conformed = side_z + (target_z - side_z) * cos_a.powf(0.55);
                    head_z + (conformed - head_z) * body_blend
                } else {
                    // Back drape: bridges softly from back of head onto upper back, then hugs the back shirt!
                    let bz = sample_grid(&back_grid, x, y);
                    let neck_bridge =
                        ((y - (lm.neck.y - 0.03 * s)) / (lm.head.y - (lm.neck.y - 0.03 * s)).max(0.04))
                            .clamp(0.0, 1.0);
                    let upper_back_z = sample_grid(&back_grid, x, lm.neck.y - 0.04 * s);
                    let bridge_z = upper_back_z + (lm.skull_min_z - upper_back_z) * neck_bridge;
                    let surface_z = bz.min(bridge_z);
                    let target_z = surface_z - vol_pad - fold;
                    let abs_c = (-cos_a).clamp(0.0, 1.0);
                    let side_z = dome_cz + cos_a * (base_rz * 0.85);
                    let conformed = side_z + (target_z - side_z) * abs_c.powf(0.55);
                    head_z + (conformed - head_z) * body_blend
                };

                Vec3::new(x, y, z)
            };

            // Pull the cloth collar immediately surrounding the face opening smoothly onto the
            // actual forehead, cheek, jawline, and under-chin skin so there is ZERO dark hollow gap!
            if ri < rows && cos_a > 0.25 {
                let oy = (p.y - face_cy) / face_ry;
                let ox = (p.x - lm.head.x) / face_rx_at(oy);
                let od = (ox * ox + oy * oy).sqrt();
                let y_fade = ((p.y - (lm.chin_y - 0.040 * s)) / (0.032 * s)).clamp(0.0, 1.0);
                let y_fade = y_fade * y_fade * (3.0 - 2.0 * y_fade);
                if od < 1.58 && y_fade > 0.0 {
                    if let Some(fz) = query_face_z(p.x, p.y) {
                        let w_od = ((1.58 - od) / 0.58).clamp(0.0, 1.0);
                        let w_od = w_od * w_od * (3.0 - 2.0 * w_od);
                        let w_front = ((cos_a - 0.25) / 0.45).clamp(0.0, 1.0);
                        let hug_w = w_od * w_front * y_fade;
                        let target_z = fz + 0.0026 * s;
                        p.z = p.z + (target_z - p.z) * hug_w;
                    }
                }
            }

            positions.push(p);
            uvs.push(Vec2::new(u, v));
        }
    }

    // Emit quads outside the arched/oval face opening
    let mut kept_quads = Vec::with_capacity(rows * segs);
    for ri in 0..rows {
        for si in 0..segs {
            let a = (ri * stride + si) as u32;
            let b = a + 1;
            let c = ((ri + 1) * stride + si + 1) as u32;
            let d = ((ri + 1) * stride + si) as u32;

            let mid = (positions[a as usize]
                + positions[b as usize]
                + positions[c as usize]
                + positions[d as usize])
                * 0.25;
            let a_mid = (si as f32 + 0.5) / segs as f32 * TAU;
            let oy = (mid.y - face_cy) / face_ry;
            let ox = (mid.x - lm.head.x) / face_rx_at(oy);
            let od = (ox * ox + oy * oy).sqrt();

            if a_mid.cos() > 0.22 && od < 0.98 && ri < rows - 3 {
                continue;
            }
            kept_quads.push([a, b, c, d]);
        }
    }

    // Identify the open face-opening boundary loop (unifying wrap seam si=0 and si=segs)
    let canon = |idx: u32| -> u32 {
        let r = idx as usize / stride;
        let s_i = idx as usize % stride;
        if s_i == segs {
            (r * stride) as u32
        } else {
            idx
        }
    };
    let mut edge_counts: std::collections::HashMap<(u32, u32), u32> =
        std::collections::HashMap::with_capacity(kept_quads.len() * 2);
    for &[a, b, c, d] in &kept_quads {
        for (u_v, v_v) in [(a, b), (b, c), (c, d), (d, a)] {
            let cu = canon(u_v);
            let cv = canon(v_v);
            if cu == cv {
                continue;
            }
            let key = if cu < cv { (cu, cv) } else { (cv, cu) };
            *edge_counts.entry(key).or_insert(0) += 1;
        }
    }

    let mut is_face_rim = vec![false; positions.len()];
    for (&(u_v, v_v), &cnt) in &edge_counts {
        if cnt != 1 {
            continue;
        }
        let ru = u_v as usize / stride;
        let rv = v_v as usize / stride;
        if (ru == 0 && rv == 0) || ru == rows || rv == rows {
            continue;
        }
        is_face_rim[u_v as usize] = true;
        is_face_rim[v_v as usize] = true;
        if u_v as usize % stride == 0 {
            is_face_rim[u_v as usize + segs] = true;
        }
        if v_v as usize % stride == 0 {
            is_face_rim[v_v as usize + segs] = true;
        }
    }

    // Seat EVERY face-opening rim vertex directly onto the actual morphed face skin contour!
    for (idx, p) in positions.iter_mut().enumerate() {
        if !is_face_rim[idx] {
            continue;
        }
        let oy0 = ((p.y - face_cy) / face_ry).clamp(-1.5, 1.5);
        let rx0 = face_rx_at(oy0);
        let ox0 = (p.x - lm.head.x) / rx0;
        let od = (ox0 * ox0 + oy0 * oy0).sqrt().max(1.0e-4);
        let oy = oy0 / od;
        let ox = ox0 / od;
        p.y = face_cy + oy * face_ry;
        p.x = lm.head.x + ox * face_rx_at(oy);

        if let Some(fz) = query_face_z(p.x, p.y) {
            p.z = fz + 0.0022 * s;
        }
    }

    // Smooth cloth relaxation across the face collar & drape interior so fabric flows like soft jersey,
    // while keeping the face rim locked snugly onto the skin and enforcing shirt clearance after each pass.
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); positions.len()];
    for &[a, b, c, d] in &kept_quads {
        for (u_v, v_v) in [(a, b), (b, c), (c, d), (d, a)] {
            let iu = u_v as usize;
            let iv = v_v as usize;
            if !adj[iu].contains(&iv) {
                adj[iu].push(iv);
            }
            if !adj[iv].contains(&iu) {
                adj[iv].push(iu);
            }
        }
    }
    let is_near_rim: Vec<bool> = (0..positions.len())
        .map(|i| {
            !is_face_rim[i]
                && i / stride > 0
                && i / stride < rows
                && adj[i].iter().any(|&nb| is_face_rim[nb])
        })
        .collect();

    let sample_grid_extrema = |grid: &[f32], x: f32, y: f32, take_max: bool| -> f32 {
        let fx = (((x - grid_x0) / grid_dx) * (gx - 1) as f32).clamp(0.0, (gx - 1) as f32);
        let fy = (((y - grid_y0) / grid_dy) * (gy - 1) as f32).clamp(0.0, (gy - 1) as f32);
        let cx = fx.round() as isize;
        let cy = fy.round() as isize;
        let mut best = sample_grid(grid, x, y);
        for dyi in -1_isize..=1 {
            let yy = (cy + dyi).clamp(0, (gy - 1) as isize) as usize;
            for dxi in -1_isize..=1 {
                let xx = (cx + dxi).clamp(0, (gx - 1) as isize) as usize;
                let val = grid[yy * gx + xx];
                if take_max {
                    best = best.max(val);
                } else {
                    best = best.min(val);
                }
            }
        }
        best
    };

    for _ in 0..3 {
        let prev = positions.clone();
        for i in 0..positions.len() {
            let ri = i / stride;
            if is_face_rim[i] || ri == 0 || ri == rows || adj[i].is_empty() {
                continue;
            }
            let weight = if is_near_rim[i] {
                0.42
            } else if ri < drape_rows {
                0.35
            } else {
                0.0
            };
            if weight <= 0.0 {
                continue;
            }
            let avg: Vec3 = adj[i].iter().map(|&nb| prev[nb]).sum::<Vec3>() / adj[i].len() as f32;
            let mut next_p = prev[i].lerp(avg, weight);
            let si = i % stride;
            let a = si as f32 / segs as f32 * TAU;
            let cos_a = a.cos();
            // Keep near-rim vertices strictly outside actual face skin
            if next_p.y >= lm.chin_y - 0.025 * s && cos_a > 0.20 {
                if let Some(fz) = query_face_z(next_p.x, next_p.y) {
                    if next_p.z < fz + 0.0022 * s {
                        next_p.z = fz + 0.0022 * s;
                    }
                }
            }
            // Keep lower front/back shawl strictly outside shirt/body surface
            if next_p.y < lm.chin_y - 0.012 * s {
                if cos_a > 0.08 {
                    let fz = sample_grid_extrema(&front_grid, next_p.x, next_p.y, true);
                    let min_z = fz + 0.0075 * s;
                    if next_p.z < min_z {
                        next_p.z = min_z;
                    }
                } else if cos_a < -0.08 {
                    let bz = sample_grid_extrema(&back_grid, next_p.x, next_p.y, false);
                    let max_z = bz - 0.0080 * s;
                    if next_p.z > max_z {
                        next_p.z = max_z;
                    }
                }
            }
            positions[i] = next_p;
        }
        for ri in 0..=rows {
            let p0 = positions[ri * stride];
            positions[ri * stride + segs] = p0;
        }
    }

    // Final safety guarantee on hem & drape so front/back shirt NEVER clips through anywhere!
    for ri in 0..=drape_rows {
        for si in 0..=segs {
            let idx = ri * stride + si;
            if is_face_rim[idx] {
                continue;
            }
            let a = si as f32 / segs as f32 * TAU;
            let cos_a = a.cos();
            let p = &mut positions[idx];
            if p.y < lm.chin_y - 0.012 * s {
                if cos_a > 0.08 {
                    let fz = sample_grid_extrema(&front_grid, p.x, p.y, true);
                    let min_z = fz + 0.0075 * s;
                    if p.z < min_z {
                        p.z = min_z;
                    }
                } else if cos_a < -0.08 {
                    let bz = sample_grid_extrema(&back_grid, p.x, p.y, false);
                    let max_z = bz - 0.0080 * s;
                    if p.z > max_z {
                        p.z = max_z;
                    }
                }
            }
        }
    }

    let mut indices = Vec::with_capacity(kept_quads.len() * 6);
    for [a, b, c, d] in kept_quads {
        indices.extend_from_slice(&[a, b, c, a, c, d]);
    }

    // Compute smooth outward normals, averaging across wrap seam si=0 / si=segs and top pole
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
    for ri in 0..rows {
        let n_seam = normals[ri * stride] + normals[ri * stride + segs];
        normals[ri * stride] = n_seam;
        normals[ri * stride + segs] = n_seam;
    }
    for si in 0..=segs {
        normals[rows * stride + si] = Vec3::Y;
    }

    // Compact away unused face-opening interior vertices + smooth Head/Neck/Spine2 skinning
    let mut remap = vec![u32::MAX; positions.len()];
    let mut vertices = Vec::with_capacity(positions.len());
    let mut compact_indices = Vec::with_capacity(indices.len());
    for old_i in indices {
        let oi = old_i as usize;
        let ni = if remap[oi] == u32::MAX {
            let id = vertices.len() as u32;
            remap[oi] = id;
            let p = positions[oi];
            let (joints, weights) = if p.y >= lm.chin_y {
                ([BONE_HEAD as u16, 0, 0, 0], [1.0, 0.0, 0.0, 0.0])
            } else if p.y >= lm.neck.y {
                let t = ((p.y - lm.neck.y) / (lm.chin_y - lm.neck.y).max(0.02)).clamp(0.0, 1.0);
                (
                    [BONE_HEAD as u16, BONE_NECK as u16, 0, 0],
                    [t, 1.0 - t, 0.0, 0.0],
                )
            } else {
                let span = (lm.neck.y - y_hem_front).max(0.05);
                let t = ((p.y - y_hem_front) / span).clamp(0.0, 1.0);
                let w_neck = t * 0.55;
                (
                    [BONE_SPINE2 as u16, BONE_NECK as u16, 0, 0],
                    [1.0 - w_neck, w_neck, 0.0, 0.0],
                )
            };
            vertices.push(Vertex {
                position: p.to_array(),
                normal: normals[oi].try_normalize().unwrap_or(Vec3::Y).to_array(),
                uv: uvs[oi].to_array(),
                joints,
                weights,
            });
            id
        } else {
            remap[oi]
        };
        compact_indices.push(ni);
    }

    SubMesh {
        name: "Hijab".to_owned(),
        material_slot: MaterialSlot::Hair,
        vertices,
        indices: compact_indices,
    }
}

fn build_fitted_accessory(id: &str, bones: &[Vec3]) -> Option<SubMesh> {
    match id {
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
