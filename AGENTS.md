# Notes for agents

- Layout: `crates/core` (model, files, compile; no UI), `crates/engine` (Session, command registry
  in `src/cmd.rs`), `crates/ui-egui` (front end), `apps/schreiber`, `apps/schreiber-cli`.
- Every action is a `CommandSpec` in `crates/engine/src/cmd.rs` (id, label, menu, shortcut,
  params, `mutates`, `undoable`, `while_typing`, `enabled`, `run`). Window-only commands (`ui.*`)
  are in `UI_COMMANDS` in `crates/ui-egui/src/lib.rs`, and the menus are in `MENUS` there. Panels
  queue commands (`app.queue`) and never change the project directly. The exception is typing in
  text fields, which edits in place and calls `Session::text_changed`.
- Colours come from `theme::Tokens`. Icons are painted in `icons.rs`.
- The core and engine must not depend on egui, eframe, winit or rfd.
- No `unsafe` (the workspace forbids it). Dates use `chrono`.
- Checks: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace`. To look at the UI, use the `ui_shot` example
  (`crates/ui-egui/examples/ui_shot.rs`).
- All sample text and icons are our own work.
