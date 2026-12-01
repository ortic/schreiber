//! Headless screenshots of the whole window, rendered offscreen (wgpu).
//!
//! `cargo run -p schreiber-ui-egui --example ui_shot -- script.jsonl`
//!
//! The script is JSON lines: `{"command": id, "params": {…}}` runs an
//! engine or `ui.*` command, `{"shot": "/abs/out.png"}` saves the window,
//! `{"steps": n}` runs frames. The window opens the sample project, or the
//! start screen when the first line is `{"start": true}`; `{"width": w}`,
//! `{"height": h}` and `{"dark": true}` on the first line set it up.

use schreiber_engine::Session;
use schreiber_ui_egui::{Prefs, SchreiberApp, ThemeChoice};

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: ui_shot script.jsonl");
    let script = std::fs::read_to_string(&path).expect("read script");
    let lines: Vec<serde_json::Value> = script
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).expect("json line"))
        .collect();
    let first = lines.first().cloned().unwrap_or_default();
    let session = if first.get("start").is_some() {
        None
    } else {
        Some(Session::sample())
    };
    let mut prefs = Prefs::default();
    if first.get("dark").and_then(|v| v.as_bool()) == Some(true) {
        prefs.theme = ThemeChoice::Dark;
    } else {
        prefs.theme = ThemeChoice::Light;
    }
    let app = SchreiberApp::new(session, prefs);
    let w = first
        .get("width")
        .and_then(|v| v.as_f64())
        .unwrap_or(1360.0) as f32;
    let h = first
        .get("height")
        .and_then(|v| v.as_f64())
        .unwrap_or(860.0) as f32;
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(w, h))
        .with_pixels_per_point(1.5)
        .with_max_steps(1000)
        .wgpu()
        .build_ui_state(
            |ui, app: &mut SchreiberApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            app,
        );
    for _ in 0..4 {
        harness.step();
    }
    for l in lines {
        if let Some(p) = l.get("shot").and_then(|v| v.as_str()) {
            for _ in 0..4 {
                harness.step();
            }
            match harness.render() {
                Ok(img) => {
                    img.save(p).expect("save png");
                    println!("{p}");
                }
                Err(e) => eprintln!("render failed: {e}"),
            }
        } else if let Some(n) = l.get("steps").and_then(|v| v.as_u64()) {
            for _ in 0..n {
                harness.step();
            }
        } else if let Some(c) = l.get("command").and_then(|v| v.as_str()) {
            let params = l.get("params").cloned().unwrap_or_default();
            let ctx = harness.ctx.clone();
            match harness.state_mut().run_command(&ctx, c, &params) {
                Ok(v) => println!(
                    "{c}: {}",
                    v.to_string().chars().take(200).collect::<String>()
                ),
                Err(e) => println!("{c}: error: {e}"),
            }
            for _ in 0..3 {
                harness.step();
            }
        }
    }
}
