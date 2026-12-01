//! Projects on disk: a folder of plain files that other tools can read.
//!
//! ```text
//! My Novel.schreiber/
//!   project.json         binder, metadata, labels, statuses, targets
//!   docs/<id>.md         each item's text
//!   snapshots/<id>.json  each item's snapshots (only when it has some)
//! ```
//!
//! Files are written to a temporary name and renamed over the old one, so a
//! crash leaves the old or the new file, never half of one. A save writes
//! only the texts that changed.

use std::fs;
use std::path::{Path, PathBuf};

use crate::model::{NodeId, Project, Snapshot};
use crate::{Error, Result};

/// The extension of project folders.
pub const EXTENSION: &str = "schreiber";

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> Error + '_ {
    move |source| Error::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// `path` with the project extension, unless it has it already.
pub fn project_path(path: &Path) -> PathBuf {
    if path.extension().and_then(|e| e.to_str()) == Some(EXTENSION) {
        path.to_path_buf()
    } else {
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(".");
        name.push(EXTENSION);
        path.with_file_name(name)
    }
}

/// Whether `dir` looks like a project folder.
pub fn is_project(dir: &Path) -> bool {
    dir.join("project.json").is_file()
}

pub fn load(dir: &Path) -> Result<Project> {
    let file = dir.join("project.json");
    let json = fs::read_to_string(&file).map_err(io(&file))?;
    let mut project: Project = serde_json::from_str(&json).map_err(|source| Error::Json {
        path: file.clone(),
        source,
    })?;
    project.validate()?;
    let ids: Vec<NodeId> = project.nodes.keys().copied().collect();
    for id in ids {
        let doc = doc_path(dir, id);
        let text = match fs::read_to_string(&doc) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(io(&doc)(e)),
        };
        let snap_file = snapshot_path(dir, id);
        let snapshots: Vec<Snapshot> = match fs::read_to_string(&snap_file) {
            Ok(j) => serde_json::from_str(&j).map_err(|source| Error::Json {
                path: snap_file.clone(),
                source,
            })?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(io(&snap_file)(e)),
        };
        let n = project.node_mut(id)?;
        n.text = text;
        n.snapshots = snapshots;
    }
    Ok(project)
}

pub fn save(project: &Project, dir: &Path) -> Result<()> {
    project.validate()?;
    for sub in ["docs", "snapshots"] {
        let d = dir.join(sub);
        fs::create_dir_all(&d).map_err(io(&d))?;
    }
    for (id, n) in &project.nodes {
        write_if_changed(&doc_path(dir, *id), n.text.as_bytes(), !n.text.is_empty())?;
        let snaps = if n.snapshots.is_empty() {
            Vec::new()
        } else {
            serde_json::to_vec_pretty(&n.snapshots).map_err(|source| Error::Json {
                path: snapshot_path(dir, *id),
                source,
            })?
        };
        write_if_changed(&snapshot_path(dir, *id), &snaps, !snaps.is_empty())?;
    }
    // Files of items deleted for good.
    for sub in ["docs", "snapshots"] {
        let d = dir.join(sub);
        for entry in fs::read_dir(&d).map_err(io(&d))?.flatten() {
            let path = entry.path();
            let id = path
                .file_stem()
                .and_then(|s| s.to_str())
                .and_then(|s| s.parse::<u64>().ok());
            if let Some(id) = id
                && !project.nodes.contains_key(&NodeId(id))
            {
                fs::remove_file(&path).map_err(io(&path))?;
            }
        }
    }
    let json = serde_json::to_vec_pretty(project).map_err(|source| Error::Json {
        path: dir.join("project.json"),
        source,
    })?;
    write_if_changed(&dir.join("project.json"), &json, true)
}

fn doc_path(dir: &Path, id: NodeId) -> PathBuf {
    dir.join("docs").join(format!("{id}.md"))
}

fn snapshot_path(dir: &Path, id: NodeId) -> PathBuf {
    dir.join("snapshots").join(format!("{id}.json"))
}

/// Writes `bytes` to `path` unless it holds them already; with `keep`
/// false, removes the file instead.
fn write_if_changed(path: &Path, bytes: &[u8], keep: bool) -> Result<()> {
    if !keep {
        return match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(io(path)(e)),
        };
    }
    if fs::read(path).is_ok_and(|old| old == bytes) {
        return Ok(());
    }
    let mut tmp = path.as_os_str().to_os_string();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, bytes).map_err(io(&tmp))?;
    fs::rename(&tmp, path).map_err(io(path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Kind;

    fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("schreiber-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn a_saved_project_loads_back_the_same() {
        let dir = temp_dir("roundtrip");
        let mut p = crate::sample::sample_project();
        let first = p.nodes[&p.draft].children[0];
        p.take_snapshot(first, "draft one").unwrap();
        save(&p, &dir).unwrap();
        let back = load(&dir).unwrap();
        assert_eq!(back, p);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn deleted_items_lose_their_files() {
        let dir = temp_dir("delete");
        let mut p = Project::new("T");
        let a = p.add(p.draft, None, Kind::Text, "A").unwrap();
        p.node_mut(a).unwrap().text = "text".into();
        save(&p, &dir).unwrap();
        assert!(doc_path(&dir, a).exists());
        p.trash(a).unwrap();
        p.empty_trash();
        save(&p, &dir).unwrap();
        assert!(!doc_path(&dir, a).exists());
        fs::remove_dir_all(&dir).unwrap();
    }
}
