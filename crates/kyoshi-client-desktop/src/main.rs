#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use kyoshi_ui::KyoshiApp;

fn main() -> eframe::Result<()> {
    env_logger::init();

    let native_options = eframe::NativeOptions::default();

    return eframe::run_native(
        "Stream kyoshi Engine",
        native_options,
        Box::new(|cc| Ok(Box::new(KyoshiApp::new(cc)))),
    );
}
