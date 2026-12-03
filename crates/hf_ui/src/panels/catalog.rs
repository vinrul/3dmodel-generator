use hf_core::{EyewearStyle, MaskStyle};

use crate::icons::Icon;
use crate::widgets::{AssetCard, DropdownItem};

#[derive(Debug, Clone, Copy)]
pub struct CatalogItem {
    pub id: &'static str,
    pub label: &'static str,
}

pub const BODY_PRESETS: &[CatalogItem] = &[
    CatalogItem { id: "average", label: "Rata-rata" },
    CatalogItem { id: "athletic", label: "Atletis" },
    CatalogItem { id: "slim", label: "Langsing" },
    CatalogItem { id: "heavyset", label: "Berisi" },
    CatalogItem { id: "muscular", label: "Berotot" },
    CatalogItem { id: "broad_shoulder", label: "Bahu Lebar" },
    CatalogItem { id: "pear_feminine", label: "Pir Feminin" },
];

pub const NECK_PRESETS: &[CatalogItem] = &[
    CatalogItem { id: "normal", label: "Normal" },
    CatalogItem { id: "slender_long", label: "Langsing Panjang" },
    CatalogItem { id: "short", label: "Pendek" },
    CatalogItem { id: "thick_muscular", label: "Tebal Berotot" },
];

pub const ARM_PRESETS: &[CatalogItem] = &[
    CatalogItem { id: "normal", label: "Normal" },
    CatalogItem { id: "slender", label: "Langsing" },
    CatalogItem { id: "muscular", label: "Berotot" },
    CatalogItem { id: "long", label: "Panjang" },
];

pub const LEG_PRESETS: &[CatalogItem] = &[
    CatalogItem { id: "normal", label: "Normal" },
    CatalogItem { id: "slender_long", label: "Langsing Panjang" },
    CatalogItem { id: "athletic", label: "Atletis" },
    CatalogItem { id: "sturdy", label: "Kokoh" },
];

pub const HEAD_PRESETS: &[CatalogItem] = &[
    CatalogItem { id: "oval", label: "Oval" },
    CatalogItem { id: "round", label: "Bulat" },
    CatalogItem { id: "square", label: "Kotak" },
    CatalogItem { id: "heart", label: "Hati" },
    CatalogItem { id: "oblong", label: "Lonjong" },
];

pub const EYE_PRESETS: &[CatalogItem] = &[
    CatalogItem { id: "almond", label: "Almond" },
    CatalogItem { id: "round_large", label: "Bulat Besar" },
    CatalogItem { id: "narrow_sharp", label: "Sempit Tajam" },
    CatalogItem { id: "droopy", label: "Turun" },
    CatalogItem { id: "deep_set", label: "Dalam" },
];

pub const EYEBROW_PRESETS: &[CatalogItem] = &[
    CatalogItem { id: "natural", label: "Natural" },
    CatalogItem { id: "thick", label: "Tebal" },
    CatalogItem { id: "thin", label: "Tipis" },
    CatalogItem { id: "arched", label: "Melengkung" },
    CatalogItem { id: "straight", label: "Lurus" },
    CatalogItem { id: "angled", label: "Miring" },
];

pub const NOSE_PRESETS: &[CatalogItem] = &[
    CatalogItem { id: "straight", label: "Lurus" },
    CatalogItem { id: "mancung_sharp", label: "Mancung" },
    CatalogItem { id: "pesek_flat", label: "Pesek" },
    CatalogItem { id: "aquiline", label: "Elang" },
    CatalogItem { id: "broad", label: "Lebar" },
    CatalogItem { id: "petite", label: "Mungil" },
];

pub const EAR_PRESETS: &[CatalogItem] = &[
    CatalogItem { id: "normal", label: "Normal" },
    CatalogItem { id: "small", label: "Kecil" },
    CatalogItem { id: "large", label: "Besar" },
    CatalogItem { id: "protruding_caplang", label: "Caplang" },
    CatalogItem { id: "subtle_pointed", label: "Sedikit Lancip" },
];

pub const MOUTH_PRESETS: &[CatalogItem] = &[
    CatalogItem { id: "neutral", label: "Netral" },
    CatalogItem { id: "thin", label: "Tipis" },
    CatalogItem { id: "full", label: "Penuh" },
    CatalogItem { id: "gentle_smile", label: "Senyum Lembut" },
    CatalogItem { id: "serious", label: "Serius" },
    CatalogItem { id: "wide", label: "Lebar" },
];

pub const HAIR_STYLES: &[CatalogItem] = &[
    CatalogItem { id: "bald", label: "Botak" },
    CatalogItem { id: "buzz_military", label: "Cepak Militer" },
    CatalogItem { id: "short_neat", label: "Pendek Rapi" },
    CatalogItem { id: "side_part", label: "Belah Samping" },
    CatalogItem { id: "straight_short", label: "Lurus Pendek" },
    CatalogItem { id: "straight_long_gondrong", label: "Gondrong" },
    CatalogItem { id: "wavy_ikal", label: "Ikal" },
    CatalogItem { id: "braid", label: "Braid" },
    CatalogItem { id: "curly_afro", label: "Afro" },
    CatalogItem { id: "bob", label: "Bob" },
    CatalogItem { id: "ponytail", label: "Ponytail" },
    CatalogItem { id: "bun", label: "Sanggul" },
    CatalogItem { id: "hijab", label: "Hijab" },
];

pub const FACIAL_HAIR_PRESETS: &[CatalogItem] = &[
    CatalogItem { id: "none", label: "Tanpa" },
    CatalogItem { id: "stubble", label: "Stubble" },
    CatalogItem { id: "mustache", label: "Kumis" },
    CatalogItem { id: "goatee", label: "Goatee" },
    CatalogItem { id: "full_beard", label: "Jenggot Penuh" },
];

pub const TOP_ITEMS: &[CatalogItem] = &[
    CatalogItem { id: "none", label: "Tanpa Atasan" },
    CatalogItem { id: "tshirt", label: "Kaos" },
    CatalogItem { id: "shirt_short", label: "Kaos Pendek" },
    CatalogItem { id: "shirt_long", label: "Kemeja Panjang" },
    CatalogItem { id: "tactical_shirt", label: "Jaket Taktis" },
    CatalogItem { id: "jacket_formal", label: "Jas Formal" },
    CatalogItem { id: "batik_korpri", label: "Kemeja Korpri" },
    CatalogItem { id: "vest_shirt", label: "Rompi Kemeja" },
    CatalogItem { id: "blouse", label: "Blus Formal" },
    CatalogItem { id: "sport_top", label: "Kaos Olahraga" },
];

pub const BOTTOM_ITEMS: &[CatalogItem] = &[
    CatalogItem { id: "none", label: "Tanpa Bawahan" },
    CatalogItem { id: "jeans", label: "Jeans" },
    CatalogItem { id: "trousers_formal", label: "Celana Formal" },
    CatalogItem { id: "tactical_pants", label: "Celana Taktis" },
    CatalogItem { id: "skirt_knee", label: "Rok Lutut" },
    CatalogItem { id: "shorts", label: "Celana Pendek" },
    CatalogItem { id: "leggings", label: "Legging" },
];

pub const SHOE_ITEMS: &[CatalogItem] = &[
    CatalogItem { id: "none", label: "Tanpa Sepatu" },
    CatalogItem { id: "sneakers", label: "Sneakers" },
    CatalogItem { id: "formal_loafers", label: "Pantofel" },
    CatalogItem { id: "combat_boots", label: "Boot Taktis" },
    CatalogItem { id: "sandals", label: "Sandal" },
    CatalogItem { id: "shoes05", label: "Boots Tinggi" },
    CatalogItem { id: "shoes06", label: "Sepatu Kasual" },
];

pub const HAT_ITEMS: &[CatalogItem] = &[
    CatalogItem { id: "none", label: "Tanpa Topi" },
    CatalogItem { id: "fedora", label: "Topi Fedora" },
    CatalogItem { id: "cap", label: "Topi Cap" },
    CatalogItem { id: "beret_tni", label: "Baret TNI" },
    CatalogItem { id: "peci", label: "Peci" },
    CatalogItem { id: "field_hat", label: "Topi Lapangan" },
    CatalogItem { id: "helmet", label: "Helm" },
];

pub const ACCESSORIES: &[CatalogItem] = &[
    CatalogItem { id: EyewearStyle::Round.id(), label: "Kacamata Bulat Bening" },
    CatalogItem { id: EyewearStyle::White.id(), label: "Bingkai Putih · Lensa Bening" },
    CatalogItem { id: EyewearStyle::Sunglasses.id(), label: "Kacamata Hitam" },
    CatalogItem { id: MaskStyle::Medical.id(), label: "Masker Kesehatan" },
    CatalogItem { id: MaskStyle::Tactical.id(), label: "Masker Tactical" },
    CatalogItem { id: "belt_tactical", label: "Sabuk Taktis" },
    CatalogItem { id: "epaulettes", label: "Epaulette" },
    CatalogItem { id: "nametag_plate", label: "Papan Nama" },
];

pub const PATTERNS: &[CatalogItem] = &[
    CatalogItem { id: "solid", label: "Solid" },
    CatalogItem { id: "camo_military", label: "Camo TNI" },
    CatalogItem { id: "batik_korpri", label: "Batik Korpri" },
    CatalogItem { id: "pinstripe", label: "Pinstripe" },
];

pub const SKIN_TONES: [[f32; 3]; 8] = [
    [0.96, 0.83, 0.72],
    [0.90, 0.74, 0.60],
    [0.82, 0.64, 0.50],
    [0.72, 0.53, 0.39],
    [0.62, 0.44, 0.31],
    [0.50, 0.34, 0.24],
    [0.40, 0.27, 0.19],
    [0.30, 0.20, 0.14],
];

pub const HAIR_COLORS: [[f32; 3]; 8] = [
    [0.05, 0.04, 0.035],
    [0.12, 0.08, 0.06],
    [0.25, 0.16, 0.10],
    [0.42, 0.28, 0.16],
    [0.68, 0.50, 0.28],
    [0.58, 0.58, 0.58],
    [0.82, 0.82, 0.80],
    [0.20, 0.08, 0.12],
];

pub const EYE_COLORS: [[f32; 3]; 6] = [
    [0.20, 0.13, 0.08],
    [0.34, 0.20, 0.10],
    [0.42, 0.34, 0.16],
    [0.20, 0.38, 0.20],
    [0.20, 0.38, 0.60],
    [0.48, 0.52, 0.55],
];

pub const FABRIC_COLORS: [[f32; 3]; 10] = [
    [0.72, 0.66, 0.47],
    [0.20, 0.27, 0.14],
    [0.36, 0.30, 0.23],
    [0.12, 0.17, 0.28],
    [0.06, 0.06, 0.08],
    [0.32, 0.34, 0.38],
    [0.55, 0.18, 0.16],
    [0.90, 0.90, 0.90],
    [0.10, 0.26, 0.50],
    [0.18, 0.40, 0.36],
];

pub fn dropdown_items(items: &'static [CatalogItem]) -> Vec<DropdownItem<'static>> {
    items
        .iter()
        .map(|item| DropdownItem::new(item.id, item.label))
        .collect()
}

pub fn asset_cards(items: &'static [CatalogItem], icon: Icon) -> Vec<AssetCard<'static>> {
    items
        .iter()
        .map(|item| {
            AssetCard::new(item.id, item.label)
                .icon(icon)
                .badge("MH")
        })
        .collect()
}
