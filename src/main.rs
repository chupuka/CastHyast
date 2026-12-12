#![windows_subsystem = "windows"]

mod api;
mod app;
mod audio;
mod config;
mod hotkey;
mod inject;
mod tray;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("CastHyast")
            .with_decorations(false)
            .with_always_on_top()
            .with_resizable(false)
            .with_transparent(true)
            .with_active(false)
            .with_inner_size(egui::vec2(440.0, 132.0)),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "CastHyast",
        options,
        Box::new(|creation| Ok(Box::new(app::CastApp::new(creation)))),
    )
}
