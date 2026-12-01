//! The corkboard: a folder's items as index cards.

use egui::epaint::TextShape;
use egui::{
    Align2, Color32, FontId, Key, Modifiers, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};
use schreiber_core::{Kind, NodeId, text};
use serde_json::json;

use crate::SchreiberApp;
use crate::theme::Tokens;

const CARD: egui::Vec2 = egui::vec2(220.0, 148.0);
const GAP: f32 = 26.0;

pub fn show(app: &mut SchreiberApp, ui: &mut Ui, group: NodeId) {
    let t = app.tokens.clone();
    let children = app
        .session
        .as_ref()
        .map(|s| s.project.nodes[&group].children.clone())
        .unwrap_or_default();
    egui::CentralPanel::no_frame().frame(egui::Frame::new().fill(t.cork)).show(ui, |ui| {
        egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt(("cork", group)).show(ui, |ui| {
            let full = ui.max_rect();
            let width = ui.available_width();
            let cols = (((width - GAP) / (CARD.x + GAP)).floor() as usize).max(1);
            let used = cols as f32 * (CARD.x + GAP) - GAP;
            let left = full.left() + ((width - used) / 2.0).max(GAP / 2.0);
            let rows = (children.len() + 1).div_ceil(cols);
            let height = rows as f32 * (CARD.y + GAP) + GAP;
            let (area, _) = ui.allocate_exact_size(vec2(width, height.max(ui.available_height())), Sense::hover());
            speckle(ui, area, &t);
            let place = |i: usize| -> Rect {
                let (r, c) = (i / cols, i % cols);
                Rect::from_min_size(pos2(left + c as f32 * (CARD.x + GAP), area.top() + GAP + r as f32 * (CARD.y + GAP)), CARD)
            };
            let mut focus_to: Option<usize> = None;
            for (i, &id) in children.iter().enumerate() {
                let rect = place(i);
                let resp = card(app, ui, rect, id, &t);
                if resp.clicked() {
                    app.st.group_sel = Some(id);
                    resp.request_focus();
                }
                if resp.double_clicked() {
                    app.queue("binder.select", json!({"id": id}));
                }
                if resp.has_focus() {
                    app.st.group_sel = Some(id);
                    let k = |ui: &mut Ui, key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
                    if k(ui, Key::ArrowRight) {
                        focus_to = Some((i + 1).min(children.len() - 1));
                    } else if k(ui, Key::ArrowLeft) {
                        focus_to = Some(i.saturating_sub(1));
                    } else if k(ui, Key::ArrowDown) {
                        focus_to = Some((i + cols).min(children.len() - 1));
                    } else if k(ui, Key::ArrowUp) {
                        focus_to = Some(i.saturating_sub(cols));
                    } else if k(ui, Key::Enter) {
                        app.queue("binder.select", json!({"id": id}));
                    }
                }
                if resp.drag_started() {
                    resp.dnd_set_drag_payload(id);
                }
                if let Some(dragged) = resp.dnd_hover_payload::<NodeId>()
                    && *dragged != id
                {
                    let after = resp.hover_pos().is_some_and(|p| p.x > rect.center().x);
                    let x = if after { rect.right() + GAP / 2.0 } else { rect.left() - GAP / 2.0 };
                    ui.painter().line_segment([pos2(x, rect.top() - 4.0), pos2(x, rect.bottom() + 4.0)], Stroke::new(3.0, t.accent));
                }
                if let Some(dragged) = resp.dnd_release_payload::<NodeId>()
                    && *dragged != id
                {
                    let after = resp.interact_pointer_pos().or(resp.hover_pos()).is_some_and(|p| p.x > rect.center().x);
                    app.queue("node.move", json!({"id": *dragged, "parent": group, "index": i + usize::from(after)}));
                }
                resp.context_menu(|ui| {
                    if ui.button("Open").clicked() {
                        app.queue("binder.select", json!({"id": id}));
                        ui.close();
                    }
                    if ui.button("Duplicate").clicked() {
                        app.queue("node.duplicate", json!({"id": id}));
                        ui.close();
                    }
                    if ui.button("Move to Trash").clicked() {
                        app.queue("node.trash", json!({"id": id}));
                        ui.close();
                    }
                });
            }
            if let Some(f) = focus_to {
                ui.memory_mut(|m| m.request_focus(egui::Id::new(("card", children[f]))));
            }
            // A blank card to add one more.
            let rect = place(children.len());
            let resp = ui.interact(rect, egui::Id::new(("new card", group)), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "New card"));
            let a = if resp.hovered() { 0.55 } else { 0.3 };
            dashed_rect(ui, rect.shrink(2.0), t.card.gamma_multiply(a));
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, "+  New card", FontId::proportional(14.0), t.card.gamma_multiply(a + 0.2));
            if resp.clicked() {
                app.queue("node.add_text", json!({"parent": group}));
            }
        });
    });
}

/// One index card.
fn card(app: &SchreiberApp, ui: &mut Ui, rect: Rect, id: NodeId, t: &Tokens) -> egui::Response {
    let s = app.session.as_ref().expect("open");
    let p = &s.project;
    let n = &p.nodes[&id];
    let resp = ui.interact(rect, egui::Id::new(("card", id)), Sense::click_and_drag());
    resp.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Button,
            true,
            app.st.group_sel == Some(id),
            format!("Card {}: {}", n.title, n.synopsis),
        )
    });
    let painter = ui.painter();
    let lift = if resp.dragged() { 4.0 } else { 0.0 };
    let rect = rect.translate(vec2(-lift, -lift));
    // A folder is a stack of cards.
    if n.kind == Kind::Folder || !n.children.is_empty() {
        let back = rect.translate(vec2(5.0, 5.0));
        painter.rect_filled(back.translate(vec2(2.0, 3.0)), 2, t.shadow);
        painter.rect_filled(back, 2, t.card.gamma_multiply(0.92));
        painter.rect_stroke(back, 2, Stroke::new(1.0, t.card_lines), StrokeKind::Inside);
    }
    painter.rect_filled(rect.translate(vec2(2.0 + lift, 3.0 + lift)), 2, t.shadow);
    painter.rect_filled(rect, 2, t.card);
    // Title, the red rule, the blue lines.
    let title_h = 30.0;
    let rule_y = rect.top() + title_h;
    let mut y = rule_y + 19.0;
    while y < rect.bottom() - 4.0 {
        painter.line_segment(
            [pos2(rect.left() + 1.0, y), pos2(rect.right() - 1.0, y)],
            Stroke::new(1.0, t.card_lines),
        );
        y += 19.0;
    }
    painter.line_segment(
        [
            pos2(rect.left() + 1.0, rule_y),
            pos2(rect.right() - 1.0, rule_y),
        ],
        Stroke::new(1.2, t.card_rule),
    );
    let title_font = FontId::new(14.0, crate::theme::ui_bold());
    let title = crate::elided(ui, &n.title, title_font, t.card_ink, rect.width() - 38.0);
    painter.galley(
        pos2(rect.left() + 10.0, rect.top() + 7.0),
        title,
        t.card_ink,
    );
    // The synopsis, or the start of the text in grey.
    let (body, color, italic) = if !n.synopsis.trim().is_empty() {
        (n.synopsis.clone(), t.card_ink, false)
    } else if !n.text.trim().is_empty() {
        (text::excerpt(&n.text, 220), t.muted, true)
    } else {
        (String::new(), t.muted, false)
    };
    if !body.is_empty() {
        let mut job = egui::text::LayoutJob::single_section(
            body,
            egui::TextFormat {
                font_id: crate::theme::page_font(13.0),
                color,
                italics: italic,
                line_height: Some(19.0),
                ..Default::default()
            },
        );
        job.wrap.max_width = rect.width() - 20.0;
        let g = ui.fonts_mut(|f| f.layout_job(job));
        let clip = Rect::from_min_max(
            pos2(rect.left(), rule_y + 1.0),
            pos2(rect.right(), rect.bottom() - 4.0),
        );
        painter
            .with_clip_rect(clip)
            .galley(pos2(rect.left() + 10.0, rule_y + 3.0), g, color);
    }
    // The status as a stamp across the card.
    if let Some(st) = n.status.and_then(|i| p.statuses.get(i)) {
        let g = painter.layout_no_wrap(
            st.to_uppercase(),
            FontId::new(19.0, crate::theme::ui_bold()),
            t.stamp,
        );
        let angle = -0.32_f32;
        let size = g.size();
        let c = rect.center() + vec2(0.0, 18.0);
        // Rotate around the text's centre.
        let rot = egui::emath::Rot2::from_angle(angle);
        let pos: Pos2 = c - rot * (size / 2.0);
        painter.add(TextShape::new(pos, g, t.stamp).with_angle(angle));
    }
    // The label as a push pin.
    if let Some(l) = n.label.and_then(|i| p.labels.get(i)) {
        let c = Color32::from_rgb(l.color[0], l.color[1], l.color[2]);
        let pin = pos2(rect.right() - 16.0, rect.top() + 14.0);
        painter.circle_filled(pin + vec2(1.5, 2.0), 6.0, t.shadow);
        painter.circle_filled(pin, 6.0, c);
        painter.circle_filled(pin + vec2(-2.0, -2.0), 1.8, Color32::from_white_alpha(170));
    }
    if !n.include_in_compile {
        painter.text(
            pos2(rect.right() - 8.0, rect.bottom() - 6.0),
            Align2::RIGHT_BOTTOM,
            "not compiled",
            FontId::proportional(10.0),
            t.muted,
        );
    }
    if app.st.group_sel == Some(id) || resp.has_focus() {
        painter.rect_stroke(
            rect.expand(2.0),
            4,
            Stroke::new(2.5, t.accent),
            StrokeKind::Outside,
        );
    } else if resp.hovered() {
        painter.rect_stroke(
            rect,
            2,
            Stroke::new(1.0, t.accent.gamma_multiply(0.6)),
            StrokeKind::Outside,
        );
    }
    resp
}

/// The cork's texture: a fixed scatter of dark specks.
fn speckle(ui: &Ui, area: Rect, t: &Tokens) {
    let clip = ui.clip_rect().intersect(area);
    let cell = 14.0;
    let x0 = ((clip.left() - area.left()) / cell).floor() as i64;
    let y0 = ((clip.top() - area.top()) / cell).floor() as i64;
    let x1 = ((clip.right() - area.left()) / cell).ceil() as i64;
    let y1 = ((clip.bottom() - area.top()) / cell).ceil() as i64;
    let p = ui.painter();
    for gy in y0..y1 {
        for gx in x0..x1 {
            let h = hash(gx, gy);
            if !h.is_multiple_of(3) {
                continue;
            }
            let fx = (h >> 8 & 0xff) as f32 / 255.0;
            let fy = (h >> 16 & 0xff) as f32 / 255.0;
            let r = 0.6 + (h >> 24 & 0x3) as f32 * 0.35;
            let pos = pos2(
                area.left() + (gx as f32 + fx) * cell,
                area.top() + (gy as f32 + fy) * cell,
            );
            p.circle_filled(pos, r, t.cork_speck);
        }
    }
}

fn hash(x: i64, y: i64) -> u64 {
    let mut h = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h ^= h >> 29;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^ (h >> 32)
}

fn dashed_rect(ui: &Ui, r: Rect, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    let corners = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
        r.left_top(),
    ];
    for w in corners.windows(2) {
        let shapes = egui::Shape::dashed_line(&[w[0], w[1]], stroke, 7.0, 5.0);
        ui.painter().extend(shapes);
    }
}
