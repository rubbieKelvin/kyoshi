# Milestone 5: File I/O — Save and Load .rsav

**Status:** ⬜ Pending

## Goal

Implement `.rsav` export (serialize current rig + pack assets into ZIP) and import (extract ZIP, deserialize, build document). Wire native file dialogs to toolbar buttons.

## Why fifth

Once the user can create and edit avatars, they need to save and load their work for it to be useful beyond a single session.

## Files to modify

- `crates/kyoshi-core/Cargo.toml` — add `zip` dependency
- `crates/kyoshi-core/src/io.rs` — new module: `export_rsav`, `import_rsav`, `save_rig_json`, `load_rig_json`
- `crates/kyoshi-core/src/lib.rs` — add `pub mod io;`
- `crates/kyoshi-core/tests/io_roundtrip.rs` — new test: RigDefinition → ZIP bytes → import → verify match
- `crates/kyoshi/src/ui/avatar_document.rs` — add `to_rig_definition()`, `asset_bytes` storage, `new_empty()` constructor
- `crates/kyoshi/src/ui/toolbar.rs` — wire "New Avatar", "Open", "Save" buttons
- `crates/kyoshi/Cargo.toml` — add `rfd` (Rust File Dialogs) dependency
- `crates/kyoshi/src/main.rs` — wire file dialog calls on button clicks, replace document entity on load/new

## Key implementation decisions

- **`.rsav` format**: ZIP archive containing `rig.json` at root and `assets/` directory with PNG files.
- **`Rig` → `RigDefinition` reverse conversion**: Map `NodeIndex` parent pointers back to string IDs (use node names). Note that `Transform2` has `Vec2` scale while `TransformDef` uses uniform `f32` scale — average x/y or use x for the serialized value.
- **`RigDefinition` → `Rig` forward conversion**: Already exists in `build_rig_from_definition`.
- **File dialogs**: Use `rfd::AsyncFileDialog` or synchronous `rfd::FileDialog` in a background executor spawned via `cx.spawn()`. On file selection: read bytes → `import_rsav` → parse → build `AvatarDocument` → replace entity. On save: serialize document → `export_rsav` → write bytes.
- **Asset bytes storage**: `HashMap<String, Vec<u8>>` on `AvatarDocument` stores raw PNG bytes keyed by asset filename. Populated on import, used for re-export. For procedural placeholder textures, skip including them in ZIP export.
- **"New Avatar"**: Replaces document entity with a fresh one (single root "body" node). Triggers full re-render via `cx.notify()`.

## Verification

- [ ] Click "New Avatar" → empty document with single root node, inspector shows it
- [ ] Click "Save" → native file dialog appears, save to `.rsav` → inspect ZIP manually (contains `rig.json` with correct structure)
- [ ] Click "Open" → select previously saved `.rsav` → document reloads with same hierarchy and properties
- [ ] Roundtrip: modify scale, physics → save → open → values preserved
- [ ] `cargo test` passes including new IO roundtrip test
