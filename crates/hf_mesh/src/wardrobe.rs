use std::collections::HashMap;

use glam::{Vec2, Vec3};
use hf_core::{DecalZone, HumanParams};

use crate::human_body::{BodyBuild, BodyShape};
use crate::{MaterialSlot, SubMesh, Vertex};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Chart {
    Plain,
    Front,
    Back,
    LeftSleeve,
    RightSleeve,
}

#[derive(Clone, Copy)]
struct TopCut {
    sleeve: f32,
    hem: f32,
    ease: f32,
    neck: f32,
}

impl TopCut {
    fn new(id: &str) -> Option<Self> {
        let (sleeve, hem, ease, neck) = match id {
            "none" | "" => return None,
            "shirt_short" => (0.42, 0.018, 0.0041, 0.022),
            "shirt_long" => (0.97, 0.018, 0.0044, 0.022),
            "tactical_shirt" => (0.95, 0.029, 0.0064, 0.016),
            "jacket_formal" => (0.98, -0.039, 0.0076, 0.048),
            "batik_korpri" => (0.97, -0.018, 0.0054, 0.019),
            _ => (0.34, -0.012, 0.0038, 0.035),
        };
        Some(Self {
            sleeve,
            hem,
            ease,
            neck,
        })
    }
}

pub(crate) struct WardrobeShells {
    pub meshes: Vec<SubMesh>,
    pub covered: Vec<bool>,
}

pub(crate) fn build_shells(
    body: &BodyBuild,
    skin: &SubMesh,
    params: &HumanParams,
    external: [bool; 3],
) -> WardrobeShells {
    let shape = body.shape();
    let outfit = &params.wardrobe;
    let mut top = Shell::new(&outfit.top_id, MaterialSlot::TopCloth);
    let mut bottom = Shell::new(&outfit.bottom_id, MaterialSlot::BottomCloth);
    let mut shoes = Shell::new(&outfit.shoe_id, MaterialSlot::Shoes);
    let top_cut = if external[0] {
        None
    } else {
        TopCut::new(&outfit.top_id)
    };
    let has_bottom = !external[1] && equipped(&outfit.bottom_id);
    let skirt = has_bottom && outfit.bottom_id == "skirt_knee";
    let has_shoes = !external[2] && equipped(&outfit.shoe_id);
    let boots = outfit.shoe_id == "combat_boots";
    let sandal = outfit.shoe_id == "sandals";
    let shoe_y = shape.ankle.y
        + if boots {
            0.067
        } else if sandal {
            0.004
        } else {
            0.009
        };
    let waist = shape.hip_y + 0.051;
    let ankle = shape.ankle.y;
    let knee = shape.knee.y;
    let bottom_y = match outfit.bottom_id.as_str() {
        "shorts" => knee + (shape.hip_y - knee) * 0.22,
        "skirt_knee" => knee + 0.027,
        _ => ankle + if boots && has_shoes { 0.061 } else { 0.010 },
    };
    let mut covered = Vec::with_capacity(skin.triangle_count());

    for &indices in &body.mesh.quads {
        let positions = indices.map(|index| local(skin.vertices[index as usize], shape));
        let normal = (positions[2] - positions[0])
            .cross(positions[3] - positions[1])
            .normalize_or_zero();
        let point = positions.iter().sum::<Vec3>() * 0.25;
        let [torso, head, left_arm, right_arm, left_leg, right_leg] = std::array::from_fn(|axis| {
            indices
                .iter()
                .map(|i| body.skin_regions[*i as usize][axis])
                .sum::<f32>()
                * 0.25
        });
        let arm = left_arm + right_arm;
        let leg = left_leg + right_leg;
        let mut was_covered = false;
        if let Some(cut) = top_cut {
            let sleeve_y = shape.shoulder_y + (shape.wrist.y - shape.shoulder_y) * cut.sleeve;
            let neckline = shape.shoulder_y + 0.005
                - cut.neck
                    * (1.0 - (point.x.abs() / (shape.neck_thickness * 1.65)).min(1.0))
                    * if point.z > 0.0 { 1.0 } else { 0.37 };
            let body_cover = arm < 0.64
                && head < 0.46
                && point.y >= shape.hip_y + cut.hem
                && point.y <= neckline;
            let arm_cover = arm >= 0.45 && point.y >= sleeve_y && point.y > shape.chest_y - 0.105;
            let long_sleeve = arm >= 0.60 && cut.sleeve > 0.6 && point.y >= sleeve_y;
            if body_cover || arm_cover || long_sleeve {
                let chart = top_chart(point, normal, arm, shape);
                top.push(skin, indices, chart, shape, cut.ease);
                was_covered = true;
            }
        }
        if !was_covered
            && has_bottom
            && arm < 0.20
            && (leg > 0.30 || torso > 0.55)
            && (bottom_y..=waist).contains(&point.y)
        {
            // The skirt has a free hem. Leg skin is retained around the open edge.
            if !skirt {
                let ease = match outfit.bottom_id.as_str() {
                    "tactical_pants" => 0.006,
                    "trousers_formal" => 0.0046,
                    "shorts" => 0.0053,
                    _ => 0.0038,
                };
                bottom.push(skin, indices, Chart::Plain, shape, ease);
            }
            was_covered = !skirt || positions.iter().all(|p| p.y > bottom_y + 0.026);
        }
        if !was_covered && has_shoes && leg > 0.6 && point.y <= shoe_y {
            let sandal_strap =
                point.z > shape.foot_center.z && point.z < shape.toe.z * 0.80 && normal.y >= 0.0;
            if !sandal || point.y < 0.012 || sandal_strap {
                let ease = match outfit.shoe_id.as_str() {
                    "combat_boots" => 0.0064,
                    "sneakers" => 0.0054,
                    "sandals" => 0.0028,
                    _ => 0.0039,
                };
                shoes.push(skin, indices, Chart::Plain, shape, ease);
                was_covered = true;
            }
        }
        covered.extend([was_covered; 2]);
    }
    let mut meshes = Vec::new();
    for shell in [top.mesh, bottom.mesh, shoes.mesh] {
        if !shell.indices.is_empty() {
            meshes.push(shell);
        }
    }
    if skirt {
        meshes.push(crate::wardrobe_details::skirt(shape, waist, bottom_y));
    }
    WardrobeShells { meshes, covered }
}

pub(crate) fn equipped(id: &str) -> bool {
    !id.is_empty() && id != "none"
}

fn local(vertex: Vertex, shape: &BodyShape) -> Vec3 {
    let mut point = Vec3::from_array(vertex.position) / shape.height;
    point.z -= shape.slouch_offset(point.y);
    point
}

fn top_chart(point: Vec3, normal: Vec3, arm: f32, shape: &BodyShape) -> Chart {
    if arm > 0.54 {
        if normal.x * point.x.signum() > 0.28 && point.y > shape.shoulder_y - 0.108 {
            if point.x > 0.0 {
                Chart::LeftSleeve
            } else {
                Chart::RightSleeve
            }
        } else {
            Chart::Plain
        }
    } else if point.z >= 0.0 {
        Chart::Front
    } else {
        Chart::Back
    }
}

fn cloth_uv(p: Vec3, shape: &BodyShape, chart: Chart) -> [f32; 2] {
    let down = shape.shoulder_y - p.y;
    let trunk = (shape.shoulder_y - shape.hip_y).max(0.1);
    let width = shape.shoulder_x.max(0.035);
    match chart {
        Chart::Front => [
            (0.49 + p.x / width * 0.255).clamp(0.235, 0.745),
            (0.16 + down / trunk * 0.33).clamp(0.10, 0.51),
        ],
        Chart::Back => [
            (0.50 - p.x / width * 0.235).clamp(0.245, 0.755),
            (0.535 + down / trunk * 0.35).clamp(0.52, 0.94),
        ],
        Chart::LeftSleeve | Chart::RightSleeve => {
            let [l, t, r, b] = if chart == Chart::LeftSleeve {
                DecalZone::SleeveLeft
            } else {
                DecalZone::SleeveRight
            }
            .uv_rect();
            let tangent = (-p.z * p.x.signum() / (shape.arm_thickness * 1.08)).clamp(-1.0, 1.0);
            [
                l + (r - l) * (0.5 + tangent * 0.5),
                t + (b - t) * (down / 0.098).clamp(0.0, 1.0),
            ]
        }
        Chart::Plain => {
            let yaw = 0.5 + p.x.atan2(p.z) / std::f32::consts::TAU;
            [yaw, 0.025 + (1.0 - p.y).clamp(0.0, 1.0) * 0.04]
        }
    }
}

struct Shell {
    mesh: SubMesh,
    chart_indices: HashMap<(u32, Chart), u32>,
}

impl Shell {
    fn new(name: &str, material_slot: MaterialSlot) -> Self {
        Self {
            mesh: SubMesh {
                name: name.to_owned(),
                material_slot,
                vertices: Vec::new(),
                indices: Vec::new(),
            },
            chart_indices: HashMap::new(),
        }
    }

    fn push(
        &mut self,
        skin: &SubMesh,
        indices: [u32; 4],
        chart: Chart,
        shape: &BodyShape,
        offset: f32,
    ) {
        let [a, b, c, d] = indices.map(|index| {
            *self.chart_indices.entry((index, chart)).or_insert_with(|| {
                let mut vertex = skin.vertices[index as usize];
                // Offset in binding space, with the same weights as the removed skin.
                let p = local(vertex, shape);
                let normal = Vec3::from_array(vertex.normal);
                let mut fit = Vec3::from_array(vertex.position) + normal * (shape.height * offset);
                if self.mesh.material_slot == MaterialSlot::Shoes && self.mesh.name != "sandals" {
                    let toe = ((p.z - shape.foot_center.z) / (shape.toe.z - shape.foot_center.z))
                        .clamp(0.0, 1.0);
                    let instep =
                        (1.0 - (p.y - shape.ankle.y).abs() / shape.ankle.y).clamp(0.0, 1.0);
                    fit.z += toe
                        * offset
                        * shape.height
                        * if self.mesh.name == "formal_loafers" {
                            1.7
                        } else {
                            1.1
                        };
                    fit.y += instep * toe * shape.height * offset * 0.55;
                }
                if self.mesh.name == "tactical_pants" {
                    let center = shape.hip_y + (shape.knee.y - shape.hip_y) * 0.36;
                    let pocket = (1.0 - (p.y - center).abs() / 0.062).clamp(0.0, 1.0);
                    let side = (normal.x * p.x.signum()).clamp(0.0, 1.0);
                    fit += normal * (shape.height * 0.008 * pocket * side);
                }
                if self.mesh.name == "trousers_formal" {
                    let fold = (1.0 - (p.x.abs() - shape.knee.x).abs() / 0.019).clamp(0.0, 1.0);
                    fit.z += normal.z * fold * shape.height * 0.0028;
                }
                vertex.uv = cloth_uv(p, shape, chart);
                vertex.position = [fit.x, fit.y.max(0.0), fit.z];
                let result = self.mesh.vertices.len() as u32;
                self.mesh.vertices.push(vertex);
                result
            })
        });
        self.mesh.indices.extend([a, b, c, a, c, d]);
    }
}

pub(crate) fn uv_surface(mesh: &SubMesh, uv: Vec2) -> Option<(Vec3, Vec3)> {
    mesh.indices.as_chunks::<3>().0.iter().find_map(|triangle| {
        let [a, b, c] = [triangle[0], triangle[1], triangle[2]].map(|i| mesh.vertices[i as usize]);
        let pa = Vec2::from_array(a.uv);
        let u = Vec2::from_array(b.uv) - pa;
        let v = Vec2::from_array(c.uv) - pa;
        let q = uv - pa;
        let det = u.perp_dot(v);
        if det.abs() < 1.0e-8 {
            return None;
        }
        let w1 = q.perp_dot(v) / det;
        let w2 = u.perp_dot(q) / det;
        let w0 = 1.0 - w1 - w2;
        if [w0, w1, w2].iter().any(|w| *w < -0.0001) {
            return None;
        }
        let interp = |a, b, c| {
            Vec3::from_array(a) * w0 + Vec3::from_array(b) * w1 + Vec3::from_array(c) * w2
        };
        Some((
            interp(a.position, b.position, c.position),
            interp(a.normal, b.normal, c.normal).normalize_or_zero(),
        ))
    })
}

pub(crate) fn mark_covered_by_templates(
    skin: &SubMesh,
    outfits: &[Vec<SubMesh>],
    covered: &mut [bool],
) {
    for garment in outfits.iter().filter(|parts| !parts.is_empty()) {
        let positions = garment
            .iter()
            .flat_map(|mesh| &mesh.vertices)
            .map(|v| Vec3::from_array(v.position));
        let (min, max) = positions.fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(-f32::INFINITY)),
            |(min, max), p| (min.min(p), max.max(p)),
        );
        let mut faces = Vec::new();
        for mesh in garment {
            for t in mesh.indices.as_chunks::<3>().0 {
                let points = [t[0], t[1], t[2]]
                    .map(|i| Vec3::from_array(mesh.vertices[i as usize].position));
                faces.push((points[0], points[1] - points[0], points[2] - points[0]));
            }
        }
        let within = |p: Vec3| p.cmpgt(min).all() && p.cmplt(max).all();
        let mut cached = vec![None; skin.vertices.len()];
        for (t, removed) in skin
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .zip(covered.iter_mut())
        {
            if *removed {
                continue;
            }
            let points =
                [t[0], t[1], t[2]].map(|i| Vec3::from_array(skin.vertices[i as usize].position));
            if !points.into_iter().all(within) {
                continue;
            }
            *removed = t
                .iter()
                .zip(points)
                .all(|(i, p)| *cached[*i as usize].get_or_insert_with(|| inside(p, &faces)));
        }
    }
}

fn inside(point: Vec3, faces: &[(Vec3, Vec3, Vec3)]) -> bool {
    let direction = Vec3::new(0.941, 0.013, 0.338);
    let mut hits = 0;
    for &(origin, edge_a, edge_b) in faces {
        let p = direction.cross(edge_b);
        let det = edge_a.dot(p);
        if det.abs() < 1.0e-9 {
            continue;
        }
        let offset = point - origin;
        let u = offset.dot(p) / det;
        if !(0.0..=1.0).contains(&u) {
            continue;
        }
        let q = offset.cross(edge_a);
        let v = direction.dot(q) / det;
        if v >= 0.0 && u + v < 1.0 && edge_b.dot(q) / det > 0.0001 {
            hits += 1;
        }
    }
    hits % 2 != 0
}
