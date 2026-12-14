use std::time::Duration;

use eframe::{NativeOptions, Renderer};
use egui::ViewportBuilder;

use idbx::app::IdbxApp;
use idbx::data::SqliteDataSource;
use idbx::theme::{ThemeConfig, ThemeWatcher};
use idbx::ui::theme_bridge::apply_theme_to_context;

fn main() -> Result<(), eframe::Error> {
    let options = NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("IDBX")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1024.0, 680.0]),
        renderer: Renderer::Glow,
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        "IDBX",
        options,
        Box::new(|cc| {
            let watcher = ThemeWatcher::with_fallback(
                "theme.toml",
                Duration::from_millis(250),
                ThemeConfig::default(),
            )?;
            let data_source = SqliteDataSource::open("idbx.db")?;
            let app = IdbxApp::new(watcher, Box::new(data_source))?;
            let _ = apply_theme_to_context(&cc.egui_ctx, app.theme());
            Ok(Box::new(app))
        }),
    )
}
