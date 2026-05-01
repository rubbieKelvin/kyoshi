//! Bottom panel: tabbed host for Animation / Assets / Log.
//!
//! The panel renders a thin header strip with tab buttons and an error
//! counter, then delegates the body to whichever sub-panel matches the
//! current [`BottomTab`]. Mounted from [`crate::lib`] via `Panel::bottom`.

use egui::{Color32, RichText, Ui};

use crate::editor_session::{BottomTab, EditorSession};
use crate::panels::{assets, log, state_machine};
use crate::ui::icons::Icon;
use crate::ui::tabs::tab_strip;

/// Renders the bottom panel contents.
pub fn show(ui: &mut Ui, session: &mut EditorSession) {
    draw_bottom_header(ui, session);
    ui.separator();
    draw_active_tab(ui, session);
}

/// Header strip: tabs on the left, error counter on the right.
fn draw_bottom_header(ui: &mut Ui, session: &mut EditorSession) {
    ui.horizontal(|row_ui| {
        let tabs = BottomTab::all();
        tab_strip(row_ui, &tabs, &mut session.bottom_active_tab);

        let error_count = session.error_count();
        row_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |right_ui| {
            if error_count > 0 {
                let error_color = Color32::from_rgb(0xd0, 0x55, 0x55);
                right_ui.add(egui::Label::new(
                    RichText::new(format!("{} {} errors", Icon::Error.glyph(), error_count))
                        .small()
                        .color(error_color),
                ));
            }
        });
    });
}

/// Dispatches body rendering to the matching tab module.
fn draw_active_tab(ui: &mut Ui, session: &mut EditorSession) {
    match session.bottom_active_tab {
        BottomTab::Animation => state_machine::show(ui, session),
        BottomTab::Assets => assets::show(ui, session),
        BottomTab::Log => log::show(ui, session),
    }
}
