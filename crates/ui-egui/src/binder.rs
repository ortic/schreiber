//! The binder: the project's outline on the left.

use egui::{Align2, FontId, Key, Modifiers, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use schreiber_core::{Kind, NodeId, Project};
use serde_json::{Value, json};

use crate::SchreiberApp;
use crate::icons::{self, Icon};
use crate::theme::Tokens;

const ROW: f32 = 24.0;
const INDENT: f32 = 16.0;

/// The icon and its colour for an item.
pub(crate) fn icon_for(p: &Project, id: NodeId, t: &Tokens) -> (Icon, egui::Color32) {
    let n = &p.nodes[&id];
    if id == p.draft {
        (Icon::Manuscript, t.accent)
    } else if id == p.research {
        (Icon::Research, t.folder)
    } else if id == p.trash {
        (Icon::Trash, t.muted)
    } else if n.kind == Kind::Folder {
        (Icon::Folder, t.folder)
    } else if n.text.trim().is_empty() {
        (Icon::Document, t.document)
    } else {
        (Icon::DocumentLines, t.document)
    }
}

/// Where a dragged item would land on a row.
#[derive(Clone, Copy, PartialEq)]
enum Drop {
    Before,
    Into,
    After,
}

pub fn show(app: &mut SchreiberApp, ui: &mut Ui) {
    let t = app.tokens.clone();
    egui::Panel::bottom("binder_footer")
        .frame(
            egui::Frame::new()
                .fill(t.binder_bg)
                .inner_margin(egui::Margin::symmetric(6, 3))
                .stroke(Stroke::new(1.0, t.chrome_border)),
        )
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if icons::button(ui, Icon::Plus, "New text", false, t.muted).clicked() {
                    app.queue("node.add_text", Value::Null);
                }
                if icons::button(ui, Icon::NewFolder, "New folder", false, t.muted).clicked() {
                    app.queue("node.add_folder", Value::Null);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(s) = &app.session {
                        let words = s.project.manuscript_words();
                        ui.label(
                            RichText::new(format!("{} words", crate::thousands(words)))
                                .size(11.5)
                                .color(t.muted),
                        );
                    }
                });
            });
        });
    if app.st.results.is_some() {
        search_results(app, ui);
        return;
    }
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(6.0);
            tree(app, ui);
            // Room below the last row: dropping there files at the manuscript's end.
            let (rest, resp) = ui.allocate_exact_size(
                vec2(ui.available_width(), (ui.available_height()).max(40.0)),
                Sense::hover(),
            );
            if let Some(dragged) = resp.dnd_release_payload::<NodeId>()
                && let Some(s) = &app.session
            {
                app.queue(
                    "node.move",
                    json!({"id": *dragged, "parent": s.project.draft}),
                );
            }
            let _ = rest;
        });
}

fn tree(app: &mut SchreiberApp, ui: &mut Ui) {
    let t = app.tokens.clone();
    let Some(s) = app.session.as_ref() else {
        return;
    };
    let rows = s.project.visible_rows();
    let selected = s.selected;
    let mut binder_focused = false;
    let mut actions: Vec<(&'static str, Value)> = Vec::new();
    let mut rename_done: Option<Option<(NodeId, String)>> = None;
    for (i, &(id, depth)) in rows.iter().enumerate() {
        let p = &app.session.as_ref().expect("open").project;
        let n = &p.nodes[&id];
        let is_root = p.is_root(id);
        if is_root && i > 0 {
            ui.add_space(8.0);
        }
        let (rect, resp) =
            ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click_and_drag());
        resp.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::SelectableLabel,
                true,
                id == selected,
                &n.title,
            )
        });
        if app.st.binder_focus == Some(id) {
            resp.request_focus();
            resp.scroll_to_me(None);
            app.st.binder_focus = None;
        }
        let focused = resp.has_focus();
        binder_focused |= focused;
        let painter = ui.painter_at(rect.expand(1.0));
        let is_sel = id == selected;
        if is_sel {
            let fill = if focused || ui.memory(|m| m.focused().is_none()) {
                t.selection
            } else {
                t.selection_unfocused
            };
            painter.rect_filled(rect.shrink2(vec2(4.0, 0.0)), 4, fill);
        } else if resp.hovered() {
            painter.rect_filled(
                rect.shrink2(vec2(4.0, 0.0)),
                4,
                t.selection_unfocused.gamma_multiply(0.5),
            );
        }
        let ink = if is_sel && (focused || ui.memory(|m| m.focused().is_none())) {
            t.selection_text
        } else {
            t.ink
        };
        let x0 = rect.left() + 10.0 + depth as f32 * INDENT;
        let tri = pos2(x0 + 4.0, rect.center().y);
        if !n.children.is_empty() {
            icons::disclosure(
                &painter,
                tri,
                n.expanded,
                if is_sel { ink } else { t.muted },
            );
        }
        let (icon, color) = icon_for(p, id, &t);
        let icon_rect = Rect::from_center_size(pos2(x0 + 19.0, rect.center().y), vec2(16.0, 16.0));
        icons::paint(
            &painter,
            icon_rect,
            icon,
            if is_sel && ink == t.selection_text {
                ink
            } else {
                color
            },
        );
        // A label shows as a dot at the end of the row.
        let mut right = rect.right() - 12.0;
        if let Some(l) = n.label.and_then(|l| p.labels.get(l)) {
            let c = egui::Color32::from_rgb(l.color[0], l.color[1], l.color[2]);
            painter.circle_filled(pos2(right - 3.0, rect.center().y), 4.0, c);
            right -= 14.0;
        }
        let text_left = x0 + 31.0;
        let font = if is_root {
            FontId::new(13.5, crate::theme::ui_bold())
        } else {
            FontId::proportional(13.5)
        };
        let renaming = app.st.renaming.as_ref().is_some_and(|(r, _)| *r == id);
        if renaming {
            let edit_rect = Rect::from_min_max(
                pos2(text_left - 3.0, rect.top() + 1.0),
                pos2(rect.right() - 6.0, rect.bottom() - 1.0),
            );
            let (_, buf) = app.st.renaming.as_mut().expect("renaming");
            let r = ui.put(
                edit_rect,
                egui::TextEdit::singleline(buf).font(FontId::proportional(13.5)),
            );
            if app.st.focus_rename {
                r.request_focus();
                app.st.focus_rename = false;
            }
            if r.lost_focus() {
                let cancelled = ui.input(|i| i.key_pressed(Key::Escape));
                rename_done = Some(if cancelled {
                    None
                } else {
                    app.st.renaming.clone()
                });
            }
        } else {
            let galley = crate::elided(ui, &n.title, font, ink, right - text_left - 4.0);
            painter.galley(
                pos2(text_left, rect.center().y - galley.size().y / 2.0),
                galley,
                ink,
            );
            if is_root && id == p.trash && !n.children.is_empty() {
                painter.text(
                    pos2(right, rect.center().y),
                    Align2::RIGHT_CENTER,
                    n.children.len().to_string(),
                    FontId::proportional(11.0),
                    t.muted,
                );
            }
        }
        // Mouse.
        if resp.clicked() {
            let on_triangle = resp
                .interact_pointer_pos()
                .is_some_and(|pp| (pp.x - tri.x).abs() < 8.0);
            if on_triangle && !n.children.is_empty() {
                actions.push(("binder.expand", json!({"id": id})));
            } else {
                actions.push(("binder.select", json!({"id": id})));
                resp.request_focus();
            }
        }
        if resp.double_clicked() && !is_root {
            app.st.renaming = Some((id, n.title.clone()));
            app.st.focus_rename = true;
        }
        if resp.drag_started() && !is_root {
            resp.dnd_set_drag_payload(id);
        }
        if let Some(dragged) = resp.dnd_hover_payload::<NodeId>()
            && *dragged != id
        {
            let zone = drop_zone(&resp, is_root);
            let y = match zone {
                Drop::Before => Some(rect.top()),
                Drop::After => Some(rect.bottom()),
                Drop::Into => None,
            };
            match y {
                Some(y) => {
                    ui.painter().line_segment(
                        [pos2(text_left - 20.0, y), pos2(rect.right() - 8.0, y)],
                        Stroke::new(2.0, t.accent),
                    );
                }
                None => {
                    ui.painter().rect_stroke(
                        rect.shrink2(vec2(4.0, 0.0)),
                        4,
                        Stroke::new(1.5, t.accent),
                        egui::StrokeKind::Inside,
                    );
                }
            }
        }
        if let Some(dragged) = resp.dnd_release_payload::<NodeId>()
            && *dragged != id
        {
            let zone = drop_zone(&resp, is_root);
            let parent = p.parent_of(id);
            let index = p.index_in_parent(id).unwrap_or(0);
            let params = match (zone, parent) {
                (Drop::Into, _) | (_, None) => json!({"id": *dragged, "parent": id}),
                (Drop::Before, Some(par)) => json!({"id": *dragged, "parent": par, "index": index}),
                (Drop::After, Some(par)) => {
                    json!({"id": *dragged, "parent": par, "index": index + 1})
                }
            };
            actions.push(("node.move", params));
        }
        resp.context_menu(|ui| context_menu(ui, p, id, &mut actions));
    }
    if let Some(done) = rename_done {
        if let Some((id, title)) = done {
            actions.push(("node.rename", json!({"id": id, "title": title})));
        }
        app.st.renaming = None;
    }
    if binder_focused {
        keyboard(app, ui, &rows, selected, &mut actions);
    }
    for (id, params) in actions {
        app.queue(id, params);
    }
}

fn drop_zone(resp: &egui::Response, is_root: bool) -> Drop {
    if is_root {
        return Drop::Into;
    }
    let Some(pp) = resp.hover_pos().or_else(|| resp.interact_pointer_pos()) else {
        return Drop::Into;
    };
    let f = (pp.y - resp.rect.top()) / resp.rect.height();
    if f < 0.28 {
        Drop::Before
    } else if f > 0.72 {
        Drop::After
    } else {
        Drop::Into
    }
}

fn context_menu(ui: &mut Ui, p: &Project, id: NodeId, actions: &mut Vec<(&'static str, Value)>) {
    let root = p.is_root(id);
    let mut item = |ui: &mut Ui, label: &str, enabled: bool, cmd: &'static str, params: Value| {
        if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
            actions.push(("binder.select", json!({"id": id})));
            actions.push((cmd, params));
            ui.close();
        }
    };
    item(ui, "New Text", id != p.trash, "node.add_text", Value::Null);
    item(
        ui,
        "New Folder",
        id != p.trash,
        "node.add_folder",
        Value::Null,
    );
    ui.separator();
    item(ui, "Rename", !root, "ui.rename", Value::Null);
    item(ui, "Duplicate", !root, "node.duplicate", json!({"id": id}));
    item(
        ui,
        "Take Snapshot",
        true,
        "snapshot.take",
        json!({"id": id}),
    );
    let include = p.nodes[&id].include_in_compile;
    item(
        ui,
        if include {
            "Leave Out of Compile"
        } else {
            "Include in Compile"
        },
        !root,
        "node.set",
        json!({"id": id, "include": !include}),
    );
    ui.separator();
    if id == p.trash {
        item(
            ui,
            "Empty Trash",
            !p.nodes[&id].children.is_empty(),
            "node.empty_trash",
            Value::Null,
        );
    } else {
        item(ui, "Move to Trash", !root, "node.trash", json!({"id": id}));
    }
}

fn keyboard(
    app: &mut SchreiberApp,
    ui: &mut Ui,
    rows: &[(NodeId, usize)],
    selected: NodeId,
    actions: &mut Vec<(&'static str, Value)>,
) {
    if app.st.renaming.is_some() {
        return;
    }
    let Some(i) = rows.iter().position(|(id, _)| *id == selected) else {
        return;
    };
    let press = |ui: &mut Ui, k: Key| ui.input_mut(|inp| inp.consume_key(Modifiers::NONE, k));
    let s = app.session.as_ref().expect("open");
    let n = &s.project.nodes[&selected];
    let mut go = None;
    if press(ui, Key::ArrowDown) {
        go = rows.get(i + 1).map(|r| r.0);
    } else if press(ui, Key::ArrowUp) {
        go = i.checked_sub(1).map(|j| rows[j].0);
    } else if press(ui, Key::ArrowRight) {
        if !n.children.is_empty() && !n.expanded {
            actions.push(("binder.expand", json!({"id": selected, "expanded": true})));
        } else if n.expanded {
            go = n.children.first().copied();
        }
    } else if press(ui, Key::ArrowLeft) {
        if !n.children.is_empty() && n.expanded {
            actions.push(("binder.expand", json!({"id": selected, "expanded": false})));
        } else {
            go = s.project.parent_of(selected);
        }
    } else if press(ui, Key::Enter) {
        app.st.focus_editor = true;
    } else if press(ui, Key::Delete) && !s.project.is_root(selected) {
        actions.push(("node.trash", json!({"id": selected})));
        app.st.binder_focus = Some(selected);
    }
    if let Some(g) = go {
        actions.push(("binder.select", json!({"id": g})));
        app.st.binder_focus = Some(g);
    }
}

fn search_results(app: &mut SchreiberApp, ui: &mut Ui) {
    let t = app.tokens.clone();
    let results = app.st.results.clone().unwrap_or_default();
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.label(
            RichText::new(format!(
                "{} found for “{}”",
                results.len(),
                app.st.search.trim()
            ))
            .color(t.muted)
            .size(12.5),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icons::button(ui, Icon::Close, "Back to the binder", false, t.muted).clicked() {
                app.st.results = None;
                app.st.search.clear();
            }
        });
    });
    ui.separator();
    let selected = app.session.as_ref().map(|s| s.selected);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for r in &results {
                let Some(id) = r.get("id").and_then(Value::as_u64).map(NodeId) else {
                    continue;
                };
                let title = r.get("title").and_then(Value::as_str).unwrap_or_default();
                let excerpt = r.get("excerpt").and_then(Value::as_str).unwrap_or_default();
                let is_sel = selected == Some(id);
                let resp = egui::Frame::new()
                    .fill(if is_sel {
                        t.selection_unfocused
                    } else {
                        egui::Color32::TRANSPARENT
                    })
                    .corner_radius(4)
                    .inner_margin(egui::Margin::symmetric(10, 5))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(title).color(t.ink).strong());
                        ui.label(RichText::new(excerpt).color(t.muted).size(12.0));
                    })
                    .response
                    .interact(Sense::click());
                if resp.clicked() {
                    app.queue("binder.select", json!({"id": id}));
                }
            }
            if results.is_empty() {
                ui.add_space(20.0);
                ui.vertical_centered(|ui| ui.label(RichText::new("Nothing found").color(t.muted)));
            }
        });
}
