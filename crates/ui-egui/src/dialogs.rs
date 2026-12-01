//! The start screen and the dialogs: compile, targets, project
//! properties, closing with unsaved work.

use std::path::PathBuf;

use egui::{Color32, FontId, RichText, Stroke, Ui};
use schreiber_core::compile::{self, Format};
use schreiber_core::sample::Template;
use schreiber_core::store;
use schreiber_engine::Session;
use serde_json::{Value, json};

use crate::icons::{self, Icon};
use crate::{Dialog, SchreiberApp, thousands};

pub fn start_screen(app: &mut SchreiberApp, ui: &mut Ui) {
    let t = app.tokens.clone();
    egui::CentralPanel::no_frame()
        .frame(egui::Frame::new().fill(t.desk))
        .show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("Schreiber")
                            .font(FontId::new(40.0, crate::theme::serif_bold()))
                            .color(t.ink),
                    );
                    ui.label(
                        RichText::new("A writing studio for long projects")
                            .color(t.muted)
                            .size(15.0),
                    );
                });
                ui.add_space(28.0);
                let width = ui.available_width().min(920.0);
                let side = ((ui.available_width() - width) / 2.0).max(0.0);
                ui.horizontal_top(|ui| {
                    ui.add_space(side);
                    egui::Frame::new()
                        .fill(t.paper)
                        .stroke(Stroke::new(1.0, t.paper_border))
                        .corner_radius(8)
                        .inner_margin(24)
                        .show(ui, |ui| {
                            ui.set_width(width - 48.0);
                            ui.columns(2, |cols| {
                                new_project(app, &mut cols[0]);
                                recent(app, &mut cols[1]);
                            });
                        });
                });
            });
        });
}

fn new_project(app: &mut SchreiberApp, ui: &mut Ui) {
    let t = app.tokens.clone();
    ui.label(
        RichText::new("New project")
            .size(18.0)
            .color(t.ink)
            .strong(),
    );
    ui.add_space(8.0);
    for tpl in Template::ALL {
        let on = app.st.start.template == tpl;
        let r = egui::Frame::new()
            .fill(if on {
                t.selection.gamma_multiply(0.15)
            } else {
                Color32::TRANSPARENT
            })
            .stroke(Stroke::new(
                1.0,
                if on { t.accent } else { t.chrome_border },
            ))
            .corner_radius(6)
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    icons::inline(
                        ui,
                        if tpl == Template::Blank {
                            Icon::Document
                        } else {
                            Icon::Manuscript
                        },
                        if on { t.accent } else { t.muted },
                        22.0,
                    );
                    ui.vertical(|ui| {
                        ui.label(RichText::new(tpl.name()).color(t.ink).strong());
                        ui.label(RichText::new(tpl.description()).color(t.muted).size(12.0));
                    });
                });
            })
            .response
            .interact(egui::Sense::click());
        if r.clicked() {
            app.st.start.template = tpl;
        }
        ui.add_space(4.0);
    }
    ui.add_space(8.0);
    egui::Grid::new("new project")
        .num_columns(2)
        .spacing([8.0, 8.0])
        .show(ui, |ui| {
            ui.label(RichText::new("Title").color(t.muted));
            ui.add(egui::TextEdit::singleline(&mut app.st.start.title).desired_width(260.0));
            ui.end_row();
            ui.label(RichText::new("Save in").color(t.muted));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut app.st.start.folder).desired_width(190.0));
                if ui.button("Choose…").clicked()
                    && let Some(d) = rfd::FileDialog::new()
                        .set_directory(&app.st.start.folder)
                        .pick_folder()
                {
                    app.st.start.folder = d.display().to_string();
                }
            });
            ui.end_row();
        });
    ui.add_space(10.0);
    let title = app.st.start.title.trim().to_string();
    let target = store::project_path(&PathBuf::from(&app.st.start.folder).join(&title));
    let exists = target.exists();
    if exists {
        ui.label(
            RichText::new(format!("{} exists already", target.display()))
                .color(t.danger)
                .size(12.0),
        );
    } else if !title.is_empty() {
        ui.label(
            RichText::new(target.display().to_string())
                .color(t.muted)
                .size(11.5),
        );
    }
    let ok = !title.is_empty() && !exists && !title.contains(['/', '\\']);
    if ui
        .add_enabled(
            ok,
            egui::Button::new(RichText::new("Create Project").strong())
                .min_size(egui::vec2(140.0, 30.0)),
        )
        .clicked()
    {
        let mut s = Session::sample();
        let template = serde_json::to_value(app.st.start.template).unwrap_or(Value::Null);
        match s.execute(
            "project.new",
            &json!({"path": target, "title": title, "template": template}),
        ) {
            Ok(_) => {
                app.session = Some(s);
                app.prefs.recent.retain(|p| *p != target);
                app.prefs.recent.insert(0, target);
                app.st.focus_editor = true;
            }
            Err(e) => app.toast(e, true),
        }
    }
}

fn recent(app: &mut SchreiberApp, ui: &mut Ui) {
    let t = app.tokens.clone();
    ui.label(RichText::new("Open").size(18.0).color(t.ink).strong());
    ui.add_space(8.0);
    let recent: Vec<PathBuf> = app
        .prefs
        .recent
        .iter()
        .filter(|p| store::is_project(p))
        .cloned()
        .collect();
    if recent.is_empty() {
        ui.label(RichText::new("Projects you open show here.").color(t.muted));
    }
    for p in recent {
        let name = p
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let r = egui::Frame::new()
            .corner_radius(6)
            .inner_margin(egui::Margin::symmetric(8, 5))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    icons::inline(ui, Icon::Manuscript, t.accent, 20.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&name).color(t.ink));
                        ui.label(
                            RichText::new(
                                p.parent()
                                    .map(|d| d.display().to_string())
                                    .unwrap_or_default(),
                            )
                            .color(t.muted)
                            .size(11.5),
                        );
                    });
                });
            })
            .response
            .interact(egui::Sense::click());
        if r.hovered() {
            ui.painter().rect_stroke(
                r.rect,
                6,
                Stroke::new(1.0, t.accent),
                egui::StrokeKind::Inside,
            );
        }
        if r.clicked() {
            app.queue("ui.open_project", json!({"path": p}));
        }
    }
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if ui.button("Open Other…").clicked() {
            app.queue("ui.open_project", Value::Null);
        }
        if ui
            .button("Explore the Sample")
            .on_hover_text("“The Salt Road”, a novel in progress; not saved until you save it")
            .clicked()
        {
            app.session = Some(Session::sample());
        }
    });
}

pub fn show(app: &mut SchreiberApp, ctx: &egui::Context) {
    let Some(d) = app.st.dialog else { return };
    if app.session.is_none() {
        app.st.dialog = None;
        return;
    }
    let mut open = true;
    match d {
        Dialog::Compile => {
            egui::Window::new("Compile")
                .pivot(egui::Align2::CENTER_CENTER)
                .default_pos(ctx.content_rect().center())
                .open(&mut open)
                .default_size([860.0, 560.0])
                .collapsible(false)
                .show(ctx, |ui| compile_dialog(app, ui));
        }
        Dialog::Targets => {
            egui::Window::new("Project Targets")
                .pivot(egui::Align2::CENTER_CENTER)
                .default_pos(ctx.content_rect().center())
                .open(&mut open)
                .resizable(false)
                .collapsible(false)
                .show(ctx, |ui| targets(app, ui));
        }
        Dialog::Properties => {
            egui::Window::new("Project Properties")
                .pivot(egui::Align2::CENTER_CENTER)
                .default_pos(ctx.content_rect().center())
                .open(&mut open)
                .resizable(false)
                .collapsible(false)
                .show(ctx, |ui| properties(app, ui));
        }
        Dialog::CloseUnsaved => {
            let r = egui::Modal::new(egui::Id::new("close unsaved")).show(ctx, |ui| {
                ui.set_width(380.0);
                ui.heading("Save the project?");
                ui.label("This project isn't saved in a folder yet. Its changes are lost if you close without saving.");
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button("Save As…").clicked() {
                        app.queue("ui.save_as", Value::Null);
                        app.st.dialog = None;
                    }
                    if ui.button("Close Without Saving").clicked() {
                        app.st.close_now = true;
                        app.st.dialog = None;
                    }
                    if ui.button("Cancel").clicked() {
                        app.st.dialog = None;
                    }
                });
            });
            if r.should_close() {
                app.st.dialog = None;
            }
        }
    }
    if !open {
        app.st.dialog = None;
    }
}

fn compile_dialog(app: &mut SchreiberApp, ui: &mut Ui) {
    let t = app.tokens.clone();
    let s = app.session.as_mut().expect("open");
    let mut o = s.project.compile.clone();
    let before = o.clone();
    let order = s.project.compile_order();
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(280.0);
            ui.label(RichText::new("Format").strong());
            for f in Format::ALL {
                ui.radio_value(&mut o.format, f, f.name());
            }
            ui.add_space(8.0);
            ui.label(RichText::new("Options").strong());
            ui.checkbox(&mut o.title_page, "Title and author first");
            ui.checkbox(&mut o.folder_titles, "Folder titles as chapter headings");
            ui.checkbox(&mut o.document_titles, "Text titles as headings");
            ui.horizontal(|ui| {
                ui.label("Scene separator");
                ui.add(egui::TextEdit::singleline(&mut o.separator).desired_width(80.0));
            });
            ui.add_space(8.0);
            ui.label(RichText::new("Contents").strong());
            ui.label(
                RichText::new("Untick an item in the outliner or the inspector to leave it out.")
                    .size(11.5)
                    .color(t.muted),
            );
            egui::ScrollArea::vertical()
                .id_salt("compile contents")
                .max_height(220.0)
                .show(ui, |ui| {
                    for (id, depth) in &order {
                        let n = &s.project.nodes[id];
                        ui.horizontal(|ui| {
                            ui.add_space(*depth as f32 * 14.0);
                            let (icon, c) = crate::binder::icon_for(&s.project, *id, &t);
                            icons::inline(ui, icon, c, 14.0);
                            ui.label(RichText::new(&n.title).size(12.5));
                            ui.label(
                                RichText::new(thousands(n.words()))
                                    .size(11.0)
                                    .color(t.muted),
                            );
                        });
                    }
                });
        });
        ui.separator();
        ui.vertical(|ui| {
            let out = compile::compile(&s.project, &o);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Preview").strong());
                ui.label(
                    RichText::new(format!("{} words", thousands(s.project.manuscript_words())))
                        .color(t.muted),
                );
            });
            egui::Frame::new()
                .fill(t.paper)
                .stroke(Stroke::new(1.0, t.paper_border))
                .inner_margin(10)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("compile preview")
                        .max_height(470.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let font = if o.format == Format::Html {
                                FontId::monospace(11.5)
                            } else {
                                crate::theme::page_font(13.5)
                            };
                            ui.label(RichText::new(out).font(font).color(t.paper_ink));
                        });
                });
        });
    });
    if o != before {
        app.queue(
            "compile.set_options",
            serde_json::to_value(&o).unwrap_or_default(),
        );
    }
    ui.separator();
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(RichText::new("Compile…").strong()).clicked() {
                let s = app.session.as_ref().expect("open");
                let name = format!("{}.{}", s.project.title, o.format.extension());
                let mut dialog = rfd::FileDialog::new()
                    .set_title("Compile to")
                    .set_file_name(name);
                if let Some(dir) = s.path.as_ref().and_then(|p| p.parent()) {
                    dialog = dialog.set_directory(dir);
                }
                if let Some(path) = dialog.save_file() {
                    app.queue("compile.export", json!({"path": path}));
                    app.st.dialog = None;
                }
            }
        });
    });
}

fn targets(app: &mut SchreiberApp, ui: &mut Ui) {
    let t = app.tokens.clone();
    let s = app.session.as_mut().expect("open");
    let session_words = s.session_words();
    let words = s.project.manuscript_words();
    let mut tg = s.project.targets.clone();
    ui.set_width(380.0);
    ui.label(RichText::new("Manuscript").strong());
    ui.horizontal(|ui| {
        ui.add(
            egui::DragValue::new(&mut tg.manuscript_words)
                .range(0..=2_000_000)
                .speed(100.0)
                .suffix(" words"),
        );
    });
    if tg.manuscript_words > 0 {
        crate::progress_bar(ui, &t, words as f32 / tg.manuscript_words as f32, 360.0);
        ui.label(
            RichText::new(format!(
                "{} of {} words",
                thousands(words),
                thousands(tg.manuscript_words as usize)
            ))
            .color(t.muted)
            .size(12.0),
        );
    }
    ui.add_space(10.0);
    ui.label(RichText::new("Today's session").strong());
    ui.add(
        egui::DragValue::new(&mut tg.session_words)
            .range(0..=100_000)
            .speed(10.0)
            .suffix(" words"),
    );
    if tg.session_words > 0 {
        crate::progress_bar(
            ui,
            &t,
            session_words as f32 / tg.session_words as f32,
            360.0,
        );
        ui.label(
            RichText::new(format!(
                "{} of {} words written today",
                thousands(session_words),
                thousands(tg.session_words as usize)
            ))
            .color(t.muted)
            .size(12.0),
        );
    }
    ui.add_space(10.0);
    ui.label(RichText::new("Deadline").strong());
    let id = egui::Id::new("deadline text");
    let mut text: String = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| {
        tg.deadline
            .map(|d| d.format("%Y-%m-%d").to_string())
            .unwrap_or_default()
    });
    let r = ui.add(
        egui::TextEdit::singleline(&mut text)
            .hint_text("YYYY-MM-DD")
            .desired_width(120.0),
    );
    if r.changed() {
        ui.data_mut(|d| d.insert_temp(id, text.clone()));
    }
    let mut deadline_change = None;
    if r.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(id));
        if text.trim().is_empty() {
            deadline_change = Some(Value::Null);
        } else if chrono::NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d").is_ok() {
            deadline_change = Some(json!(text.trim()));
        } else {
            app.toast("A deadline is a date like 2027-03-31", true);
        }
    }
    if let Some(d) = tg.deadline {
        let days = (d - chrono::Local::now().date_naive()).num_days();
        if days > 0 && tg.manuscript_words as usize > words {
            let per_day = (tg.manuscript_words as usize - words).div_ceil(days as usize);
            ui.label(
                RichText::new(format!(
                    "{days} days left: about {} words a day",
                    thousands(per_day)
                ))
                .color(t.muted)
                .size(12.0),
            );
        }
    }
    let s = app.session.as_ref().expect("open");
    if tg != s.project.targets {
        app.queue(
            "targets.set",
            json!({"manuscript": tg.manuscript_words, "session": tg.session_words}),
        );
    }
    if let Some(d) = deadline_change {
        app.queue("targets.set", json!({"deadline": d}));
    }
}

fn properties(app: &mut SchreiberApp, ui: &mut Ui) {
    let t = app.tokens.clone();
    let s = app.session.as_mut().expect("open");
    let info = s.execute("project.info", &Value::Null).unwrap_or_default();
    let (old_title, old_author) = (s.project.title.clone(), s.project.author.clone());
    let id = egui::Id::new("props form");
    let (mut title, mut author): (String, String) = ui
        .data(|d| d.get_temp(id))
        .unwrap_or((old_title.clone(), old_author.clone()));
    let mut commit = false;
    ui.set_width(360.0);
    egui::Grid::new("props")
        .num_columns(2)
        .spacing([10.0, 8.0])
        .show(ui, |ui| {
            ui.label(RichText::new("Title").color(t.muted));
            let a = ui.add(egui::TextEdit::singleline(&mut title).desired_width(240.0));
            ui.end_row();
            ui.label(RichText::new("Author").color(t.muted));
            let b = ui.add(egui::TextEdit::singleline(&mut author).desired_width(240.0));
            ui.end_row();
            commit = a.lost_focus() || b.lost_focus();
            let num = |k: &str| info.get(k).and_then(Value::as_u64).unwrap_or(0) as usize;
            for (label, key) in [
                ("Manuscript words", "manuscript_words"),
                ("Characters", "manuscript_characters"),
                ("Printed pages (about)", "pages"),
                ("Words in all texts", "all_words"),
                ("Text documents", "documents"),
            ] {
                ui.label(RichText::new(label).color(t.muted));
                ui.label(thousands(num(key)));
                ui.end_row();
            }
            ui.label(RichText::new("Folder").color(t.muted));
            ui.label(
                info.get("path")
                    .and_then(Value::as_str)
                    .unwrap_or("not saved yet"),
            );
            ui.end_row();
        });
    if commit {
        ui.data_mut(|d| d.remove::<(String, String)>(id));
        if title != old_title || author != old_author {
            app.queue(
                "project.set_meta",
                json!({"title": title, "author": author}),
            );
        }
    } else {
        ui.data_mut(|d| d.insert_temp(id, (title, author)));
    }
}
