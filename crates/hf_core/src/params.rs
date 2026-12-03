use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Supported character age range, inclusive.
pub const MIN_AGE: f32 = 2.0;
/// Supported character age range, inclusive.
pub const MAX_AGE: f32 = 85.0;

/// Clamps a raw age into the supported `2.0 ..= 85.0` range.
///
/// Non-finite input (`NaN`, infinities) safely falls back to [`MIN_AGE`] or
/// [`MAX_AGE`] instead of propagating NaNs into the rig and mesh builders.
pub fn clamp_age(age: f32) -> f32 {
    finite_clamp(age, MIN_AGE, MAX_AGE)
}

fn finite_clamp(value: f32, min: f32, max: f32) -> f32 {
    if value.is_nan() {
        min
    } else {
        value.clamp(min, max)
    }
}

fn clamp_unit(value: f32) -> f32 {
    finite_clamp(value, 0.0, 1.0)
}

fn clamp_color(color: [f32; 3]) -> [f32; 3] {
    [
        clamp_unit(color[0]),
        clamp_unit(color[1]),
        clamp_unit(color[2]),
    ]
}

/// Backwards-compatible alias used by earlier documents and UI prompts.
pub type CharacterParams = HumanParams;

/// Complete human generator parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HumanParams {
    pub name: String,
    pub profile: ProfileParams,
    pub body: BodyParams,
    pub face: FaceParams,
    pub hair: HairParams,
    pub wardrobe: WardrobeParams,
    pub decals: Vec<LogoDecal>,
}

impl Default for HumanParams {
    fn default() -> Self {
        Self {
            name: "New Character".to_owned(),
            profile: ProfileParams::default(),
            body: BodyParams::default(),
            face: FaceParams::default(),
            hair: HairParams::default(),
            wardrobe: WardrobeParams::default(),
            decals: Vec::new(),
        }
    }
}

impl HumanParams {
    /// Clamps every numeric field into its documented range.
    pub fn normalize_in_place(&mut self) {
        self.profile.normalize_in_place();
        self.body.normalize_in_place();
        self.face.normalize_in_place();
        self.hair.normalize_in_place();
        self.wardrobe.normalize_in_place();
        for decal in &mut self.decals {
            decal.normalize_in_place();
        }
    }

    /// Returns a normalized clone, leaving `self` untouched.
    #[must_use]
    pub fn normalized(mut self) -> Self {
        self.normalize_in_place();
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gender {
    #[default]
    Male,
    Female,
}

/// Target mesh resolution / LOD preset for the generated 3D human.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeshDetail {
    /// Full-detail MakeHuman base topology (~15k–30k tris).
    #[default]
    High,
    /// Game-ready Low-Poly MakeHuman topology (guaranteed ≤ 10,000 tris).
    LowPoly,
}

impl MeshDetail {
    /// Hard triangle ceiling enforced in `LowPoly` mode.
    pub const LOW_POLY_MAX_TRIS: usize = 10_000;

    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::High => "Detail",
            Self::LowPoly => "Low Poly",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfileParams {
    pub gender: Gender,
    /// Character age in years, clamped to `2.0 ..= 85.0`.
    pub age: f32,
    /// sRGB color in `0.0 ..= 1.0` per channel.
    pub skin_tone: [f32; 3],
    /// Target mesh resolution (`High` full MakeHuman detail vs `LowPoly` ≤ 10,000 tris).
    pub mesh_detail: MeshDetail,
}

impl Default for ProfileParams {
    fn default() -> Self {
        Self {
            gender: Gender::Male,
            age: 30.0,
            skin_tone: [0.82, 0.64, 0.52],
            mesh_detail: MeshDetail::High,
        }
    }
}

impl ProfileParams {
    /// Sets the age with clamping to the supported range.
    pub fn set_age(&mut self, age: f32) {
        self.age = clamp_age(age);
    }

    pub fn normalize_in_place(&mut self) {
        self.age = clamp_age(self.age);
        self.skin_tone = clamp_color(self.skin_tone);
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BodyParams {
    /// `athletic`, `slim`, `average`, `heavyset`, `muscular`,
    /// `broad_shoulder`, `pear_feminine`.
    pub body_preset: String,
    /// `normal`, `slender_long`, `short`, `thick_muscular`.
    pub neck_preset: String,
    /// `normal`, `slender`, `muscular`, `long`.
    pub arm_preset: String,
    /// `normal`, `slender_long`, `athletic`, `sturdy`.
    pub leg_preset: String,
    /// Multiplier on top of the age-curve height, `0.85 ..= 1.15`.
    pub height_scale: f32,
    /// `-1.0` (slim) `..= 1.0` (heavy).
    pub weight: f32,
    /// `0.0 ..= 1.0`.
    pub muscle: f32,
    /// `-1.0 ..= 1.0`.
    pub shoulder_width: f32,
    /// `-1.0 ..= 1.0`.
    pub hip_width: f32,
    /// `-1.0 ..= 1.0`.
    pub neck_length: f32,
    /// `-1.0 ..= 1.0`.
    pub arm_length: f32,
    /// `-1.0 ..= 1.0`.
    pub leg_length: f32,
    /// `0.0 ..= 1.0`.
    pub posture_slouch: f32,
}

impl Default for BodyParams {
    fn default() -> Self {
        Self {
            body_preset: "average".to_owned(),
            neck_preset: "normal".to_owned(),
            arm_preset: "normal".to_owned(),
            leg_preset: "normal".to_owned(),
            height_scale: 1.0,
            weight: 0.0,
            muscle: 0.35,
            shoulder_width: 0.0,
            hip_width: 0.0,
            neck_length: 0.0,
            arm_length: 0.0,
            leg_length: 0.0,
            posture_slouch: 0.0,
        }
    }
}

impl BodyParams {
    pub fn normalize_in_place(&mut self) {
        self.height_scale = finite_clamp(self.height_scale, 0.85, 1.15);
        self.weight = finite_clamp(self.weight, -1.0, 1.0);
        self.muscle = clamp_unit(self.muscle);
        self.shoulder_width = finite_clamp(self.shoulder_width, -1.0, 1.0);
        self.hip_width = finite_clamp(self.hip_width, -1.0, 1.0);
        self.neck_length = finite_clamp(self.neck_length, -1.0, 1.0);
        self.arm_length = finite_clamp(self.arm_length, -1.0, 1.0);
        self.leg_length = finite_clamp(self.leg_length, -1.0, 1.0);
        self.posture_slouch = clamp_unit(self.posture_slouch);
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FaceParams {
    /// `oval`, `round`, `square`, `heart`, `oblong`.
    pub head_preset: String,
    /// `0.85 ..= 1.15`.
    pub head_scale: f32,
    /// `-1.0 ..= 1.0`.
    pub jaw_width: f32,
    /// `-1.0 ..= 1.0`.
    pub cheek_fullness: f32,
    /// `almond`, `round_large`, `narrow_sharp`, `droopy`, `deep_set`.
    pub eye_preset: String,
    /// `0.7 ..= 1.3`.
    pub eye_size: f32,
    /// `-1.0 ..= 1.0`.
    pub eye_spacing: f32,
    /// `-1.0 ..= 1.0`.
    pub eye_tilt: f32,
    /// sRGB color in `0.0 ..= 1.0` per channel.
    pub eye_color: [f32; 3],
    /// `natural`, `thick`, `thin`, `arched`, `straight`, `angled`.
    pub eyebrow_preset: String,
    /// `0.5 ..= 1.5`.
    pub eyebrow_thickness: f32,
    /// `straight`, `mancung_sharp`, `pesek_flat`, `aquiline`, `broad`, `petite`.
    pub nose_preset: String,
    /// `0.7 ..= 1.3`.
    pub nose_length: f32,
    /// `0.7 ..= 1.3`.
    pub nose_width: f32,
    /// `-1.0` (pesek) `..= 1.0` (mancung).
    pub nose_bridge: f32,
    /// `normal`, `small`, `large`, `protruding_caplang`, `subtle_pointed`.
    pub ear_preset: String,
    /// `0.7 ..= 1.3`.
    pub ear_size: f32,
    /// `0.0 ..= 1.0`.
    pub ear_protrusion: f32,
    /// `neutral`, `thin`, `full`, `gentle_smile`, `serious`, `wide`.
    pub mouth_preset: String,
    /// `0.7 ..= 1.3`.
    pub mouth_width: f32,
    /// `0.5 ..= 1.5`.
    pub lip_fullness: f32,
}

impl Default for FaceParams {
    fn default() -> Self {
        Self {
            head_preset: "oval".to_owned(),
            head_scale: 1.0,
            jaw_width: 0.0,
            cheek_fullness: 0.0,
            eye_preset: "almond".to_owned(),
            eye_size: 1.0,
            eye_spacing: 0.0,
            eye_tilt: 0.0,
            eye_color: [0.20, 0.14, 0.10],
            eyebrow_preset: "natural".to_owned(),
            eyebrow_thickness: 1.0,
            nose_preset: "straight".to_owned(),
            nose_length: 1.0,
            nose_width: 1.0,
            nose_bridge: 0.0,
            ear_preset: "normal".to_owned(),
            ear_size: 1.0,
            ear_protrusion: 0.5,
            mouth_preset: "neutral".to_owned(),
            mouth_width: 1.0,
            lip_fullness: 1.0,
        }
    }
}

impl FaceParams {
    pub fn normalize_in_place(&mut self) {
        self.head_scale = finite_clamp(self.head_scale, 0.85, 1.15);
        self.jaw_width = finite_clamp(self.jaw_width, -1.0, 1.0);
        self.cheek_fullness = finite_clamp(self.cheek_fullness, -1.0, 1.0);
        self.eye_size = finite_clamp(self.eye_size, 0.7, 1.3);
        self.eye_spacing = finite_clamp(self.eye_spacing, -1.0, 1.0);
        self.eye_tilt = finite_clamp(self.eye_tilt, -1.0, 1.0);
        self.eye_color = clamp_color(self.eye_color);
        self.eyebrow_thickness = finite_clamp(self.eyebrow_thickness, 0.5, 1.5);
        self.nose_length = finite_clamp(self.nose_length, 0.7, 1.3);
        self.nose_width = finite_clamp(self.nose_width, 0.7, 1.3);
        self.nose_bridge = finite_clamp(self.nose_bridge, -1.0, 1.0);
        self.ear_size = finite_clamp(self.ear_size, 0.7, 1.3);
        self.ear_protrusion = clamp_unit(self.ear_protrusion);
        self.mouth_width = finite_clamp(self.mouth_width, 0.7, 1.3);
        self.lip_fullness = finite_clamp(self.lip_fullness, 0.5, 1.5);
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HairParams {
    /// `bald`, `buzz_military`, `short_neat`, `side_part`, `straight_short`,
    /// `straight_long_gondrong`, `wavy_ikal`, `braid`, `curly_afro`,
    /// `bob`, `ponytail`, `bun`, `hijab`, or a modular GLB asset id.
    pub style_preset: String,
    /// `0.5 ..= 1.5`.
    pub hair_length: f32,
    /// `0.5 ..= 1.5`.
    pub hair_volume: f32,
    /// `0.0` (lurus) `..= 1.0` (keriting rapat).
    pub curl_intensity: f32,
    /// sRGB color in `0.0 ..= 1.0` per channel.
    pub color: [f32; 3],
    /// `0.0 ..= 1.0`, auto-suggested from age but user overridable.
    pub grey_blend: f32,
    /// `none`, `stubble`, `mustache`, `goatee`, `full_beard`.
    pub facial_hair_preset: String,
}

impl Default for HairParams {
    fn default() -> Self {
        Self {
            style_preset: "short_neat".to_owned(),
            hair_length: 1.0,
            hair_volume: 1.0,
            curl_intensity: 0.0,
            color: [0.075, 0.055, 0.040],
            grey_blend: 0.0,
            facial_hair_preset: "none".to_owned(),
        }
    }
}

impl HairParams {
    pub fn normalize_in_place(&mut self) {
        self.hair_length = finite_clamp(self.hair_length, 0.5, 1.5);
        self.hair_volume = finite_clamp(self.hair_volume, 0.5, 1.5);
        self.curl_intensity = clamp_unit(self.curl_intensity);
        self.color = clamp_color(self.color);
        self.grey_blend = clamp_unit(self.grey_blend);
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WardrobeParams {
    /// Institution preset id such as `sipil_casual` or `tni_ad_pdl`.
    pub preset_id: Option<String>,
    /// `tshirt`, `shirt_short`, `shirt_long`, `tactical_shirt`,
    /// `jacket_formal`, `batik_korpri`, or a modular GLB asset id.
    pub top_id: String,
    /// sRGB color in `0.0 ..= 1.0` per channel.
    pub top_primary_color: [f32; 3],
    /// sRGB color in `0.0 ..= 1.0` per channel.
    pub top_secondary_color: [f32; 3],
    pub top_pattern: ClothPattern,
    pub bottom_id: String,
    /// sRGB color in `0.0 ..= 1.0` per channel.
    pub bottom_color: [f32; 3],
    pub shoe_id: String,
    /// sRGB color in `0.0 ..= 1.0` per channel.
    pub shoe_color: [f32; 3],
    pub hat_id: String,
    /// sRGB color in `0.0 ..= 1.0` per channel.
    pub hat_color: [f32; 3],
    pub accessories: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EyewearStyle {
    Round,
    White,
    Sunglasses,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MaskStyle {
    Medical,
    Tactical,
}

impl MaskStyle {
    pub const fn id(self) -> &'static str {
        match self {
            Self::Medical => "mask_medical",
            Self::Tactical => "mask_tactical",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        [Self::Medical, Self::Tactical]
            .into_iter()
            .find(|style| style.id() == id)
    }
}

impl EyewearStyle {
    pub const fn id(self) -> &'static str {
        match self {
            Self::Round => "glasses_round",
            Self::White => "glasses_white",
            Self::Sunglasses => "glasses_sunglasses",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        [Self::Round, Self::White, Self::Sunglasses]
            .into_iter()
            .find(|style| style.id() == id)
    }
}

impl Default for WardrobeParams {
    fn default() -> Self {
        Self {
            preset_id: None,
            top_id: "tshirt".to_owned(),
            top_primary_color: [0.20, 0.42, 0.68],
            top_secondary_color: [0.13, 0.27, 0.46],
            top_pattern: ClothPattern::Solid,
            bottom_id: "jeans".to_owned(),
            bottom_color: [0.12, 0.17, 0.28],
            shoe_id: "sneakers".to_owned(),
            shoe_color: [0.88, 0.89, 0.91],
            hat_id: "none".to_owned(),
            hat_color: [0.12, 0.12, 0.14],
            accessories: Vec::new(),
        }
    }
}

impl WardrobeParams {
    pub fn normalize_in_place(&mut self) {
        if self
            .preset_id
            .as_ref()
            .is_some_and(|id| id.trim().is_empty())
        {
            self.preset_id = None;
        }
        self.top_primary_color = clamp_color(self.top_primary_color);
        self.top_secondary_color = clamp_color(self.top_secondary_color);
        self.bottom_color = clamp_color(self.bottom_color);
        self.shoe_color = clamp_color(self.shoe_color);
        self.hat_color = clamp_color(self.hat_color);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClothPattern {
    #[default]
    Solid,
    CamoMilitary,
    BatikKorpri,
    Pinstripe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecalZone {
    #[default]
    #[serde(alias = "ChestLeft")]
    ChestLeft,
    #[serde(alias = "ChestRight")]
    ChestRight,
    #[serde(alias = "BackCenter")]
    BackCenter,
    #[serde(alias = "SleeveLeft")]
    SleeveLeft,
    #[serde(alias = "SleeveRight")]
    SleeveRight,
    #[serde(alias = "HatFront")]
    HatFront,
}

impl DecalZone {
    /// Atlas rectangle as [left, top, right, bottom], in normalized UV units.
    pub const fn uv_rect(self) -> [f32; 4] {
        match self {
            Self::ChestLeft => [0.52, 0.22, 0.70, 0.40],
            Self::ChestRight => [0.28, 0.22, 0.46, 0.40],
            Self::BackCenter => [0.28, 0.54, 0.72, 0.86],
            Self::SleeveLeft => [0.76, 0.22, 0.94, 0.42],
            Self::SleeveRight => [0.04, 0.22, 0.22, 0.42],
            Self::HatFront => [0.30, 0.25, 0.70, 0.65],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecalMode {
    /// Alpha-blended onto the clothing UV atlas (portable default).
    #[default]
    BakedTexture,
    /// Embossed 3D badge quad attached to the zone's bone.
    BadgeMesh3D,
}

/// A user-uploaded logo placed on a clothing/hat decal zone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LogoDecal {
    pub id: u64,
    pub label: String,
    /// References `ProjectFile::embedded_assets`.
    pub asset_id: Option<String>,
    /// Optional original path, display/reload convenience only.
    pub source_path: Option<PathBuf>,
    pub target_zone: DecalZone,
    /// `-1.0 ..= 1.0` within the zone.
    pub offset_x: f32,
    /// `-1.0 ..= 1.0` within the zone.
    pub offset_y: f32,
    /// `0.1 ..= 2.0`.
    pub scale: f32,
    /// `-180.0 ..= 180.0` degrees.
    pub rotation_deg: f32,
    /// `0.0 ..= 1.0`.
    pub opacity: f32,
    pub mode: DecalMode,
    pub visible: bool,
}

impl Default for LogoDecal {
    fn default() -> Self {
        Self {
            id: 1,
            label: "Logo".to_owned(),
            asset_id: None,
            source_path: None,
            target_zone: DecalZone::ChestLeft,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
            opacity: 1.0,
            mode: DecalMode::BakedTexture,
            visible: true,
        }
    }
}

impl LogoDecal {
    /// Center and dimensions relative to the upper-left of a decal zone.
    pub fn layout(&self, width: f32, height: f32, image_aspect: f32) -> ([f32; 2], [f32; 2]) {
        let aspect = image_aspect.clamp(0.01, 100.0);
        let w = width.min(height * aspect) * 0.52 * self.scale.clamp(0.1, 2.0);
        (
            [
                width * (0.5 + 0.5 * self.offset_x.clamp(-1.0, 1.0)),
                height * (0.5 + 0.5 * self.offset_y.clamp(-1.0, 1.0)),
            ],
            [w, w / aspect],
        )
    }

    pub fn normalize_in_place(&mut self) {
        self.offset_x = finite_clamp(self.offset_x, -1.0, 1.0);
        self.offset_y = finite_clamp(self.offset_y, -1.0, 1.0);
        self.scale = finite_clamp(self.scale, 0.1, 2.0);
        self.rotation_deg = finite_clamp(self.rotation_deg, -180.0, 180.0);
        self.opacity = clamp_unit(self.opacity);
    }
}
