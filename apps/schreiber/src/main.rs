//! Schreiber, the desktop app.
//!
//! `schreiber [PROJECT.schreiber]` opens a project; `schreiber --sample`
//! opens the sample novel; without arguments the start screen shows.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::path::PathBuf;

use schreiber_engine::Session;
use schreiber_ui_egui::SchreiberApp;

fn main() -> eframe::Result {
    let mut sample = false;
    let mut path = None;
    for a in std::env::args().skip(1) {
        match a.as_str() {
            "--sample" => sample = true,
            "--version" => {
                println!("schreiber {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "--help" | "-h" => {
                println!("usage: schreiber [--sample] [PROJECT.schreiber]");
                return Ok(());
            }
            p => path = Some(PathBuf::from(p)),
        }
    }
    let result = run(eframe::Renderer::Wgpu, sample, path.clone());
    match result {
        Err(e) => {
            eprintln!("schreiber: the wgpu renderer failed ({e}), trying OpenGL");
            run(eframe::Renderer::Glow, sample, path)
        }
        ok => ok,
    }
}

fn run(renderer: eframe::Renderer, sample: bool, path: Option<PathBuf>) -> eframe::Result {
    let options = eframe::NativeOptions {
        renderer,
        viewport: egui::ViewportBuilder::default()
            .with_title("Schreiber")
            .with_app_id("schreiber")
            .with_inner_size([1360.0, 860.0])
            .with_min_inner_size([760.0, 480.0])
            .with_icon(window_icon()),
        event_loop_builder: x11_on_wslg(),
        ..Default::default()
    };
    eframe::run_native(
        "schreiber",
        options,
        Box::new(move |cc| {
            let prefs = SchreiberApp::load_prefs(cc.storage);
            let mut app = SchreiberApp::new(None, prefs);
            if sample {
                app.session = Some(Session::sample());
            } else if let Some(p) = path {
                app.open(p);
            }
            Ok(Box::new(app))
        }),
    )
}

fn window_icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/icon/schreiber-256.png"))
        .expect("embedded icon is a valid PNG")
}

/// Under WSLg the window opens through X11: WSLg's Wayland compositor
/// crashes when a client grows its cursor pool (microsoft/wslg#1386).
/// `SCHREIBER_WAYLAND=1` keeps Wayland.
#[cfg(target_os = "linux")]
fn x11_on_wslg() -> Option<eframe::EventLoopBuilderHook> {
    let kernel = std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
    let wsl = kernel.to_lowercase().contains("microsoft");
    let keep = std::env::var_os("SCHREIBER_WAYLAND").is_some_and(|v| !v.is_empty());
    if !wsl || keep || std::env::var_os("DISPLAY").is_none() {
        return None;
    }
    Some(Box::new(|builder| {
        use winit::platform::x11::EventLoopBuilderExtX11;
        builder.with_x11();
    }))
}

#[cfg(not(target_os = "linux"))]
fn x11_on_wslg() -> Option<eframe::EventLoopBuilderHook> {
    None
}
