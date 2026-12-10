//! Hand-drawn vector icons.
//!
//! LinHex does not depend on an icon theme or a symbol font: every icon is a
//! small set of painter primitives, so the UI looks identical on a minimal
//! Fedora container and a fully themed Arch desktop.

use eframe::egui::{
    self, Color32, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Disk,
    Partitions,
    Tools,
    Health,
    Info,
    Sun,
    Moon,
    Refresh,
    Plus,
    Trash,
    Format,
    Backup,
    Restore,
    Scan,
    Search,
    ChevronDown,
    ChevronRight,
    Close,
    Warning,
    Check,
    Settings,
    Lock,
    Menu,
    Hex,
    Palette,
    Folder,
    File,
}

pub fn icon(ui: &mut Ui, kind: Icon, size: f32, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint(ui.painter(), rect, kind, color);
    response
}

pub fn paint(painter: &egui::Painter, rect: Rect, kind: Icon, color: Color32) {
    let s = rect.width();
    let w = (s * 0.085).max(1.3);
    let stroke = Stroke::new(w, color);
    let p = |x: f32, y: f32| Pos2::new(rect.left() + x * s, rect.top() + y * s);
    match kind {
        Icon::Disk => {
            let body = Rect::from_min_max(p(0.1, 0.22), p(0.9, 0.78));
            let radius = s * 0.16;
            painter.rect_filled(
                body,
                radius,
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 26),
            );
            painter.rect_stroke(body, radius, stroke, StrokeKind::Inside);
            let slot = Rect::from_min_max(p(0.2, 0.34), p(0.8, 0.43));
            painter.rect_filled(slot, slot.height() / 2.0, alpha(color, 180));
            painter.circle_filled(p(0.24, 0.63), s * 0.035, color);
            rounded_line(painter, p(0.34, 0.63), p(0.58, 0.63), w * 0.9, color);
        }
        Icon::Partitions => {
            for (y, width) in [(0.2, 0.62), (0.44, 0.44), (0.68, 0.7)] {
                let bar = Rect::from_min_max(p(0.16, y), p(0.16 + width, y + 0.1));
                painter.rect_filled(bar, bar.height() / 2.0, alpha(color, 230));
                painter.circle_filled(p(0.1, y + 0.05), s * 0.035, color);
            }
        }
        Icon::Tools => {
            for (y, x) in [(0.25, 0.38), (0.5, 0.66), (0.75, 0.46)] {
                rounded_line(painter, p(0.16, y), p(0.84, y), w * 0.85, color);
                painter.circle_filled(p(x, y), s * 0.062, color);
                painter.circle_stroke(p(x, y), s * 0.09, Stroke::new(w * 0.8, alpha(color, 210)));
            }
        }
        Icon::Health => {
            let body = Rect::from_min_max(p(0.1, 0.24), p(0.9, 0.76));
            painter.rect_filled(
                body,
                s * 0.12,
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 22),
            );
            painter.rect_stroke(body, s * 0.12, stroke, StrokeKind::Inside);
            let points = [
                p(0.2, 0.52),
                p(0.34, 0.52),
                p(0.42, 0.38),
                p(0.54, 0.66),
                p(0.62, 0.47),
                p(0.7, 0.52),
                p(0.8, 0.52),
            ];
            for pair in points.windows(2) {
                rounded_line(painter, pair[0], pair[1], w * 0.85, color);
            }
        }
        Icon::Info => {
            painter.circle_stroke(p(0.5, 0.5), s * 0.36, stroke);
            painter.circle_filled(p(0.5, 0.31), s * 0.05, color);
            rounded_line(painter, p(0.5, 0.45), p(0.5, 0.69), w, color);
        }
        Icon::Sun => {
            painter.circle_filled(p(0.5, 0.5), s * 0.19, alpha(color, 45));
            painter.circle_stroke(p(0.5, 0.5), s * 0.19, Stroke::new(w * 1.05, color));
            for index in 0..8 {
                let angle = index as f32 * std::f32::consts::TAU / 8.0;
                let inner = Pos2::new(
                    rect.center().x + angle.cos() * s * 0.3,
                    rect.center().y + angle.sin() * s * 0.3,
                );
                let outer = Pos2::new(
                    rect.center().x + angle.cos() * s * 0.41,
                    rect.center().y + angle.sin() * s * 0.41,
                );
                rounded_line(painter, inner, outer, w * 0.9, color);
            }
        }
        Icon::Moon => {
            // Crescent outline: an outer arc and a reversed inner arc.
            let c = rect.center();
            let mut outer = Vec::new();
            for step in 0..24 {
                let angle = 0.7 + step as f32 * 4.6 / 23.0;
                outer.push(Pos2::new(
                    c.x + angle.cos() * s * 0.34,
                    c.y + angle.sin() * s * 0.34,
                ));
            }
            for pair in outer.windows(2) {
                rounded_line(painter, pair[0], pair[1], w, color);
            }
            let inner_c = Pos2::new(c.x + s * 0.15, c.y - s * 0.13);
            let mut inner = Vec::new();
            for step in 0..20 {
                let angle = 5.3 - step as f32 * 4.4 / 19.0;
                inner.push(Pos2::new(
                    inner_c.x + angle.cos() * s * 0.29,
                    inner_c.y + angle.sin() * s * 0.29,
                ));
            }
            for pair in inner.windows(2) {
                rounded_line(painter, pair[0], pair[1], w, color);
            }
            painter.circle_filled(p(0.66, 0.26), s * 0.035, color);
        }
        Icon::Refresh => {
            let center = rect.center();
            let mut points = Vec::new();
            for step in 0..24 {
                let angle = -1.2 + step as f32 * 1.5 * std::f32::consts::TAU / 24.0;
                points.push(Pos2::new(
                    center.x + angle.cos() * s * 0.32,
                    center.y + angle.sin() * s * 0.32,
                ));
            }
            painter.add(Shape::line(points, stroke));
            painter.add(Shape::convex_polygon(
                vec![p(0.68, 0.12), p(0.9, 0.3), p(0.66, 0.44)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Plus => {
            rounded_line(painter, p(0.5, 0.2), p(0.5, 0.8), w, color);
            rounded_line(painter, p(0.2, 0.5), p(0.8, 0.5), w, color);
        }
        Icon::Trash => {
            painter.line_segment([p(0.18, 0.28), p(0.82, 0.28)], stroke);
            painter.line_segment([p(0.38, 0.28), p(0.4, 0.18)], stroke);
            painter.line_segment([p(0.62, 0.28), p(0.6, 0.18)], stroke);
            let body = Rect::from_min_max(p(0.26, 0.36), p(0.74, 0.86));
            painter.rect_stroke(body, 3.0, stroke, StrokeKind::Inside);
            rounded_line(painter, p(0.42, 0.46), p(0.42, 0.76), w * 0.9, color);
            rounded_line(painter, p(0.58, 0.46), p(0.58, 0.76), w * 0.9, color);
        }
        Icon::Format => {
            rounded_line(painter, p(0.3, 0.72), p(0.7, 0.32), w * 1.1, color);
            let sparkle = |cx: f32, cy: f32, r: f32, width: f32| {
                rounded_line(painter, p(cx - r, cy), p(cx + r, cy), width, color);
                rounded_line(painter, p(cx, cy - r), p(cx, cy + r), width, color);
            };
            sparkle(0.25, 0.28, 0.09, w * 0.9);
            sparkle(0.78, 0.7, 0.07, w * 0.8);
        }
        Icon::Backup => {
            rounded_line(painter, p(0.5, 0.14), p(0.5, 0.56), w, color);
            rounded_line(painter, p(0.31, 0.4), p(0.5, 0.58), w, color);
            rounded_line(painter, p(0.69, 0.4), p(0.5, 0.58), w, color);
            let tray = Rect::from_min_max(p(0.16, 0.64), p(0.84, 0.86));
            painter.rect_filled(tray, 6.0, alpha(color, 28));
            painter.rect_stroke(tray, 6.0, stroke, StrokeKind::Inside);
        }
        Icon::Restore => {
            rounded_line(painter, p(0.5, 0.62), p(0.5, 0.2), w, color);
            rounded_line(painter, p(0.31, 0.38), p(0.5, 0.2), w, color);
            rounded_line(painter, p(0.69, 0.38), p(0.5, 0.2), w, color);
            let tray = Rect::from_min_max(p(0.16, 0.68), p(0.84, 0.9));
            painter.rect_filled(tray, 6.0, alpha(color, 28));
            painter.rect_stroke(tray, 6.0, stroke, StrokeKind::Inside);
        }
        Icon::Scan => {
            for radius in [0.16, 0.28] {
                painter.circle_stroke(rect.center(), s * radius, stroke);
            }
            painter.circle_filled(rect.center(), s * 0.04, color);
            rounded_line(painter, rect.center(), p(0.82, 0.24), w, color);
        }
        Icon::Search => {
            painter.circle_stroke(p(0.42, 0.42), s * 0.23, Stroke::new(w * 1.1, color));
            rounded_line(painter, p(0.59, 0.59), p(0.84, 0.84), w * 1.15, color);
        }
        Icon::ChevronDown => {
            rounded_line(painter, p(0.24, 0.4), p(0.5, 0.64), w, color);
            rounded_line(painter, p(0.5, 0.64), p(0.76, 0.4), w, color);
        }
        Icon::ChevronRight => {
            rounded_line(painter, p(0.4, 0.24), p(0.64, 0.5), w, color);
            rounded_line(painter, p(0.64, 0.5), p(0.4, 0.76), w, color);
        }
        Icon::Close => {
            rounded_line(painter, p(0.3, 0.3), p(0.7, 0.7), w, color);
            rounded_line(painter, p(0.7, 0.3), p(0.3, 0.7), w, color);
        }
        Icon::Warning => {
            painter.add(Shape::convex_polygon(
                vec![p(0.5, 0.12), p(0.9, 0.84), p(0.1, 0.84)],
                egui::Color32::TRANSPARENT,
                stroke,
            ));
            painter.line_segment([p(0.5, 0.38), p(0.5, 0.62)], stroke);
            painter.circle_filled(p(0.5, 0.72), s * 0.035, color);
        }
        Icon::Check => {
            rounded_line(painter, p(0.18, 0.52), p(0.42, 0.76), w, color);
            rounded_line(painter, p(0.42, 0.76), p(0.84, 0.26), w, color);
        }
        Icon::Settings => {
            painter.circle_stroke(rect.center(), s * 0.18, stroke);
            painter.circle_filled(rect.center(), s * 0.05, color);
            for index in 0..8 {
                let angle = index as f32 * std::f32::consts::TAU / 8.0;
                let inner = Pos2::new(
                    rect.center().x + angle.cos() * s * 0.24,
                    rect.center().y + angle.sin() * s * 0.24,
                );
                let outer = Pos2::new(
                    rect.center().x + angle.cos() * s * 0.36,
                    rect.center().y + angle.sin() * s * 0.36,
                );
                painter.line_segment([inner, outer], Stroke::new(w * 1.1, color));
            }
        }
        Icon::Lock => {
            let body = Rect::from_min_max(p(0.24, 0.46), p(0.76, 0.86));
            painter.rect_filled(body, 6.0, alpha(color, 28));
            painter.rect_stroke(body, 6.0, stroke, StrokeKind::Inside);
            let mut arc = Vec::new();
            for step in 0..22 {
                let angle = std::f32::consts::PI + step as f32 * std::f32::consts::PI / 21.0;
                arc.push(Pos2::new(
                    rect.center().x + angle.cos() * s * 0.2,
                    rect.center().y - s * 0.04 + angle.sin() * s * 0.2,
                ));
            }
            for pair in arc.windows(2) {
                rounded_line(painter, pair[0], pair[1], w, color);
            }
            painter.circle_filled(p(0.5, 0.62), s * 0.035, color);
            rounded_line(painter, p(0.5, 0.64), p(0.5, 0.73), w * 0.9, color);
        }
        Icon::Menu => {
            for (y, width) in [(0.28, 0.6), (0.5, 0.44), (0.72, 0.66)] {
                rounded_line(painter, p(0.2, y), p(0.2 + width, y), w, color);
            }
        }
        Icon::Hex => {
            rounded_line(painter, p(0.36, 0.24), p(0.16, 0.5), w, color);
            rounded_line(painter, p(0.16, 0.5), p(0.36, 0.76), w, color);
            rounded_line(painter, p(0.64, 0.24), p(0.84, 0.5), w, color);
            rounded_line(painter, p(0.84, 0.5), p(0.64, 0.76), w, color);
            rounded_line(painter, p(0.56, 0.18), p(0.44, 0.82), w * 0.9, color);
        }
        Icon::Folder => {
            let tab = Rect::from_min_max(p(0.14, 0.26), p(0.46, 0.39));
            painter.rect_filled(tab, 3.0, alpha(color, 190));
            let body = Rect::from_min_max(p(0.12, 0.35), p(0.88, 0.82));
            painter.rect_filled(body, 6.0, alpha(color, 34));
            painter.rect_stroke(body, 6.0, stroke, StrokeKind::Inside);
            painter.line_segment(
                [p(0.22, 0.52), p(0.5, 0.52)],
                Stroke::new(w * 0.8, alpha(color, 150)),
            );
        }
        Icon::File => {
            let page = Rect::from_min_max(p(0.24, 0.12), p(0.76, 0.88));
            painter.rect_filled(page, 5.0, alpha(color, 28));
            painter.rect_stroke(page, 5.0, stroke, StrokeKind::Inside);
            rounded_line(painter, p(0.34, 0.36), p(0.66, 0.36), w * 0.8, color);
            rounded_line(painter, p(0.34, 0.5), p(0.66, 0.5), w * 0.8, color);
            rounded_line(painter, p(0.34, 0.64), p(0.56, 0.64), w * 0.8, color);
        }
        Icon::Palette => {
            painter.circle_stroke(rect.center(), s * 0.34, stroke);
            for (x, y) in [(0.38, 0.34), (0.6, 0.3), (0.66, 0.52), (0.46, 0.64)] {
                painter.circle_filled(p(x, y), s * 0.055, color);
            }
        }
    }
}

fn alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

fn rounded_line(painter: &egui::Painter, a: Pos2, b: Pos2, width: f32, color: Color32) {
    let stroke = Stroke::new(width, color);
    painter.line_segment([a, b], stroke);
    painter.circle_filled(a, width / 2.0, color);
    painter.circle_filled(b, width / 2.0, color);
}

/// Draws an icon inside an arbitrary rect (nav rail, table cells).
pub fn paint_centered(
    painter: &egui::Painter,
    center: Pos2,
    size: f32,
    kind: Icon,
    color: Color32,
) {
    let rect = Rect::from_center_size(center, Vec2::splat(size));
    paint(painter, rect, kind, color);
}
