# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project overview

Kyoshi is a desktop-only Rust application for creating, rigging, and previewing procedural 2D avatars. It uses **wgpu** for GPU rendering and **gpui** (Zed's UI framework) for the native UI. No browser, no web views, no Electron — the entire stack is native Rust.

At the MVP level, the goal is a **PNGTuber lookalike** — a 2D avatar composed of layered PNG sprites on a rig, with spring physics for secondary motion and state-machine-driven animation, all configurable through a native editor.

## Build / test / run

```bash
cargo run --release          # build and launch the app
cargo build                  # compile only
cargo test                   # run all tests
cargo test -p kyoshi-core    # run only engine tests
cargo check                  # fast compile check (no codegen)
```

## Workspace structure

```
crates/kyoshi-core/   — engine: rig hierarchy, physics, animation, serialization (no UI)
crates/kyoshi/        — binary: gpui app shell, panels, viewport canvas
```

**Note:** `ARCHITECTURE.md` references separate `kyoshi-render` and `kyoshi-ui` crates — those are aspirational and do not exist yet. Currently the `kyoshi` binary crate combines UI layout + viewport rendering, reusing gpui's internal wgpu device rather than managing its own. The `RenderState`/`GpuSnapshot` types in `kyoshi-core::render` exist as a future hook for when a separate render crate is split out.

## Engine architecture (`kyoshi-core`)

### Deterministic update order

Every frame, transforms flow through a fixed pipeline (documented in `lib.rs`):

1. **Animation** — `AnimationStateMachine::step` advances transition time, then `sample_locals` produces animated `Transform2` per node (lerped between states during a blend).
2. **Physics** — `PhysicsSim::step_fixed` integrates spring offsets (semi-implicit Euler, `F = -k x - c v`) on translation and rotation toward the animated pose as equilibrium.
3. **Apply offsets** — `PhysicsSim::apply_offsets` right-multiplies physics offsets onto the animated affines to produce display locals.
4. **Solve hierarchy** — `solve_world_transforms` chains display locals using a cached parent-before-child propagation order.

### Key types

- **`NodeIndex(u32)`** — dense handle into `Rig::nodes` and all parallel vectors (pose arrays, physics slots, editor states). Everything is indexed, never hashed by name at runtime.
- **`Rig`** — validated node hierarchy. On construction (`try_new`), it validates parent pointers (no cycles, no dangling refs) and caches a `propagation_order: Vec<NodeIndex>` where every parent appears before its children. This order is used by the hierarchy solver. Topology changes (parent mutations) require building a new `Rig` — `node_mut` exists for non-topology edits only (`bind_rest`, `physics`, `name`).
- **`Transform2`** — local TRS (translation `Vec2` + rotation `f32` + scale `Vec2`). Converts to `glam::Affine2` for chaining.
- **`AnimationStateMachine`** — holds named pose sets (dense `Vec<Transform2>` per state), a `current` steady state, and an optional `Transition` that blends between two states with an easing curve.
- **`PhysicsSim`** — `Vec<Option<PhysicsState>>` aligned with rig nodes. `Some` only where `NodePhysicsParams` (stiffness, damping) are set on the node.
- **`RigDefinition`** (in `types::v1`) — the serializable format (`rig.json` inside `.rsav`). Uses string parent IDs that get resolved to `NodeIndex` at load time.

## App architecture (`kyoshi` binary)

### Central state: `AvatarDocument`

An `Entity<AvatarDocument>` (gpui entity) owns the `Rig`, `PhysicsSim`, per-node `editor_states` (visibility/locked), and `selected_node`. It is the single source of truth. All panels pre-read data from it via `document.read_with(cx, ...)` before rendering.

### Panel data flow

The parent `KyoshiApp::render` does all reads from `AvatarDocument` and passes pre-computed data down to panels as plain `Vec<LayerRowData>` / `Option<InspectorData>` / `Vec<ViewportNodeData>`. Panels are pure presentational functions that receive data and return `impl IntoElement` — they do not hold state or read from the document themselves.

### Layout

- **Toolbar** — app name + action buttons (top)
- **Left sidebar** — layer hierarchy tree with indent by parent depth, selection highlight
- **Center** — viewport canvas (grid overlay + colored dot per node position) stacked above bottom panel (tabbed: Logs / Assets / Console / History)
- **Right inspector** — Transform, Physics, Appearance sections for the selected node (read-only currently)

### Physics tick

`KyoshiApp::tick_physics` is called at the start of every `render` frame, advancing `PhysicsSim` by `1/60 s` using a fixed-timestep accumulator in `AvatarDocument`.

## Code style (from AGENTS.md)

- **Explicit returns** — use `return Ok(());` not bare `Ok(())`.
- **Doc comments** — every function gets at least a 1–2 line comment explaining its purpose. Complex functions get detailed doc strings with internal comments at key points.
- **Break down** — complex functions into smaller functions; large files into smaller files with dedicated logic.
- **Components in own files** — each UI component lives in its own file.
- **Tests in `tests/`** — never inline `#[test]` in source files. Only `tests/` directory (see `crates/kyoshi-core/tests/rig_animation.rs`).
- **Descriptive variable names** — no single-letter names (exception: struct fields). Use `let node_count = 0`, not `let n = 0`.
- **Struct field docstrings** — every struct field gets a doc comment explaining its purpose.

## Current project phase

The codebase is in **Phase 1–2** of the milestones:
- Rig hierarchy, transform solver, physics sim, and animation state machine are implemented and tested.
- The gpui app shell has dockable/resizable panels with a hardcoded sample rig.
- The viewport renders colored position dots (not textured quads yet).
- The inspector is read-only (no interactive editing wired up).
- `.rsav` serialization types exist but file I/O is not implemented.
- Audio reactivity, undo/redo, and export are future phases.
