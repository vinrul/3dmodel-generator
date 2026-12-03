#![forbid(unsafe_code)]
//! HumanForge "Dark Studio Pro" UI kit.
//!
//! Built on egui 0.31 for `bevy_egui 0.33`: CSS-like theme tokens,
//! vector-painted icons, custom controls and the four-region studio layout.

pub mod icons;
pub mod panels;
pub mod theme;
pub mod widgets;

pub use icons::Icon;
pub use panels::{
    draw_studio, CameraFocus, ModalChoice, SettingsValues, ShadingMode, StudioContext, StudioTab,
    StudioUiState, TemplateCard, TimelineClip, UiActions, ViewportStats,
};
pub use theme::{apply_theme, ThemeTokens};
pub use widgets::{
    draw_toast, hf_asset_card_grid, hf_button, hf_color_swatch, hf_decal_canvas, hf_dropdown,
    hf_icon_button, hf_section_card, hf_segmented, hf_slider, hf_stepper, AssetCard, ButtonConfig,
    ButtonVariant, DropdownConfig, DropdownItem, SliderConfig, StepperConfig, ToastKind,
    ToastState, WidgetResponse,
};
