//! Center column: viewport with an internal tab strip.
//!
//! Phase 3 still keeps this minimal: a tab strip at the top, a placeholder
//! canvas underneath with subtle grid lines, and a faint corner overlay
//! reminding the user they can drop PNGs onto the window. Imported assets
//! and editor errors used to live here; both have moved to the bottom panel.

use egui::{Align2, Color32, FontId, Sense, Stroke, Ui};

use crate::editor_session::{EditorSession, ViewportTab};
use crate::ui::icons::Icon;
use crate::ui::tabs::tab_strip;

/// Pixel-spacing of the faint background grid drawn behind the placeholder text.
const GRID_SPACING_PX: f32 = 32.0;

/// Renders the viewport panel contents.
pub fn show(ui: &mut Ui, session: &mut EditorSession) {
    draw_viewport_header(ui, session);
    ui.separator();
    draw_active_tab(ui, session);
}

/// Top strip: tabs on the left, supplementary info on the right.
fn draw_viewport_header(ui: &mut Ui, session: &mut EditorSession) {
    ui.horizontal(|row_ui| {
        let tabs = [ViewportTab::Preview];
        tab_strip(row_ui, &tabs, &mut session.viewport_active_tab);
        row_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |right_ui| {
            right_ui.weak(format!(
                "current state: {}",
                session.animation.current_state(),
            ));
        });
    });
}

/// Dispatches to the renderer for whichever viewport tab is currently active.
fn draw_active_tab(ui: &mut Ui, session: &mut EditorSession) {
    match session.viewport_active_tab {
        ViewportTab::Preview => draw_preview_canvas(ui, session),
    }
}

/// Renders the placeholder preview canvas with grid lines and a faint drop hint.
fn draw_preview_canvas(ui: &mut Ui, _session: &mut EditorSession) {
    let canvas_size = ui.available_size_before_wrap();
    let (canvas_rect, _response) = ui.allocate_exact_size(canvas_size, Sense::hover());
    let painter = ui.painter_at(canvas_rect);

    let grid_color = Color32::from_gray(40);
    let mut horizontal_y = canvas_rect.top();
    while horizontal_y < canvas_rect.bottom() {
        painter.line_segment(
            [
                egui::pos2(canvas_rect.left(), horizontal_y),
                egui::pos2(canvas_rect.right(), horizontal_y),
            ],
            Stroke::new(1.0, grid_color),
        );
        horizontal_y += GRID_SPACING_PX;
    }
    let mut vertical_x = canvas_rect.left();
    while vertical_x < canvas_rect.right() {
        painter.line_segment(
            [
                egui::pos2(vertical_x, canvas_rect.top()),
                egui::pos2(vertical_x, canvas_rect.bottom()),
            ],
            Stroke::new(1.0, grid_color),
        );
        vertical_x += GRID_SPACING_PX;
    }

    painter.rect_stroke(
        canvas_rect,
        4.0,
        Stroke::new(1.0, Color32::from_gray(60)),
        egui::StrokeKind::Inside,
    );

    painter.text(
        canvas_rect.center(),
        Align2::CENTER_CENTER,
        "preview pending wgpu integration",
        FontId::proportional(14.0),
        Color32::from_gray(120),
    );

    let drop_hint_pos = egui::pos2(canvas_rect.left() + 8.0, canvas_rect.bottom() - 14.0);
    painter.text(
        drop_hint_pos,
        Align2::LEFT_BOTTOM,
        format!("{} drop PNGs here", Icon::DropFile.glyph()),
        FontId::proportional(11.0),
        Color32::from_gray(80),
    );
}
