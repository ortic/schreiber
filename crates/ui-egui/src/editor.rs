//! The editor: a document on a page, a folder as scrivenings, corkboard
//! or outline, and composition mode.

use std::sync::Arc;

use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId, Galley, RichText, Stroke, Ui, vec2};
use schreiber_core::compile::emphasis_spans;
use schreiber_core::{Kind, NodeId, text};
use schreiber_engine::GroupView;
use serde_json::Value;

use crate::icons;
use crate::theme::{self, Tokens};
use crate::{SchreiberApp, corkboard, outliner, thousands};

/// Colours of the page, normal or in composition mode.
#[derive(Clone, Copy)]
struct Page {
    paper: Color32,
    ink: Color32,
    markup: Color32,
    border: Color32,
}

pub fn show(app: &mut SchreiberApp, ui: &mut Ui) {
    let t = app.tokens.clone();
    let Some(s) = app.session.as_ref() else {
        return;
    };
    let sel = s.selected;
    let n = &s.project.nodes[&sel];
    let group = s.group();
    let view = s.view;
    let title = n.title.clone();
    let (icon, color) = crate::binder::icon_for(&s.project, sel, &t);
    let path: Vec<String> = s
        .project
        .ancestors(sel)
        .iter()
        .rev()
        .map(|a| s.project.nodes[a].title.clone())
        .collect();
    let kind = n.kind;

    // Header: where we are.
    egui::Panel::top("editor_header")
        .frame(
            egui::Frame::new()
                .fill(t.chrome)
                .inner_margin(egui::Margin::symmetric(12, 5))
                .stroke(Stroke::new(1.0, t.chrome_border)),
        )
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                icons::inline(ui, icon, color, 15.0);
                for p in &path {
                    ui.label(RichText::new(p).color(t.muted).size(12.5));
                    ui.label(RichText::new("›").color(t.faint).size(12.5));
                }
                ui.label(RichText::new(&title).color(t.ink).size(13.0).strong());
            });
        });
    footer(app, ui);
    let showing_group = group.as_ref().is_some_and(|g| !g.is_empty()) || kind == Kind::Folder;
    match (showing_group, view) {
        (true, GroupView::Corkboard) => corkboard::show(app, ui, sel),
        (true, GroupView::Outliner) => outliner::show(app, ui, sel),
        (true, GroupView::Scrivenings) => {
            let page = Page {
                paper: t.paper,
                ink: t.paper_ink,
                markup: t.markup,
                border: t.paper_border,
            };
            desk(app, ui, sel, true, page, t.desk);
        }
        (false, _) => {
            let page = Page {
                paper: t.paper,
                ink: t.paper_ink,
                markup: t.markup,
                border: t.paper_border,
            };
            desk(app, ui, sel, false, page, t.desk);
        }
    }
}

fn footer(app: &mut SchreiberApp, ui: &mut Ui) {
    let t = app.tokens.clone();
    let Some(s) = app.session.as_ref() else {
        return;
    };
    let sel = s.selected;
    // Counts for the document the cursor is in, else the selection.
    let doc = app
        .st
        .cursor
        .map(|c| c.0)
        .filter(|d| s.project.nodes.contains_key(d))
        .unwrap_or(sel);
    let scrivenings =
        s.group().is_some_and(|g| !g.is_empty()) || s.project.nodes[&sel].kind == Kind::Folder;
    let (words, chars, target, label) = if scrivenings {
        let words = s.project.words_under(sel);
        let chars: usize = s
            .project
            .subtree(sel)
            .iter()
            .map(|i| text::char_count(&s.project.nodes[i].text))
            .sum();
        (
            words,
            chars,
            s.project.nodes[&sel].target_words,
            "in these texts",
        )
    } else {
        let n = &s.project.nodes[&doc];
        (n.words(), text::char_count(&n.text), n.target_words, "")
    };
    let size = app.prefs.text_size;
    egui::Panel::bottom("editor_footer")
        .frame(
            egui::Frame::new()
                .fill(t.chrome)
                .inner_margin(egui::Margin::symmetric(12, 4))
                .stroke(Stroke::new(1.0, t.chrome_border)),
        )
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "Words: {}   Characters: {} {label}",
                        thousands(words),
                        thousands(chars)
                    ))
                    .size(12.0)
                    .color(t.muted),
                );
                if target > 0 {
                    ui.add_space(10.0);
                    crate::progress_bar(ui, &t, words as f32 / target as f32, 90.0);
                    ui.label(
                        RichText::new(format!("of {}", thousands(target as usize)))
                            .size(12.0)
                            .color(t.muted),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut pct = (size / 17.0 * 100.0).round() as i32;
                    let before = pct;
                    egui::ComboBox::from_id_salt("zoom")
                        .width(64.0)
                        .selected_text(format!("{pct}%"))
                        .show_ui(ui, |ui| {
                            for p in [75, 90, 100, 110, 125, 150, 175, 200] {
                                ui.selectable_value(&mut pct, p, format!("{p}%"));
                            }
                        });
                    if pct != before {
                        app.prefs.text_size = 17.0 * pct as f32 / 100.0;
                    }
                });
            });
        });
}

/// The grey desk with the page on it: one document, or a folder's texts
/// one after another.
fn desk(
    app: &mut SchreiberApp,
    ui: &mut Ui,
    sel: NodeId,
    scrivenings: bool,
    page: Page,
    desk: Color32,
) {
    let docs: Vec<NodeId> = {
        let s = app.session.as_ref().expect("open");
        if scrivenings {
            s.project
                .subtree(sel)
                .into_iter()
                .filter(|id| *id != sel || !s.project.nodes[id].text.is_empty())
                .collect()
        } else {
            vec![sel]
        }
    };
    egui::CentralPanel::no_frame()
        .frame(egui::Frame::new().fill(desk))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .id_salt(("desk", sel, scrivenings))
                .show(ui, |ui| {
                    let avail = ui.available_width();
                    let width = app.prefs.page_width.min(avail - 32.0).max(240.0);
                    let side = ((avail - width) / 2.0).max(8.0);
                    ui.add_space(24.0);
                    ui.horizontal_top(|ui| {
                        ui.add_space(side);
                        egui::Frame::new()
                            .fill(page.paper)
                            .stroke(Stroke::new(1.0, page.border))
                            .shadow(egui::Shadow {
                                offset: [0, 2],
                                blur: 8,
                                spread: 0,
                                color: Color32::from_black_alpha(25),
                            })
                            .inner_margin(egui::Margin {
                                left: 56,
                                right: 56,
                                top: 48,
                                bottom: 64,
                            })
                            .show(ui, |ui| {
                                ui.set_width(width - 112.0);
                                let min_height =
                                    (ui.ctx().content_rect().height() - 200.0).max(300.0);
                                ui.set_min_height(min_height);
                                ui.vertical(|ui| texts(app, ui, &docs, sel, scrivenings, page));
                            });
                    });
                    ui.add_space(40.0);
                });
        });
}

/// The editable texts of `docs`, with separators between them.
fn texts(
    app: &mut SchreiberApp,
    ui: &mut Ui,
    docs: &[NodeId],
    sel: NodeId,
    scrivenings: bool,
    page: Page,
) {
    let size = app.prefs.text_size;
    let t = app.tokens.clone();
    if docs.is_empty() {
        ui.label(
            RichText::new("This folder is empty. Add a text with Ctrl+N.")
                .color(t.muted)
                .italics(),
        );
        return;
    }
    let width = ui.available_width();
    for (i, &id) in docs.iter().enumerate() {
        let (title, kind) = {
            let n = &app.session.as_ref().expect("open").project.nodes[&id];
            (n.title.clone(), n.kind)
        };
        if scrivenings {
            if i > 0 {
                ui.add_space(10.0);
                separator(ui, page.markup, width);
                ui.add_space(6.0);
            }
            ui.label(RichText::new(&title).color(page.markup).size(11.5));
            if kind == Kind::Folder && id != sel {
                ui.label(
                    RichText::new(&title)
                        .font(FontId::new(size * 1.35, theme::serif_bold()))
                        .color(page.ink),
                );
            }
        }
        let mut layouter = |ui: &Ui, buf: &dyn egui::TextBuffer, wrap: f32| -> Arc<Galley> {
            let job = markdown_job(buf.as_str(), size, wrap, page.ink, page.markup);
            ui.fonts_mut(|f| f.layout_job(job))
        };
        let session = app.session.as_mut().expect("open");
        let n = session.project.nodes.get_mut(&id).expect("listed");
        let hint = if scrivenings { "" } else { "Start writing…" };
        let output = egui::TextEdit::multiline(&mut n.text)
            .id_salt(("text", id))
            .frame(egui::Frame::NONE)
            .desired_width(width)
            .desired_rows(if scrivenings { 2 } else { 12 })
            .hint_text(
                RichText::new(hint)
                    .color(page.markup)
                    .font(theme::page_font(size)),
            )
            .text_color(page.ink)
            .lock_focus(true)
            .layouter(&mut layouter)
            .show(ui);
        if output.response.changed() {
            session.text_changed(id);
        }
        if output.response.has_focus()
            && let Some(c) = output.cursor_range
        {
            app.st.cursor = Some((id, c.primary.index.0));
        }
        if app.st.focus_editor && (i == 0 || app.st.cursor.is_some_and(|c| c.0 == id)) {
            output.response.request_focus();
            app.st.focus_editor = false;
        }
    }
    // Clicking below the text puts the cursor at its end.
    let rest = ui.available_rect_before_wrap();
    if rest.height() > 0.0 {
        let r = ui.allocate_rect(rest, egui::Sense::click());
        if r.clicked()
            && let Some(last) = docs.last()
        {
            let id = egui::Id::new(("text", *last));
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(id)));
            app.st.focus_editor = true;
        }
    }
}

fn separator(ui: &mut Ui, color: Color32, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 8.0), egui::Sense::hover());
    let y = rect.center().y;
    let mut x = rect.left();
    while x < rect.right() {
        ui.painter().line_segment(
            [egui::pos2(x, y), egui::pos2((x + 5.0).min(rect.right()), y)],
            Stroke::new(1.0, color),
        );
        x += 9.0;
    }
}

/// Lays out light Markdown: `#` headings larger, `**bold**`, `*italic*`;
/// the markers stay, in a quieter colour, so the text is what's stored.
pub(crate) fn markdown_job(
    text: &str,
    size: f32,
    wrap: f32,
    ink: Color32,
    markup: Color32,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap;
    let body = TextFormat {
        font_id: theme::page_font(size),
        color: ink,
        line_height: Some(size * 1.6),
        ..Default::default()
    };
    for line in text.split_inclusive('\n') {
        let content = line.trim_end_matches('\n');
        let hashes = content.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&hashes) && content[hashes..].starts_with(' ') {
            let hsize = size * [1.6, 1.35, 1.2, 1.1, 1.0, 1.0][hashes - 1];
            let head = TextFormat {
                font_id: FontId::new(hsize, theme::serif_bold()),
                color: ink,
                line_height: Some(hsize * 1.5),
                ..Default::default()
            };
            job.append(
                &line[..hashes + 1],
                0.0,
                TextFormat {
                    color: markup,
                    ..head.clone()
                },
            );
            job.append(&line[hashes + 1..], 0.0, head);
            continue;
        }
        let mut at = 0;
        for (s, e, m, bold) in emphasis_spans(content) {
            if s > at {
                job.append(&content[at..s], 0.0, body.clone());
            }
            let mut f = body.clone();
            if bold {
                f.font_id = FontId::new(size, theme::serif_bold());
            } else {
                f.italics = true;
            }
            job.append(
                &content[s..s + m],
                0.0,
                TextFormat {
                    color: markup,
                    ..f.clone()
                },
            );
            job.append(&content[s + m..e - m], 0.0, f.clone());
            job.append(&content[e - m..e], 0.0, TextFormat { color: markup, ..f });
            at = e;
        }
        if at < content.len() {
            job.append(&content[at..], 0.0, body.clone());
        }
        if line.ends_with('\n') {
            job.append("\n", 0.0, body.clone());
        }
    }
    if text.is_empty() {
        job.append("", 0.0, body);
    }
    job
}

/// Full screen, nothing but the page.
pub fn composition(app: &mut SchreiberApp, ui: &mut Ui) {
    let t: Tokens = app.tokens.clone();
    let Some(s) = app.session.as_ref() else {
        return;
    };
    let sel = s.selected;
    let scrivenings =
        s.group().is_some_and(|g| !g.is_empty()) || s.project.nodes[&sel].kind == Kind::Folder;
    let words = if scrivenings {
        s.project.words_under(sel)
    } else {
        s.project.nodes[&sel].words()
    };
    let page = Page {
        paper: t.composition_paper,
        ink: t.composition_ink,
        markup: t.markup,
        border: t.composition_backdrop,
    };
    egui::Panel::bottom("composition_hud")
        .frame(
            egui::Frame::new()
                .fill(t.composition_backdrop)
                .inner_margin(egui::Margin::symmetric(16, 8)),
        )
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{} words", thousands(words)))
                        .color(Color32::from_gray(150))
                        .size(12.0),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Leave (Esc)").color(Color32::from_gray(170)),
                            )
                            .frame(false),
                        )
                        .clicked()
                    {
                        app.queue("ui.composition", Value::Null);
                    }
                });
            });
        });
    egui::CentralPanel::no_frame().show(ui, |ui| {
        desk(app, ui, sel, scrivenings, page, t.composition_backdrop);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layout_keeps_every_character() {
        for text in [
            "",
            "plain",
            "# Head\nbody **bold** and *it*\n",
            "a * b\n\n**x",
        ] {
            let job = markdown_job(text, 16.0, 400.0, Color32::BLACK, Color32::GRAY);
            assert_eq!(job.text, text);
        }
    }
}
