//! Viewport canvas: renders the grid overlay and layered sprite images,
//! and handles click-to-select, pan, and zoom interactions.
//!
//! `ViewportCanvas` is a gpui [`Entity`] so it can own mutable camera state
//! (`pan_offset`, `zoom`) and wire mouse event handlers via [`Context::listener`].

use glam::Vec2;
use gpui::*;
use gpui_component::v_flex;

use crate::ui::avatar_document::AvatarDocument;
use crate::ui::ViewportNodeData;

const GRID_SPACING: f32 = 40.0;
const GRID_LINES_H: usize = 30;
const GRID_LINES_V: usize = 30;

/// Center of the world grid in pixel coordinates (the world origin in screen space).
const GRID_CENTER_X: f32 = GRID_SPACING * 7.5;
const GRID_CENTER_Y: f32 = GRID_SPACING * 6.0;

/// Default sprite size in pixels when no `RenderImage` size is known.
const DEFAULT_SPRITE_SIZE_PX: f32 = 128.0;

// ---------------------------------------------------------------------------
// Entity
// ---------------------------------------------------------------------------

/// Interactive viewport entity: reads rig state from the document and renders
/// sprites with camera transforms.
pub struct ViewportCanvas {
    /// Handle to the central document for reading node data and dispatching selections.
    document: WeakEntity<AvatarDocument>,
    /// World-space pan offset (accumulated from middle-mouse drags, in rig units).
    pan_offset: Vec2,
    /// Zoom factor (1.0 = default, clamped to `[0.1, 10.0]`).
    zoom: f32,
    /// Anchor point for the current middle-mouse pan drag in screen pixels, or `None`.
    drag_anchor: Option<(f32, f32)>,
}

impl ViewportCanvas {
    /// Create a new viewport bound to the given document.
    pub fn new(document: WeakEntity<AvatarDocument>) -> Self {
        return Self {
            document,
            pan_offset: Vec2::ZERO,
            zoom: 1.0,
            drag_anchor: None,
        };
    }

    // -----------------------------------------------------------------------
    // Camera helpers (all math in plain `f32` to avoid `Pixels` arithmetic)
    // -----------------------------------------------------------------------

    /// Convert a world-space point to screen pixel coordinates.
    fn world_to_screen(&self, world: Vec2) -> (f32, f32) {
        let sx = GRID_CENTER_X + (world.x + self.pan_offset.x) * self.zoom;
        let sy = GRID_CENTER_Y + (world.y + self.pan_offset.y) * self.zoom;
        return (sx, sy);
    }

    /// Convert screen pixel coordinates to a world-space point.
    fn screen_to_world(&self, screen_x: f32, screen_y: f32) -> Vec2 {
        let wx = (screen_x - GRID_CENTER_X) / self.zoom - self.pan_offset.x;
        let wy = (screen_y - GRID_CENTER_Y) / self.zoom - self.pan_offset.y;
        return Vec2::new(wx, wy);
    }

    // -----------------------------------------------------------------------
    // Hit-testing
    // -----------------------------------------------------------------------

    /// Find the topmost node whose world-space AABB contains `world_point`.
    ///
    /// Iterates front-to-back (reverse propagation order) so later-drawn
    /// (visually topmost) nodes are tested first.
    fn hit_test(
        &self,
        world_point: Vec2,
        node_data: &[ViewportNodeData],
        rig: &kyoshi_core::prelude::Rig,
    ) -> Option<kyoshi_core::prelude::NodeIndex> {
        let order = rig.propagation_order();
        // Walk in reverse: topmost paint → first hit wins.
        for &node_index in order.iter().rev() {
            let data = &node_data[node_index.index()];
            let half_w = DEFAULT_SPRITE_SIZE_PX * data.world_scale.0 * 0.5;
            let half_h = DEFAULT_SPRITE_SIZE_PX * data.world_scale.1 * 0.5;
            let left = data.world_x - half_w;
            let right = data.world_x + half_w;
            let top = data.world_y - half_h;
            let bottom = data.world_y + half_h;
            if world_point.x >= left
                && world_point.x <= right
                && world_point.y >= top
                && world_point.y <= bottom
            {
                return Some(node_index);
            }
        }
        return None;
    }
}

// ---------------------------------------------------------------------------
// Render
// ---------------------------------------------------------------------------

impl Render for ViewportCanvas {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Read node data from the document.
        let node_data: Vec<ViewportNodeData> = self
            .document
            .read_with(cx, |doc, _cx| {
                let transforms = doc.compute_world_transforms();
                doc.rig
                    .nodes()
                    .iter()
                    .enumerate()
                    .filter_map(|(array_index, node)| {
                        let visible = doc
                            .editor_states
                            .get(array_index)
                            .map(|s| s.visible)
                            .unwrap_or(true);
                        if !visible {
                            return None;
                        }
                        let world_affine = transforms[array_index];
                        let (world_scale, world_rotation, world_translation) =
                            world_affine.to_scale_angle_translation();
                        let sprite = doc.sprite_for_asset(&node.name);
                        Some(ViewportNodeData {
                            name: node.name.clone(),
                            world_x: world_translation.x,
                            world_y: world_translation.y,
                            world_rotation,
                            world_scale: (world_scale.x, world_scale.y),
                            is_selected: doc.selected_node
                                == Some(kyoshi_core::prelude::NodeIndex(array_index as u32)),
                            sprite,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        // Build grid lines (transformed by camera).
        let horizontal_lines: Vec<AnyElement> = (0..GRID_LINES_H)
            .map(|i| {
                let world_y = (i as f32) * GRID_SPACING - GRID_CENTER_Y;
                let (_sx, sy) = self.world_to_screen(Vec2::new(0.0, world_y));
                div()
                    .absolute()
                    .top(px(sy))
                    .left(px(0.))
                    .right(px(0.))
                    .h(px(1.))
                    .bg(rgb(0x252525))
                    .into_any_element()
            })
            .collect();

        let vertical_lines: Vec<AnyElement> = (0..GRID_LINES_V)
            .map(|i| {
                let world_x = (i as f32) * GRID_SPACING - GRID_CENTER_X;
                let (sx, _sy) = self.world_to_screen(Vec2::new(world_x, 0.0));
                div()
                    .absolute()
                    .left(px(sx))
                    .top(px(0.))
                    .bottom(px(0.))
                    .w(px(1.))
                    .bg(rgb(0x252525))
                    .into_any_element()
            })
            .collect();

        // Grid origin crosshair (world (0,0)).
        let (origin_sx, origin_sy) = self.world_to_screen(Vec2::ZERO);

        // Build sprite elements in propagation order (parent before child → children paint on top).
        let sprites: Vec<AnyElement> = {
            // We need the rig's propagation order for correct z-sorting.
            let order: Vec<kyoshi_core::prelude::NodeIndex> = self
                .document
                .read_with(cx, |doc, _cx| doc.rig.propagation_order().to_vec())
                .unwrap_or_default();

            order
                .into_iter()
                .filter_map(|ni| {
                    let data = node_data.get(ni.index())?;
                    let (sx, sy) = self.world_to_screen(Vec2::new(data.world_x, data.world_y));
                    let sprite_w = DEFAULT_SPRITE_SIZE_PX * data.world_scale.0 * self.zoom;
                    let sprite_h = DEFAULT_SPRITE_SIZE_PX * data.world_scale.1 * self.zoom;
                    let half_w = sprite_w * 0.5;
                    let half_h = sprite_h * 0.5;

                    let border_color = if data.is_selected {
                        rgb(0xffaa33)
                    } else {
                        rgb(0x444444)
                    };

                    let inner: AnyElement = if let Some(sprite) = &data.sprite {
                        img(sprite.clone())
                            .object_fit(gpui::ObjectFit::Fill)
                            .w(px(sprite_w))
                            .h(px(sprite_h))
                            .into_any_element()
                    } else {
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

                    Some(
                        div()
                            .absolute()
                            .left(px(sx - half_w))
                            .top(px(sy - half_h))
                            .w(px(sprite_w))
                            .h(px(sprite_h))
                            .border_1()
                            .border_color(border_color)
                            .child(inner)
                            .into_any_element(),
                    )
                })
                .collect()
        };

        v_flex()
            .size_full()
            .relative()
            .bg(rgb(0x1e1e1e))
            .overflow_hidden()
            // --- Mouse event handlers ---
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(
                    |this: &mut Self, event: &MouseDownEvent, _window, cx| {
                        let sx = f32::from(event.position.x);
                        let sy = f32::from(event.position.y);
                        let world_pos = this.screen_to_world(sx, sy);
                        // Read rig for hit-testing.
                        let hit = this
                            .document
                            .read_with(cx, |doc, _cx| {
                                let node_data: Vec<ViewportNodeData> = doc
                                    .rig
                                    .nodes()
                                    .iter()
                                    .enumerate()
                                    .map(|(i, node)| {
                                        let transforms = doc.compute_world_transforms();
                                        let world_affine = transforms[i];
                                        let (ws, _wr, wt) =
                                            world_affine.to_scale_angle_translation();
                                        ViewportNodeData {
                                            name: node.name.clone(),
                                            world_x: wt.x,
                                            world_y: wt.y,
                                            world_rotation: 0.0,
                                            world_scale: (ws.x, ws.y),
                                            is_selected: false,
                                            sprite: None,
                                        }
                                    })
                                    .collect();
                                this.hit_test(world_pos, &node_data, &doc.rig)
                            })
                            .unwrap_or(None);
                        this.document
                            .update(cx, |doc, doc_cx| doc.select_node(hit, doc_cx))
                            .ok();
                        cx.notify();
                    },
                ),
            )
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(
                    |this: &mut Self, event: &MouseDownEvent, _window, _cx| {
                        let sx = f32::from(event.position.x);
                        let sy = f32::from(event.position.y);
                        this.drag_anchor = Some((sx, sy));
                    },
                ),
            )
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(
                    |this: &mut Self, _event: &MouseUpEvent, _window, _cx| {
                        this.drag_anchor = None;
                    },
                ),
            )
            .on_mouse_move(cx.listener(
                |this: &mut Self, event: &MouseMoveEvent, _window, cx| {
                    if let Some((anchor_x, anchor_y)) = this.drag_anchor {
                        let sx = f32::from(event.position.x);
                        let sy = f32::from(event.position.y);
                        let delta_x = sx - anchor_x;
                        let delta_y = sy - anchor_y;
                        this.pan_offset.x += delta_x / this.zoom;
                        this.pan_offset.y += delta_y / this.zoom;
                        this.drag_anchor = Some((sx, sy));
                        cx.notify();
                    }
                },
            ))
            .on_scroll_wheel(cx.listener(
                |this: &mut Self, event: &ScrollWheelEvent, window, cx| {
                    let delta = event.delta.pixel_delta(window.line_height());
                    let dy = f32::from(delta.y);
                    this.zoom *= 1.0 + dy * 0.001;
                    this.zoom = this.zoom.clamp(0.1, 10.0);
                    cx.notify();
                },
            ))
            // --- Grid ---
            .children(horizontal_lines)
            .children(vertical_lines)
            .child(
                div()
                    .absolute()
                    .left(px(origin_sx))
                    .top(px(0.))
                    .bottom(px(0.))
                    .w(px(1.))
                    .bg(rgb(0x333333)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(origin_sy))
                    .left(px(0.))
                    .right(px(0.))
                    .h(px(1.))
                    .bg(rgb(0x333333)),
            )
            .children(sprites)
    }
}
