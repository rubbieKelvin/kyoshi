//! Center column: viewport with an internal tab strip.
//!
//! The preview tab now delegates to a `wgpu` paint callback through
//! [`ViewportGpuBridge`] when the host runs on the wgpu backend. When the
//! bridge is unavailable (eg. tests, glow renderer) we fall back to the
//! original CPU placeholder so the layout still looks alive.

use egui::{Align2, Color32, FontId, Sense, Stroke, Ui};

use crate::editor_session::{EditorSession, ViewportTab};
use crate::ui::icons::Icon;
use crate::ui::tabs::tab_strip;
use crate::viewport_gpu::ViewportGpuBridge;

/// Pixel-spacing of the faint background grid drawn behind the placeholder text.
const GRID_SPACING_PX: f32 = 32.0;

/// Renders the viewport panel contents. `viewport_gpu` is `None` when the host
/// is not running on a wgpu backend; in that case we draw the CPU placeholder.
pub fn show(ui: &mut Ui, session: &mut EditorSession, viewport_gpu: Option<&ViewportGpuBridge>) {
    draw_viewport_header(ui, session);
    ui.separator();
    draw_active_tab(ui, session, viewport_gpu);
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
fn draw_active_tab(
    ui: &mut Ui,
    session: &mut EditorSession,
    viewport_gpu: Option<&ViewportGpuBridge>,
) {
    match session.viewport_active_tab {
        ViewportTab::Preview => match viewport_gpu {
            Some(bridge) => draw_preview_canvas_gpu(ui, bridge),
            None => draw_preview_canvas_cpu(ui),
        },
    }
}

/// Issues a wgpu paint callback covering the entire preview rect, then layers
/// a single-line drop hint on top so users know they can keep dropping PNGs.
fn draw_preview_canvas_gpu(ui: &mut Ui, viewport_gpu: &ViewportGpuBridge) {
    let canvas_size = ui.available_size_before_wrap();
    let (canvas_rect, _response) = ui.allocate_exact_size(canvas_size, Sense::hover());

    ui.painter()
        .add(viewport_gpu.paint_callback(canvas_rect));

    let drop_hint_pos = egui::pos2(canvas_rect.left() + 8.0, canvas_rect.bottom() - 14.0);
    ui.painter().text(
        drop_hint_pos,
        Align2::LEFT_BOTTOM,
        format!("{} drop PNGs here", Icon::DropFile.glyph()),
        FontId::proportional(11.0),
        Color32::from_gray(160),
    );
}

/// CPU fallback used when the host is not running on the wgpu backend; keeps
/// the original grid placeholder so the layout still looks alive.
fn draw_preview_canvas_cpu(ui: &mut Ui) {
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
        "wgpu backend unavailable",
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
