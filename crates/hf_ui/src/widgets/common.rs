use egui::{Color32, CornerRadius, FontId, Painter, Pos2, Rect, Stroke, StrokeKind};

/// Result returned by every HumanForge custom widget.
///
/// `changed` drives live preview updates. `committed` triggers a discrete
/// undo snapshot and unsaved-changes flag in `hf_app`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WidgetResponse {
    pub changed: bool,
    pub committed: bool,
}

impl WidgetResponse {
    pub const NONE: Self = Self {
        changed: false,
        committed: false,
    };
    pub const CHANGED: Self = Self {
        changed: true,
        committed: false,
    };
    pub const COMMITTED: Self = Self {
        changed: true,
        committed: true,
    };

    #[must_use]
    pub fn merge(self, other: Self) -> Self {
        Self {
            changed: self.changed || other.changed,
            committed: self.committed || other.committed,
        }
    }

    pub fn merge_assign(&mut self, other: Self) {
        *self = self.merge(other);
    }
}

pub(crate) fn corner_radius(radius: f32) -> CornerRadius {
    CornerRadius::same(radius.round().clamp(0.0, 255.0) as u8)
}

pub(crate) fn paint_surface(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    fill: Color32,
    stroke: Option<(f32, Color32)>,
) {
    painter.rect_filled(rect, corner_radius(radius), fill);
    if let Some((width, color)) = stroke {
        painter.rect_stroke(
            rect,
            corner_radius(radius),
            Stroke::new(width, color),
            StrokeKind::Inside,
        );
    }
}

pub(crate) fn paint_text_left(
    painter: &Painter,
    rect: Rect,
    text: &str,
    font: FontId,
    color: Color32,
) -> f32 {
    let galley = painter.layout_no_wrap(text.to_owned(), font.clone(), color);
    let width = galley.size().x;
    painter.galley(
        Pos2::new(rect.left(), rect.center().y - galley.size().y * 0.5),
        galley,
        color,
    );
    width
}

pub(crate) fn format_number(value: f32, decimals: usize) -> String {
    format!("{value:.decimals$}")
}

pub(crate) fn parse_number(text: &str) -> Option<f32> {
    let cleaned = text.trim().replace(',', ".");
    cleaned.parse::<f32>().ok().filter(|value| value.is_finite())
}

pub(crate) fn clamp_range(value: f32, min: f32, max: f32) -> f32 {
    if value.is_nan() {
        min
    } else {
        value.clamp(min, max)
    }
}

pub(crate) fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}
