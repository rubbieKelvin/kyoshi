#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::ViewportBuilder;
use kyoshi_ui::KyoshiApp;

/// Default initial window size on first launch.
const INITIAL_WINDOW_WIDTH: f32 = 1280.0;
/// Default initial window size on first launch.
const INITIAL_WINDOW_HEIGHT: f32 = 800.0;
/// Hard floor for the window size; anything smaller compresses our panels too far.
const MIN_WINDOW_WIDTH: f32 = 800.0;
/// Hard floor for the window height.
const MIN_WINDOW_HEIGHT: f32 = 500.0;

fn main() -> eframe::Result<()> {
    env_logger::init();

    let viewport_builder = build_viewport();
    let native_options = eframe::NativeOptions {
        viewport: viewport_builder,
        ..Default::default()
    };

    return eframe::run_native(
        "Stream kyoshi Engine",
        native_options,
        Box::new(|cc| Ok(Box::new(KyoshiApp::new(cc)))),
    );
}

/// Builds the viewport configuration that hides the platform-default title
/// bar so our custom top bar can act as the application chrome.
///
/// On macOS we still want the traffic-light controls (close / minimize /
/// maximize), so we keep `decorations` on and instead hide the titlebar
/// surface plus the title text. Combined with `fullsize_content_view` this
/// lets our top panel render right under where the title used to be while
/// the traffic lights stay overlaid in the top-left. On Linux/Windows the
/// macOS-only flags no-op and the OS chrome stays as-is for now.
fn build_viewport() -> ViewportBuilder {
    return ViewportBuilder::default()
        .with_inner_size([INITIAL_WINDOW_WIDTH, INITIAL_WINDOW_HEIGHT])
        .with_min_inner_size([MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT])
        .with_decorations(true)
        .with_titlebar_shown(false)
        .with_title_shown(false)
        .with_fullsize_content_view(true);
}
