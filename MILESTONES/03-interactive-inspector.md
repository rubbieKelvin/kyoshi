# Milestone 3: Interactive Inspector and Layer Controls

**Status:** ✅ Complete

## Goal

Make the inspector panels actually editable — numeric inputs for transform and physics fields, visibility toggle, and wire the layer list for selection and add/remove operations.

## Why third

With sprites rendering and viewport interaction working, the user needs to actually edit parameters to configure the avatar.

## Files to modify

- `crates/kyoshi/src/ui/right_inspector.rs` — replace read-only `field_row` with interactive inputs
- `crates/kyoshi/src/ui/left_sidebar.rs` — wire `on_click` on layer rows, wire "+" button, add visibility toggle
- `crates/kyoshi/src/ui/avatar_document.rs` — add `add_new_node()`, `remove_node()`, improve mutation methods
- `crates/kyoshi/src/ui/mod.rs` — pass `WeakEntity<AvatarDocument>` to panels for dispatching mutations
- `crates/kyoshi-core/tests/document_mutations.rs` — new test file for add/remove/transform mutations

## Key implementation decisions

- **Pass document handle to panels**: Add `WeakEntity<AvatarDocument>` parameter to `left_sidebar`, `right_inspector`, etc. Panels can call `document.update(cx, |doc, doc_cx| doc.update_node_transform(...))` in event handlers. This preserves the pre-read data pattern while enabling write-back.
- **Transform editing**: Use gpui `TextInput` components (or simple text input elements) for x, y, rotation (degrees), scale_x, scale_y. On blur/enter, parse the value and dispatch to `AvatarDocument::update_node_transform`.
- **Physics editing**: Numeric inputs for stiffness and damping, plus an "Enable" toggle that adds/removes `NodePhysicsParams` from the node.
- **Visibility toggle**: Eye icon button in each layer row calling `toggle_node_visibility`.
- **Add node**: Creates a new root node (`parent: None`) with default name and identity transform. Requires rebuilding `Rig`, `PhysicsSim`, and `editor_states` vectors (topology change → new `Rig::try_new`).
- **Remove node**: Also requires topology rebuild. Children of removed nodes are reparented to root for MVP simplicity.

## Verification

- [x] Click a layer in sidebar → selection changes, inspector updates
- [x] Type a new X value in inspector → sprite moves in viewport in real time
- [x] Toggle visibility eye icon → sprite disappears/appears
- [x] Click "+" → new layer appears in list and viewport
- [x] Change stiffness value → hair spring motion changes visibly
- [x] Remove a node → it disappears from list and viewport
- [x] `cargo test` passes including new mutation tests (8/8)
