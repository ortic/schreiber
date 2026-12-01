//! The command registry.

use std::path::PathBuf;

use chrono::NaiveDate;
use schreiber_core::compile::{self, Format};
use schreiber_core::sample::{self, Template};
use schreiber_core::{Kind, NodeId, Project, store, text};
use serde_json::{Map, Value, json};

use crate::{CmdResult, GroupView, Session};

/// One thing the app can do.
pub struct CommandSpec {
    pub id: &'static str,
    pub label: &'static str,
    /// The menu it's in: `File`, `Edit`, `Documents`, `View`, `Project`.
    pub location: &'static str,
    /// A portable shortcut (`Mod+S`, `Mod+Shift+E`, `F11`); `Mod` is Ctrl,
    /// or ⌘ on macOS.
    pub shortcut: &'static str,
    /// The parameters, for agents (`{"id"?: number, "title": string}`).
    pub params: &'static str,
    /// Changes the project.
    pub mutates: bool,
    /// Edit › Undo can take it back.
    pub undoable: bool,
    /// Its shortcut works while text is being typed; binder moves on
    /// arrow keys don't, the arrows move the text cursor then.
    pub while_typing: bool,
    /// `None` = enabled; `Some(reason)` = disabled.
    pub enabled: fn(&Session) -> Option<&'static str>,
    pub run: fn(&mut Session, &Value) -> CmdResult,
}

fn always(_: &Session) -> Option<&'static str> {
    None
}

impl CommandSpec {
    const fn new(
        id: &'static str,
        label: &'static str,
        location: &'static str,
        run: fn(&mut Session, &Value) -> CmdResult,
    ) -> Self {
        CommandSpec {
            id,
            label,
            location,
            shortcut: "",
            params: "{}",
            mutates: true,
            undoable: true,
            while_typing: true,
            enabled: always,
            run,
        }
    }
    const fn key(mut self, s: &'static str) -> Self {
        self.shortcut = s;
        self
    }
    const fn params(mut self, p: &'static str) -> Self {
        self.params = p;
        self
    }
    /// Reads only.
    const fn read(mut self) -> Self {
        self.mutates = false;
        self.undoable = false;
        self
    }
    /// Changes the project but isn't undone (view state, snapshots).
    const fn no_undo(mut self) -> Self {
        self.undoable = false;
        self
    }
    const fn not_while_typing(mut self) -> Self {
        self.while_typing = false;
        self
    }
    const fn when(mut self, f: fn(&Session) -> Option<&'static str>) -> Self {
        self.enabled = f;
        self
    }
}

pub fn commands() -> &'static [CommandSpec] {
    COMMANDS
}

pub fn find_command(id: &str) -> Option<&'static CommandSpec> {
    COMMANDS.iter().find(|c| c.id == id)
}

static COMMANDS: &[CommandSpec] = &[
    // File
    CommandSpec::new("project.new", "New Project", "File", project_new)
        .params(r#"{"path": string, "title"?: string, "template"?: "blank"|"novel"|"short-story"|"non-fiction"}"#)
        .read(),
    CommandSpec::new("project.open", "Open Project", "File", project_open)
        .params(r#"{"path": string}"#)
        .read(),
    CommandSpec::new("project.save", "Save", "File", project_save)
        .key("Mod+S")
        .read()
        .when(has_path),
    CommandSpec::new("project.save_as", "Save As", "File", project_save_as)
        .params(r#"{"path": string}"#)
        .read(),
    CommandSpec::new("compile.export", "Compile", "File", compile_export)
        .params(r#"{"path": string, "format"?: "markdown"|"html"|"text"}"#)
        .read(),
    CommandSpec::new("compile.preview", "Compile Preview", "File", compile_preview)
        .params(r#"{"format"?: "markdown"|"html"|"text"}"#)
        .read(),
    CommandSpec::new("compile.set_options", "Compile Options", "File", compile_set_options)
        .params(r#"{"format"?: string, "title_page"?: bool, "folder_titles"?: bool, "document_titles"?: bool, "separator"?: string}"#)
        .no_undo(),
    // Edit
    CommandSpec::new("edit.undo", "Undo Binder Change", "Edit", undo)
        .key("Mod+Z")
        .not_while_typing()
        .read()
        .when(can_undo),
    CommandSpec::new("edit.redo", "Redo Binder Change", "Edit", redo)
        .key("Mod+Shift+Z")
        .not_while_typing()
        .read()
        .when(can_redo),
    // Documents
    CommandSpec::new("node.add_text", "New Text", "Documents", add_text)
        .key("Mod+N")
        .params(r#"{"title"?: string, "parent"?: id, "after"?: id, "index"?: number}"#),
    CommandSpec::new("node.add_folder", "New Folder", "Documents", add_folder)
        .key("Mod+Alt+N")
        .params(r#"{"title"?: string, "parent"?: id, "after"?: id, "index"?: number}"#),
    CommandSpec::new("node.rename", "Rename", "Documents", rename)
        .params(r#"{"id"?: id, "title": string}"#),
    CommandSpec::new("node.set", "Edit Metadata", "Documents", set_meta)
        .params(r#"{"id"?: id, "title"?: string, "synopsis"?: string, "notes"?: string, "label"?: number|null, "status"?: number|null, "include"?: bool, "target"?: number, "keywords"?: [string], "kind"?: "folder"|"text"}"#),
    CommandSpec::new("node.duplicate", "Duplicate", "Documents", duplicate)
        .key("Mod+D")
        .params(r#"{"id"?: id}"#)
        .when(not_root),
    CommandSpec::new("node.trash", "Move to Trash", "Documents", trash)
        .key("Mod+Delete")
        .params(r#"{"id"?: id}"#)
        .when(not_root),
    CommandSpec::new("node.empty_trash", "Empty Trash", "Documents", empty_trash)
        .when(trash_not_empty),
    CommandSpec::new("node.move_up", "Move Up", "Documents", move_up)
        .key("Mod+Up")
        .params(r#"{"id"?: id}"#)
        .not_while_typing()
        .when(not_root),
    CommandSpec::new("node.move_down", "Move Down", "Documents", move_down)
        .key("Mod+Down")
        .params(r#"{"id"?: id}"#)
        .not_while_typing()
        .when(not_root),
    CommandSpec::new("node.indent", "Move In", "Documents", indent)
        .key("Mod+Right")
        .params(r#"{"id"?: id}"#)
        .not_while_typing()
        .when(not_root),
    CommandSpec::new("node.outdent", "Move Out", "Documents", outdent)
        .key("Mod+Left")
        .params(r#"{"id"?: id}"#)
        .not_while_typing()
        .when(not_root),
    CommandSpec::new("node.move", "Move To", "Documents", move_to)
        .params(r#"{"id": id, "parent": id, "index"?: number}"#),
    CommandSpec::new("node.split", "Split at Cursor", "Documents", split)
        .key("Mod+K")
        .params(r#"{"id"?: id, "at": number (character offset)}"#)
        .when(not_root),
    CommandSpec::new("node.merge", "Merge", "Documents", merge)
        .params(r#"{"ids": [id]}"#),
    CommandSpec::new("doc.read", "Read Document", "Documents", doc_read)
        .params(r#"{"id"?: id}"#)
        .read(),
    CommandSpec::new("doc.set_text", "Replace Text", "Documents", doc_set_text)
        .params(r#"{"id"?: id, "text": string}"#),
    CommandSpec::new("doc.append", "Append Text", "Documents", doc_append)
        .params(r#"{"id"?: id, "text": string}"#),
    CommandSpec::new("snapshot.take", "Take Snapshot", "Documents", snapshot_take)
        .key("Mod+5")
        .params(r#"{"id"?: id, "title"?: string}"#)
        .no_undo(),
    CommandSpec::new("snapshot.list", "List Snapshots", "Documents", snapshot_list)
        .params(r#"{"id"?: id}"#)
        .read(),
    CommandSpec::new("snapshot.restore", "Restore Snapshot", "Documents", snapshot_restore)
        .params(r#"{"id"?: id, "index": number}"#),
    CommandSpec::new("snapshot.delete", "Delete Snapshot", "Documents", snapshot_delete)
        .params(r#"{"id"?: id, "index": number}"#)
        .no_undo(),
    // View
    CommandSpec::new("view.scrivenings", "Scrivenings", "View", view_scrivenings)
        .key("Mod+1")
        .read(),
    CommandSpec::new("view.corkboard", "Corkboard", "View", view_corkboard)
        .key("Mod+2")
        .read(),
    CommandSpec::new("view.outliner", "Outliner", "View", view_outliner)
        .key("Mod+3")
        .read(),
    CommandSpec::new("binder.select", "Select", "View", select)
        .params(r#"{"id": id}"#)
        .read(),
    CommandSpec::new("binder.expand", "Expand or Collapse", "View", expand)
        .params(r#"{"id"?: id, "expanded"?: bool}"#)
        .no_undo(),
    CommandSpec::new("binder.tree", "Binder", "View", tree).read(),
    // Project
    CommandSpec::new("project.info", "Project Statistics", "Project", info).read(),
    CommandSpec::new("project.set_meta", "Project Properties", "Project", set_project_meta)
        .params(r#"{"title"?: string, "author"?: string}"#),
    CommandSpec::new("targets.get", "Targets", "Project", targets_get).read(),
    CommandSpec::new("targets.set", "Set Targets", "Project", targets_set)
        .params(r#"{"manuscript"?: number, "session"?: number, "deadline"?: "YYYY-MM-DD"|null}"#)
        .no_undo(),
    CommandSpec::new("search.find", "Find in Project", "Project", find)
        .params(r#"{"query": string}"#)
        .read(),
];

// Enabled checks.

fn has_path(s: &Session) -> Option<&'static str> {
    s.path
        .is_none()
        .then_some("the project isn't saved in a folder yet")
}

fn can_undo(s: &Session) -> Option<&'static str> {
    (!s.can_undo()).then_some("nothing to undo")
}

fn can_redo(s: &Session) -> Option<&'static str> {
    (!s.can_redo()).then_some("nothing to redo")
}

fn not_root(s: &Session) -> Option<&'static str> {
    s.project
        .is_root(s.selected)
        .then_some("the binder's top folders stay where they are")
}

fn trash_not_empty(s: &Session) -> Option<&'static str> {
    s.project.nodes[&s.project.trash]
        .children
        .is_empty()
        .then_some("the trash is empty")
}

// Parameters.

fn str_param<'a>(p: &'a Value, key: &str) -> Option<&'a str> {
    p.get(key).and_then(Value::as_str)
}

fn need_str<'a>(p: &'a Value, key: &str) -> Result<&'a str, String> {
    str_param(p, key).ok_or_else(|| format!("“{key}” (a string) is missing"))
}

fn opt_id(s: &Session, p: &Value, key: &str) -> Result<Option<NodeId>, String> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => {
            let id = NodeId(
                v.as_u64()
                    .ok_or_else(|| format!("“{key}” is not an item id"))?,
            );
            s.project.node(id).map_err(|e| e.to_string())?;
            Ok(Some(id))
        }
    }
}

/// `id`, or the selection.
fn target(s: &Session, p: &Value) -> Result<NodeId, String> {
    Ok(opt_id(s, p, "id")?.unwrap_or(s.selected))
}

fn need_usize(p: &Value, key: &str) -> Result<usize, String> {
    p.get(key)
        .and_then(Value::as_u64)
        .map(|v| v as usize)
        .ok_or_else(|| format!("“{key}” (a number) is missing"))
}

fn e(err: schreiber_core::Error) -> String {
    err.to_string()
}

fn path_param(p: &Value) -> Result<PathBuf, String> {
    Ok(PathBuf::from(need_str(p, "path")?))
}

// File.

fn project_new(s: &mut Session, p: &Value) -> CmdResult {
    let dir = store::project_path(&path_param(p)?);
    if dir.exists() {
        return Err(format!("{} exists already", dir.display()));
    }
    let title = str_param(p, "title")
        .map(String::from)
        .or_else(|| dir.file_stem().and_then(|n| n.to_str()).map(String::from))
        .unwrap_or_else(|| "Untitled".into());
    let template = match str_param(p, "template") {
        Some(t) => Template::parse(t).ok_or_else(|| format!("no template “{t}”"))?,
        None => Template::Blank,
    };
    let project = sample::from_template(template, &title);
    store::save(&project, &dir).map_err(e)?;
    *s = Session::new(project, Some(dir.clone()));
    Ok(json!({"path": dir}))
}

fn project_open(s: &mut Session, p: &Value) -> CmdResult {
    let dir = path_param(p)?;
    *s = Session::open(&dir)?;
    Ok(json!({"path": dir, "title": s.project.title}))
}

fn project_save(s: &mut Session, _: &Value) -> CmdResult {
    s.save()?;
    Ok(json!({"path": s.path}))
}

fn project_save_as(s: &mut Session, p: &Value) -> CmdResult {
    let dir = store::project_path(&path_param(p)?);
    let ours = s.path.as_ref() == Some(&dir);
    if !ours && dir.exists() {
        return Err(format!("{} exists already", dir.display()));
    }
    let old = s.path.replace(dir.clone());
    if let Err(err) = s.save() {
        s.path = old;
        return Err(err);
    }
    Ok(json!({"path": dir}))
}

fn compile_options(s: &Session, p: &Value) -> Result<compile::Options, String> {
    let mut o = s.project.compile.clone();
    if let Some(f) = str_param(p, "format") {
        o.format = Format::parse(f).ok_or_else(|| format!("no format “{f}”"))?;
    }
    if let Some(v) = p.get("title_page").and_then(Value::as_bool) {
        o.title_page = v;
    }
    if let Some(v) = p.get("folder_titles").and_then(Value::as_bool) {
        o.folder_titles = v;
    }
    if let Some(v) = p.get("document_titles").and_then(Value::as_bool) {
        o.document_titles = v;
    }
    if let Some(v) = str_param(p, "separator") {
        o.separator = v.to_string();
    }
    Ok(o)
}

fn compile_preview(s: &mut Session, p: &Value) -> CmdResult {
    let o = compile_options(s, p)?;
    let out = compile::compile(&s.project, &o);
    Ok(json!({"format": o.format, "text": out, "words": s.project.manuscript_words()}))
}

fn compile_set_options(s: &mut Session, p: &Value) -> CmdResult {
    s.project.compile = compile_options(s, p)?;
    Ok(serde_json::to_value(&s.project.compile).unwrap_or_default())
}

fn compile_export(s: &mut Session, p: &Value) -> CmdResult {
    let o = compile_options(s, p)?;
    let mut path = path_param(p)?;
    if path.extension().is_none() {
        path.set_extension(o.format.extension());
    }
    let out = compile::compile(&s.project, &o);
    std::fs::write(&path, out).map_err(|err| format!("{}: {err}", path.display()))?;
    Ok(json!({"path": path, "format": o.format, "words": s.project.manuscript_words()}))
}

// Edit.

fn undo(s: &mut Session, _: &Value) -> CmdResult {
    let (project, selected) = s.undo.pop().ok_or("nothing to undo")?;
    let now = std::mem::replace(&mut s.project, project);
    s.redo.push((now, s.selected));
    s.selected = selected;
    s.changed();
    Ok(Value::Null)
}

fn redo(s: &mut Session, _: &Value) -> CmdResult {
    let (project, selected) = s.redo.pop().ok_or("nothing to redo")?;
    let now = std::mem::replace(&mut s.project, project);
    s.undo.push((now, s.selected));
    s.selected = selected;
    s.changed();
    Ok(Value::Null)
}

// Documents.

fn add(s: &mut Session, p: &Value, kind: Kind) -> CmdResult {
    let default_title = match kind {
        Kind::Folder => "New Folder",
        Kind::Text => "Untitled",
    };
    let title = str_param(p, "title").unwrap_or(default_title);
    let index = p.get("index").and_then(Value::as_u64).map(|i| i as usize);
    let id = if let Some(parent) = opt_id(s, p, "parent")? {
        s.project.add(parent, index, kind, title)
    } else if let Some(after) = opt_id(s, p, "after")? {
        s.project.add_after(after, kind, title)
    } else {
        // Into a folder that's selected, else after the selection.
        let sel = s.selected;
        if s.project.nodes[&sel].kind == Kind::Folder {
            s.project.add(sel, None, kind, title)
        } else {
            s.project.add_after(sel, kind, title)
        }
    }
    .map_err(e)?;
    s.selected = id;
    Ok(json!({"id": id}))
}

fn add_text(s: &mut Session, p: &Value) -> CmdResult {
    add(s, p, Kind::Text)
}

fn add_folder(s: &mut Session, p: &Value) -> CmdResult {
    add(s, p, Kind::Folder)
}

fn rename(s: &mut Session, p: &Value) -> CmdResult {
    let id = target(s, p)?;
    let title = need_str(p, "title")?.trim();
    if title.is_empty() {
        return Err("a title can't be empty".into());
    }
    s.project.node_mut(id).map_err(e)?.title = title.to_string();
    s.project.touch(id);
    Ok(Value::Null)
}

fn set_meta(s: &mut Session, p: &Value) -> CmdResult {
    let id = target(s, p)?;
    let labels = s.project.labels.len();
    let statuses = s.project.statuses.len();
    let n = s.project.node_mut(id).map_err(e)?;
    let index = |key: &str, max: usize| -> Result<Option<Option<usize>>, String> {
        match p.get(key) {
            None => Ok(None),
            Some(Value::Null) => Ok(Some(None)),
            Some(v) => match v.as_u64() {
                Some(i) if (i as usize) < max => Ok(Some(Some(i as usize))),
                _ => Err(format!("“{key}” must be below {max} or null")),
            },
        }
    };
    let label = index("label", labels)?;
    let status = index("status", statuses)?;
    if let Some(t) = str_param(p, "title") {
        if t.trim().is_empty() {
            return Err("a title can't be empty".into());
        }
        n.title = t.trim().to_string();
    }
    if let Some(v) = str_param(p, "synopsis") {
        n.synopsis = v.to_string();
    }
    if let Some(v) = str_param(p, "notes") {
        n.notes = v.to_string();
    }
    if let Some(l) = label {
        n.label = l;
    }
    if let Some(st) = status {
        n.status = st;
    }
    if let Some(v) = p.get("include").and_then(Value::as_bool) {
        n.include_in_compile = v;
    }
    if let Some(v) = p.get("target").and_then(Value::as_u64) {
        n.target_words = v.min(u32::MAX as u64) as u32;
    }
    if let Some(k) = p.get("keywords").and_then(Value::as_array) {
        n.keywords = k
            .iter()
            .filter_map(Value::as_str)
            .map(|k| k.trim().to_string())
            .filter(|k| !k.is_empty())
            .collect();
    }
    match str_param(p, "kind") {
        Some("folder") => n.kind = Kind::Folder,
        Some("text") => n.kind = Kind::Text,
        Some(k) => return Err(format!("no kind “{k}”")),
        None => {}
    }
    s.project.touch(id);
    Ok(node_json(&s.project, id))
}

fn duplicate(s: &mut Session, p: &Value) -> CmdResult {
    let id = target(s, p)?;
    let copy = s.project.duplicate(id).map_err(e)?;
    s.selected = copy;
    Ok(json!({"id": copy}))
}

fn trash(s: &mut Session, p: &Value) -> CmdResult {
    let id = target(s, p)?;
    if s.project.is_root(id) {
        return Err("the binder's top folders stay where they are".into());
    }
    // Select what was above it, as the binder does.
    let parent = s.project.parent_of(id);
    let above = s.project.index_in_parent(id).and_then(|i| {
        let p = parent?;
        i.checked_sub(1).map(|j| s.project.nodes[&p].children[j])
    });
    s.project.trash(id).map_err(e)?;
    if s.selected == id || s.project.is_in_trash(s.selected) {
        s.selected = above.or(parent).unwrap_or(s.project.draft);
    }
    Ok(Value::Null)
}

fn empty_trash(s: &mut Session, _: &Value) -> CmdResult {
    let n = s.project.empty_trash();
    Ok(json!({"deleted": n}))
}

fn move_up(s: &mut Session, p: &Value) -> CmdResult {
    let id = target(s, p)?;
    s.project.shift(id, -1).map_err(e)?;
    Ok(Value::Null)
}

fn move_down(s: &mut Session, p: &Value) -> CmdResult {
    let id = target(s, p)?;
    s.project.shift(id, 1).map_err(e)?;
    Ok(Value::Null)
}

fn indent(s: &mut Session, p: &Value) -> CmdResult {
    let id = target(s, p)?;
    s.project.indent(id).map_err(e)?;
    Ok(Value::Null)
}

fn outdent(s: &mut Session, p: &Value) -> CmdResult {
    let id = target(s, p)?;
    s.project.outdent(id).map_err(e)?;
    Ok(Value::Null)
}

fn move_to(s: &mut Session, p: &Value) -> CmdResult {
    let id = opt_id(s, p, "id")?.ok_or("“id” is missing")?;
    let parent = opt_id(s, p, "parent")?.ok_or("“parent” is missing")?;
    let index = p
        .get("index")
        .and_then(Value::as_u64)
        .map(|i| i as usize)
        .unwrap_or(usize::MAX);
    s.project.move_node(id, parent, index).map_err(e)?;
    Ok(Value::Null)
}

fn split(s: &mut Session, p: &Value) -> CmdResult {
    let id = target(s, p)?;
    let at = need_usize(p, "at")?;
    let new = s.project.split(id, at).map_err(e)?;
    s.selected = new;
    Ok(json!({"id": new}))
}

fn merge(s: &mut Session, p: &Value) -> CmdResult {
    let ids = p
        .get("ids")
        .and_then(Value::as_array)
        .ok_or("“ids” (a list of item ids) is missing")?
        .iter()
        .map(|v| {
            v.as_u64()
                .map(NodeId)
                .ok_or("“ids” holds a value that isn't an id")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let id = s.project.merge(&ids).map_err(e)?;
    s.selected = id;
    Ok(json!({"id": id}))
}

fn doc_read(s: &mut Session, p: &Value) -> CmdResult {
    let id = target(s, p)?;
    let mut v = node_json(&s.project, id);
    v["text"] = json!(s.project.nodes[&id].text);
    Ok(v)
}

fn doc_set_text(s: &mut Session, p: &Value) -> CmdResult {
    let id = target(s, p)?;
    let t = need_str(p, "text")?.to_string();
    let n = s.project.node_mut(id).map_err(e)?;
    n.text = t;
    s.project.touch(id);
    Ok(json!({"words": s.project.nodes[&id].words()}))
}

fn doc_append(s: &mut Session, p: &Value) -> CmdResult {
    let id = target(s, p)?;
    let t = need_str(p, "text")?;
    let n = s.project.node_mut(id).map_err(e)?;
    if !n.text.is_empty() && !n.text.ends_with('\n') {
        n.text.push_str("\n\n");
    }
    n.text.push_str(t);
    s.project.touch(id);
    Ok(json!({"words": s.project.nodes[&id].words()}))
}

fn snapshot_take(s: &mut Session, p: &Value) -> CmdResult {
    let id = target(s, p)?;
    let title = str_param(p, "title")
        .map(String::from)
        .unwrap_or_else(|| chrono::Local::now().format("%d %b %Y, %H:%M").to_string());
    let i = s.project.take_snapshot(id, &title).map_err(e)?;
    Ok(json!({"index": i}))
}

fn snapshot_list(s: &mut Session, p: &Value) -> CmdResult {
    let id = target(s, p)?;
    let n = s.project.node(id).map_err(e)?;
    Ok(Value::Array(
        n.snapshots
            .iter()
            .enumerate()
            .map(|(i, sn)| {
                json!({"index": i, "title": sn.title, "taken": sn.taken,
                       "words": text::word_count(&sn.text)})
            })
            .collect(),
    ))
}

fn snapshot_restore(s: &mut Session, p: &Value) -> CmdResult {
    let id = target(s, p)?;
    s.project
        .restore_snapshot(id, need_usize(p, "index")?)
        .map_err(e)?;
    Ok(Value::Null)
}

fn snapshot_delete(s: &mut Session, p: &Value) -> CmdResult {
    let id = target(s, p)?;
    s.project
        .delete_snapshot(id, need_usize(p, "index")?)
        .map_err(e)?;
    Ok(Value::Null)
}

// View.

fn set_view(s: &mut Session, v: GroupView) -> CmdResult {
    s.view = v;
    Ok(json!({"view": v}))
}

fn view_scrivenings(s: &mut Session, _: &Value) -> CmdResult {
    set_view(s, GroupView::Scrivenings)
}

fn view_corkboard(s: &mut Session, _: &Value) -> CmdResult {
    set_view(s, GroupView::Corkboard)
}

fn view_outliner(s: &mut Session, _: &Value) -> CmdResult {
    set_view(s, GroupView::Outliner)
}

fn select(s: &mut Session, p: &Value) -> CmdResult {
    let id = opt_id(s, p, "id")?.ok_or("“id” is missing")?;
    s.selected = id;
    Ok(node_json(&s.project, id))
}

fn expand(s: &mut Session, p: &Value) -> CmdResult {
    let id = target(s, p)?;
    let n = s.project.node_mut(id).map_err(e)?;
    n.expanded = p
        .get("expanded")
        .and_then(Value::as_bool)
        .unwrap_or(!n.expanded);
    Ok(json!({"expanded": n.expanded}))
}

fn tree(s: &mut Session, _: &Value) -> CmdResult {
    fn walk(p: &Project, id: NodeId) -> Value {
        let mut v = node_json(p, id);
        v["children"] = Value::Array(p.nodes[&id].children.iter().map(|c| walk(p, *c)).collect());
        v
    }
    Ok(json!({
        "selected": s.selected,
        "roots": s.project.roots.iter().map(|r| walk(&s.project, *r)).collect::<Vec<_>>(),
    }))
}

/// An item's metadata, for agents.
pub(crate) fn node_json(p: &Project, id: NodeId) -> Value {
    let n = &p.nodes[&id];
    let mut m = Map::new();
    m.insert("id".into(), json!(id));
    m.insert("title".into(), json!(n.title));
    m.insert("kind".into(), json!(n.kind));
    m.insert("words".into(), json!(n.words()));
    if !n.synopsis.is_empty() {
        m.insert("synopsis".into(), json!(n.synopsis));
    }
    if let Some(l) = n.label {
        m.insert("label".into(), json!(p.labels[l].name));
    }
    if let Some(st) = n.status {
        m.insert("status".into(), json!(p.statuses[st]));
    }
    if !n.keywords.is_empty() {
        m.insert("keywords".into(), json!(n.keywords));
    }
    if !n.include_in_compile {
        m.insert("include".into(), json!(false));
    }
    if n.target_words > 0 {
        m.insert("target".into(), json!(n.target_words));
    }
    if !n.snapshots.is_empty() {
        m.insert("snapshots".into(), json!(n.snapshots.len()));
    }
    Value::Object(m)
}

// Project.

fn info(s: &mut Session, _: &Value) -> CmdResult {
    let p = &s.project;
    let texts = p.nodes.values().filter(|n| n.kind == Kind::Text).count();
    let manuscript = p.manuscript_words();
    let all: usize = p.nodes.values().map(|n| n.words()).sum();
    let chars: usize = p
        .compile_order()
        .iter()
        .map(|(id, _)| text::char_count(&p.nodes[id].text))
        .sum();
    Ok(json!({
        "title": p.title,
        "author": p.author,
        "path": s.path,
        "manuscript_words": manuscript,
        "manuscript_characters": chars,
        "all_words": all,
        "documents": texts,
        "items": p.nodes.len(),
        // About 250 words a printed page.
        "pages": manuscript.div_ceil(250),
        "labels": p.labels.iter().map(|l| &l.name).collect::<Vec<_>>(),
        "statuses": p.statuses,
        "saved": !s.dirty,
    }))
}

fn set_project_meta(s: &mut Session, p: &Value) -> CmdResult {
    if let Some(t) = str_param(p, "title") {
        if t.trim().is_empty() {
            return Err("a title can't be empty".into());
        }
        s.project.title = t.trim().to_string();
    }
    if let Some(a) = str_param(p, "author") {
        s.project.author = a.trim().to_string();
    }
    Ok(Value::Null)
}

fn targets_get(s: &mut Session, _: &Value) -> CmdResult {
    let session = s.session_words();
    let t = &s.project.targets;
    let days_left = t
        .deadline
        .map(|d| (d - chrono::Local::now().date_naive()).num_days());
    Ok(json!({
        "manuscript_words": s.project.manuscript_words(),
        "manuscript_target": t.manuscript_words,
        "session_words": session,
        "session_target": t.session_words,
        "deadline": t.deadline,
        "days_left": days_left,
    }))
}

fn targets_set(s: &mut Session, p: &Value) -> CmdResult {
    let t = &mut s.project.targets;
    if let Some(v) = p.get("manuscript").and_then(Value::as_u64) {
        t.manuscript_words = v.min(u32::MAX as u64) as u32;
    }
    if let Some(v) = p.get("session").and_then(Value::as_u64) {
        t.session_words = v.min(u32::MAX as u64) as u32;
    }
    match p.get("deadline") {
        Some(Value::Null) => t.deadline = None,
        Some(Value::String(d)) => {
            t.deadline = Some(
                NaiveDate::parse_from_str(d, "%Y-%m-%d")
                    .map_err(|_| format!("“{d}” isn't a date like 2027-03-31"))?,
            );
        }
        _ => {}
    }
    Ok(serde_json::to_value(&s.project.targets).unwrap_or_default())
}

fn find(s: &mut Session, p: &Value) -> CmdResult {
    let q = need_str(p, "query")?;
    let hits = s.project.find(q);
    Ok(Value::Array(
        hits.iter()
            .map(|h| {
                json!({"id": h.id, "title": s.project.nodes[&h.id].title,
                       "field": h.field, "excerpt": h.excerpt})
            })
            .collect(),
    ))
}
