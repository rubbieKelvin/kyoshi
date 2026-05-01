// This crate only does anything on the wasm32 target; on native targets it
// compiles to an empty rlib so it can still participate in the workspace
// `cargo check` without dragging in browser-only types.
#![cfg(target_arch = "wasm32")]

use kyoshi_ui::KyoshiApp;
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

/// Entry point invoked from JavaScript. Pass the id of an existing
/// `<canvas>` element; eframe takes over from there.
#[wasm_bindgen]
pub async fn start(canvas_id: String) -> Result<(), JsValue> {
    console_error_panic_hook::set_once();

    let canvas = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(&canvas_id))
        .and_then(|el| el.dyn_into::<HtmlCanvasElement>().ok())
        .ok_or_else(|| JsValue::from_str("canvas element not found"))?;

    let web_options = eframe::WebOptions::default();

    return eframe::WebRunner::new()
        .start(
            canvas,
            web_options,
            Box::new(|cc| Ok(Box::new(KyoshiApp::new(cc)))),
        )
        .await
        .map_err(|e| JsValue::from_str(&format!("eframe start failed: {e:?}")));
}
