use crate::theme::ThemeTokens;
use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Vec2};
use hf_core::{DecalZone, LogoDecal};

use crate::widgets::common::{
    clamp_range, corner_radius, paint_surface, with_alpha, WidgetResponse,
};

pub fn hf_decal_canvas(
    ui: &mut egui::Ui,
    theme: &ThemeTokens,
    id_salt: &str,
    decal: &mut LogoDecal,
    preview: Option<&egui::TextureHandle>,
) -> WidgetResponse {
    let width = 220.0_f32.min(ui.available_width());
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 180.0), Sense::drag());
    let id = ui.id().with(("hf_decal_canvas", id_salt));
    let drag_key = id.with(("drag_anchor", decal.id));
    let change_key = id.with(("drag_changed", decal.id));
    let mut result = WidgetResponse::NONE;

    paint_surface(
        ui.painter(),
        rect,
        theme.radii.md,
        theme.colors.bg_input,
        Some((1.0_f32, theme.colors.border_subtle)),
    );

    let grid_step = 20.0_f32;
    let grid_color = with_alpha(theme.colors.border_subtle, 120);
    let mut x = rect.left() + grid_step;
    while x < rect.right() {
        ui.painter().line_segment(
            [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
            Stroke::new(1.0_f32, grid_color),
        );
        x += grid_step;
    }
    let mut y = rect.top() + grid_step;
    while y < rect.bottom() {
        ui.painter().line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            Stroke::new(1.0_f32, grid_color),
        );
        y += grid_step;
    }

    ui.painter().line_segment(
        [rect.center_top(), rect.center_bottom()],
        Stroke::new(1.0_f32, with_alpha(theme.colors.accent_primary, 80)),
    );
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0_f32, with_alpha(theme.colors.accent_primary, 80)),
    );

    let zone_rect = zone_outline(rect, decal.target_zone);
    if response.drag_started() {
        let origin = ui.input(|input| input.pointer.press_origin());
        if let Some(origin) = origin {
            let offset = Vec2::new(decal.offset_x, decal.offset_y);
            ui.memory_mut(|memory| {
                memory.data.insert_temp(drag_key, (origin, offset));
                memory.data.insert_temp(change_key, false);
            });
        }
    }
    if response.dragged() || response.drag_stopped() {
        let anchor = ui.memory(|memory| memory.data.get_temp::<(Pos2, Vec2)>(drag_key));
        let position = response
            .interact_pointer_pos()
            .or_else(|| ui.input(|input| input.pointer.latest_pos()));
        if let (Some((origin, offset)), Some(position)) = (anchor, position) {
            if move_logo(decal, offset, position - origin, zone_rect) {
                result.changed = true;
                ui.memory_mut(|memory| memory.data.insert_temp(change_key, true));
            }
        }
    }
    if response.drag_stopped() {
        result.committed = ui
            .memory(|memory| memory.data.get_temp::<bool>(change_key))
            .unwrap_or(false);
        ui.memory_mut(|memory| {
            memory.data.remove::<(Pos2, Vec2)>(drag_key);
            memory.data.remove::<bool>(change_key);
        });
    }
    // A quick gesture can start and end before egui reports a held drag.
    if !result.changed && !result.committed && response.contains_pointer() {
        let clip = rect.intersect(ui.clip_rect());
        let movement = ui.input(|input| {
            let mut origin = None;
            input.events.iter().find_map(|event| match event {
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    ..
                } if clip.contains(*pos) => {
                    origin = Some(*pos);
                    None
                }
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    ..
                } => origin
                    .take()
                    .map(|start| *pos - start)
                    .filter(|delta| delta.length_sq() > 4.0),
                _ => None,
            })
        });
        if let Some(delta) = movement {
            let offset = Vec2::new(decal.offset_x, decal.offset_y);
            if move_logo(decal, offset, delta, zone_rect) {
                result = WidgetResponse::COMMITTED;
            }
        }
    }
    if response.hovered() {
        let scroll = ui.input(|input| input.smooth_scroll_delta.y);
        if scroll.abs() > 0.5 {
            ui.input_mut(|input| input.smooth_scroll_delta.y = 0.0);
            let next = clamp_range(decal.scale + scroll * 0.0025, 0.1, 2.0);
            if next != decal.scale {
                decal.scale = next;
                result = WidgetResponse::COMMITTED;
            }
        }
    }

    ui.painter().rect_stroke(
        zone_rect,
        corner_radius(theme.radii.sm),
        Stroke::new(1.5_f32, theme.colors.border_strong),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        zone_rect.left_top() + Vec2::new(6.0, 6.0),
        Align2::LEFT_TOP,
        zone_label(decal.target_zone),
        theme.proportional_font(10.0),
        theme.colors.text_muted,
    );

    let aspect = preview.map_or(1.0, |texture| {
        let size = texture.size_vec2();
        size.x / size.y.max(1.0)
    });
    let ([cx, cy], [w, h]) = decal.layout(zone_rect.width(), zone_rect.height(), aspect);
    let center = zone_rect.min + Vec2::new(cx, cy);
    let (sin, cos) = decal.rotation_deg.to_radians().sin_cos();
    let corners = [
        Vec2::new(-w, -h),
        Vec2::new(w, -h),
        Vec2::new(w, h),
        Vec2::new(-w, h),
    ]
    .map(|p| center + Vec2::new(p.x * cos - p.y * sin, p.x * sin + p.y * cos) * 0.5);
    let painter = ui.painter().with_clip_rect(zone_rect);
    if let Some(texture) = preview {
        let mut quad = egui::Mesh::with_texture(texture.id());
        let alpha = (decal.opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
        for (pos, uv) in corners.into_iter().zip([
            Pos2::ZERO,
            Pos2::new(1.0, 0.0),
            Pos2::new(1.0, 1.0),
            Pos2::new(0.0, 1.0),
        ]) {
            quad.vertices.push(egui::epaint::Vertex {
                pos,
                uv,
                color: Color32::from_white_alpha(alpha),
            });
        }
        quad.indices.extend([0, 1, 2, 0, 2, 3]);
        painter.add(egui::Shape::mesh(quad));
    } else {
        painter.add(egui::Shape::convex_polygon(
            corners.to_vec(),
            with_alpha(theme.colors.accent_primary, 32),
            Stroke::new(1.0_f32, theme.colors.accent_hover),
        ));
    }
    result
}

fn move_logo(decal: &mut LogoDecal, offset: Vec2, delta: Vec2, zone: Rect) -> bool {
    let next = Vec2::new(
        clamp_range(
            offset.x + delta.x / (zone.width() * 0.5).max(1.0),
            -1.0,
            1.0,
        ),
        clamp_range(
            offset.y + delta.y / (zone.height() * 0.5).max(1.0),
            -1.0,
            1.0,
        ),
    );
    if next == Vec2::new(decal.offset_x, decal.offset_y) {
        return false;
    }
    [decal.offset_x, decal.offset_y] = [next.x, next.y];
    true
}

fn zone_outline(canvas: Rect, zone: DecalZone) -> Rect {
    let [left, top, right, bottom] = zone.uv_rect();
    let aspect = (right - left) / (bottom - top);
    let width = (canvas.width() - 30.0).min((canvas.height() - 38.0) * aspect);
    Rect::from_center_size(canvas.center(), Vec2::new(width, width / aspect))
}
fn zone_label(zone: DecalZone) -> &'static str {
    match zone {
        DecalZone::ChestLeft => "Dada Kiri",
        DecalZone::ChestRight => "Dada Kanan",
        DecalZone::BackCenter => "Punggung",
        DecalZone::SleeveLeft => "Lengan Kiri",
        DecalZone::SleeveRight => "Lengan Kanan",
        DecalZone::HatFront => "Depan Topi",
    }
}
