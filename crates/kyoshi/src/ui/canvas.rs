//! Viewport canvas: renders the grid overlay and layered sprite images.
//!
//! All node state is pre-read by the parent and passed as [`ViewportNodeData`] values.
//! Sprites are rendered as gpui `img()` elements positioned via world-space transforms,
//! z-ordered by hierarchy depth (children paint on top of parents).

use gpui::*;
use gpui_component::v_flex;

use crate::ui::ViewportNodeData;

const GRID_SPACING: f32 = 40.0;
const GRID_LINES_H: usize = 30;
const GRID_LINES_V: usize = 30;

/// Center of the world grid in pixel coordinates.
const GRID_CENTER_X: f32 = GRID_SPACING * 7.5;
const GRID_CENTER_Y: f32 = GRID_SPACING * 6.0;

/// Default size in pixels for a sprite when no RenderImage size is known (square).
const DEFAULT_SPRITE_SIZE_PX: f32 = 128.0;

/// Viewport with grid background + layered sprite images.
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

    // Build sprite elements. Iterate in propagation order (parent-before-child)
    // so that children paint on top of parents in HTML-derived z-stacking.
    let sprites: Vec<AnyElement> = node_markers
        .into_iter()
        .map(|data| {
            // Compute screen-space position from world coordinates (origin at sprite center).
            let screen_x = GRID_CENTER_X + data.world_x;
            let screen_y = GRID_CENTER_Y + data.world_y;

            // Sprite half-size for centering.
            let half_w = DEFAULT_SPRITE_SIZE_PX / 2.0 * data.world_scale.0;
            let half_h = DEFAULT_SPRITE_SIZE_PX / 2.0 * data.world_scale.1;
            let sprite_w = DEFAULT_SPRITE_SIZE_PX * data.world_scale.0;
            let sprite_h = DEFAULT_SPRITE_SIZE_PX * data.world_scale.1;

            // Selection border color.
            let border_color = if data.is_selected {
                rgb(0xffaa33)
            } else {
                rgb(0x444444)
            };

            // Build the sprite container, positioned so the world origin is at sprite center.
            let container = div()
                .absolute()
                .left(px(screen_x - half_w))
                .top(px(screen_y - half_h))
                .w(px(sprite_w))
                .h(px(sprite_h))
                .border_1()
                .border_color(border_color);

            // If we have a RenderImage, render it as an img element inside the
            // sized container. Otherwise show a colored dot as a fallback.
            let inner: AnyElement = if let Some(sprite) = data.sprite {
                img(sprite)
                    .object_fit(gpui::ObjectFit::Fill)
                    .w(px(DEFAULT_SPRITE_SIZE_PX))
                    .h(px(DEFAULT_SPRITE_SIZE_PX))
                    .into_any_element()
            } else {
                // Fallback colored dot (same as before).
                div()
                    .w(px(8.))
                    .h(px(8.))
                    .rounded_full()
                    .bg(if data.is_selected {
                        rgb(0xffaa33)
                    } else {
                        rgb(0x4488cc)
                    })
                    .shadow_sm()
                    .into_any_element()
            };

            container.child(inner).into_any_element()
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
        .children(sprites)
}
