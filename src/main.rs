#![windows_subsystem = "windows"]

mod api;
mod app;
mod audio;
mod config;
mod platform;
mod ssh_tunnel;
mod ui;

fn load_app_icon() -> Option<std::sync::Arc<egui::IconData>> {
    let img = image::load_from_memory(include_bytes!("../assets/icon.png"))
        .ok()?
        .to_rgba8();
    let (width, height) = (img.width(), img.height());
    Some(std::sync::Arc::new(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    }))
}

fn main() -> eframe::Result<()> {
    let Some(_single_instance) = platform::acquire_single_instance() else {
        return Ok(());
    };
    platform::start_show_pipe_server();
    if let Ok(exe_path) = std::env::current_exe() {
        let _ = std::fs::remove_file(format!("{}.old", exe_path.display()));
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("CastHyast")
        .with_decorations(false)
        .with_always_on_top()
        .with_resizable(false)
        .with_transparent(true)
        .with_active(false)
        .with_inner_size(egui::vec2(440.0, 108.0));
    let saved = config::Config::load();
    if let (Some(x), Some(y)) = (saved.window_x, saved.window_y) {
        if x >= -100.0 && y >= -50.0 {
            viewport = viewport.with_position(egui::pos2(x, y));
        }
    }
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "CastHyast",
        options,
        Box::new(|c| Ok(Box::new(app::CastApp::new(c)))),
    )
}
