//! An MCP server on standard input and output, for agents.
//!
//! It refuses to start without `--automation-read-root` and
//! `--automation-write-root`, and every file a command reads or writes must
//! be inside them: projects open from the read root, and new projects,
//! saves and compiled files go to the write root.

use std::io::{BufRead, Write};
use std::path::{Component, Path, PathBuf};

use schreiber_engine::{Session, commands, find_command};
use serde_json::{Value, json};

struct Server {
    read_root: PathBuf,
    write_root: PathBuf,
    session: Option<Session>,
}

pub fn command_list() -> Value {
    Value::Array(
        commands()
            .iter()
            .map(|c| {
                json!({"id": c.id, "label": c.label, "menu": c.location, "shortcut": c.shortcut,
                       "params": c.params, "changes_project": c.mutates})
            })
            .collect(),
    )
}

pub fn serve(args: &[String]) -> Result<(), String> {
    let root = |name: &str| -> Result<PathBuf, String> {
        let dir = super::flag(args, name).ok_or(format!("{name} DIR is required"))?;
        std::fs::canonicalize(dir).map_err(|e| format!("{name} {dir}: {e}"))
    };
    let mut server = Server {
        read_root: root("--automation-read-root")?,
        write_root: root("--automation-write-root")?,
        session: None,
    };
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(req) => server.handle(&req),
            Err(e) => Some(
                json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": e.to_string()}}),
            ),
        };
        if let Some(r) = reply {
            writeln!(out, "{r}").map_err(|e| e.to_string())?;
            out.flush().map_err(|e| e.to_string())?;
        }
    }
    // Leave nothing unsaved that may be saved.
    if let Some(s) = server.session.as_mut()
        && s.dirty
        && s.path
            .as_ref()
            .is_some_and(|p| inside(p, &server.write_root))
    {
        s.save()?;
    }
    Ok(())
}

impl Server {
    fn handle(&mut self, req: &Value) -> Option<Value> {
        let id = req.get("id").cloned();
        let method = req
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let params = req.get("params").cloned().unwrap_or(Value::Null);
        // Notifications get no reply.
        let id = id?;
        let result = match method {
            "initialize" => Ok(json!({
                "protocolVersion": params.get("protocolVersion").cloned().unwrap_or(json!("2025-06-18")),
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "schreiber", "version": env!("CARGO_PKG_VERSION")},
                "instructions": "Schreiber writing projects: a binder of folders and texts with synopses, notes, labels, statuses, snapshots and targets. Open or create a project first, then use `execute` with any command from `list_commands`. Items are addressed by numeric id; `inspect_project` shows the binder.",
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": tools()})),
            "tools/call" => {
                let name = params
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                Ok(match self.call(name, &args) {
                    Ok(v) => {
                        json!({"content": [{"type": "text", "text": serde_json::to_string_pretty(&v).unwrap_or_default()}]})
                    }
                    Err(e) => json!({"content": [{"type": "text", "text": e}], "isError": true}),
                })
            }
            _ => Err(json!({"code": -32601, "message": format!("no method {method}")})),
        };
        Some(match result {
            Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
            Err(e) => json!({"jsonrpc": "2.0", "id": id, "error": e}),
        })
    }

    fn call(&mut self, name: &str, args: &Value) -> Result<Value, String> {
        match name {
            "list_commands" => Ok(command_list()),
            "open_project" => self.execute("project.open", args),
            "new_project" => self.execute("project.new", args),
            "inspect_project" => {
                let s = self.session.as_mut().ok_or(NO_PROJECT)?;
                let mut info = s.execute("project.info", &Value::Null)?;
                info["binder"] = s.execute("binder.tree", &Value::Null)?;
                Ok(info)
            }
            "execute" => {
                let cmd = args
                    .get("command")
                    .and_then(Value::as_str)
                    .ok_or("“command” is missing")?;
                let params = args.get("params").cloned().unwrap_or(Value::Null);
                self.execute(cmd, &params)
            }
            _ => Err(format!("no tool {name}")),
        }
    }

    fn execute(&mut self, cmd: &str, params: &Value) -> Result<Value, String> {
        if find_command(cmd).is_none() {
            return Err(format!("unknown command “{cmd}”; see list_commands"));
        }
        let path = params
            .get("path")
            .and_then(Value::as_str)
            .map(PathBuf::from);
        match cmd {
            "project.open" => self.check(path.as_deref(), &self.read_root, "read")?,
            "project.new" | "project.save_as" | "compile.export" => {
                self.check(path.as_deref(), &self.write_root, "write")?
            }
            "project.save" => {
                let p = self.session.as_ref().and_then(|s| s.path.clone());
                self.check(p.as_deref(), &self.write_root, "write")?;
            }
            _ => {}
        }
        if matches!(cmd, "project.open" | "project.new") {
            let mut s = Session::sample();
            let r = s.execute(cmd, params)?;
            self.session = Some(s);
            return Ok(r);
        }
        let s = self.session.as_mut().ok_or(NO_PROJECT)?;
        s.execute(cmd, params)
    }

    fn check(&self, path: Option<&Path>, root: &Path, what: &str) -> Result<(), String> {
        let p = path.ok_or("“path” is missing")?;
        if inside(p, root) {
            Ok(())
        } else {
            Err(format!(
                "{} is outside the folder this server may {what} ({})",
                p.display(),
                root.display()
            ))
        }
    }
}

const NO_PROJECT: &str = "no project is open: call open_project or new_project first";

/// Whether `path` (which may not exist yet) is inside `root` (canonical).
fn inside(path: &Path, root: &Path) -> bool {
    if path.components().any(|c| c == Component::ParentDir) {
        return false;
    }
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        match std::env::current_dir() {
            Ok(d) => d.join(path),
            Err(_) => return false,
        }
    };
    // The nearest part that exists, resolved, plus the rest.
    let mut existing = abs.as_path();
    let mut rest = Vec::new();
    while !existing.exists() {
        match (existing.parent(), existing.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_os_string());
                existing = parent;
            }
            _ => return false,
        }
    }
    let Ok(mut resolved) = std::fs::canonicalize(existing) else {
        return false;
    };
    for part in rest.iter().rev() {
        resolved.push(part);
    }
    resolved.starts_with(root)
}

fn tools() -> Value {
    json!([
        {"name": "list_commands", "description": "Every Schreiber command with its parameters.",
         "inputSchema": {"type": "object", "properties": {}}},
        {"name": "open_project", "description": "Open a project folder (NAME.schreiber) inside the read root.",
         "inputSchema": {"type": "object", "properties": {"path": {"type": "string"}}, "required": ["path"]}},
        {"name": "new_project", "description": "Create a project inside the write root and open it.",
         "inputSchema": {"type": "object", "properties": {"path": {"type": "string"}, "title": {"type": "string"},
             "template": {"type": "string", "enum": ["blank", "novel", "short-story", "non-fiction"]}}, "required": ["path"]}},
        {"name": "inspect_project", "description": "Statistics and the whole binder with ids, titles, synopses, labels and word counts.",
         "inputSchema": {"type": "object", "properties": {}}},
        {"name": "execute", "description": "Run a command from list_commands, e.g. doc.read, doc.set_text, node.add_text, node.set, compile.preview, project.save.",
         "inputSchema": {"type": "object", "properties": {"command": {"type": "string"}, "params": {"type": "object"}}, "required": ["command"]}}
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_outside_the_root_are_refused() {
        let root = std::fs::canonicalize(std::env::temp_dir()).unwrap();
        assert!(inside(&root.join("new/Book.schreiber"), &root));
        assert!(!inside(&root.join("../etc/passwd"), &root));
        assert!(!inside(Path::new("/"), &root));
    }

    #[test]
    fn commands_need_an_open_project() {
        let root = std::fs::canonicalize(std::env::temp_dir()).unwrap();
        let mut s = Server {
            read_root: root.clone(),
            write_root: root,
            session: None,
        };
        let r = s
            .handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": "execute", "arguments": {"command": "doc.read"}}}))
            .unwrap();
        assert_eq!(r["result"]["isError"], json!(true));
    }
}
