//! The inspector: the synopsis card, metadata, notes and snapshots of the
//! selected item (or the card picked on the corkboard or outliner).

use egui::{Color32, FontId, RichText, Stroke, Ui};
use schreiber_core::{NodeId, text};
use serde_json::{Value, json};

use crate::icons::{self, Icon};
use crate::{InspectorTab, SchreiberApp, thousands};

fn section(ui: &mut Ui, t: &crate::theme::Tokens, name: &str) {
    ui.add_space(10.0);
    ui.label(
        RichText::new(name.to_uppercase())
            .size(11.0)
            .color(t.muted)
            .strong(),
    );
    ui.add_space(2.0);
}

pub fn show(app: &mut SchreiberApp, ui: &mut Ui) {
    let t = app.tokens.clone();
    let Some(s) = app.session.as_ref() else {
        return;
    };
    let id: NodeId = app
        .st
        .group_sel
        .filter(|g| s.project.nodes.contains_key(g))
        .unwrap_or(s.selected);
    let is_root = s.project.is_root(id);
    let labels = s.project.labels.clone();
    let statuses = s.project.statuses.clone();
    let mut queue: Vec<(&'static str, Value)> = Vec::new();
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // The synopsis as an index card.
            section(ui, &t, "Synopsis");
            let session = app.session.as_mut().expect("open");
            let mut changed = false;
            egui::Frame::new()
                .fill(t.card)
                .stroke(Stroke::new(1.0, t.card_lines))
                .shadow(egui::Shadow {
                    offset: [0, 1],
                    blur: 4,
                    spread: 0,
                    color: Color32::from_black_alpha(30),
                })
                .corner_radius(2)
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let n = session.project.nodes.get_mut(&id).expect("exists");
                    let title = egui::TextEdit::singleline(&mut n.title)
                        .id_salt(("insp title", id))
                        .frame(egui::Frame::NONE)
                        .font(FontId::new(14.5, crate::theme::ui_bold()))
                        .text_color(t.card_ink)
                        .interactive(!is_root)
                        .desired_width(f32::INFINITY);
                    let r = ui.add(title);
                    if r.changed() {
                        changed = true;
                    }
                    if r.lost_focus() && n.title.trim().is_empty() {
                        n.title = "Untitled".into();
                    }
                    let (rule, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 3.0),
                        egui::Sense::hover(),
                    );
                    ui.painter().line_segment(
                        [rule.left_center(), rule.right_center()],
                        Stroke::new(1.2, t.card_rule),
                    );
                    let r = ui.add(
                        egui::TextEdit::multiline(&mut n.synopsis)
                            .id_salt(("insp synopsis", id))
                            .frame(egui::Frame::NONE)
                            .hint_text("Sum up this part in a sentence or two…")
                            .font(crate::theme::page_font(13.5))
                            .text_color(t.card_ink)
                            .desired_rows(5)
                            .desired_width(f32::INFINITY),
                    );
                    changed |= r.changed();
                });
            if changed {
                session.text_changed(id);
            }

            // Metadata.
            section(ui, &t, "General");
            let n = &session.project.nodes[&id];
            egui::Grid::new(("meta", id))
                .num_columns(2)
                .spacing([10.0, 6.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Label").color(t.muted));
                    let current = n.label.and_then(|i| labels.get(i));
                    egui::ComboBox::from_id_salt(("label", id))
                        .width(150.0)
                        .selected_text(current.map(|l| l.name.as_str()).unwrap_or("No Label"))
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(n.label.is_none(), "No Label").clicked() {
                                queue.push(("node.set", json!({"id": id, "label": null})));
                            }
                            for (i, l) in labels.iter().enumerate() {
                                let c = Color32::from_rgb(l.color[0], l.color[1], l.color[2]);
                                let text = RichText::new(format!("●  {}", l.name)).color(c);
                                if ui.selectable_label(n.label == Some(i), text).clicked() {
                                    queue.push(("node.set", json!({"id": id, "label": i})));
                                }
                            }
                        });
                    ui.end_row();
                    ui.label(RichText::new("Status").color(t.muted));
                    egui::ComboBox::from_id_salt(("status", id))
                        .width(150.0)
                        .selected_text(
                            n.status
                                .and_then(|i| statuses.get(i))
                                .map(String::as_str)
                                .unwrap_or("No Status"),
                        )
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(n.status.is_none(), "No Status")
                                .clicked()
                            {
                                queue.push(("node.set", json!({"id": id, "status": null})));
                            }
                            for (i, st) in statuses.iter().enumerate() {
                                if ui.selectable_label(n.status == Some(i), st).clicked() {
                                    queue.push(("node.set", json!({"id": id, "status": i})));
                                }
                            }
                        });
                    ui.end_row();
                    ui.label(RichText::new("Target").color(t.muted));
                    let mut target = n.target_words;
                    ui.horizontal(|ui| {
                        let r = ui.add(
                            egui::DragValue::new(&mut target)
                                .range(0..=1_000_000)
                                .speed(10.0)
                                .suffix(" words"),
                        );
                        if r.changed() {
                            queue.push(("node.set", json!({"id": id, "target": target})));
                        }
                    });
                    ui.end_row();
                    ui.label("");
                    let mut include = n.include_in_compile;
                    if ui
                        .add_enabled(
                            !is_root,
                            egui::Checkbox::new(&mut include, "Include in compile"),
                        )
                        .changed()
                    {
                        queue.push(("node.set", json!({"id": id, "include": include})));
                    }
                    ui.end_row();
                    ui.label(RichText::new("Words").color(t.muted));
                    ui.label(format!(
                        "{} in this text, {} with what's inside",
                        thousands(n.words()),
                        thousands(session.project.words_under(id))
                    ));
                    ui.end_row();
                    ui.label(RichText::new("Modified").color(t.muted));
                    let local = n.modified.with_timezone(&chrono::Local);
                    ui.label(local.format("%d %b %Y, %H:%M").to_string());
                    ui.end_row();
                });

            // Keywords, comma-separated.
            section(ui, &t, "Keywords");
            let kw_id = egui::Id::new(("keywords", id));
            let mut kw: String = ui
                .data(|d| d.get_temp::<String>(kw_id))
                .unwrap_or_else(|| n.keywords.join(", "));
            let r = ui.add(
                egui::TextEdit::singleline(&mut kw)
                    .hint_text("storm, harbour, Ines")
                    .desired_width(f32::INFINITY),
            );
            if r.changed() {
                ui.data_mut(|d| d.insert_temp(kw_id, kw.clone()));
            }
            if r.lost_focus() {
                let list: Vec<String> = kw
                    .split(',')
                    .map(|k| k.trim().to_string())
                    .filter(|k| !k.is_empty())
                    .collect();
                if list != n.keywords {
                    queue.push(("node.set", json!({"id": id, "keywords": list})));
                }
                ui.data_mut(|d| d.remove::<String>(kw_id));
            }

            // Notes and snapshots.
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.selectable_value(&mut app.st.inspector_tab, InspectorTab::Notes, "Notes");
                ui.selectable_value(
                    &mut app.st.inspector_tab,
                    InspectorTab::Snapshots,
                    "Snapshots",
                );
            });
            ui.separator();
            match app.st.inspector_tab {
                InspectorTab::Notes => {
                    let session = app.session.as_mut().expect("open");
                    let n = session.project.nodes.get_mut(&id).expect("exists");
                    let r = egui::Frame::new()
                        .fill(t.paper)
                        .stroke(Stroke::new(1.0, t.chrome_border))
                        .corner_radius(3)
                        .inner_margin(6)
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut n.notes)
                                    .id_salt(("notes", id))
                                    .frame(egui::Frame::NONE)
                                    .hint_text("Notes about this document…")
                                    .desired_rows(10)
                                    .desired_width(f32::INFINITY),
                            )
                        });
                    if r.inner.changed() {
                        session.text_changed(id);
                    }
                }
                InspectorTab::Snapshots => snapshots(app, ui, id, &mut queue),
            }
        });
    for (c, p) in queue {
        app.queue(c, p);
    }
}

fn snapshots(
    app: &mut SchreiberApp,
    ui: &mut Ui,
    id: NodeId,
    queue: &mut Vec<(&'static str, Value)>,
) {
    let t = app.tokens.clone();
    let s = app.session.as_ref().expect("open");
    let n = &s.project.nodes[&id];
    ui.horizontal(|ui| {
        if icons::button(
            ui,
            Icon::Snapshot,
            "Take a snapshot of this text (Ctrl+5)",
            false,
            t.muted,
        )
        .clicked()
        {
            queue.push(("snapshot.take", json!({"id": id})));
        }
        ui.label(RichText::new("Take Snapshot").color(t.muted));
    });
    if n.snapshots.is_empty() {
        ui.label(RichText::new("No snapshots yet. A snapshot keeps a copy of the text as it is now, to compare with or go back to.").color(t.muted).size(12.0));
        return;
    }
    let mut view = app.st.snapshot_view;
    for (i, sn) in n.snapshots.iter().enumerate().rev() {
        let taken = sn
            .taken
            .with_timezone(&chrono::Local)
            .format("%d %b %Y, %H:%M")
            .to_string();
        let words = text::word_count(&sn.text);
        let on = view == Some(i);
        let r = egui::Frame::new()
            .fill(if on {
                t.selection_unfocused
            } else {
                Color32::TRANSPARENT
            })
            .corner_radius(4)
            .inner_margin(egui::Margin::symmetric(6, 4))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(&sn.title).color(t.ink));
                ui.label(
                    RichText::new(format!("{taken} · {} words", thousands(words)))
                        .color(t.muted)
                        .size(11.5),
                );
            })
            .response
            .interact(egui::Sense::click());
        if r.clicked() {
            view = if on { None } else { Some(i) };
        }
    }
    app.st.snapshot_view = view;
    if let Some(i) = view
        && let Some(sn) = n.snapshots.get(i)
    {
        ui.separator();
        ui.horizontal(|ui| {
            if ui
                .button("Restore")
                .on_hover_text("Put this text back; the current text is kept as a snapshot")
                .clicked()
            {
                queue.push(("snapshot.restore", json!({"id": id, "index": i})));
            }
            if ui.button("Delete").clicked() {
                queue.push(("snapshot.delete", json!({"id": id, "index": i})));
                app.st.snapshot_view = None;
            }
        });
        let diff = text::word_count(&n.text) as i64 - text::word_count(&sn.text) as i64;
        ui.label(
            RichText::new(format!(
                "The text now has {}{diff} words compared with this snapshot.",
                if diff >= 0 { "+" } else { "" }
            ))
            .size(11.5)
            .color(t.muted),
        );
        egui::Frame::new()
            .fill(t.paper)
            .stroke(Stroke::new(1.0, t.chrome_border))
            .inner_margin(6)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(&sn.text)
                        .font(crate::theme::page_font(13.0))
                        .color(t.paper_ink),
                );
            });
    }
}
