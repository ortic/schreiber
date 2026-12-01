# Schreiber

A writing studio for long projects: novels, scripts, theses. Native and fast, in pure Rust. Write
in pieces, see them as a manuscript, rearrange them on a corkboard, keep research next to the
draft, and compile it all into one document.

![A scene of the sample novel: the binder on the left, the page in the middle, the inspector with synopsis, label, status and target on the right](docs/screenshots/doc.png)

| Corkboard | Outliner |
|---|---|
| ![Index cards with titles, synopses, label pins and status stamps on a cork board](docs/screenshots/cork.png) | ![The manuscript as a table of titles, synopses, labels, statuses, word counts and targets](docs/screenshots/outliner.png) |
| **Scrivenings** | **Compile** |
| ![A chapter's scenes on one page, separated by dashed lines](docs/screenshots/scriv.png) | ![The compile dialog with format, options, contents and a live preview](docs/screenshots/compile.png) |

## Features

- **Binder**: folders and texts under *Manuscript*, *Research* and *Trash* (plus Characters,
  Places… from the templates). Drag and drop to reorder or nest, keyboard navigation, inline
  rename, label colours, context menu, search across titles, text, synopses, notes and keywords.
- **Editor**: a page in a serif font with light Markdown (`#` headings, `**bold**`, `*italic*`)
  styled as you type; zoom; word and character counts with the document's target.
- **Group views** for a folder: **scrivenings** (all its texts on one editable page),
  **corkboard** (index cards with synopsis, label pin and status stamp; drag cards to reorder) and
  **outliner** (titles, synopses, label, status, words, target and progress).
- **Inspector**: synopsis card, label, status, word target, include-in-compile, keywords, notes and
  **snapshots** (keep a copy of a text, compare word counts, restore).
- **Split at cursor**, **merge with next**, duplicate, move in/out/up/down, undo for binder changes.
- **Composition mode** (F11): full screen, just the page.
- **Project targets**: manuscript and today's session word goals, deadline with words per day.
- **Compile** to Markdown, HTML or plain text: title page, folder titles as chapter headings,
  scene separators, items left out of compile skipped.
- **Templates**: Blank, Novel, Short Story, Non-Fiction, and a sample novel to explore.
- **Plain files**: a project is a folder (`My Novel.schreiber/`) with `project.json`, one Markdown
  file per text and the snapshots as JSON. Saves are atomic, and autosave runs 2 s after you stop
  typing.
- Light and dark themes.

## Quick start

```sh
cargo run --release -p schreiber                    # start screen
cargo run --release -p schreiber -- --sample        # the sample novel
cargo run --release -p schreiber -- "My Novel.schreiber"
```

Shortcuts: `Ctrl+N` new text, `Ctrl+Alt+N` new folder, `F2` rename, `Ctrl+1/2/3` scrivenings /
corkboard / outliner, `Ctrl+K` split at cursor, `Ctrl+5` snapshot, `Ctrl+Up/Down/Left/Right` move
the selected item (when not typing), `Ctrl+Shift+F` find, `Ctrl+Shift+E` compile, `F11`
composition mode, `Ctrl+Alt+B` / `Ctrl+Alt+I` binder / inspector.

## For agents: CLI and MCP

Every action is a command in the engine's registry. The menus, toolbar and shortcuts run them,
and so do the command line and the MCP server.

```sh
schreiber-cli commands                                   # every command and its parameters
schreiber-cli new ~/Writing/Book --template novel
schreiber-cli exec ~/Writing/Book.schreiber doc.append '{"text": "It began with a letter."}'
schreiber-cli run ~/Writing/Book.schreiber script.jsonl  # {"command": …, "params": …} per line
schreiber-cli compile ~/Writing/Book.schreiber out.html --format html
schreiber-cli stats ~/Writing/Book.schreiber

claude mcp add schreiber -- schreiber-cli mcp --automation-read-root DIR --automation-write-root DIR
```

The MCP server refuses to start without both roots. Projects open only from the read root.
New projects, saves and compiled files go only to the write root. Its tools are `list_commands`,
`open_project`, `new_project`, `inspect_project` and `execute`.

## Architecture

| Crate | Job |
|---|---|
| `schreiber-core` | project model (binder, metadata, snapshots, targets), project files, compile, templates |
| `schreiber-engine` | session (open project, selection, view, undo) and the command registry |
| `schreiber-ui-egui` | the desktop front end (egui): binder, editor, corkboard, outliner, inspector, dialogs |
| `apps/schreiber` | the desktop app |
| `apps/schreiber-cli` | the command line and the MCP server |

Nothing below `ui-egui` depends on egui. Panels change the project only by queuing commands.
Typing is the one exception: it edits text in place and tells the session.

Checks: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test --workspace`. Headless screenshots:
`cargo run -p schreiber-ui-egui --example ui_shot -- script.jsonl` (see the example's header).

## License

MIT or Apache-2.0, at your option.
