//! Schreiber on the command line.
//!
//! ```text
//! schreiber-cli commands [--json]                 list every command
//! schreiber-cli new PATH [--title T] [--template novel|short-story|non-fiction|blank]
//! schreiber-cli exec PROJECT COMMAND [PARAMS-JSON] run one command, save
//! schreiber-cli run PROJECT [SCRIPT.jsonl|-]      run {"command","params"} lines, save
//! schreiber-cli compile PROJECT OUT [--format markdown|html|text]
//! schreiber-cli stats PROJECT
//! schreiber-cli mcp --automation-read-root DIR --automation-write-root DIR
//! ```

mod mcp;

use std::io::{BufRead, Read};
use std::path::PathBuf;
use std::process::ExitCode;

use schreiber_engine::{Session, commands};
use serde_json::{Value, json};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("commands") => list(args.iter().any(|a| a == "--json")),
        Some("new") => new(&args[1..]),
        Some("exec") => exec(&args[1..]),
        Some("run") => run(&args[1..]),
        Some("compile") => compile(&args[1..]),
        Some("stats") => stats(&args[1..]),
        Some("mcp") => mcp::serve(&args[1..]),
        Some("--version") => {
            println!("schreiber-cli {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        _ => {
            eprintln!("{}", USAGE);
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("schreiber-cli: {e}");
            ExitCode::FAILURE
        }
    }
}

const USAGE: &str = "usage:
  schreiber-cli commands [--json]
  schreiber-cli new PATH [--title T] [--template blank|novel|short-story|non-fiction]
  schreiber-cli exec PROJECT COMMAND [PARAMS-JSON]
  schreiber-cli run PROJECT [SCRIPT.jsonl|-]
  schreiber-cli compile PROJECT OUT [--format markdown|html|text]
  schreiber-cli stats PROJECT
  schreiber-cli mcp --automation-read-root DIR --automation-write-root DIR";

fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
}

fn positional(args: &[String], n: usize) -> Option<&str> {
    let mut skip = false;
    let mut found = 0;
    for a in args {
        if skip {
            skip = false;
            continue;
        }
        if a.starts_with("--") {
            skip = true;
            continue;
        }
        if found == n {
            return Some(a);
        }
        found += 1;
    }
    None
}

fn list(as_json: bool) -> Result<(), String> {
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&mcp::command_list()).unwrap_or_default()
        );
        return Ok(());
    }
    for c in commands() {
        let key = if c.shortcut.is_empty() {
            String::new()
        } else {
            format!("  [{}]", c.shortcut)
        };
        println!("{:<22} {:<10} {}{key}", c.id, c.location, c.label);
        if c.params != "{}" {
            println!("{:<33} {}", "", c.params);
        }
    }
    Ok(())
}

fn open(path: Option<&str>) -> Result<Session, String> {
    let p = path.ok_or("which project? Give its folder")?;
    Session::open(&PathBuf::from(p))
}

fn print(v: &Value) {
    println!("{}", serde_json::to_string_pretty(v).unwrap_or_default());
}

fn new(args: &[String]) -> Result<(), String> {
    let path = positional(args, 0).ok_or("where? Give the new project's path")?;
    let mut s = Session::sample();
    let mut params = json!({"path": path});
    if let Some(t) = flag(args, "--title") {
        params["title"] = json!(t);
    }
    if let Some(t) = flag(args, "--template") {
        params["template"] = json!(t);
    }
    print(&s.execute("project.new", &params)?);
    Ok(())
}

fn exec(args: &[String]) -> Result<(), String> {
    let mut s = open(args.first().map(String::as_str))?;
    let cmd = args
        .get(1)
        .ok_or("which command? See `schreiber-cli commands`")?;
    let params: Value = match args.get(2) {
        Some(j) => {
            serde_json::from_str(j).map_err(|e| format!("the parameters aren't JSON: {e}"))?
        }
        None => Value::Null,
    };
    let r = s.execute(cmd, &params)?;
    print(&r);
    if s.dirty {
        s.save()?;
    }
    Ok(())
}

fn run(args: &[String]) -> Result<(), String> {
    let mut s = open(args.first().map(String::as_str))?;
    let script = match args.get(1).map(String::as_str) {
        None | Some("-") => {
            let mut buf = String::new();
            std::io::stdin()
                .read_to_string(&mut buf)
                .map_err(|e| e.to_string())?;
            buf
        }
        Some(p) => std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}"))?,
    };
    let mut failed = false;
    for (n, line) in script.as_bytes().lines().enumerate() {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim().is_empty() || line.trim_start().starts_with("//") {
            continue;
        }
        let v: Value = serde_json::from_str(&line).map_err(|e| format!("line {}: {e}", n + 1))?;
        let cmd = v
            .get("command")
            .and_then(Value::as_str)
            .ok_or(format!("line {}: no \"command\"", n + 1))?;
        let params = v.get("params").cloned().unwrap_or(Value::Null);
        match s.execute(cmd, &params) {
            Ok(r) => println!("{}", json!({"line": n + 1, "command": cmd, "ok": r})),
            Err(e) => {
                failed = true;
                println!("{}", json!({"line": n + 1, "command": cmd, "error": e}));
            }
        }
    }
    if s.dirty {
        s.save()?;
    }
    if failed {
        Err("some commands failed".into())
    } else {
        Ok(())
    }
}

fn compile(args: &[String]) -> Result<(), String> {
    let mut s = open(positional(args, 0))?;
    let out = positional(args, 1).ok_or("where to? Give the output file")?;
    let mut params = json!({"path": out});
    if let Some(f) = flag(args, "--format") {
        params["format"] = json!(f);
    }
    print(&s.execute("compile.export", &params)?);
    Ok(())
}

fn stats(args: &[String]) -> Result<(), String> {
    let mut s = open(positional(args, 0))?;
    let mut info = s.execute("project.info", &Value::Null)?;
    info["targets"] = s.execute("targets.get", &Value::Null)?;
    print(&info);
    Ok(())
}
