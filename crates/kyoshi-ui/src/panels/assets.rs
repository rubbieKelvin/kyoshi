//! Bottom-panel "Assets" tab: list of imported PNGs with thumbnails.
//!
//! Extracted from the previous viewport panel where the list was bolted under
//! the canvas. The renderer here is purely passive — drag-and-drop ingestion
//! still happens in [`crate::ingest_dropped_files`].

use egui::{ScrollArea, Ui, Vec2};

use crate::editor_session::EditorSession;
use crate::ui::icons::Icon;

/// Pixel size of the dropped-asset preview thumbnails.
const ASSET_THUMBNAIL_PX: f32 = 48.0;

/// Renders the imported asset list.
pub fn show(ui: &mut Ui, session: &mut EditorSession) {
    ui.horizontal(|row_ui| {
        row_ui.strong(format!("{}  Imported assets", Icon::Image.glyph()));
        row_ui.weak(format!("({})", session.dropped_assets.len()));
    });
    ui.separator();

    if session.dropped_assets.is_empty() {
        ui.weak("Drop PNG files anywhere in the window to import.");
        return;
    }

    ScrollArea::vertical().show(ui, |scroll_ui| {
        for asset in &session.dropped_assets {
            scroll_ui.horizontal(|row_ui| {
                if let Some(texture_handle) = &asset.texture {
                    row_ui.image((texture_handle.id(), Vec2::splat(ASSET_THUMBNAIL_PX)));
                } else {
                    row_ui.add_space(ASSET_THUMBNAIL_PX);
                }
                row_ui.vertical(|info_ui| {
                    info_ui.strong(&asset.label);
                    info_ui.weak(&asset.status);
                });
            });
            scroll_ui.separator();
        }
    });
}
