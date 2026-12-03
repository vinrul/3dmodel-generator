//! Custom-painted Dark Studio Pro widget library.
//!
//! Feature panels must use these controls instead of raw egui sliders,
//! drag-values, combo boxes or color pickers.

pub mod asset_grid;
pub mod button;
pub mod color_swatch;
pub mod common;
pub mod decal_canvas;
pub mod dropdown;
pub mod section_card;
pub mod segmented;
pub mod slider;
pub mod stepper;
pub mod toast;

pub use asset_grid::{hf_asset_card_grid, AssetCard};
pub use button::{hf_button, hf_icon_button, ButtonConfig, ButtonVariant};
pub use color_swatch::hf_color_swatch;
pub use common::WidgetResponse;
pub use decal_canvas::hf_decal_canvas;
pub use dropdown::{hf_dropdown, DropdownConfig, DropdownItem};
pub use section_card::hf_section_card;
pub use segmented::hf_segmented;
pub use slider::{hf_slider, SliderConfig};
pub use stepper::{hf_stepper, StepperConfig};
pub use toast::{draw_toast, ToastKind, ToastState};
