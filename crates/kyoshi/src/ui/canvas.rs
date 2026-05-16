//! Viewport canvas: renders the grid overlay and node position markers.
//!
//! All node state is pre-read by the parent and passed as [`ViewportNodeData`] values.

use gpui::*;
use gpui_component::v_flex;

use crate::ui::ViewportNodeData;

const GRID_SPACING: f32 = 40.0;
const GRID_LINES_H: usize = 30;
const GRID_LINES_V: usize = 30;

/// Center of the world grid in pixel coordinates.
const GRID_CENTER_X: f32 = GRID_SPACING * 7.5;
const GRID_CENTER_Y: f32 = GRID_SPACING * 6.0;

/// Size of each node position dot.
const NODE_DOT_SIZE: f32 = 8.0;

/// Viewport with grid background + node position markers.
pub fn avatar_viewport(node_markers: Vec<ViewportNodeData>) -> impl IntoElement {
    // Build grid lines.
    let horizontal_lines: Vec<_> = (0..GRID_LINES_H)
        .map(|i| {
            let top = px((i as f32 + 1.0) * GRID_SPACING);
            div()
                .absolute()
                .top(top)
                .left(px(0.))
                .right(px(0.))
                .h(px(1.))
                .bg(rgb(0x252525))
                .into_any_element()
        })
        .collect();

    let vertical_lines: Vec<_> = (0..GRID_LINES_V)
        .map(|i| {
            let left = px((i as f32 + 1.0) * GRID_SPACING);
            div()
                .absolute()
                .left(left)
                .top(px(0.))
                .bottom(px(0.))
                .w(px(1.))
                .bg(rgb(0x252525))
                .into_any_element()
        })
        .collect();

    let center_x = px(GRID_CENTER_X);
    let center_y = px(GRID_CENTER_Y);

    // Build node position markers.
    let markers: Vec<AnyElement> = node_markers
        .into_iter()
        .map(|data| {
            let screen_x = GRID_CENTER_X + data.world_x;
            let screen_y = GRID_CENTER_Y + data.world_y;

            let dot_color = if data.is_selected {
                rgb(0xffaa33)
            } else {
                rgb(0x4488cc)
            };

            let dot_size = px(NODE_DOT_SIZE);

            div()
                .absolute()
                .left(px(screen_x - NODE_DOT_SIZE / 2.0))
                .top(px(screen_y - NODE_DOT_SIZE / 2.0))
                .w(dot_size)
                .h(dot_size)
                .rounded_full()
                .bg(dot_color)
                .shadow_sm()
                .into_any_element()
        })
        .collect();

    v_flex()
        .size_full()
        .relative()
        .bg(rgb(0x1e1e1e))
        .overflow_hidden()
        .children(horizontal_lines)
        .children(vertical_lines)
        .child(
            div()
                .absolute()
                .left(center_x)
                .top(px(0.))
                .bottom(px(0.))
                .w(px(1.))
                .bg(rgb(0x333333)),
        )
        .child(
            div()
                .absolute()
                .top(center_y)
                .left(px(0.))
                .right(px(0.))
                .h(px(1.))
                .bg(rgb(0x333333)),
        )
        .children(markers)
}
