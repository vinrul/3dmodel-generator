use hf_core::{BodyParams, DirtyFlags, FaceParams, HairParams, HumanParams, ProfileParams};
use crate::icons::Icon;
use crate::theme::ThemeTokens;

use crate::panels::catalog;
use crate::panels::UiActions;
use crate::widgets::{hf_section_card, WidgetResponse};

use super::{note_reset, track, tracked_cards, tracked_color, tracked_dropdown, tracked_slider, tracked_stepper};

pub(crate) fn profile_tab(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    human: &mut HumanParams,
    actions: &mut UiActions,
) {
    let _ = hf_section_card(
        ui,
        theme,
        "profile_identity",
        "Identitas",
        true,
        true,
        |ui, reset| {
            if reset {
                let defaults = ProfileParams::default();
                human.name = HumanParams::default().name;
                human.profile.gender = defaults.gender;
                human.profile.age = defaults.age;
                human.body.height_scale = BodyParams::default().height_scale;
                note_reset(actions, DirtyFlags::RIG_AND_MESH);
            }
            ui.label(
                egui::RichText::new("Nama Karakter")
                    .size(11.5)
                    .color(theme.colors.text_secondary),
            );
            let name_response = ui.add(
                egui::TextEdit::singleline(&mut human.name)
                    .font(theme.proportional_font(12.5))
                    .desired_width(f32::INFINITY),
            );
            if name_response.changed() {
                actions.changed = true;
            }
            if name_response.lost_focus() {
                actions.committed = true;
            }
            ui.add_space(4.0);

            let mut gender_index = match human.profile.gender {
                hf_core::Gender::Male => 0,
                hf_core::Gender::Female => 1,
            };
            let gender_response = crate::widgets::hf_segmented(
                ui,
                theme,
                "profile_gender",
                &["Cowok", "Cewek"],
                &mut gender_index,
            );
            if gender_response.changed {
                human.profile.gender = if gender_index == 0 {
                    hf_core::Gender::Male
                } else {
                    hf_core::Gender::Female
                };
            }
            track(actions, gender_response, DirtyFlags::RIG_AND_MESH);

            tracked_stepper(
                ui,
                theme,
                Some("Umur"),
                &mut human.profile.age,
                2.0..=85.0,
                1.0,
                30.0,
                "thn",
                0,
                actions,
                DirtyFlags::RIG_AND_MESH,
            );
            tracked_slider(
                ui,
                theme,
                "Tinggi Badan",
                &mut human.body.height_scale,
                0.85..=1.15,
                0.01,
                1.0,
                "×",
                2,
                actions,
                DirtyFlags::RIG_AND_MESH,
            );
            WidgetResponse::NONE
        },
    );

    let _ = hf_section_card(
        ui,
        theme,
        "profile_mesh_detail",
        "Kualitas Mesh",
        true,
        true,
        |ui, reset| {
            if reset {
                human.profile.mesh_detail = ProfileParams::default().mesh_detail;
                note_reset(actions, DirtyFlags::MESH);
            }
            let mut detail_index = match human.profile.mesh_detail {
                hf_core::MeshDetail::High => 0,
                hf_core::MeshDetail::LowPoly => 1,
            };
            let detail_response = crate::widgets::hf_segmented(
                ui,
                theme,
                "profile_mesh_detail_seg",
                &["Detail", "Low Poly (≤10k)"],
                &mut detail_index,
            );
            if detail_response.changed {
                human.profile.mesh_detail = if detail_index == 0 {
                    hf_core::MeshDetail::High
                } else {
                    hf_core::MeshDetail::LowPoly
                };
            }
            track(actions, detail_response, DirtyFlags::MESH);
            ui.label(
                egui::RichText::new(match human.profile.mesh_detail {
                    hf_core::MeshDetail::High => {
                        "Detail penuh MakeHuman (~15k–30k tris) dengan 66 tulang Mixamo."
                    }
                    hf_core::MeshDetail::LowPoly => {
                        "Topologi Low Poly MakeHuman (maks. 10.000 tris) untuk game/web, tetap 66 tulang Mixamo."
                    }
                })
                .size(9.5)
                .color(theme.colors.text_muted),
            );
            WidgetResponse::NONE
        },
    );

    let _ = hf_section_card(
        ui,
        theme,
        "profile_skin",
        "Warna Kulit",
        true,
        true,
        |ui, reset| {
            if reset {
                human.profile.skin_tone = ProfileParams::default().skin_tone;
                note_reset(actions, DirtyFlags::TEXTURE);
            }
            tracked_color(
                ui,
                theme,
                "profile_skin_color",
                &mut human.profile.skin_tone,
                &catalog::SKIN_TONES,
                actions,
                DirtyFlags::TEXTURE,
            );
            ui.label(
                egui::RichText::new("Preset kulit & warna kustom")
                    .size(9.5)
                    .color(theme.colors.text_muted),
            );
            WidgetResponse::NONE
        },
    );

    ui.add_space(4.0);
    ui.label(
        egui::RichText::new("Perubahan tinggi, umur, dan jenis kelamin langsung memperbarui mesh organik.")
            .size(9.5)
            .color(theme.colors.text_muted),
    );
}

pub(crate) fn face_tab(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    human: &mut HumanParams,
    actions: &mut UiActions,
) {
    let _ = hf_section_card(
        ui,
        theme,
        "face_head",
        "Bentuk Kepala",
        true,
        true,
        |ui, reset| {
            if reset {
                let defaults = FaceParams::default();
                human.face.head_preset = defaults.head_preset;
                human.face.head_scale = defaults.head_scale;
                human.face.jaw_width = defaults.jaw_width;
                human.face.cheek_fullness = defaults.cheek_fullness;
                note_reset(actions, DirtyFlags::RIG_AND_MESH);
            }
            tracked_cards(
                ui,
                theme,
                "face_head_cards",
                &mut human.face.head_preset,
                catalog::HEAD_PRESETS,
                Icon::Face,
                3,
                actions,
                DirtyFlags::RIG_AND_MESH,
            );
            tracked_slider(ui, theme, "Skala Kepala", &mut human.face.head_scale, 0.85..=1.15, 0.01, 1.0, "×", 2, actions, DirtyFlags::RIG_AND_MESH);
            tracked_slider(ui, theme, "Lebar Rahang", &mut human.face.jaw_width, -1.0..=1.0, 0.01, 0.0, "", 2, actions, DirtyFlags::RIG_AND_MESH);
            tracked_slider(ui, theme, "Kepenuhan Pipi", &mut human.face.cheek_fullness, -1.0..=1.0, 0.01, 0.0, "", 2, actions, DirtyFlags::RIG_AND_MESH);
            WidgetResponse::NONE
        },
    );

    let _ = hf_section_card(
        ui,
        theme,
        "face_eyes",
        "Mata",
        true,
        true,
        |ui, reset| {
            if reset {
                let defaults = FaceParams::default();
                human.face.eye_preset = defaults.eye_preset;
                human.face.eye_size = defaults.eye_size;
                human.face.eye_spacing = defaults.eye_spacing;
                human.face.eye_tilt = defaults.eye_tilt;
                human.face.eye_color = defaults.eye_color;
                note_reset(actions, DirtyFlags::RIG_AND_MESH);
            }
            tracked_cards(ui, theme, "face_eye_cards", &mut human.face.eye_preset, catalog::EYE_PRESETS, Icon::Face, 3, actions, DirtyFlags::RIG_AND_MESH);
            tracked_slider(ui, theme, "Ukuran Mata", &mut human.face.eye_size, 0.7..=1.3, 0.01, 1.0, "×", 2, actions, DirtyFlags::RIG_AND_MESH);
            tracked_slider(ui, theme, "Jarak Mata", &mut human.face.eye_spacing, -1.0..=1.0, 0.01, 0.0, "", 2, actions, DirtyFlags::RIG_AND_MESH);
            tracked_slider(ui, theme, "Kemiringan Mata", &mut human.face.eye_tilt, -1.0..=1.0, 0.01, 0.0, "", 2, actions, DirtyFlags::RIG_AND_MESH);
            tracked_color(ui, theme, "face_eye_color", &mut human.face.eye_color, &catalog::EYE_COLORS, actions, DirtyFlags::TEXTURE);
            WidgetResponse::NONE
        },
    );

    let _ = hf_section_card(
        ui,
        theme,
        "face_brows",
        "Alis",
        true,
        true,
        |ui, reset| {
            if reset {
                let defaults = FaceParams::default();
                human.face.eyebrow_preset = defaults.eyebrow_preset;
                human.face.eyebrow_thickness = defaults.eyebrow_thickness;
                note_reset(actions, DirtyFlags::RIG_AND_MESH);
            }
            tracked_dropdown(ui, theme, "face_brow_dropdown", Some("Bentuk Alis"), &mut human.face.eyebrow_preset, catalog::EYEBROW_PRESETS, actions, DirtyFlags::RIG_AND_MESH);
            tracked_slider(ui, theme, "Ketebalan Alis", &mut human.face.eyebrow_thickness, 0.5..=1.5, 0.01, 1.0, "×", 2, actions, DirtyFlags::RIG_AND_MESH);
            WidgetResponse::NONE
        },
    );

    let _ = hf_section_card(
        ui,
        theme,
        "face_nose",
        "Hidung",
        true,
        true,
        |ui, reset| {
            if reset {
                let defaults = FaceParams::default();
                human.face.nose_preset = defaults.nose_preset;
                human.face.nose_length = defaults.nose_length;
                human.face.nose_width = defaults.nose_width;
                human.face.nose_bridge = defaults.nose_bridge;
                note_reset(actions, DirtyFlags::RIG_AND_MESH);
            }
            tracked_cards(ui, theme, "face_nose_cards", &mut human.face.nose_preset, catalog::NOSE_PRESETS, Icon::Face, 3, actions, DirtyFlags::RIG_AND_MESH);
            tracked_slider(ui, theme, "Panjang Hidung", &mut human.face.nose_length, 0.7..=1.3, 0.01, 1.0, "×", 2, actions, DirtyFlags::RIG_AND_MESH);
            tracked_slider(ui, theme, "Lebar Hidung", &mut human.face.nose_width, 0.7..=1.3, 0.01, 1.0, "×", 2, actions, DirtyFlags::RIG_AND_MESH);
            tracked_slider(ui, theme, "Batang Mancung", &mut human.face.nose_bridge, -1.0..=1.0, 0.01, 0.0, "", 2, actions, DirtyFlags::RIG_AND_MESH);
            WidgetResponse::NONE
        },
    );

    let _ = hf_section_card(
        ui,
        theme,
        "face_ears",
        "Kuping",
        true,
        true,
        |ui, reset| {
            if reset {
                let defaults = FaceParams::default();
                human.face.ear_preset = defaults.ear_preset;
                human.face.ear_size = defaults.ear_size;
                human.face.ear_protrusion = defaults.ear_protrusion;
                note_reset(actions, DirtyFlags::RIG_AND_MESH);
            }
            tracked_dropdown(ui, theme, "face_ear_dropdown", Some("Bentuk Kuping"), &mut human.face.ear_preset, catalog::EAR_PRESETS, actions, DirtyFlags::RIG_AND_MESH);
            tracked_slider(ui, theme, "Ukuran Kuping", &mut human.face.ear_size, 0.7..=1.3, 0.01, 1.0, "×", 2, actions, DirtyFlags::RIG_AND_MESH);
            tracked_slider(ui, theme, "Kuping Caplang", &mut human.face.ear_protrusion, 0.0..=1.0, 0.01, 0.5, "", 2, actions, DirtyFlags::RIG_AND_MESH);
            WidgetResponse::NONE
        },
    );

    let _ = hf_section_card(
        ui,
        theme,
        "face_mouth",
        "Bibir",
        true,
        true,
        |ui, reset| {
            if reset {
                let defaults = FaceParams::default();
                human.face.mouth_preset = defaults.mouth_preset;
                human.face.mouth_width = defaults.mouth_width;
                human.face.lip_fullness = defaults.lip_fullness;
                note_reset(actions, DirtyFlags::RIG_AND_MESH);
            }
            tracked_dropdown(ui, theme, "face_mouth_dropdown", Some("Bentuk Mulut"), &mut human.face.mouth_preset, catalog::MOUTH_PRESETS, actions, DirtyFlags::RIG_AND_MESH);
            tracked_slider(ui, theme, "Lebar Mulut", &mut human.face.mouth_width, 0.7..=1.3, 0.01, 1.0, "×", 2, actions, DirtyFlags::RIG_AND_MESH);
            tracked_slider(ui, theme, "Kepenuhan Bibir", &mut human.face.lip_fullness, 0.5..=1.5, 0.01, 1.0, "×", 2, actions, DirtyFlags::RIG_AND_MESH);
            WidgetResponse::NONE
        },
    );
}

pub(crate) fn hair_tab(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    human: &mut HumanParams,
    studio: &crate::panels::StudioContext<'_>,
    actions: &mut UiActions,
) {
    let dirty = DirtyFlags::MESH | DirtyFlags::TEXTURE;
    let _ = hf_section_card(
        ui,
        theme,
        "hair_style",
        "Gaya Rambut",
        true,
        true,
        |ui, reset| {
            if reset {
                let defaults = HairParams::default();
                human.hair.style_preset = defaults.style_preset;
                human.hair.hair_length = defaults.hair_length;
                human.hair.hair_volume = defaults.hair_volume;
                human.hair.curl_intensity = defaults.curl_intensity;
                note_reset(actions, dirty);
            }
            tracked_cards(ui, theme, "hair_style_cards", &mut human.hair.style_preset, catalog::HAIR_STYLES, Icon::Hair, 3, actions, dirty);
            super::wardrobe::track_template_cards(ui, theme, "hair_templates", "hair", &mut human.hair.style_preset, studio, Icon::Hair, actions, dirty);
            tracked_slider(ui, theme, "Panjang Rambut", &mut human.hair.hair_length, 0.5..=1.5, 0.01, 1.0, "×", 2, actions, dirty);
            tracked_slider(ui, theme, "Volume Rambut", &mut human.hair.hair_volume, 0.5..=1.5, 0.01, 1.0, "×", 2, actions, dirty);
            tracked_slider(ui, theme, "Intensitas Keriting", &mut human.hair.curl_intensity, 0.0..=1.0, 0.01, 0.0, "", 2, actions, dirty);
            WidgetResponse::NONE
        },
    );

    let _ = hf_section_card(
        ui,
        theme,
        "hair_color",
        "Warna & Uban",
        true,
        true,
        |ui, reset| {
            if reset {
                let defaults = HairParams::default();
                human.hair.color = defaults.color;
                human.hair.grey_blend = defaults.grey_blend;
                note_reset(actions, DirtyFlags::TEXTURE);
            }
            tracked_color(ui, theme, "hair_color_swatch", &mut human.hair.color, &catalog::HAIR_COLORS, actions, DirtyFlags::TEXTURE);
            tracked_slider(ui, theme, "Uban", &mut human.hair.grey_blend, 0.0..=1.0, 0.01, 0.0, "", 2, actions, DirtyFlags::TEXTURE);
            WidgetResponse::NONE
        },
    );

    let _ = hf_section_card(
        ui,
        theme,
        "hair_facial",
        "Kumis & Jenggot",
        true,
        true,
        |ui, reset| {
            if reset {
                human.hair.facial_hair_preset = HairParams::default().facial_hair_preset;
                note_reset(actions, dirty);
            }
            tracked_dropdown(ui, theme, "hair_facial_dropdown", Some("Facial Hair"), &mut human.hair.facial_hair_preset, catalog::FACIAL_HAIR_PRESETS, actions, dirty);
            WidgetResponse::NONE
        },
    );

}

pub(crate) fn body_tab(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    human: &mut HumanParams,
    actions: &mut UiActions,
) {
    let dirty = DirtyFlags::RIG_AND_MESH;
    let _ = hf_section_card(
        ui,
        theme,
        "body_preset",
        "Preset Badan",
        true,
        true,
        |ui, reset| {
            if reset {
                human.body.body_preset = BodyParams::default().body_preset;
                note_reset(actions, dirty);
            }
            tracked_cards(ui, theme, "body_preset_cards", &mut human.body.body_preset, catalog::BODY_PRESETS, Icon::Body, 3, actions, dirty);
            WidgetResponse::NONE
        },
    );

    let _ = hf_section_card(
        ui,
        theme,
        "body_neck",
        "Leher",
        true,
        true,
        |ui, reset| {
            if reset {
                let defaults = BodyParams::default();
                human.body.neck_preset = defaults.neck_preset;
                human.body.neck_length = defaults.neck_length;
                note_reset(actions, dirty);
            }
            tracked_dropdown(ui, theme, "body_neck_dropdown", Some("Bentuk Leher"), &mut human.body.neck_preset, catalog::NECK_PRESETS, actions, dirty);
            tracked_slider(ui, theme, "Panjang Leher", &mut human.body.neck_length, -1.0..=1.0, 0.01, 0.0, "", 2, actions, dirty);
            WidgetResponse::NONE
        },
    );

    let _ = hf_section_card(
        ui,
        theme,
        "body_arms",
        "Lengan",
        true,
        true,
        |ui, reset| {
            if reset {
                let defaults = BodyParams::default();
                human.body.arm_preset = defaults.arm_preset;
                human.body.arm_length = defaults.arm_length;
                note_reset(actions, dirty);
            }
            tracked_dropdown(ui, theme, "body_arm_dropdown", Some("Bentuk Lengan"), &mut human.body.arm_preset, catalog::ARM_PRESETS, actions, dirty);
            tracked_slider(ui, theme, "Panjang Lengan", &mut human.body.arm_length, -1.0..=1.0, 0.01, 0.0, "", 2, actions, dirty);
            WidgetResponse::NONE
        },
    );

    let _ = hf_section_card(
        ui,
        theme,
        "body_legs",
        "Kaki",
        true,
        true,
        |ui, reset| {
            if reset {
                let defaults = BodyParams::default();
                human.body.leg_preset = defaults.leg_preset;
                human.body.leg_length = defaults.leg_length;
                note_reset(actions, dirty);
            }
            tracked_dropdown(ui, theme, "body_leg_dropdown", Some("Bentuk Kaki"), &mut human.body.leg_preset, catalog::LEG_PRESETS, actions, dirty);
            tracked_slider(ui, theme, "Panjang Kaki", &mut human.body.leg_length, -1.0..=1.0, 0.01, 0.0, "", 2, actions, dirty);
            WidgetResponse::NONE
        },
    );

    let _ = hf_section_card(
        ui,
        theme,
        "body_fine",
        "Proporsi & Postur",
        true,
        true,
        |ui, reset| {
            if reset {
                let defaults = BodyParams::default();
                human.body.height_scale = defaults.height_scale;
                human.body.weight = defaults.weight;
                human.body.muscle = defaults.muscle;
                human.body.shoulder_width = defaults.shoulder_width;
                human.body.hip_width = defaults.hip_width;
                human.body.posture_slouch = defaults.posture_slouch;
                note_reset(actions, dirty);
            }
            tracked_slider(ui, theme, "Tinggi", &mut human.body.height_scale, 0.85..=1.15, 0.01, 1.0, "×", 2, actions, dirty);
            tracked_slider(ui, theme, "Berat", &mut human.body.weight, -1.0..=1.0, 0.01, 0.0, "", 2, actions, dirty);
            tracked_slider(ui, theme, "Otot", &mut human.body.muscle, 0.0..=1.0, 0.01, 0.35, "", 2, actions, dirty);
            tracked_slider(ui, theme, "Lebar Bahu", &mut human.body.shoulder_width, -1.0..=1.0, 0.01, 0.0, "", 2, actions, dirty);
            tracked_slider(ui, theme, "Lebar Pinggul", &mut human.body.hip_width, -1.0..=1.0, 0.01, 0.0, "", 2, actions, dirty);
            tracked_slider(ui, theme, "Postur Bungkuk", &mut human.body.posture_slouch, 0.0..=1.0, 0.01, 0.0, "", 2, actions, dirty);
            WidgetResponse::NONE
        },
    );

    ui.label(
        egui::RichText::new("Semua kontrol badan mengubah quad cage yang sama — tanpa bola/robot joint.")
            .size(9.5)
            .color(theme.colors.text_muted),
    );
}

