mod app;
mod csv_export;
mod desktop;
mod i18n;
mod journal;
mod model;
mod paths;
mod prefs;
mod timeline;
mod tracker;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1300.0, 720.0])
            .with_min_inner_size([800.0, 500.0])
            .with_title("Session Timeline")
            .with_app_id("session-timeline")
            .with_decorations(true)
            .with_resizable(true),
        ..Default::default()
    };
    eframe::run_native(
        "Session Timeline",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
