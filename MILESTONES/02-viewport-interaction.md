# Milestone 2: Viewport Interaction (Pan, Zoom, Click-to-Select)

**Status:** ⬜ Pending

## Goal

Make the viewport interactive — click sprites to select them, pan the canvas with mouse drag, zoom with scroll wheel.

## Why second

Once sprites are visible (Milestone 1), the user needs to interact with them to make the editor useful. Click-to-select is the primary navigation mechanism.

## Files to modify

- `crates/kyoshi/src/ui/canvas.rs` — major rewrite: convert from pure function to gpui `Entity<ViewportCanvas>` struct with camera state and event handlers
- `crates/kyoshi/src/ui/mod.rs` — extend `ViewportNodeData` with world-space bounding box (computed from sprite size + world transform)
- `crates/kyoshi/src/main.rs` — replace `avatar_viewport(node_markers)` call with entity construction, pass document handle

## Key implementation decisions

- **Camera model**: `world_to_screen(p) = (p + pan_offset) * zoom + viewport_center`. `screen_to_world(p) = (p - viewport_center) / zoom - pan_offset`.
- **Hit-testing**: Iterate nodes front-to-back (reverse propagation order — topmost paint first in hit-test). Transform click point from screen to world space. Test point against each sprite's world-space AABB. Select the first (topmost) hit.
- **Pan**: Track `on_drag(MouseButton::Middle)` or a modifier key + left drag. Accumulate delta into `pan_offset`.
- **Zoom**: `on_scroll` adjusts `zoom *= 1.0 + delta_y * 0.001`, clamped to `[0.1, 10.0]`.
- **Selection dispatch**: ViewportCanvas holds `WeakEntity<AvatarDocument>` and calls `document.update(cx, |doc, doc_cx| doc.select_node(Some(hit_node), doc_cx))`.
- **Grid lines** transform with camera (they live in world space).

## Verification

- [ ] Click on a sprite in viewport → inspector panel updates to show that node's properties
- [ ] Scroll wheel → canvas zooms in/out
- [ ] Middle-mouse drag → canvas pans
- [ ] Selection highlight (orange dot or border) follows whichever node was clicked in viewport
- [ ] Clicking empty space could deselect, or keep current selection (TBD)
- [ ] `cargo test` passes
