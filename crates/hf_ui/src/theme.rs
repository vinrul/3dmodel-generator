use std::path::Path;
use std::sync::Arc;

use egui::{
    Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle, Vec2,
};
use serde::Deserialize;

/// Resolved theme tokens used by every custom widget and panel.
#[derive(Debug, Clone)]
pub struct ThemeTokens {
    pub colors: Palette,
    pub radii: Radii,
    pub spacing: Spacing,
    pub layout: Layout,
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg_viewport_top: Color32,
    pub bg_viewport_bottom: Color32,
    pub bg_rail: Color32,
    pub bg_panel: Color32,
    pub bg_card: Color32,
    pub bg_input: Color32,
    pub bg_surface_hover: Color32,
    pub bg_surface_active: Color32,
    pub border_subtle: Color32,
    pub border_strong: Color32,
    pub accent_primary: Color32,
    pub accent_hover: Color32,
    pub accent_pressed: Color32,
    pub accent_muted: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Radii {
    pub xs: f32,
    pub sm: f32,
    pub md: f32,
    pub lg: f32,
    pub pill: f32,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Spacing {
    pub xs: f32,
    pub sm: f32,
    pub md: f32,
    pub lg: f32,
    pub section_gap: f32,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Layout {
    pub topbar_height: f32,
    pub nav_rail_width: f32,
    pub inspector_width: f32,
    pub timeline_height: f32,
    pub control_height: f32,
}

#[derive(Debug, Deserialize)]
struct ThemeFile {
    colors: ColorStrings,
    radii: Radii,
    spacing: Spacing,
    layout: Layout,
}

#[derive(Debug, Deserialize)]
struct ColorStrings {
    bg_viewport_top: String,
    bg_viewport_bottom: String,
    bg_rail: String,
    bg_panel: String,
    bg_card: String,
    bg_input: String,
    bg_surface_hover: String,
    bg_surface_active: String,
    border_subtle: String,
    border_strong: String,
    accent_primary: String,
    accent_hover: String,
    accent_pressed: String,
    accent_muted: String,
    success: String,
    warning: String,
    danger: String,
    text_primary: String,
    text_secondary: String,
    text_muted: String,
}

impl Default for ThemeFile {
    fn default() -> Self {
        Self {
            colors: ColorStrings {
                bg_viewport_top: "#181C24".to_owned(),
                bg_viewport_bottom: "#0E1015".to_owned(),
                bg_rail: "#13161C".to_owned(),
                bg_panel: "#1A1E26".to_owned(),
                bg_card: "#212631".to_owned(),
                bg_input: "#151820".to_owned(),
                bg_surface_hover: "#2A303E".to_owned(),
                bg_surface_active: "#323A4C".to_owned(),
                border_subtle: "#2B3140".to_owned(),
                border_strong: "#3B4357".to_owned(),
                accent_primary: "#4F8CFF".to_owned(),
                accent_hover: "#6DA1FF".to_owned(),
                accent_pressed: "#3A74E6".to_owned(),
                accent_muted: "#233554".to_owned(),
                success: "#34D399".to_owned(),
                warning: "#FBBF24".to_owned(),
                danger: "#F87171".to_owned(),
                text_primary: "#F1F5F9".to_owned(),
                text_secondary: "#94A3B8".to_owned(),
                text_muted: "#64748B".to_owned(),
            },
            radii: Radii {
                xs: 4.0,
                sm: 6.0,
                md: 10.0,
                lg: 14.0,
                pill: 999.0,
            },
            spacing: Spacing {
                xs: 4.0,
                sm: 8.0,
                md: 12.0,
                lg: 16.0,
                section_gap: 14.0,
            },
            layout: Layout {
                topbar_height: 46.0,
                nav_rail_width: 64.0,
                inspector_width: 336.0,
                timeline_height: 52.0,
                control_height: 30.0,
            },
        }
    }
}

impl Default for ThemeTokens {
    fn default() -> Self {
        Self::from_file(ThemeFile::default())
    }
}

impl ThemeTokens {
    /// Loads `theme.json`, falling back to the compiled Dark Studio Pro tokens.
    #[must_use]
    pub fn load_or_default(path: &Path) -> Self {
        let Ok(contents) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        let Ok(file) = serde_json::from_str::<ThemeFile>(&contents) else {
            return Self::default();
        };
        Self::from_file(file)
    }

    fn from_file(file: ThemeFile) -> Self {
        Self {
            colors: Palette {
                bg_viewport_top: parse_hex(&file.colors.bg_viewport_top),
                bg_viewport_bottom: parse_hex(&file.colors.bg_viewport_bottom),
                bg_rail: parse_hex(&file.colors.bg_rail),
                bg_panel: parse_hex(&file.colors.bg_panel),
                bg_card: parse_hex(&file.colors.bg_card),
                bg_input: parse_hex(&file.colors.bg_input),
                bg_surface_hover: parse_hex(&file.colors.bg_surface_hover),
                bg_surface_active: parse_hex(&file.colors.bg_surface_active),
                border_subtle: parse_hex(&file.colors.border_subtle),
                border_strong: parse_hex(&file.colors.border_strong),
                accent_primary: parse_hex(&file.colors.accent_primary),
                accent_hover: parse_hex(&file.colors.accent_hover),
                accent_pressed: parse_hex(&file.colors.accent_pressed),
                accent_muted: parse_hex(&file.colors.accent_muted),
                success: parse_hex(&file.colors.success),
                warning: parse_hex(&file.colors.warning),
                danger: parse_hex(&file.colors.danger),
                text_primary: parse_hex(&file.colors.text_primary),
                text_secondary: parse_hex(&file.colors.text_secondary),
                text_muted: parse_hex(&file.colors.text_muted),
            },
            radii: file.radii,
            spacing: file.spacing,
            layout: file.layout,
        }
    }

    /// Monospace font used for every numeric readout.
    #[must_use]
    pub fn mono_font(&self, size: f32) -> FontId {
        FontId::new(size, FontFamily::Name("mono".into()))
    }

    #[must_use]
    pub fn proportional_font(&self, size: f32) -> FontId {
        FontId::new(size, FontFamily::Proportional)
    }
}

/// Applies fonts, visuals, spacing and typography to an egui context.
pub fn apply_theme(ctx: &Context, theme: &ThemeTokens) {
    apply_fonts(ctx);
    apply_visuals(ctx, theme);
}

fn apply_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let mono_fallback = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    let fonts_dir = hf_core::assets_dir().join("fonts");
    if let Ok(data) = std::fs::read(fonts_dir.join("Inter-Regular.ttf")) {
        fonts
            .font_data
            .insert("inter".to_owned(), Arc::new(FontData::from_owned(data)));
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "inter".to_owned());
    }

    let mut mono_family = mono_fallback;
    if mono_family.is_empty() {
        mono_family = fonts
            .families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or_default();
    }
    if mono_family.is_empty() {
        mono_family = vec!["Hack".to_owned()];
    }
    if let Ok(data) = std::fs::read(fonts_dir.join("JetBrainsMono-Medium.ttf")) {
        fonts.font_data.insert(
            "jetbrains_mono".to_owned(),
            Arc::new(FontData::from_owned(data)),
        );
        mono_family.insert(0, "jetbrains_mono".to_owned());
    }
    fonts
        .families
        .insert(FontFamily::Name("mono".into()), mono_family);

    ctx.set_fonts(fonts);
}

fn apply_visuals(ctx: &Context, theme: &ThemeTokens) {
    let colors = theme.colors;
    let mut style = (*ctx.style()).clone();
    let mut visuals = egui::Visuals::dark();

    visuals.panel_fill = colors.bg_panel;
    visuals.window_fill = colors.bg_card;
    visuals.faint_bg_color = colors.bg_rail;
    visuals.extreme_bg_color = colors.bg_input;
    visuals.override_text_color = Some(colors.text_primary);
    visuals.hyperlink_color = colors.accent_primary;
    visuals.warn_fg_color = colors.warning;
    visuals.error_fg_color = colors.danger;
    visuals.window_stroke = Stroke::new(1.0_f32, colors.border_strong);
    visuals.window_corner_radius = egui::CornerRadius::same(theme.radii.md as u8);
    visuals.menu_corner_radius = egui::CornerRadius::same(theme.radii.md as u8);
    visuals.selection.bg_fill = colors.accent_muted;
    visuals.selection.stroke = Stroke::new(1.0_f32, colors.accent_primary);

    visuals.widgets.noninteractive.bg_fill = colors.bg_panel;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, colors.border_subtle);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, colors.text_secondary);
    visuals.widgets.inactive.bg_fill = colors.bg_input;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, colors.border_subtle);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, colors.text_secondary);
    visuals.widgets.hovered.bg_fill = colors.bg_surface_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, colors.border_strong);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, colors.text_primary);
    visuals.widgets.active.bg_fill = colors.bg_surface_active;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, colors.accent_primary);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, colors.text_primary);
    visuals.widgets.open.bg_fill = colors.bg_surface_active;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, colors.border_strong);

    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::new(theme.spacing.sm, theme.spacing.sm);
    style.spacing.button_padding = Vec2::new(theme.spacing.md, 5.0);
    style.spacing.interact_size = Vec2::new(40.0, theme.layout.control_height);
    style.spacing.window_margin = egui::Margin::same(10);
    style.spacing.menu_margin = egui::Margin::same(8);
    style.spacing.indent = 16.0;

    style.text_styles.insert(
        TextStyle::Small,
        FontId::new(11.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Body,
        FontId::new(13.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(12.5, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Heading,
        FontId::new(18.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Monospace,
        theme.mono_font(12.0),
    );

    ctx.set_style(style);
}

fn parse_hex(value: &str) -> Color32 {
    let hex = value.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return Color32::from_rgb(255, 0, 255);
    }
    let parsed = u32::from_str_radix(hex, 16).unwrap_or(0xFF00FF);
    Color32::from_rgb(
        ((parsed >> 16) & 0xFF) as u8,
        ((parsed >> 8) & 0xFF) as u8,
        (parsed & 0xFF) as u8,
    )
}
