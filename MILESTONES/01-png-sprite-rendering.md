# Milestone 1: PNG Sprite Rendering in Viewport

**Status:** ✅ Complete

## Goal

Replace colored dots in the viewport with actual PNG sprites at correct world-space positions, z-ordered by hierarchy depth (back-to-front from `propagation_order`).

## Why first

Without real sprite layers visible, nothing else about the tool has visual meaning — the viewport currently shows colored dots on a grid, not an avatar.

## Files to modify

- `crates/kyoshi/Cargo.toml` — add `image` dependency (already in workspace deps)
- `crates/kyoshi/src/ui/avatar_document.rs` — add `sprite_cache: HashMap<String, Arc<RenderImage>>`, sprite loading method, sprite accessor
- `crates/kyoshi/src/ui/mod.rs` — extend `ViewportNodeData` with `sprite: Option<Arc<RenderImage>>`, `world_rotation: f32`, `world_scale: Vec2`
- `crates/kyoshi/src/ui/canvas.rs` — rewrite to render absolute-positioned `img()` elements instead of colored dots
- `crates/kyoshi/src/main.rs` — call sprite loading after document creation, pass sprite references through viewport data

## Key implementation decisions

- **Use gpui's built-in image pipeline**: `Image::from_bytes(ImageFormat::Png, bytes)` → `image.use_render_image(window, cx)` → `Arc<RenderImage>` → render via `img(element)`. No raw wgpu pipelines needed.
- **Procedural placeholder textures**: Since real PNG files don't exist yet, generate solid-color procedural `RenderImage` values (one color per node) using gpui's `Image` API. Real PNG loading can be added later via `include_bytes!`.
- **z-ordering**: Iterate `rig.propagation_order()` (parent-before-child preorder). In HTML-derived stacking, later elements paint on top, so this naturally places children over parents.
- **World-space positioning**: Extract translation, rotation, and scale from the world `Affine2` matrices already computed by `compute_world_transforms()`. Position `img()` elements via absolute positioning with CSS transforms.

## Verification

- [x] Launch app → 7 colored/textured rectangles visible in viewport at correct hierarchy positions
- [x] Hair layers (hair-back, hair-front) visibly jitter from spring physics
- [x] Sidebar selection highlight still works
- [x] Sprites are z-ordered correctly (children render on top of parents)
- [x] `cargo test -p kyoshi-core` passes all existing tests
