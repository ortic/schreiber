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
- All sample text and icons are our own work; the app icon is drawn by `assets/icon/make_icon.py`.

## Releases

A release is a commit and a tag on master. `.github/workflows/release.yml` builds the packages
for the tag and leaves a **draft** release whose body is only GitHub's generated changelog link.
The release isn't done until its body says what changed.

1. Commit `Release X.Y.Z`: `version` in the workspace `Cargo.toml` (then `cargo update -w`),
   `## [X.Y.Z] - YYYY-MM-DD` in `CHANGELOG.md` with its compare links, and
   `<release version="X.Y.Z" date="YYYY-MM-DD"/>` first in
   `assets/linux/com.ortic.schreiber.metainfo.xml`.
2. Push master, then `git tag -a vX.Y.Z -m "Schreiber X.Y.Z"` and push the tag.
3. While the workflow runs, write the notes from the CHANGELOG section (`## Highlights`, then
   `## Added` / `## Changed` / `## Fixed` with a bold lead per entry, and last
   `**Full Changelog**: https://github.com/ortic/schreiber/compare/vPREV...vX.Y.Z`).
4. Once every job has succeeded: `gh release edit vX.Y.Z --notes-file notes.md --draft=false
   --latest`, and check with `gh release view vX.Y.Z` that the packages (14 files with
   `SHA256SUMS.txt`) are attached.
