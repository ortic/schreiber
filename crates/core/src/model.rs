//! The binder and its items.

use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::text;
use crate::{Error, Result};

/// An item's id, unique in its project and never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NodeId(pub u64);

impl std::fmt::Display for NodeId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Folders group items; text documents hold the writing. Both can have
/// children and text, as in an outline, they differ in how they show and
/// compile: a folder's title is a heading.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Folder,
    Text,
}

/// A saved copy of a document's text, to compare with or go back to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub title: String,
    pub taken: DateTime<Utc>,
    pub text: String,
}

/// A label: a name and a colour, shown on cards and in the binder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Label {
    pub name: String,
    pub color: [u8; 3],
}

/// Word goals: for the whole manuscript, for today's writing, and an
/// optional deadline.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Targets {
    #[serde(default)]
    pub manuscript_words: u32,
    #[serde(default)]
    pub session_words: u32,
    #[serde(default)]
    pub deadline: Option<NaiveDate>,
}

fn yes() -> bool {
    true
}

/// One item of the binder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: NodeId,
    pub kind: Kind,
    pub title: String,
    #[serde(default)]
    pub children: Vec<NodeId>,
    /// The writing; kept in its own file (`docs/<id>.md`).
    #[serde(skip)]
    pub text: String,
    #[serde(default)]
    pub synopsis: String,
    #[serde(default)]
    pub notes: String,
    /// Index into [`Project::labels`].
    #[serde(default)]
    pub label: Option<usize>,
    /// Index into [`Project::statuses`].
    #[serde(default)]
    pub status: Option<usize>,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default = "yes")]
    pub include_in_compile: bool,
    /// 0 = no target.
    #[serde(default)]
    pub target_words: u32,
    /// Whether the binder shows its children.
    #[serde(default = "yes")]
    pub expanded: bool,
    pub created: DateTime<Utc>,
    pub modified: DateTime<Utc>,
    /// Kept in their own file (`snapshots/<id>.json`).
    #[serde(skip)]
    pub snapshots: Vec<Snapshot>,
}

impl Node {
    fn new(id: NodeId, kind: Kind, title: &str) -> Self {
        let now = Utc::now();
        Node {
            id,
            kind,
            title: title.to_string(),
            children: Vec::new(),
            text: String::new(),
            synopsis: String::new(),
            notes: String::new(),
            label: None,
            status: None,
            keywords: Vec::new(),
            include_in_compile: true,
            target_words: 0,
            expanded: true,
            created: now,
            modified: now,
            snapshots: Vec::new(),
        }
    }

    pub fn words(&self) -> usize {
        text::word_count(&self.text)
    }
}

/// Where a search found its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Field {
    Title,
    Text,
    Synopsis,
    Notes,
    Keywords,
}

/// One item a search found, with the first match in it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Hit {
    pub id: NodeId,
    pub field: Field,
    pub excerpt: String,
}

/// A writing project: the binder and its settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub title: String,
    #[serde(default)]
    pub author: String,
    pub nodes: BTreeMap<NodeId, Node>,
    /// The top level of the binder, in order: the manuscript first, the
    /// trash last.
    pub roots: Vec<NodeId>,
    pub draft: NodeId,
    pub research: NodeId,
    pub trash: NodeId,
    pub labels: Vec<Label>,
    pub statuses: Vec<String>,
    #[serde(default)]
    pub targets: Targets,
    #[serde(default)]
    pub compile: crate::compile::Options,
    next_id: u64,
}

impl Project {
    /// An empty project: the manuscript, research and the trash.
    pub fn new(title: &str) -> Self {
        let mut p = Project {
            title: title.to_string(),
            author: String::new(),
            nodes: BTreeMap::new(),
            roots: Vec::new(),
            draft: NodeId(0),
            research: NodeId(0),
            trash: NodeId(0),
            labels: default_labels(),
            statuses: [
                "To Do",
                "First Draft",
                "Revised Draft",
                "Final Draft",
                "Done",
            ]
            .map(String::from)
            .to_vec(),
            targets: Targets::default(),
            compile: crate::compile::Options::default(),
            next_id: 1,
        };
        p.draft = p.new_root("Manuscript");
        p.research = p.new_root("Research");
        p.trash = p.new_root("Trash");
        p.node_mut_unchecked(p.trash).expanded = false;
        p
    }

    fn new_root(&mut self, title: &str) -> NodeId {
        let id = self.alloc();
        self.nodes.insert(id, Node::new(id, Kind::Folder, title));
        self.roots.push(id);
        id
    }

    /// A top-level folder of the binder (Characters, Places…), before
    /// Research.
    pub fn add_root(&mut self, title: &str) -> NodeId {
        let id = self.alloc();
        self.nodes.insert(id, Node::new(id, Kind::Folder, title));
        let at = self
            .roots
            .iter()
            .position(|r| *r == self.research)
            .unwrap_or(self.roots.len());
        self.roots.insert(at, id);
        id
    }

    fn alloc(&mut self) -> NodeId {
        let id = NodeId(self.next_id);
        self.next_id += 1;
        id
    }

    fn node_mut_unchecked(&mut self, id: NodeId) -> &mut Node {
        self.nodes.get_mut(&id).expect("node exists")
    }

    pub fn node(&self, id: NodeId) -> Result<&Node> {
        self.nodes.get(&id).ok_or(Error::NoSuchNode(id))
    }

    pub fn node_mut(&mut self, id: NodeId) -> Result<&mut Node> {
        self.nodes.get_mut(&id).ok_or(Error::NoSuchNode(id))
    }

    pub fn is_root(&self, id: NodeId) -> bool {
        self.roots.contains(&id)
    }

    pub fn parent_of(&self, id: NodeId) -> Option<NodeId> {
        self.nodes
            .values()
            .find(|n| n.children.contains(&id))
            .map(|n| n.id)
    }

    /// `id`'s ancestors, nearest first.
    pub fn ancestors(&self, id: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut at = id;
        while let Some(p) = self.parent_of(at) {
            out.push(p);
            at = p;
        }
        out
    }

    pub fn is_in_trash(&self, id: NodeId) -> bool {
        self.ancestors(id).contains(&self.trash)
    }

    /// The binder root `id` is under (or `id` itself).
    pub fn root_of(&self, id: NodeId) -> NodeId {
        self.ancestors(id).last().copied().unwrap_or(id)
    }

    /// `id` and everything under it, depth first, in binder order.
    pub fn subtree(&self, id: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        self.walk(id, &mut out);
        out
    }

    fn walk(&self, id: NodeId, out: &mut Vec<NodeId>) {
        out.push(id);
        if let Some(n) = self.nodes.get(&id) {
            for c in &n.children {
                self.walk(*c, out);
            }
        }
    }

    /// The binder as rows (item, depth), skipping the children of items
    /// that aren't expanded.
    pub fn visible_rows(&self) -> Vec<(NodeId, usize)> {
        let mut out = Vec::new();
        for r in &self.roots {
            self.rows(*r, 0, &mut out);
        }
        out
    }

    fn rows(&self, id: NodeId, depth: usize, out: &mut Vec<(NodeId, usize)>) {
        out.push((id, depth));
        if let Some(n) = self.nodes.get(&id)
            && n.expanded
        {
            for c in &n.children {
                self.rows(*c, depth + 1, out);
            }
        }
    }

    /// Adds an item under `parent` at `index` (the end when `None`).
    pub fn add(
        &mut self,
        parent: NodeId,
        index: Option<usize>,
        kind: Kind,
        title: &str,
    ) -> Result<NodeId> {
        self.node(parent)?;
        let id = self.alloc();
        self.nodes.insert(id, Node::new(id, kind, title));
        let p = self.node_mut_unchecked(parent);
        let at = index.unwrap_or(p.children.len()).min(p.children.len());
        p.children.insert(at, id);
        p.expanded = true;
        Ok(id)
    }

    /// Adds an item right after `sibling` (or as the last child of a
    /// binder root when `sibling` is one).
    pub fn add_after(&mut self, sibling: NodeId, kind: Kind, title: &str) -> Result<NodeId> {
        if self.is_root(sibling) {
            return self.add(sibling, None, kind, title);
        }
        let parent = self.parent_of(sibling).ok_or(Error::NoSuchNode(sibling))?;
        let index = self.index_in_parent(sibling).map(|i| i + 1);
        self.add(parent, index, kind, title)
    }

    pub fn index_in_parent(&self, id: NodeId) -> Option<usize> {
        let p = self.parent_of(id)?;
        self.nodes[&p].children.iter().position(|c| *c == id)
    }

    /// Moves `id` under `parent` at `index`, where `index` counts the
    /// parent's children before the move.
    pub fn move_node(&mut self, id: NodeId, parent: NodeId, index: usize) -> Result<()> {
        self.node(id)?;
        self.node(parent)?;
        if self.is_root(id) {
            return Err(Error::Invalid(
                "the binder's top folders stay where they are".into(),
            ));
        }
        if id == parent || self.ancestors(parent).contains(&id) {
            return Err(Error::Invalid("an item can't move into itself".into()));
        }
        let old_parent = self.parent_of(id).ok_or(Error::NoSuchNode(id))?;
        let old_index = self.index_in_parent(id).unwrap_or(0);
        self.node_mut_unchecked(old_parent)
            .children
            .retain(|c| *c != id);
        let mut index = index;
        if old_parent == parent && old_index < index {
            index -= 1;
        }
        let p = self.node_mut_unchecked(parent);
        let at = index.min(p.children.len());
        p.children.insert(at, id);
        p.expanded = true;
        Ok(())
    }

    /// One place up (`-1`) or down (`1`) among its siblings.
    pub fn shift(&mut self, id: NodeId, by: i32) -> Result<()> {
        let parent = self.parent_of(id).ok_or(Error::NoSuchNode(id))?;
        let i = self.index_in_parent(id).unwrap_or(0) as i64;
        let len = self.nodes[&parent].children.len() as i64;
        let to = i + by as i64;
        if to < 0 || to >= len {
            return Ok(());
        }
        self.node_mut_unchecked(parent)
            .children
            .swap(i as usize, to as usize);
        Ok(())
    }

    /// Makes `id` the last child of the item above it.
    pub fn indent(&mut self, id: NodeId) -> Result<()> {
        let parent = self.parent_of(id).ok_or(Error::NoSuchNode(id))?;
        let i = self.index_in_parent(id).unwrap_or(0);
        if i == 0 {
            return Err(Error::Invalid("there is no item above to move into".into()));
        }
        let above = self.nodes[&parent].children[i - 1];
        let end = self.nodes[&above].children.len();
        self.move_node(id, above, end)
    }

    /// Moves `id` out of its folder, to right after it.
    pub fn outdent(&mut self, id: NodeId) -> Result<()> {
        let parent = self.parent_of(id).ok_or(Error::NoSuchNode(id))?;
        if self.is_root(parent) {
            return Err(Error::Invalid(
                "the item is already at the top of its folder".into(),
            ));
        }
        let grand = self.parent_of(parent).ok_or(Error::NoSuchNode(parent))?;
        let at = self.index_in_parent(parent).unwrap_or(0) + 1;
        self.move_node(id, grand, at)
    }

    /// Moves `id` to the trash.
    pub fn trash(&mut self, id: NodeId) -> Result<()> {
        if self.is_in_trash(id) {
            return Ok(());
        }
        let end = self.nodes[&self.trash].children.len();
        self.move_node(id, self.trash, end)?;
        self.node_mut_unchecked(self.trash).expanded = false;
        Ok(())
    }

    /// Deletes everything in the trash for good; returns how many items.
    pub fn empty_trash(&mut self) -> usize {
        let gone: Vec<NodeId> = self
            .subtree(self.trash)
            .into_iter()
            .filter(|id| *id != self.trash)
            .collect();
        for id in &gone {
            self.nodes.remove(id);
        }
        self.node_mut_unchecked(self.trash).children.clear();
        gone.len()
    }

    /// A copy of `id` and everything under it, right after it.
    pub fn duplicate(&mut self, id: NodeId) -> Result<NodeId> {
        if self.is_root(id) {
            return Err(Error::Invalid(
                "the binder's top folders can't be copied".into(),
            ));
        }
        let copy = self.copy_tree(id)?;
        let title = format!("{} (copy)", self.nodes[&copy].title);
        self.node_mut_unchecked(copy).title = title;
        let parent = self.parent_of(id).ok_or(Error::NoSuchNode(id))?;
        let at = self.index_in_parent(id).unwrap_or(0) + 1;
        self.node_mut_unchecked(parent).children.insert(at, copy);
        Ok(copy)
    }

    fn copy_tree(&mut self, id: NodeId) -> Result<NodeId> {
        let src = self.node(id)?.clone();
        let new_id = self.alloc();
        let mut children = Vec::new();
        for c in &src.children {
            children.push(self.copy_tree(*c)?);
        }
        let now = Utc::now();
        let node = Node {
            id: new_id,
            children,
            created: now,
            modified: now,
            snapshots: Vec::new(),
            ..src
        };
        self.nodes.insert(new_id, node);
        Ok(new_id)
    }

    /// Splits a document at character `at`: the text from there on goes
    /// to a new document right after it.
    pub fn split(&mut self, id: NodeId, at: usize) -> Result<NodeId> {
        let node = self.node(id)?;
        let byte = node
            .text
            .char_indices()
            .nth(at)
            .map(|(b, _)| b)
            .unwrap_or(node.text.len());
        let rest = node.text[byte..]
            .trim_start_matches(['\n', ' '])
            .to_string();
        let title = format!("{} (part 2)", node.title);
        let kind = node.kind;
        let label = node.label;
        let status = node.status;
        let new_id = self.add_after(id, kind, &title)?;
        {
            let n = self.node_mut_unchecked(id);
            n.text.truncate(byte);
            let kept = n.text.trim_end().len();
            n.text.truncate(kept);
            n.modified = Utc::now();
        }
        let n = self.node_mut_unchecked(new_id);
        n.text = rest;
        n.label = label;
        n.status = status;
        Ok(new_id)
    }

    /// Joins the texts of `ids` into the first, in the order given, and
    /// moves the others to the trash.
    pub fn merge(&mut self, ids: &[NodeId]) -> Result<NodeId> {
        let Some((&first, rest)) = ids.split_first() else {
            return Err(Error::Invalid("nothing to merge".into()));
        };
        if rest.is_empty() {
            return Err(Error::Invalid("merging needs two items or more".into()));
        }
        for id in ids {
            if self.is_root(*id) {
                return Err(Error::Invalid(
                    "the binder's top folders can't be merged".into(),
                ));
            }
            self.node(*id)?;
        }
        let mut text = self.nodes[&first].text.clone();
        let mut synopsis = self.nodes[&first].synopsis.clone();
        for id in rest {
            let n = &self.nodes[id];
            if !n.text.trim().is_empty() {
                if !text.is_empty() {
                    text.push_str("\n\n");
                }
                text.push_str(n.text.trim_end());
            }
            if !n.synopsis.trim().is_empty() {
                if !synopsis.is_empty() {
                    synopsis.push(' ');
                }
                synopsis.push_str(n.synopsis.trim());
            }
        }
        for id in rest {
            self.trash(*id)?;
        }
        let n = self.node_mut_unchecked(first);
        n.text = text;
        n.synopsis = synopsis;
        n.modified = Utc::now();
        Ok(first)
    }

    /// Words of `id` and everything under it.
    pub fn words_under(&self, id: NodeId) -> usize {
        self.subtree(id)
            .iter()
            .filter_map(|i| self.nodes.get(i))
            .map(Node::words)
            .sum()
    }

    /// The manuscript's items that compile, in reading order: an item set
    /// not to compile leaves out its children too.
    pub fn compile_order(&self) -> Vec<(NodeId, usize)> {
        let mut out = Vec::new();
        for c in &self.nodes[&self.draft].children {
            self.compiled(*c, 0, &mut out);
        }
        out
    }

    fn compiled(&self, id: NodeId, depth: usize, out: &mut Vec<(NodeId, usize)>) {
        let Some(n) = self.nodes.get(&id) else {
            return;
        };
        if !n.include_in_compile {
            return;
        }
        out.push((id, depth));
        for c in &n.children {
            self.compiled(*c, depth + 1, out);
        }
    }

    /// Words of everything that compiles.
    pub fn manuscript_words(&self) -> usize {
        self.compile_order()
            .iter()
            .map(|(id, _)| self.nodes[id].words())
            .sum()
    }

    /// Items whose title, text, synopsis, notes or keywords hold `query`,
    /// ignoring case; the trash is left out.
    pub fn find(&self, query: &str) -> Vec<Hit> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let mut hits = Vec::new();
        for root in &self.roots {
            if *root == self.trash {
                continue;
            }
            for id in self.subtree(*root) {
                let n = &self.nodes[&id];
                let keywords = n.keywords.join(", ");
                let fields = [
                    (Field::Title, n.title.as_str()),
                    (Field::Text, n.text.as_str()),
                    (Field::Synopsis, n.synopsis.as_str()),
                    (Field::Notes, n.notes.as_str()),
                    (Field::Keywords, keywords.as_str()),
                ];
                if let Some((field, s)) = fields.iter().find(|(_, s)| s.to_lowercase().contains(&q))
                {
                    hits.push(Hit {
                        id,
                        field: *field,
                        excerpt: around(s, &q),
                    });
                }
            }
        }
        hits
    }

    /// Saves `id`'s text as a snapshot.
    pub fn take_snapshot(&mut self, id: NodeId, title: &str) -> Result<usize> {
        let n = self.node_mut(id)?;
        let title = if title.trim().is_empty() {
            "Untitled snapshot".to_string()
        } else {
            title.trim().to_string()
        };
        n.snapshots.push(Snapshot {
            title,
            taken: Utc::now(),
            text: n.text.clone(),
        });
        Ok(n.snapshots.len() - 1)
    }

    /// Puts snapshot `index` back as `id`'s text, keeping the current text
    /// as a snapshot first.
    pub fn restore_snapshot(&mut self, id: NodeId, index: usize) -> Result<()> {
        let n = self.node(id)?;
        let Some(snap) = n.snapshots.get(index).cloned() else {
            return Err(Error::Invalid(format!("no snapshot {index}")));
        };
        if n.text != snap.text {
            self.take_snapshot(id, &format!("Before restoring “{}”", snap.title))?;
        }
        let n = self.node_mut_unchecked(id);
        n.text = snap.text;
        n.modified = Utc::now();
        Ok(())
    }

    pub fn delete_snapshot(&mut self, id: NodeId, index: usize) -> Result<()> {
        let n = self.node_mut(id)?;
        if index >= n.snapshots.len() {
            return Err(Error::Invalid(format!("no snapshot {index}")));
        }
        n.snapshots.remove(index);
        Ok(())
    }

    /// Marks `id` as changed now.
    pub fn touch(&mut self, id: NodeId) {
        if let Some(n) = self.nodes.get_mut(&id) {
            n.modified = Utc::now();
        }
    }

    /// Checks the tree: every item reachable once, every child exists.
    pub fn validate(&self) -> Result<()> {
        let mut seen = std::collections::BTreeSet::new();
        for r in &self.roots {
            for id in self.subtree(*r) {
                if !self.nodes.contains_key(&id) {
                    return Err(Error::Invalid(format!("item {id} is listed but missing")));
                }
                if !seen.insert(id) {
                    return Err(Error::Invalid(format!("item {id} is in the binder twice")));
                }
            }
        }
        for need in [self.draft, self.research, self.trash] {
            if !self.roots.contains(&need) {
                return Err(Error::Invalid(
                    "a top folder of the binder is missing".into(),
                ));
            }
        }
        if let Some(max) = self.nodes.keys().max()
            && max.0 >= self.next_id
        {
            return Err(Error::Invalid("item ids are out of order".into()));
        }
        Ok(())
    }
}

/// Up to 90 characters of `s` around the first `q` (lower case).
fn around(s: &str, q: &str) -> String {
    let lower = s.to_lowercase();
    let Some(byte) = lower.find(q) else {
        return text::excerpt(s, 90);
    };
    // Lower-casing can change byte lengths; go by characters.
    let at = lower[..byte].chars().count();
    let start = at.saturating_sub(30);
    let snippet: String = s.chars().skip(start).take(90).collect();
    let snippet = snippet.split_whitespace().collect::<Vec<_>>().join(" ");
    if start > 0 {
        format!("…{snippet}")
    } else {
        snippet
    }
}

fn default_labels() -> Vec<Label> {
    [
        ("Chapter", [64, 120, 200]),
        ("Scene", [70, 160, 90]),
        ("Idea", [230, 150, 40]),
        ("Concept", [150, 90, 190]),
        ("Problem", [210, 70, 60]),
    ]
    .into_iter()
    .map(|(name, color)| Label {
        name: name.to_string(),
        color,
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn three() -> (Project, NodeId, NodeId, NodeId) {
        let mut p = Project::new("T");
        let a = p.add(p.draft, None, Kind::Text, "A").unwrap();
        let b = p.add(p.draft, None, Kind::Text, "B").unwrap();
        let c = p.add(p.draft, None, Kind::Text, "C").unwrap();
        (p, a, b, c)
    }

    #[test]
    fn moving_down_in_the_same_folder_lands_before_the_target() {
        let (mut p, a, b, c) = three();
        // Drop A before C.
        p.move_node(a, p.draft, 2).unwrap();
        assert_eq!(p.nodes[&p.draft].children, vec![b, a, c]);
        p.validate().unwrap();
    }

    #[test]
    fn an_item_cannot_move_into_its_own_subtree() {
        let (mut p, a, b, _) = three();
        p.move_node(b, a, 0).unwrap();
        assert!(p.move_node(a, b, 0).is_err());
        p.validate().unwrap();
    }

    #[test]
    fn indent_then_outdent_returns_to_the_same_place() {
        let (mut p, a, b, c) = three();
        p.indent(b).unwrap();
        assert_eq!(p.parent_of(b), Some(a));
        p.outdent(b).unwrap();
        assert_eq!(p.nodes[&p.draft].children, vec![a, b, c]);
    }

    #[test]
    fn split_and_merge_keep_the_text() {
        let (mut p, a, _, _) = three();
        p.node_mut(a).unwrap().text = "First part.\n\nSecond part.".into();
        let words = p.manuscript_words();
        let second = p.split(a, 12).unwrap();
        assert_eq!(p.nodes[&second].text, "Second part.");
        assert_eq!(p.manuscript_words(), words);
        p.merge(&[a, second]).unwrap();
        assert!(p.is_in_trash(second));
        assert_eq!(p.nodes[&a].text, "First part.\n\nSecond part.");
    }

    #[test]
    fn excluded_folders_leave_out_their_children() {
        let (mut p, a, b, _) = three();
        p.move_node(b, a, 0).unwrap();
        p.node_mut(a).unwrap().include_in_compile = false;
        let order: Vec<_> = p.compile_order().into_iter().map(|(id, _)| id).collect();
        assert!(!order.contains(&a) && !order.contains(&b));
    }

    #[test]
    fn trash_hides_from_search_and_empty_trash_deletes() {
        let (mut p, a, _, _) = three();
        p.node_mut(a).unwrap().text = "a lighthouse".into();
        assert_eq!(p.find("LIGHTHOUSE").len(), 1);
        p.trash(a).unwrap();
        assert!(p.find("lighthouse").is_empty());
        assert_eq!(p.empty_trash(), 1);
        assert!(p.node(a).is_err());
        p.validate().unwrap();
    }

    #[test]
    fn restoring_a_snapshot_keeps_the_current_text() {
        let (mut p, a, _, _) = three();
        p.node_mut(a).unwrap().text = "old".into();
        p.take_snapshot(a, "v1").unwrap();
        p.node_mut(a).unwrap().text = "new".into();
        p.restore_snapshot(a, 0).unwrap();
        let n = &p.nodes[&a];
        assert_eq!(n.text, "old");
        assert!(n.snapshots.iter().any(|s| s.text == "new"));
    }
}
