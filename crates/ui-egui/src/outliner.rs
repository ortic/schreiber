//! The outliner: a folder's items as a table of titles, synopses and
//! metadata.

use egui::{Color32, RichText, Sense, Ui, pos2, vec2};
use egui_extras::{Column, TableBuilder};
use schreiber_core::{NodeId, Project};
use serde_json::json;

use crate::icons;
use crate::{SchreiberApp, thousands};

fn rows(p: &Project, group: NodeId) -> Vec<(NodeId, usize)> {
    fn walk(p: &Project, id: NodeId, depth: usize, out: &mut Vec<(NodeId, usize)>) {
        out.push((id, depth));
        let n = &p.nodes[&id];
        if n.expanded {
            for c in &n.children {
                walk(p, *c, depth + 1, out);
            }
        }
    }
    let mut out = Vec::new();
    for c in &p.nodes[&group].children {
        walk(p, *c, 0, &mut out);
    }
    out
}

pub fn show(app: &mut SchreiberApp, ui: &mut Ui, group: NodeId) {
    let t = app.tokens.clone();
    let Some(s) = app.session.as_ref() else {
        return;
    };
    let p = &s.project;
    let list = rows(p, group);
    let picked = app.st.group_sel;
    let mut clicked: Option<NodeId> = None;
    let mut opened: Option<NodeId> = None;
    let mut toggled: Option<NodeId> = None;
    let mut include: Option<(NodeId, bool)> = None;
    egui::CentralPanel::no_frame()
        .frame(
            egui::Frame::new()
                .fill(t.paper)
                .inner_margin(egui::Margin::symmetric(8, 6)),
        )
        .show(ui, |ui| {
            let heights: Vec<f32> = list
                .iter()
                .map(|(id, _)| {
                    if p.nodes[id].synopsis.trim().is_empty() {
                        26.0
                    } else {
                        44.0
                    }
                })
                .collect();
            TableBuilder::new(ui)
                .id_salt(("outliner", group))
                .striped(true)
                .sense(Sense::click())
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::remainder().at_least(220.0).clip(true))
                .column(Column::exact(100.0))
                .column(Column::exact(110.0))
                .column(Column::exact(70.0))
                .column(Column::exact(70.0))
                .column(Column::exact(80.0))
                .column(Column::exact(64.0))
                .header(24.0, |mut h| {
                    for name in [
                        "Title and Synopsis",
                        "Label",
                        "Status",
                        "Words",
                        "Target",
                        "Progress",
                        "Compile",
                    ] {
                        h.col(|ui| {
                            ui.label(RichText::new(name).size(12.0).color(t.muted).strong());
                        });
                    }
                })
                .body(|body| {
                    body.heterogeneous_rows(heights.into_iter(), |mut row| {
                        let (id, depth) = list[row.index()];
                        let n = &p.nodes[&id];
                        row.set_selected(picked == Some(id));
                        let words = p.words_under(id);
                        row.col(|ui| {
                            ui.add_space(depth as f32 * 16.0);
                            let (tri, tri_resp) =
                                ui.allocate_exact_size(vec2(14.0, 14.0), Sense::click());
                            if !n.children.is_empty() {
                                icons::disclosure(ui.painter(), tri.center(), n.expanded, t.muted);
                                if tri_resp.clicked() {
                                    toggled = Some(id);
                                }
                            }
                            let (icon, color) = crate::binder::icon_for(p, id, &t);
                            icons::inline(ui, icon, color, 15.0);
                            ui.vertical(|ui| {
                                ui.add_space(2.0);
                                ui.label(RichText::new(&n.title).color(t.ink).size(13.5));
                                if !n.synopsis.trim().is_empty() {
                                    ui.label(
                                        RichText::new(n.synopsis.trim())
                                            .color(t.muted)
                                            .size(12.0)
                                            .italics(),
                                    );
                                }
                            });
                        });
                        row.col(|ui| {
                            if let Some(l) = n.label.and_then(|i| p.labels.get(i)) {
                                let c = Color32::from_rgb(l.color[0], l.color[1], l.color[2]);
                                let (r, _) =
                                    ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                                ui.painter().circle_filled(r.center(), 4.5, c);
                                ui.label(RichText::new(&l.name).size(12.5).color(t.ink));
                            }
                        });
                        row.col(|ui| {
                            if let Some(st) = n.status.and_then(|i| p.statuses.get(i)) {
                                ui.label(RichText::new(st).size(12.5).color(t.ink));
                            }
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(thousands(words)).size(12.5).color(t.ink));
                        });
                        row.col(|ui| {
                            if n.target_words > 0 {
                                ui.label(
                                    RichText::new(thousands(n.target_words as usize))
                                        .size(12.5)
                                        .color(t.ink),
                                );
                            }
                        });
                        row.col(|ui| {
                            if n.target_words > 0 {
                                crate::progress_bar(
                                    ui,
                                    &t,
                                    words as f32 / n.target_words as f32,
                                    64.0,
                                );
                            }
                        });
                        row.col(|ui| {
                            let mut on = n.include_in_compile;
                            if ui
                                .checkbox(&mut on, "")
                                .on_hover_text("Include in compile")
                                .changed()
                            {
                                include = Some((id, on));
                            }
                        });
                        let r = row.response();
                        if r.clicked() {
                            clicked = Some(id);
                        }
                        if r.double_clicked() {
                            opened = Some(id);
                        }
                    });
                });
            if list.is_empty() {
                let r = ui.available_rect_before_wrap();
                ui.painter().text(
                    pos2(r.center().x, r.top() + 40.0),
                    egui::Align2::CENTER_CENTER,
                    "This folder is empty",
                    egui::FontId::proportional(14.0),
                    t.muted,
                );
            }
        });
    if let Some(id) = clicked {
        app.st.group_sel = Some(id);
    }
    if let Some(id) = opened {
        app.queue("binder.select", json!({"id": id}));
    }
    if let Some(id) = toggled {
        app.queue("binder.expand", json!({"id": id}));
    }
    if let Some((id, on)) = include {
        app.queue("node.set", json!({"id": id, "include": on}));
    }
}
