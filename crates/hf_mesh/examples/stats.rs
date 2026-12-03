use hf_core::{Gender, HumanParams};
use hf_mesh::build_human_model;

fn total(params: &HumanParams) -> (usize, usize) {
    let model = build_human_model(params).expect("human");
    let tris = model.stats.total_triangles;
    let verts = model.stats.total_vertices;
    (tris, verts)
}

fn main() {
    let body = [
        "average",
        "athletic",
        "slim",
        "heavyset",
        "muscular",
        "broad_shoulder",
        "pear_feminine",
    ];
    let hair = [
        "bald",
        "buzz_military",
        "short_neat",
        "side_part",
        "straight_short",
        "straight_long_gondrong",
        "wavy_ikal",
        "curly_keriting",
        "curly_afro",
        "bob",
        "ponytail",
        "bun",
        "hijab",
    ];
    let nose = [
        "straight",
        "mancung_sharp",
        "pesek_flat",
        "aquiline",
        "broad",
        "petite",
    ];
    for gender in [Gender::Male, Gender::Female] {
        for age in [2.0_f32, 12.0, 30.0, 80.0] {
            for preset in body {
                let mut params = HumanParams::default();
                params.profile.gender = gender;
                params.profile.age = age;
                params.body.body_preset = preset.to_owned();
                let (tris, _) = total(&params);
                if tris > 8000 {
                    println!("BODY OVER {gender:?} {age} {preset}: {tris}");
                }
            }
            for style in hair {
                let mut params = HumanParams::default();
                params.profile.gender = gender;
                params.profile.age = age;
                params.hair.style_preset = style.to_owned();
                let (tris, verts) = total(&params);
                println!("HAIR {gender:?} {age} {style}: tris={tris} verts={verts}");
            }
        }
    }
    for nose_preset in nose {
        let mut params = HumanParams::default();
        params.face.nose_preset = nose_preset.to_owned();
        let (tris, _) = total(&params);
        println!("NOSE {nose_preset}: tris={tris}");
    }
    let (tris, verts) = total(&HumanParams::default());
    println!("DEFAULT tris={tris} verts={verts}");
}
