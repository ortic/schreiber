//! The engine: one open project and everything that can be done to it.
//!
//! Every action is a [`CommandSpec`] in the registry ([`commands`]), with an
//! id, a label, its menu, a portable shortcut and a description of its
//! parameters. The desktop app's menus, toolbar and shortcuts, the command
//! line (`schreiber-cli run`) and the MCP server all run the same commands,
//! so whatever a panel does an agent can do too.

mod cmd;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use chrono::{Local, NaiveDate};
use schreiber_core::{NodeId, Project, sample, store};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use cmd::{CommandSpec, commands, find_command};

/// The result of a command: data for the caller, or why it failed.
pub type CmdResult = Result<Value, String>;

/// How a folder (or a document with children) shows in the editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum GroupView {
    /// The texts one after another, all editable.
    Scrivenings,
    /// Index cards with titles and synopses.
    #[default]
    Corkboard,
    /// A table of titles, synopses and metadata.
    Outliner,
}

/// Structure changes kept for undo.
const UNDO_DEPTH: usize = 100;

/// After the last change, how long an open project waits before it saves.
pub const AUTOSAVE_AFTER: Duration = Duration::from_secs(2);

pub struct Session {
    pub project: Project,
    /// The project folder; `None` until it's saved somewhere.
    pub path: Option<PathBuf>,
    /// The binder selection, what the editor shows.
    pub selected: NodeId,
    pub view: GroupView,
    /// Unsaved changes.
    pub dirty: bool,
    /// Counts changes, so views can tell their copy is stale.
    pub revision: u64,
    pub last_change: Option<Instant>,
    undo: Vec<(Project, NodeId)>,
    redo: Vec<(Project, NodeId)>,
    /// Manuscript words when today's session began.
    session_start: usize,
    session_date: NaiveDate,
}

impl Session {
    pub fn new(project: Project, path: Option<PathBuf>) -> Self {
        let selected = first_document(&project);
        let start = project.manuscript_words();
        Session {
            project,
            path,
            selected,
            view: GroupView::default(),
            dirty: false,
            revision: 0,
            last_change: None,
            undo: Vec::new(),
            redo: Vec::new(),
            session_start: start,
            session_date: Local::now().date_naive(),
        }
    }

    /// The sample project, not saved anywhere.
    pub fn sample() -> Self {
        Session::new(sample::sample_project(), None)
    }

    pub fn open(path: &Path) -> Result<Self, String> {
        let project = store::load(path).map_err(|e| e.to_string())?;
        Ok(Session::new(project, Some(path.to_path_buf())))
    }

    pub fn save(&mut self) -> Result<(), String> {
        let Some(path) = self.path.clone() else {
            return Err("the project has no folder yet: save it as a new project first".into());
        };
        store::save(&self.project, &path).map_err(|e| e.to_string())?;
        self.dirty = false;
        Ok(())
    }

    /// Runs a command by id.
    pub fn execute(&mut self, id: &str, params: &Value) -> CmdResult {
        let spec = find_command(id).ok_or_else(|| format!("unknown command “{id}”"))?;
        self.run(spec, params)
    }

    pub fn run(&mut self, spec: &CommandSpec, params: &Value) -> CmdResult {
        if let Some(why) = (spec.enabled)(self) {
            return Err(format!("{}: {why}", spec.label));
        }
        let before = spec.undoable.then(|| (self.project.clone(), self.selected));
        let result = (spec.run)(self, params);
        match &result {
            Ok(_) if spec.mutates => {
                if let Some(before) = before {
                    self.undo.push(before);
                    if self.undo.len() > UNDO_DEPTH {
                        self.undo.remove(0);
                    }
                    self.redo.clear();
                }
                self.changed();
            }
            _ => {}
        }
        if !self.project.nodes.contains_key(&self.selected) {
            self.selected = first_document(&self.project);
        }
        result
    }

    /// Records a change made in place (typing in the editor or a field).
    pub fn text_changed(&mut self, id: NodeId) {
        self.project.touch(id);
        self.changed();
    }

    fn changed(&mut self) {
        self.dirty = true;
        self.revision += 1;
        self.last_change = Some(Instant::now());
    }

    /// Whether an autosave is due: changes, a folder to save to, and no
    /// change for [`AUTOSAVE_AFTER`].
    pub fn autosave_due(&self, now: Instant) -> bool {
        self.dirty
            && self.path.is_some()
            && self
                .last_change
                .is_none_or(|t| now.duration_since(t) >= AUTOSAVE_AFTER)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Words written today: the manuscript's words now less at the start
    /// of the day's session (a new day starts a new session).
    pub fn session_words(&mut self) -> usize {
        let today = Local::now().date_naive();
        let now = self.project.manuscript_words();
        if today != self.session_date {
            self.session_date = today;
            self.session_start = now;
        }
        now.saturating_sub(self.session_start)
    }

    /// The selection's children, for corkboard and outliner, or `None`
    /// when it shows as one document.
    pub fn group(&self) -> Option<Vec<NodeId>> {
        let n = self.project.nodes.get(&self.selected)?;
        let is_group = n.kind == schreiber_core::Kind::Folder || !n.children.is_empty();
        is_group.then(|| n.children.clone())
    }
}

/// The first text document of the manuscript, or the manuscript.
fn first_document(p: &Project) -> NodeId {
    p.subtree(p.draft)
        .into_iter()
        .find(|id| p.nodes[id].kind == schreiber_core::Kind::Text)
        .unwrap_or(p.draft)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_command_has_a_unique_id_and_a_menu() {
        let mut seen = std::collections::HashSet::new();
        for c in commands() {
            assert!(seen.insert(c.id), "{} twice", c.id);
            assert!(!c.location.is_empty(), "{}", c.id);
        }
    }

    #[test]
    fn undo_puts_back_a_structure_change_and_redo_repeats_it() {
        let mut s = Session::sample();
        let before = s.project.clone();
        s.execute("node.add_text", &json!({"title": "New scene"}))
            .unwrap();
        assert_ne!(s.project, before);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.project, before);
        s.execute("edit.redo", &json!({})).unwrap();
        assert_ne!(s.project, before);
    }

    #[test]
    fn a_failed_command_leaves_no_undo_step() {
        let mut s = Session::sample();
        let draft = s.project.draft;
        assert!(s.execute("node.trash", &json!({"id": draft.0})).is_err());
        assert!(!s.can_undo());
        assert!(!s.dirty);
    }

    #[test]
    fn session_words_count_what_was_written_since_opening() {
        let mut s = Session::sample();
        assert_eq!(s.session_words(), 0);
        let id = s.selected;
        s.execute(
            "doc.append",
            &json!({"id": id.0, "text": "three more words"}),
        )
        .unwrap();
        assert_eq!(s.session_words(), 3);
    }

    #[test]
    fn save_and_open_through_commands() {
        let dir = std::env::temp_dir().join(format!("schreiber-engine-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut s = Session::sample();
        let r = s
            .execute("project.save_as", &json!({"path": dir.to_str().unwrap()}))
            .unwrap();
        let saved = PathBuf::from(r["path"].as_str().unwrap());
        assert!(store::is_project(&saved));
        let mut t = Session::sample();
        t.execute("project.open", &json!({"path": saved.to_str().unwrap()}))
            .unwrap();
        assert_eq!(t.project, s.project);
        std::fs::remove_dir_all(&saved).unwrap();
    }
}
