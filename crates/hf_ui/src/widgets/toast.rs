use egui::{Align2, Color32, Id, Stroke};
use crate::theme::ThemeTokens;

use crate::widgets::common::corner_radius;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Danger,
}

#[derive(Debug, Clone)]
pub struct ToastState {
    pub message: String,
    pub kind: ToastKind,
    expires_at: f64,
    visible: bool,
}

impl Default for ToastState {
    fn default() -> Self {
        Self {
            message: String::new(),
            kind: ToastKind::Info,
            expires_at: 0.0,
            visible: false,
        }
    }
}

impl ToastState {
    pub fn push(
        &mut self,
        context: &egui::Context,
        message: impl Into<String>,
        kind: ToastKind,
        duration_secs: f64,
    ) {
        self.message = message.into();
        self.kind = kind;
        self.expires_at = context.input(|input| input.time) + duration_secs.max(0.5);
        self.visible = true;
    }

    pub fn info(&mut self, context: &egui::Context, message: impl Into<String>) {
        self.push(context, message, ToastKind::Info, 4.0);
    }

    pub fn success(&mut self, context: &egui::Context, message: impl Into<String>) {
        self.push(context, message, ToastKind::Success, 4.5);
    }

    pub fn warning(&mut self, context: &egui::Context, message: impl Into<String>) {
        self.push(context, message, ToastKind::Warning, 5.0);
    }

    pub fn danger(&mut self, context: &egui::Context, message: impl Into<String>) {
        self.push(context, message, ToastKind::Danger, 6.0);
    }

    pub fn clear(&mut self) {
        self.visible = false;
    }
}

/// Draws a non-blocking bottom-right notification pill.
pub fn draw_toast(
    context: &egui::Context,
    theme: &ThemeTokens,
    toast: &ToastState,
    bottom_offset: f32,
) {
    if !toast.visible {
        return;
    }
    let now = context.input(|input| input.time);
    if now >= toast.expires_at {
        return;
    }

    let accent = match toast.kind {
        ToastKind::Info => theme.colors.accent_primary,
        ToastKind::Success => theme.colors.success,
        ToastKind::Warning => theme.colors.warning,
        ToastKind::Danger => theme.colors.danger,
    };
    let remaining = (toast.expires_at - now) as f32;
    let alpha = (remaining.min(1.0) * 255.0).clamp(0.0, 255.0) as u8;
    let fill = Color32::from_rgba_unmultiplied(
        theme.colors.bg_card.r(),
        theme.colors.bg_card.g(),
        theme.colors.bg_card.b(),
        alpha,
    );

    egui::Area::new(Id::new("hf_toast"))
        .anchor(Align2::RIGHT_BOTTOM, egui::vec2(-18.0, -bottom_offset))
        .order(egui::Order::Foreground)
        .interactable(false)
        .show(context, |ui| {
            egui::Frame::new()
                .fill(fill)
                .stroke(Stroke::new(1.0_f32, accent))
                .corner_radius(corner_radius(theme.radii.md))
                .inner_margin(egui::Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_max_width(420.0);
                    ui.label(
                        egui::RichText::new(&toast.message)
                            .size(12.0)
                            .color(theme.colors.text_primary),
                    );
                });
        });
}
