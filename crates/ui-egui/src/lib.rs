//! Schreiber's desktop front end.
//!
//! The window is laid out like a writer's studio: the binder on the left,
//! the editor in the middle (one document, or a folder as scrivenings, a
//! corkboard or an outline) and the inspector on the right. Panels never
//! change the project themselves: they queue commands from the engine's
//! registry (or the `ui.*` commands here), which run after the frame is
//! drawn. Typing is the one exception: it edits the text in place and
//! tells the session ([`Session::text_changed`]).

mod binder;
mod corkboard;
mod dialogs;
mod editor;
pub mod icons;
mod inspector;
mod outliner;
pub mod theme;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui::{Color32, Key, KeyboardShortcut, Modifiers, RichText};
use schreiber_core::{Kind, NodeId, store};
use schreiber_engine::{GroupView, Session, commands, find_command};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use icons::Icon;
use theme::Tokens;

/// Settings kept between runs.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub recent: Vec<PathBuf>,
    pub show_binder: bool,
    pub show_inspector: bool,
    /// Editor text size in points.
    pub text_size: f32,
    pub theme: ThemeChoice,
    /// Width of the page column in points.
    pub page_width: f32,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            recent: Vec::new(),
            show_binder: true,
            show_inspector: true,
            text_size: 17.0,
            theme: ThemeChoice::System,
            page_width: 700.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeChoice {
    System,
    Light,
    Dark,
}

/// A command of the window itself, not of the project.
pub struct UiCommand {
    pub id: &'static str,
    pub label: &'static str,
    pub shortcut: &'static str,
}

pub const UI_COMMANDS: &[UiCommand] = &[
    UiCommand {
        id: "ui.new_project",
        label: "New Project…",
        shortcut: "Mod+Shift+N",
    },
    UiCommand {
        id: "ui.open_project",
        label: "Open Project…",
        shortcut: "Mod+O",
    },
    UiCommand {
        id: "ui.save_as",
        label: "Save As…",
        shortcut: "Mod+Shift+S",
    },
    UiCommand {
        id: "ui.compile",
        label: "Compile…",
        shortcut: "Mod+Shift+E",
    },
    UiCommand {
        id: "ui.close_project",
        label: "Close Project",
        shortcut: "Mod+W",
    },
    UiCommand {
        id: "ui.rename",
        label: "Rename",
        shortcut: "F2",
    },
    UiCommand {
        id: "ui.merge_next",
        label: "Merge With Next",
        shortcut: "",
    },
    UiCommand {
        id: "ui.toggle_binder",
        label: "Binder",
        shortcut: "Mod+Alt+B",
    },
    UiCommand {
        id: "ui.toggle_inspector",
        label: "Inspector",
        shortcut: "Mod+Alt+I",
    },
    UiCommand {
        id: "ui.composition",
        label: "Composition Mode",
        shortcut: "F11",
    },
    UiCommand {
        id: "ui.zoom_in",
        label: "Larger Text",
        shortcut: "Mod+Plus",
    },
    UiCommand {
        id: "ui.zoom_out",
        label: "Smaller Text",
        shortcut: "Mod+Minus",
    },
    UiCommand {
        id: "ui.theme",
        label: "Switch Theme",
        shortcut: "",
    },
    UiCommand {
        id: "ui.find",
        label: "Find in Project",
        shortcut: "Mod+Shift+F",
    },
    UiCommand {
        id: "ui.targets",
        label: "Project Targets…",
        shortcut: "Mod+Shift+T",
    },
    UiCommand {
        id: "ui.properties",
        label: "Project Properties…",
        shortcut: "",
    },
];

/// The menus: command ids, `-` for a separator.
const MENUS: &[(&str, &[&str])] = &[
    (
        "File",
        &[
            "ui.new_project",
            "ui.open_project",
            "recent",
            "-",
            "project.save",
            "ui.save_as",
            "-",
            "ui.compile",
            "-",
            "ui.close_project",
        ],
    ),
    ("Edit", &["edit.undo", "edit.redo"]),
    (
        "Documents",
        &[
            "node.add_text",
            "node.add_folder",
            "-",
            "ui.rename",
            "node.duplicate",
            "node.trash",
            "node.empty_trash",
            "-",
            "node.move_up",
            "node.move_down",
            "node.indent",
            "node.outdent",
            "-",
            "node.split",
            "ui.merge_next",
            "-",
            "snapshot.take",
        ],
    ),
    (
        "View",
        &[
            "view.scrivenings",
            "view.corkboard",
            "view.outliner",
            "-",
            "ui.toggle_binder",
            "ui.toggle_inspector",
            "ui.composition",
            "-",
            "ui.zoom_in",
            "ui.zoom_out",
            "ui.theme",
        ],
    ),
    ("Project", &["ui.find", "ui.targets", "ui.properties"]),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Dialog {
    Compile,
    Targets,
    Properties,
    CloseUnsaved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InspectorTab {
    Notes,
    Snapshots,
}

pub(crate) struct Toast {
    text: String,
    error: bool,
    at: Instant,
}

/// The new-project form of the start screen.
pub(crate) struct StartForm {
    pub title: String,
    pub template: schreiber_core::sample::Template,
    pub folder: String,
}

/// What the window remembers between frames.
pub(crate) struct UiState {
    pub renaming: Option<(NodeId, String)>,
    pub search: String,
    pub results: Option<Vec<Value>>,
    pub composition: bool,
    pub dialog: Option<Dialog>,
    pub start: StartForm,
    pub toasts: Vec<Toast>,
    /// The editor's text cursor: which document, which character.
    pub cursor: Option<(NodeId, usize)>,
    /// The card or outline row picked in a folder view.
    pub group_sel: Option<NodeId>,
    pub inspector_tab: InspectorTab,
    /// A snapshot shown next to the text.
    pub snapshot_view: Option<usize>,
    /// Gives a binder row the keyboard focus next frame.
    pub binder_focus: Option<NodeId>,
    pub focus_editor: bool,
    pub focus_search: bool,
    pub focus_rename: bool,
    pub window_title: String,
    pub last_selected: Option<NodeId>,
    pub close_now: bool,
    pub was_fullscreen: bool,
}

pub struct SchreiberApp {
    pub session: Option<Session>,
    pub prefs: Prefs,
    pub(crate) tokens: Tokens,
    pub(crate) st: UiState,
    queue: Vec<(String, Value)>,
    fonts_installed: bool,
    applied_theme: Option<bool>,
}

impl SchreiberApp {
    pub fn new(session: Option<Session>, prefs: Prefs) -> Self {
        let folder = default_folder();
        SchreiberApp {
            session,
            prefs,
            tokens: Tokens::light(),
            st: UiState {
                renaming: None,
                search: String::new(),
                results: None,
                composition: false,
                dialog: None,
                start: StartForm {
                    title: "Untitled Project".into(),
                    template: schreiber_core::sample::Template::Novel,
                    folder,
                },
                toasts: Vec::new(),
                cursor: None,
                group_sel: None,
                inspector_tab: InspectorTab::Notes,
                snapshot_view: None,
                binder_focus: None,
                focus_editor: false,
                focus_search: false,
                focus_rename: false,
                window_title: String::new(),
                last_selected: None,
                close_now: false,
                was_fullscreen: false,
            },
            queue: Vec::new(),
            fonts_installed: false,
            applied_theme: None,
        }
    }

    /// Queues a command to run after this frame.
    pub fn queue(&mut self, id: &str, params: Value) {
        self.queue.push((id.to_string(), params));
    }

    pub(crate) fn toast(&mut self, text: impl Into<String>, error: bool) {
        self.st.toasts.push(Toast {
            text: text.into(),
            error,
            at: Instant::now(),
        });
    }

    /// Runs an engine or `ui.*` command now.
    pub fn run_command(
        &mut self,
        ctx: &egui::Context,
        id: &str,
        params: &Value,
    ) -> Result<Value, String> {
        if id.starts_with("ui.") {
            return self.run_ui(ctx, id, params);
        }
        let Some(session) = self.session.as_mut() else {
            return Err("no project is open".into());
        };
        let mut params = params.clone();
        // Split at Cursor: where the cursor is.
        if id == "node.split" && params.get("at").is_none() {
            match self.st.cursor {
                Some((doc, at)) => {
                    params = json!({"id": doc, "at": at});
                }
                None => return Err("put the text cursor where the document should split".into()),
            }
        }
        let opened = matches!(id, "project.open" | "project.new" | "project.save_as");
        let result = session.execute(id, &params);
        if let Ok(v) = &result {
            if opened && let Some(p) = v.get("path").and_then(Value::as_str) {
                self.remember(PathBuf::from(p));
            }
            match id {
                "project.save" => self.toast("Saved", false),
                "node.add_text" | "node.add_folder" => {
                    self.st.focus_rename = true;
                    if let Some(id) = v.get("id").and_then(Value::as_u64) {
                        let title = self
                            .session
                            .as_ref()
                            .and_then(|s| s.project.nodes.get(&NodeId(id)))
                            .map(|n| n.title.clone())
                            .unwrap_or_default();
                        self.st.renaming = Some((NodeId(id), title));
                    }
                }
                "compile.export" => {
                    let p = v.get("path").and_then(Value::as_str).unwrap_or_default();
                    self.toast(format!("Compiled to {p}"), false);
                }
                _ => {}
            }
        }
        result
    }

    fn run_ui(&mut self, ctx: &egui::Context, id: &str, params: &Value) -> Result<Value, String> {
        match id {
            "ui.new_project" | "ui.close_project" => {
                self.save_now();
                self.session = None;
                self.st.composition = false;
                self.st.dialog = None;
            }
            "ui.open_project" => {
                if let Some(p) = params.get("path").and_then(Value::as_str) {
                    self.open(PathBuf::from(p));
                } else if let Some(dir) = rfd::FileDialog::new()
                    .set_title("Open a Schreiber project folder")
                    .pick_folder()
                {
                    self.open(dir);
                }
            }
            "ui.save_as" => {
                let Some(s) = self.session.as_ref() else {
                    return Err("no project is open".into());
                };
                let name = format!("{}.{}", s.project.title, store::EXTENSION);
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Save the project as")
                    .set_file_name(name)
                    .save_file()
                {
                    let r = self.run_command(ctx, "project.save_as", &json!({"path": path}));
                    if let Err(e) = &r {
                        self.toast(e.clone(), true);
                    }
                    return r;
                }
            }
            "ui.compile" => self.st.dialog = Some(Dialog::Compile),
            "ui.targets" => self.st.dialog = Some(Dialog::Targets),
            "ui.properties" => self.st.dialog = Some(Dialog::Properties),
            "ui.rename" => {
                if let Some(s) = &self.session {
                    let id = s.selected;
                    if !s.project.is_root(id) {
                        self.st.renaming = Some((id, s.project.nodes[&id].title.clone()));
                        self.st.focus_rename = true;
                    }
                }
            }
            "ui.merge_next" => {
                let Some(s) = &self.session else {
                    return Err("no project is open".into());
                };
                let id = s.selected;
                let next = s.project.parent_of(id).and_then(|p| {
                    let kids = &s.project.nodes[&p].children;
                    kids.iter()
                        .position(|c| *c == id)
                        .and_then(|i| kids.get(i + 1))
                        .copied()
                });
                let Some(next) = next else {
                    return Err("there is no item after this one to merge".into());
                };
                return self.run_command(ctx, "node.merge", &json!({"ids": [id, next]}));
            }
            "ui.toggle_binder" => self.prefs.show_binder = !self.prefs.show_binder,
            "ui.toggle_inspector" => self.prefs.show_inspector = !self.prefs.show_inspector,
            "ui.composition" => {
                self.st.composition = !self.st.composition;
                self.st.focus_editor = true;
            }
            "ui.zoom_in" => self.prefs.text_size = (self.prefs.text_size + 1.0).min(40.0),
            "ui.zoom_out" => self.prefs.text_size = (self.prefs.text_size - 1.0).max(10.0),
            "ui.theme" => {
                self.prefs.theme = if self.tokens.dark {
                    ThemeChoice::Light
                } else {
                    ThemeChoice::Dark
                };
            }
            "ui.find" => {
                self.prefs.show_binder = true;
                self.st.focus_search = true;
            }
            _ => return Err(format!("unknown command “{id}”")),
        }
        Ok(Value::Null)
    }

    /// Opens a project folder.
    pub fn open(&mut self, dir: PathBuf) {
        if !store::is_project(&dir) {
            self.toast(
                format!("{} is not a Schreiber project folder", dir.display()),
                true,
            );
            return;
        }
        self.save_now();
        match Session::open(&dir) {
            Ok(s) => {
                self.session = Some(s);
                self.remember(dir);
                self.st.results = None;
                self.st.group_sel = None;
            }
            Err(e) => self.toast(e, true),
        }
    }

    fn remember(&mut self, dir: PathBuf) {
        self.prefs.recent.retain(|p| *p != dir);
        self.prefs.recent.insert(0, dir);
        self.prefs.recent.truncate(8);
    }

    /// Saves now if there's something to save and a place for it.
    pub fn save_now(&mut self) {
        if let Some(s) = self.session.as_mut()
            && s.dirty
            && s.path.is_some()
            && let Err(e) = s.save()
        {
            self.toast(e, true);
        }
    }

    /// Before drawing: fonts, theme, shortcuts, autosave, window title.
    pub fn logic(&mut self, ctx: &egui::Context) {
        if !self.fonts_installed {
            ctx.set_fonts(theme::fonts());
            self.fonts_installed = true;
        }
        let dark = match self.prefs.theme {
            ThemeChoice::System => ctx.system_theme().is_some_and(|t| t == egui::Theme::Dark),
            ThemeChoice::Light => false,
            ThemeChoice::Dark => true,
        };
        if self.applied_theme != Some(dark) {
            self.applied_theme = Some(dark);
            self.tokens = if dark {
                Tokens::dark()
            } else {
                Tokens::light()
            };
            self.tokens.apply(ctx);
        }
        self.shortcuts(ctx);
        if let Some(s) = self.session.as_mut()
            && s.autosave_due(Instant::now())
            && let Err(e) = s.save()
        {
            // Don't retry every frame.
            s.last_change = Some(Instant::now() + Duration::from_secs(30));
            self.toast(format!("Autosave failed: {e}"), true);
        }
        if let Some(s) = &self.session
            && s.dirty
            && s.path.is_some()
        {
            ctx.request_repaint_after(schreiber_engine::AUTOSAVE_AFTER);
        }
        let title = match &self.session {
            Some(s) => format!(
                "{}{} — Schreiber",
                s.project.title,
                if s.path.is_none() { " (not saved)" } else { "" }
            ),
            None => "Schreiber".to_string(),
        };
        if title != self.st.window_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.st.window_title = title;
        }
        if self.st.composition != self.st.was_fullscreen {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.st.composition));
            self.st.was_fullscreen = self.st.composition;
        }
        // Closing the window: save, or ask when there's no folder yet.
        if ctx.input(|i| i.viewport().close_requested()) && !self.st.close_now {
            let unsaved = self
                .session
                .as_ref()
                .is_some_and(|s| s.dirty && s.path.is_none());
            if unsaved {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.st.dialog = Some(Dialog::CloseUnsaved);
            } else {
                self.save_now();
            }
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let typing = ctx.egui_wants_keyboard_input();
        let mut fired = Vec::new();
        let engine = commands()
            .iter()
            .map(|c| (c.id, c.shortcut, c.while_typing));
        let ui = UI_COMMANDS.iter().map(|c| (c.id, c.shortcut, true));
        for (id, key, while_typing) in engine.chain(ui) {
            if key.is_empty() || (typing && !while_typing) {
                continue;
            }
            if let Some(sc) = parse_shortcut(key)
                && ctx.input_mut(|i| i.consume_shortcut(&sc))
            {
                fired.push(id);
            }
        }
        if self.st.composition && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.st.composition = false;
        }
        for id in fired {
            if self.session.is_none()
                && !matches!(id, "ui.open_project" | "ui.new_project" | "ui.theme")
            {
                continue;
            }
            if let Err(e) = self.run_command(ctx, id, &Value::Null) {
                self.toast(e, true);
            }
        }
    }

    /// Draws the window.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        // Fonts set this frame apply from the next one; the serif and bold
        // families don't exist before.
        if !ctx.fonts(|f| f.families().contains(&theme::ui_bold())) {
            ctx.request_repaint();
            return;
        }
        if self.session.is_none() {
            dialogs::start_screen(self, ui);
        } else if self.st.composition {
            editor::composition(self, ui);
        } else {
            self.studio(ui);
        }
        dialogs::show(self, &ctx);
        self.toasts(&ctx);
        // Commands the panels asked for.
        for (id, params) in std::mem::take(&mut self.queue) {
            if let Err(e) = self.run_command(&ctx, &id, &params) {
                self.toast(e, true);
            }
        }
        // A new selection starts without a picked card or snapshot.
        let sel = self.session.as_ref().map(|s| s.selected);
        if sel != self.st.last_selected {
            self.st.group_sel = None;
            self.st.snapshot_view = None;
            self.st.last_selected = sel;
        }
        if self.st.close_now {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn studio(&mut self, ui: &mut egui::Ui) {
        let t = self.tokens.clone();
        egui::Panel::top("menu")
            .frame(
                egui::Frame::new()
                    .fill(t.chrome)
                    .inner_margin(egui::Margin::symmetric(6, 2)),
            )
            .show(ui, |ui| {
                self.menu_bar(ui);
            });
        egui::Panel::top("toolbar")
            .frame(
                egui::Frame::new()
                    .fill(t.chrome)
                    .inner_margin(egui::Margin::symmetric(8, 5))
                    .stroke(egui::Stroke::new(1.0, t.chrome_border)),
            )
            .show(ui, |ui| self.toolbar(ui));
        if self.prefs.show_binder {
            egui::Panel::left("binder")
                .default_size(250.0)
                .size_range(170.0..=460.0)
                .frame(egui::Frame::new().fill(t.binder_bg))
                .show(ui, |ui| binder::show(self, ui));
        }
        if self.prefs.show_inspector {
            egui::Panel::right("inspector")
                .default_size(280.0)
                .size_range(220.0..=460.0)
                .frame(
                    egui::Frame::new()
                        .fill(t.inspector_bg)
                        .inner_margin(egui::Margin::same(10)),
                )
                .show(ui, |ui| inspector::show(self, ui));
        }
        egui::CentralPanel::no_frame().show(ui, |ui| editor::show(self, ui));
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            for (menu, items) in MENUS {
                ui.menu_button(*menu, |ui| {
                    for id in *items {
                        match *id {
                            "-" => {
                                ui.separator();
                            }
                            "recent" => {
                                let recent = self.prefs.recent.clone();
                                ui.add_enabled_ui(!recent.is_empty(), |ui| {
                                    ui.menu_button("Open Recent", |ui| {
                                        for p in recent {
                                            let name = p
                                                .file_stem()
                                                .map(|s| s.to_string_lossy().to_string())
                                                .unwrap_or_default();
                                            if ui
                                                .button(name)
                                                .on_hover_text(p.display().to_string())
                                                .clicked()
                                            {
                                                self.queue("ui.open_project", json!({"path": p}));
                                            }
                                        }
                                    });
                                });
                            }
                            id => self.menu_item(ui, id),
                        }
                    }
                });
            }
        });
    }

    fn menu_item(&mut self, ui: &mut egui::Ui, id: &str) {
        let (label, shortcut, enabled, checked) = if let Some(c) = find_command(id) {
            let enabled = self
                .session
                .as_ref()
                .is_some_and(|s| (c.enabled)(s).is_none());
            let checked = self.session.as_ref().map(|s| match id {
                "view.scrivenings" => s.view == GroupView::Scrivenings,
                "view.corkboard" => s.view == GroupView::Corkboard,
                "view.outliner" => s.view == GroupView::Outliner,
                _ => false,
            });
            (c.label, c.shortcut, enabled, checked.unwrap_or(false))
        } else if let Some(c) = UI_COMMANDS.iter().find(|c| c.id == id) {
            let checked = match id {
                "ui.toggle_binder" => self.prefs.show_binder,
                "ui.toggle_inspector" => self.prefs.show_inspector,
                _ => false,
            };
            (c.label, c.shortcut, true, checked)
        } else {
            return;
        };
        let text = if checked {
            format!("✔ {label}")
        } else {
            label.to_string()
        };
        let mut button = egui::Button::new(text);
        if !shortcut.is_empty() {
            button = button.shortcut_text(display_shortcut(shortcut));
        }
        if ui.add_enabled(enabled, button).clicked() {
            self.queue(id, Value::Null);
            ui.close();
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        let t = self.tokens.clone();
        let ink = t.muted;
        let Some(s) = self.session.as_ref() else {
            return;
        };
        let view = s.view;
        let selected_kind = s.project.nodes.get(&s.selected).map(|n| n.kind);
        let title = s.project.title.clone();
        ui.horizontal(|ui| {
            if icons::button(
                ui,
                Icon::Binder,
                "Show or hide the binder (Ctrl+Alt+B)",
                self.prefs.show_binder,
                ink,
            )
            .clicked()
            {
                self.queue("ui.toggle_binder", Value::Null);
            }
            ui.add_space(6.0);
            if icons::button(ui, Icon::Plus, "New text (Ctrl+N)", false, ink).clicked() {
                self.queue("node.add_text", Value::Null);
            }
            if icons::button(ui, Icon::NewFolder, "New folder (Ctrl+Alt+N)", false, ink).clicked() {
                self.queue("node.add_folder", Value::Null);
            }
            if icons::button(ui, Icon::Trash, "Move to trash (Ctrl+Delete)", false, ink).clicked() {
                self.queue("node.trash", Value::Null);
            }
            ui.add_space(12.0);
            // The group views, as one segmented control.
            let is_group = selected_kind == Some(Kind::Folder)
                || self
                    .session
                    .as_ref()
                    .is_some_and(|s| s.group().is_some_and(|g| !g.is_empty()));
            egui::Frame::new()
                .fill(t.chrome_border.gamma_multiply(0.45))
                .corner_radius(6)
                .inner_margin(2)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for (v, icon, cmd, tip) in [
                        (
                            GroupView::Scrivenings,
                            Icon::Scrivenings,
                            "view.scrivenings",
                            "Scrivenings: the texts as one (Ctrl+1)",
                        ),
                        (
                            GroupView::Corkboard,
                            Icon::Corkboard,
                            "view.corkboard",
                            "Corkboard: index cards (Ctrl+2)",
                        ),
                        (
                            GroupView::Outliner,
                            Icon::Outliner,
                            "view.outliner",
                            "Outliner (Ctrl+3)",
                        ),
                    ] {
                        let on = is_group && view == v;
                        if icons::button(ui, icon, tip, on, if on { t.accent } else { ink })
                            .clicked()
                        {
                            self.queue(cmd, Value::Null);
                        }
                    }
                });
            ui.add_space(12.0);
            ui.label(RichText::new(title).color(t.muted).size(13.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icons::button(
                    ui,
                    Icon::Inspector,
                    "Show or hide the inspector (Ctrl+Alt+I)",
                    self.prefs.show_inspector,
                    ink,
                )
                .clicked()
                {
                    self.queue("ui.toggle_inspector", Value::Null);
                }
                if icons::button(
                    ui,
                    Icon::Composition,
                    "Composition mode: write full screen (F11)",
                    false,
                    ink,
                )
                .clicked()
                {
                    self.queue("ui.composition", Value::Null);
                }
                if icons::button(
                    ui,
                    Icon::Compile,
                    "Compile the manuscript (Ctrl+Shift+E)",
                    false,
                    ink,
                )
                .clicked()
                {
                    self.queue("ui.compile", Value::Null);
                }
                if icons::button(
                    ui,
                    Icon::Target,
                    "Project targets (Ctrl+Shift+T)",
                    false,
                    ink,
                )
                .clicked()
                {
                    self.queue("ui.targets", Value::Null);
                }
                ui.add_space(8.0);
                self.search_field(ui);
            });
        });
    }

    fn search_field(&mut self, ui: &mut egui::Ui) {
        let t = self.tokens.clone();
        let resp = egui::Frame::new()
            .fill(t.paper)
            .corner_radius(6)
            .stroke(egui::Stroke::new(1.0, t.chrome_border))
            .inner_margin(egui::Margin::symmetric(6, 2))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    icons::inline(ui, Icon::Search, t.faint, 14.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.st.search)
                            .hint_text("Search project")
                            .frame(egui::Frame::NONE)
                            .desired_width(170.0),
                    )
                })
                .inner
            });
        let r = resp.inner;
        if self.st.focus_search {
            r.request_focus();
            self.st.focus_search = false;
        }
        if r.changed() {
            if self.st.search.trim().is_empty() {
                self.st.results = None;
            } else if let Some(s) = self.session.as_mut() {
                self.st.results = s
                    .execute("search.find", &json!({"query": self.st.search}))
                    .ok()
                    .and_then(|v| v.as_array().cloned());
            }
        }
        if r.has_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
            self.st.search.clear();
            self.st.results = None;
        }
    }

    fn toasts(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        self.st.toasts.retain(|t| {
            now.duration_since(t.at) < Duration::from_secs(if t.error { 6 } else { 3 })
        });
        if self.st.toasts.is_empty() {
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(250));
        let tokens = self.tokens.clone();
        egui::Area::new(egui::Id::new("toasts"))
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-16.0, -36.0))
            .show(ctx, |ui| {
                for t in &self.st.toasts {
                    let fill = if t.error {
                        tokens.danger
                    } else {
                        Color32::from_rgb(0x33, 0x33, 0x36)
                    };
                    egui::Frame::new()
                        .fill(fill)
                        .corner_radius(6)
                        .inner_margin(egui::Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_max_width(380.0);
                            ui.label(RichText::new(&t.text).color(Color32::WHITE));
                        });
                    ui.add_space(4.0);
                }
            });
    }

    /// Saves preferences.
    fn persist(&self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, "prefs", &self.prefs);
    }

    pub fn load_prefs(storage: Option<&dyn eframe::Storage>) -> Prefs {
        storage
            .and_then(|s| eframe::get_value(s, "prefs"))
            .unwrap_or_default()
    }
}

impl eframe::App for SchreiberApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        SchreiberApp::logic(self, ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        SchreiberApp::ui(self, ui);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.save_now();
        self.persist(storage);
    }
}

fn default_folder() -> String {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_default();
    let docs = home.join("Documents");
    if docs.is_dir() { docs } else { home }
        .display()
        .to_string()
}

/// `Mod+Shift+E` → the egui shortcut.
pub fn parse_shortcut(s: &str) -> Option<KeyboardShortcut> {
    let mut mods = Modifiers::NONE;
    let mut key = None;
    for part in s.split('+') {
        match part {
            "Mod" => mods |= Modifiers::COMMAND,
            "Shift" => mods |= Modifiers::SHIFT,
            "Alt" => mods |= Modifiers::ALT,
            "" => key = Key::from_name("Plus"),
            k => key = Key::from_name(k),
        }
    }
    Some(KeyboardShortcut::new(mods, key?))
}

/// `Mod+Shift+E` as this platform writes it.
pub fn display_shortcut(s: &str) -> String {
    let m = if cfg!(target_os = "macos") {
        "⌘"
    } else {
        "Ctrl"
    };
    s.replace("Mod", m)
}

/// Words with thousands separators: 12,345.
pub(crate) fn thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// One line of text, cut with … when it doesn't fit `width`.
pub(crate) fn elided(
    ui: &egui::Ui,
    text: &str,
    font: egui::FontId,
    color: Color32,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::single_section(
        text.to_string(),
        egui::TextFormat::simple(font, color),
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(10.0));
    ui.fonts_mut(|f| f.layout_job(job))
}

/// A thin progress bar in the theme's colours.
pub(crate) fn progress_bar(ui: &mut egui::Ui, t: &Tokens, fraction: f32, width: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 6.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 3, t.chrome_border);
    let f = fraction.clamp(0.0, 1.0);
    let mut done = rect;
    done.set_width(rect.width() * f);
    ui.painter().rect_filled(
        done,
        3,
        if fraction >= 1.0 {
            t.progress_done
        } else {
            t.progress
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shortcut_parses_and_none_is_taken_twice() {
        let mut seen = std::collections::HashMap::new();
        let all = commands()
            .iter()
            .map(|c| (c.id, c.shortcut))
            .chain(UI_COMMANDS.iter().map(|c| (c.id, c.shortcut)));
        for (id, key) in all.filter(|(_, k)| !k.is_empty()) {
            let sc = parse_shortcut(key).unwrap_or_else(|| panic!("{id}: {key}"));
            if let Some(other) = seen.insert(format!("{sc:?}"), id) {
                panic!("{id} and {other} share {key}");
            }
        }
    }

    #[test]
    fn every_menu_item_is_a_command() {
        for (_, items) in MENUS {
            for id in *items {
                if *id == "-" || *id == "recent" {
                    continue;
                }
                assert!(
                    find_command(id).is_some() || UI_COMMANDS.iter().any(|c| c.id == *id),
                    "{id}"
                );
            }
        }
    }

    /// Every view draws, and commands from the window reach the project.
    #[test]
    fn every_view_draws_and_commands_apply() {
        let app = SchreiberApp::new(
            Some(Session::sample()),
            Prefs {
                theme: ThemeChoice::Light,
                ..Prefs::default()
            },
        );
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(1280.0, 800.0))
            .build_ui_state(
                |ui, app: &mut SchreiberApp| {
                    let ctx = ui.ctx().clone();
                    app.logic(&ctx);
                    app.ui(ui);
                },
                app,
            );
        h.run_steps(3);
        let draft = h.state().session.as_ref().unwrap().project.draft;
        let steps: &[(&str, Value)] = &[
            ("binder.select", json!({"id": draft})),
            ("view.corkboard", Value::Null),
            ("view.outliner", Value::Null),
            ("view.scrivenings", Value::Null),
            ("ui.composition", Value::Null),
            ("ui.composition", Value::Null),
            ("ui.compile", Value::Null),
            ("ui.targets", Value::Null),
            ("ui.properties", Value::Null),
            ("node.add_text", json!({"title": "From the window"})),
            ("ui.theme", Value::Null),
            ("ui.close_project", Value::Null),
        ];
        let before = h.state().session.as_ref().unwrap().project.nodes.len();
        for (id, params) in steps {
            if *id == "ui.close_project" {
                let after = h.state().session.as_ref().unwrap().project.nodes.len();
                assert!(after > before, "the new text is in the project");
            }
            let ctx = h.ctx.clone();
            h.state_mut()
                .run_command(&ctx, id, params)
                .unwrap_or_else(|e| panic!("{id}: {e}"));
            h.run_steps(3);
        }
        assert!(
            h.state().session.is_none(),
            "closing shows the start screen"
        );
    }

    #[test]
    fn thousands_separators() {
        assert_eq!(thousands(1234567), "1,234,567");
        assert_eq!(thousands(999), "999");
    }
}
