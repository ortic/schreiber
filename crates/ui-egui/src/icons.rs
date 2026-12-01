//! Our own icons, drawn with the painter so they scale and take the
//! theme's colours.

use egui::{
    Color32, CornerRadius, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Document,
    DocumentLines,
    Folder,
    Manuscript,
    Research,
    Trash,
    Binder,
    Inspector,
    Plus,
    NewFolder,
    Scrivenings,
    Corkboard,
    Outliner,
    Compile,
    Target,
    Composition,
    Search,
    Snapshot,
    Close,
}

/// Draws `icon` inside `rect` in `color`.
pub fn paint(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.width().min(rect.height());
    let r = Rect::from_center_size(rect.center(), vec2(s, s));
    let u = s / 16.0;
    let at = |x: f32, y: f32| pos2(r.left() + x * u, r.top() + y * u);
    let line = Stroke::new((1.3 * u).max(1.0), color);
    let thin = Stroke::new((1.0 * u).max(0.8), color);
    match icon {
        Icon::Document | Icon::DocumentLines => {
            let pts = vec![
                at(3.5, 1.5),
                at(10.0, 1.5),
                at(12.5, 4.0),
                at(12.5, 14.5),
                at(3.5, 14.5),
            ];
            p.add(egui::Shape::closed_line(pts, line));
            p.line_segment([at(10.0, 1.5), at(10.0, 4.0)], thin);
            p.line_segment([at(10.0, 4.0), at(12.5, 4.0)], thin);
            if icon == Icon::DocumentLines {
                for y in [7.0, 9.5, 12.0] {
                    p.line_segment([at(5.5, y), at(10.5, y)], thin);
                }
            }
        }
        Icon::Folder | Icon::Research => {
            let pts = vec![
                at(1.5, 3.5),
                at(6.0, 3.5),
                at(7.5, 5.0),
                at(14.5, 5.0),
                at(14.5, 13.5),
                at(1.5, 13.5),
            ];
            p.add(egui::Shape::convex_polygon(
                pts,
                color.gamma_multiply(0.25),
                line,
            ));
            if icon == Icon::Research {
                p.circle_stroke(at(8.0, 9.0), 2.2 * u, thin);
                p.line_segment([at(9.6, 10.6), at(11.5, 12.3)], line);
            }
        }
        Icon::Manuscript => {
            for (dx, dy) in [(2.0, 0.0), (0.0, 2.0)] {
                let rr = Rect::from_min_max(at(3.0 + dx, 1.5 + dy), at(11.0 + dx, 12.5 + dy));
                p.rect_filled(rr, CornerRadius::same(1), color.gamma_multiply(0.08));
                p.rect_stroke(rr, CornerRadius::same(1), line, StrokeKind::Middle);
            }
            for y in [7.0, 9.5, 12.0] {
                p.line_segment([at(5.0, y), at(9.5, y)], thin);
            }
        }
        Icon::Trash => {
            p.line_segment([at(2.5, 4.0), at(13.5, 4.0)], line);
            p.line_segment([at(6.0, 4.0), at(6.5, 2.0)], thin);
            p.line_segment([at(6.5, 2.0), at(9.5, 2.0)], thin);
            p.line_segment([at(9.5, 2.0), at(10.0, 4.0)], thin);
            let pts = vec![at(4.0, 4.0), at(12.0, 4.0), at(11.0, 14.5), at(5.0, 14.5)];
            p.add(egui::Shape::closed_line(pts, line));
            for x in [6.8, 9.2] {
                p.line_segment([at(x, 6.5), at(x, 12.5)], thin);
            }
        }
        Icon::Binder | Icon::Inspector => {
            let rr = Rect::from_min_max(at(1.5, 2.5), at(14.5, 13.5));
            p.rect_stroke(
                rr,
                CornerRadius::same((1.5 * u) as u8),
                line,
                StrokeKind::Middle,
            );
            let x = if icon == Icon::Binder { 6.0 } else { 10.0 };
            p.line_segment([at(x, 2.5), at(x, 13.5)], line);
            let (a, b) = if icon == Icon::Binder {
                (2.0, 6.0)
            } else {
                (10.0, 14.0)
            };
            p.rect_filled(
                Rect::from_min_max(at(a, 3.0), at(b, 13.0)),
                CornerRadius::ZERO,
                color.gamma_multiply(0.3),
            );
        }
        Icon::Plus => {
            p.line_segment([at(8.0, 3.0), at(8.0, 13.0)], line);
            p.line_segment([at(3.0, 8.0), at(13.0, 8.0)], line);
        }
        Icon::NewFolder => {
            paint(
                p,
                Rect::from_min_max(at(0.0, 1.0), at(13.0, 14.0)),
                Icon::Folder,
                color,
            );
            p.line_segment([at(13.0, 8.5), at(13.0, 14.5)], line);
            p.line_segment([at(10.0, 11.5), at(16.0, 11.5)], line);
        }
        Icon::Scrivenings => {
            for (y0, y1) in [(1.5, 7.0), (9.0, 14.5)] {
                let rr = Rect::from_min_max(at(3.0, y0), at(13.0, y1));
                p.rect_stroke(rr, CornerRadius::same(1), line, StrokeKind::Middle);
                p.line_segment([at(5.0, y0 + 2.5), at(11.0, y0 + 2.5)], thin);
            }
        }
        Icon::Corkboard => {
            for (x, y) in [(1.5, 2.0), (8.5, 2.0), (1.5, 9.0), (8.5, 9.0)] {
                let rr = Rect::from_min_size(at(x, y), vec2(6.0 * u, 5.0 * u));
                p.rect_stroke(rr, CornerRadius::same(1), line, StrokeKind::Middle);
            }
        }
        Icon::Outliner => {
            for (i, y) in [3.5, 8.0, 12.5].into_iter().enumerate() {
                let x = if i == 1 { 5.0 } else { 2.5 };
                p.circle_filled(at(x, y), 1.1 * u, color);
                p.line_segment([at(x + 2.5, y), at(14.0, y)], line);
            }
        }
        Icon::Compile => {
            let pts = vec![at(2.0, 9.0), at(2.0, 14.0), at(14.0, 14.0), at(14.0, 9.0)];
            p.add(egui::Shape::line(pts, line));
            p.line_segment([at(8.0, 11.0), at(8.0, 2.0)], line);
            p.line_segment([at(4.8, 5.0), at(8.0, 1.8)], line);
            p.line_segment([at(11.2, 5.0), at(8.0, 1.8)], line);
        }
        Icon::Target => {
            p.circle_stroke(at(8.0, 8.0), 6.3 * u, line);
            p.circle_stroke(at(8.0, 8.0), 3.6 * u, line);
            p.circle_filled(at(8.0, 8.0), 1.3 * u, color);
        }
        Icon::Composition => {
            for (c, dx, dy) in [
                ((2.0, 2.0), 1.0, 1.0),
                ((14.0, 2.0), -1.0, 1.0),
                ((2.0, 14.0), 1.0, -1.0),
                ((14.0, 14.0), -1.0, -1.0),
            ] {
                let o = at(c.0, c.1);
                p.line_segment([o, o + vec2(4.0 * u * dx, 0.0)], line);
                p.line_segment([o, o + vec2(0.0, 4.0 * u * dy)], line);
            }
        }
        Icon::Search => {
            p.circle_stroke(at(6.5, 6.5), 4.5 * u, line);
            p.line_segment([at(9.8, 9.8), at(14.0, 14.0)], Stroke::new(2.0 * u, color));
        }
        Icon::Snapshot => {
            let rr = Rect::from_min_max(at(1.5, 4.5), at(14.5, 13.5));
            p.rect_stroke(rr, CornerRadius::same(2), line, StrokeKind::Middle);
            p.rect_filled(
                Rect::from_min_max(at(5.5, 2.5), at(10.5, 4.5)),
                CornerRadius::ZERO,
                color,
            );
            p.circle_stroke(at(8.0, 9.0), 2.7 * u, line);
        }
        Icon::Close => {
            p.line_segment([at(4.0, 4.0), at(12.0, 12.0)], line);
            p.line_segment([at(12.0, 4.0), at(4.0, 12.0)], line);
        }
    }
}

/// A toolbar button showing `icon`; `selected` draws it pressed.
pub fn button(ui: &mut Ui, icon: Icon, tip: &str, selected: bool, ink: Color32) -> Response {
    let size = vec2(30.0, 26.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, tip));
    let v = ui.style().interact_selectable(&resp, selected);
    if selected || resp.hovered() || resp.has_focus() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(5), v.weak_bg_fill);
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(5),
            ui.visuals().selection.stroke,
            StrokeKind::Inside,
        );
    }
    let icon_rect = Rect::from_center_size(rect.center(), vec2(17.0, 17.0));
    paint(ui.painter(), icon_rect, icon, ink);
    resp.on_hover_text(tip)
}

/// A small icon inline with text.
pub fn inline(ui: &mut Ui, icon: Icon, color: Color32, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    paint(ui.painter(), rect, icon, color);
    resp
}

/// A disclosure triangle, pointing right (closed) or down (open).
pub fn disclosure(p: &Painter, center: Pos2, open: bool, color: Color32) {
    let s = 3.5;
    let pts = if open {
        vec![
            center + vec2(-s, -s * 0.6),
            center + vec2(s, -s * 0.6),
            center + vec2(0.0, s * 0.8),
        ]
    } else {
        vec![
            center + vec2(-s * 0.6, -s),
            center + vec2(-s * 0.6, s),
            center + vec2(s * 0.8, 0.0),
        ]
    };
    p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}
