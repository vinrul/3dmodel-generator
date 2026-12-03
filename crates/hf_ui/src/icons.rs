use egui::{Color32, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2};

/// Vector-drawn icon set, immune to missing glyph fonts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    ChevronUp,
    ChevronDown,
    ChevronRight,
    Play,
    Pause,
    Stop,
    Undo,
    Redo,
    Upload,
    Eye,
    Trash,
    Reset,
    Camera,
    Wireframe,
    Bones,
    Export,
    User,
    Face,
    Hair,
    Body,
    Shirt,
    Hat,
    Badge,
    Save,
    Folder,
    NewFile,
    Settings,
    Plus,
    Check,
    Search,
    Randomize,
    Grid,
    Focus,
    Close,
    Sun,
}

/// Allocates a square icon and paints it with the current UI painter.
pub fn icon(ui: &mut Ui, icon: Icon, size: f32, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_icon(ui.painter(), rect.shrink(size * 0.08), icon, color);
    response
}

/// Paints `icon` inside `rect` using crisp vector strokes.
pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let stroke_width = (rect.width().min(rect.height()) * 0.09).clamp(1.2, 2.0);
    let stroke = Stroke::new(stroke_width, color);
    let p = |x: f32, y: f32| Pos2::new(rect.left() + rect.width() * x, rect.top() + rect.height() * y);
    let line = |points: &[(f32, f32)]| {
        let points: Vec<Pos2> = points.iter().map(|(x, y)| p(*x, *y)).collect();
        if points.len() >= 2 {
            painter.add(Shape::line(points, stroke));
        }
    };
    let poly = |points: &[(f32, f32)]| {
        let points: Vec<Pos2> = points.iter().map(|(x, y)| p(*x, *y)).collect();
        painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
    };
    let circle = |x: f32, y: f32, radius: f32| {
        painter.circle_stroke(
            p(x, y),
            rect.width() * radius,
            Stroke::new(stroke_width, color),
        );
    };

    match icon {
        Icon::ChevronUp => line(&[(0.35, 0.62), (0.5, 0.42), (0.65, 0.62)]),
        Icon::ChevronDown => line(&[(0.35, 0.38), (0.5, 0.58), (0.65, 0.38)]),
        Icon::ChevronRight => line(&[(0.40, 0.32), (0.60, 0.50), (0.40, 0.68)]),
        Icon::Play => poly(&[(0.36, 0.24), (0.78, 0.50), (0.36, 0.76)]),
        Icon::Pause => {
            painter.rect_filled(
                Rect::from_min_max(p(0.30, 0.25), p(0.44, 0.75)),
                1.0,
                color,
            );
            painter.rect_filled(
                Rect::from_min_max(p(0.56, 0.25), p(0.70, 0.75)),
                1.0,
                color,
            );
        }
        Icon::Stop => {
            painter.rect_filled(
                Rect::from_min_max(p(0.28, 0.28), p(0.72, 0.72)),
                1.0,
                color,
            );
        }
        Icon::Undo => {
            arc(painter, p(0.20, 0.62), rect.width() * 0.28, 2.6, 5.7, stroke);
            line(&[(0.50, 0.58), (0.70, 0.58)]);
            line(&[(0.24, 0.48), (0.24, 0.66)]);
            line(&[(0.24, 0.48), (0.40, 0.54)]);
        }
        Icon::Redo => {
            arc(painter, p(0.80, 0.62), rect.width() * 0.28, 3.7, 0.6, stroke);
            line(&[(0.50, 0.58), (0.30, 0.58)]);
            line(&[(0.76, 0.48), (0.76, 0.66)]);
            line(&[(0.76, 0.48), (0.60, 0.54)]);
        }
        Icon::Upload => {
            line(&[(0.50, 0.72), (0.50, 0.24)]);
            line(&[(0.32, 0.42), (0.50, 0.24), (0.68, 0.42)]);
            line(&[(0.22, 0.72), (0.22, 0.82), (0.78, 0.82), (0.78, 0.72)]);
        }
        Icon::Eye => {
            line(&[(0.16, 0.50), (0.32, 0.36), (0.50, 0.32), (0.68, 0.36), (0.84, 0.50)]);
            line(&[(0.16, 0.50), (0.32, 0.64), (0.50, 0.68), (0.68, 0.64), (0.84, 0.50)]);
            painter.circle_filled(p(0.50, 0.50), rect.width() * 0.09, color);
        }
        Icon::Trash => {
            line(&[(0.24, 0.30), (0.76, 0.30)]);
            line(&[(0.42, 0.30), (0.44, 0.20), (0.56, 0.20), (0.58, 0.30)]);
            line(&[(0.30, 0.30), (0.34, 0.82), (0.66, 0.82), (0.70, 0.30)]);
            line(&[(0.44, 0.42), (0.45, 0.70)]);
            line(&[(0.56, 0.42), (0.55, 0.70)]);
        }
        Icon::Reset => {
            arc(painter, p(0.50, 0.52), rect.width() * 0.26, 1.2, 5.0, stroke);
            line(&[(0.34, 0.26), (0.26, 0.40), (0.44, 0.44)]);
        }
        Icon::Camera => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.16, 0.34), p(0.84, 0.76)),
                2.0,
                stroke,
                egui::StrokeKind::Inside,
            );
            circle(0.50, 0.55, 0.15);
            line(&[(0.36, 0.34), (0.40, 0.25), (0.58, 0.25), (0.64, 0.34)]);
        }
        Icon::Wireframe => {
            line(&[(0.20, 0.34), (0.50, 0.18), (0.80, 0.34), (0.80, 0.68), (0.50, 0.84), (0.20, 0.68), (0.20, 0.34)]);
            line(&[(0.20, 0.34), (0.50, 0.50), (0.80, 0.34)]);
            line(&[(0.50, 0.50), (0.50, 0.84)]);
        }
        Icon::Bones => {
            circle(0.34, 0.30, 0.08);
            circle(0.66, 0.30, 0.08);
            circle(0.34, 0.70, 0.08);
            circle(0.66, 0.70, 0.08);
            line(&[(0.38, 0.34), (0.62, 0.66)]);
            line(&[(0.62, 0.34), (0.38, 0.66)]);
        }
        Icon::Export => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.22, 0.48), p(0.78, 0.82)),
                2.0,
                stroke,
                egui::StrokeKind::Inside,
            );
            line(&[(0.50, 0.60), (0.50, 0.18)]);
            line(&[(0.34, 0.34), (0.50, 0.18), (0.66, 0.34)]);
        }
        Icon::User => {
            circle(0.50, 0.32, 0.14);
            line(&[(0.22, 0.82), (0.30, 0.62), (0.50, 0.54), (0.70, 0.62), (0.78, 0.82)]);
        }
        Icon::Face => {
            circle(0.50, 0.50, 0.32);
            painter.circle_filled(p(0.38, 0.44), rect.width() * 0.035, color);
            painter.circle_filled(p(0.62, 0.44), rect.width() * 0.035, color);
            line(&[(0.36, 0.64), (0.50, 0.68), (0.64, 0.64)]);
        }
        Icon::Hair => {
            line(&[(0.26, 0.56), (0.26, 0.38), (0.36, 0.22), (0.60, 0.18), (0.76, 0.32), (0.78, 0.52)]);
            line(&[(0.34, 0.54), (0.40, 0.34), (0.58, 0.28), (0.68, 0.40)]);
            line(&[(0.26, 0.56), (0.30, 0.74), (0.46, 0.82), (0.70, 0.76), (0.78, 0.52)]);
        }
        Icon::Body => {
            line(&[(0.50, 0.20), (0.36, 0.34), (0.36, 0.60), (0.28, 0.82)]);
            line(&[(0.50, 0.20), (0.64, 0.34), (0.64, 0.60), (0.72, 0.82)]);
            line(&[(0.36, 0.44), (0.28, 0.62)]);
            line(&[(0.64, 0.44), (0.72, 0.62)]);
            line(&[(0.44, 0.60), (0.44, 0.84)]);
            line(&[(0.56, 0.60), (0.56, 0.84)]);
        }
        Icon::Shirt => {
            line(&[(0.30, 0.28), (0.42, 0.22), (0.58, 0.22), (0.70, 0.28), (0.82, 0.42), (0.70, 0.50), (0.66, 0.44), (0.66, 0.80), (0.34, 0.80), (0.34, 0.44), (0.30, 0.50), (0.18, 0.42), (0.30, 0.28)]);
        }
        Icon::Hat => {
            line(&[(0.18, 0.62), (0.82, 0.62)]);
            line(&[(0.32, 0.62), (0.34, 0.42), (0.50, 0.26), (0.66, 0.42), (0.68, 0.62)]);
            line(&[(0.26, 0.54), (0.74, 0.54)]);
        }
        Icon::Badge => {
            line(&[(0.50, 0.18), (0.76, 0.28), (0.72, 0.62), (0.50, 0.82), (0.28, 0.62), (0.24, 0.28), (0.50, 0.18)]);
            line(&[(0.40, 0.48), (0.47, 0.56), (0.62, 0.38)]);
        }
        Icon::Save => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.20, 0.20), p(0.80, 0.82)),
                2.0,
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(0.30, 0.20), p(0.66, 0.40)),
                1.0,
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(0.30, 0.60), p(0.70, 0.82)),
                1.0,
                stroke,
                egui::StrokeKind::Inside,
            );
        }
        Icon::Folder => {
            line(&[(0.18, 0.34), (0.40, 0.34), (0.46, 0.42), (0.82, 0.42), (0.82, 0.76), (0.18, 0.76), (0.18, 0.34)]);
        }
        Icon::NewFile => {
            line(&[(0.34, 0.16), (0.62, 0.16), (0.74, 0.30), (0.74, 0.84), (0.34, 0.84), (0.34, 0.16)]);
            line(&[(0.62, 0.16), (0.62, 0.30), (0.74, 0.30)]);
            line(&[(0.54, 0.50), (0.54, 0.70)]);
            line(&[(0.44, 0.60), (0.64, 0.60)]);
        }
        Icon::Settings => {
            circle(0.50, 0.50, 0.16);
            for index in 0..8 {
                let angle = index as f32 / 8.0 * std::f32::consts::TAU;
                let inner = 0.26;
                let outer = 0.38;
                line(&[
                    (0.50 + angle.cos() * inner, 0.50 + angle.sin() * inner),
                    (0.50 + angle.cos() * outer, 0.50 + angle.sin() * outer),
                ]);
            }
        }
        Icon::Plus => {
            line(&[(0.50, 0.24), (0.50, 0.76)]);
            line(&[(0.24, 0.50), (0.76, 0.50)]);
        }
        Icon::Check => line(&[(0.24, 0.52), (0.42, 0.70), (0.78, 0.30)]),
        Icon::Search => {
            circle(0.44, 0.44, 0.20);
            line(&[(0.60, 0.60), (0.80, 0.80)]);
        }
        Icon::Randomize => {
            line(&[(0.20, 0.30), (0.68, 0.30), (0.58, 0.22)]);
            line(&[(0.68, 0.30), (0.58, 0.38)]);
            line(&[(0.20, 0.70), (0.68, 0.70), (0.58, 0.62)]);
            line(&[(0.68, 0.70), (0.58, 0.78)]);
            line(&[(0.30, 0.40), (0.42, 0.60)]);
        }
        Icon::Grid => {
            line(&[(0.16, 0.50), (0.84, 0.50)]);
            line(&[(0.50, 0.16), (0.50, 0.84)]);
            line(&[(0.28, 0.30), (0.72, 0.70)]);
            line(&[(0.72, 0.30), (0.28, 0.70)]);
        }
        Icon::Focus => {
            line(&[(0.18, 0.38), (0.18, 0.18), (0.38, 0.18)]);
            line(&[(0.62, 0.18), (0.82, 0.18), (0.82, 0.38)]);
            line(&[(0.82, 0.62), (0.82, 0.82), (0.62, 0.82)]);
            line(&[(0.38, 0.82), (0.18, 0.82), (0.18, 0.62)]);
        }
        Icon::Close => {
            line(&[(0.28, 0.28), (0.72, 0.72)]);
            line(&[(0.72, 0.28), (0.28, 0.72)]);
        }
        Icon::Sun => {
            circle(0.50, 0.50, 0.16);
            for index in 0..8 {
                let angle = index as f32 / 8.0 * std::f32::consts::TAU;
                line(&[
                    (0.50 + angle.cos() * 0.25, 0.50 + angle.sin() * 0.25),
                    (0.50 + angle.cos() * 0.36, 0.50 + angle.sin() * 0.36),
                ]);
            }
        }
    }
}

fn arc(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    start: f32,
    end: f32,
    stroke: Stroke,
) {
    let segments = 14;
    let mut points = Vec::with_capacity(segments + 1);
    for index in 0..=segments {
        let t = index as f32 / segments as f32;
        let angle = start + (end - start) * t;
        points.push(Pos2::new(
            center.x + radius * angle.cos(),
            center.y + radius * angle.sin(),
        ));
    }
    painter.add(Shape::line(points, stroke));
}
