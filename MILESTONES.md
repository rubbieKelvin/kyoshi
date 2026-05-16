# MILESTONES.md

## Phase 0: UI framework investigation

**Goal:** Pick a native Rust UI framework that can host a wgpu viewport.

- [ ] Evaluate **gpui** — can it expose its internal wgpu `Device`/`Queue` for custom rendering?
- [ ] Evaluate fallbacks (e.g. raw `winit` + `wgpu` + custom immediate-mode UI toolkit, or other native Rust UI frameworks)
- [ ] Produce a decision doc: selected framework, how viewport embedding works, risk areas
- [ ] Set the project up to use the chosen framework

## Phase 1: Engine + render skeleton

**Goal:** wgpu window, scene graph, textured quad on screen.

- [ ] `kyoshi-core` with `Node2D`, transform tree, parent-child cascade
- [ ] `kyoshi-render` with wgpu `Device`/`Queue`/`Surface` setup and textured-quad pipeline
- [ ] Wire end-to-end: UI framework creates a window → shares wgpu context → `kyoshi-render` draws a hardcoded quad → UI framework presents it
- [ ] `.rsav` pack/unpack scaffold (ZIP + `rig.json`)

## Phase 2: Rigging workflow

**Goal:** User can import assets, build a node hierarchy, and see the avatar in the viewport.

- [ ] Asset import (PNG → wgpu texture)
- [ ] Hierarchy panel — tree view with drag-and-drop parenting, add/delete nodes
- [ ] Inspector panel — transform (x, y, rotation, scale) editors bound to selected node
- [ ] Viewport reflects live hierarchy changes

## Phase 3: Physics + animation

**Goal:** Procedural motion.

- [ ] `PhysicsSim` — Hooke-style springs on flagged nodes
- [ ] Physics configurator UI (stiffness/damping sliders per node)
- [ ] Animation state machine — define states with per-node keyframes
- [ ] Timeline panel — add/remove states, set transition duration, preview blending
- [ ] Live viewport playback of state transitions

## Phase 4: Audio reactivity

**Goal:** Mic-driven avatar animation.

- [ ] cpal microphone capture (device selection, permission handling)
- [ ] `kyoshi-core` audio analysis (RMS amplitude, frequency bands)
- [ ] Map amplitude → squash/stretch deformation on body/bust nodes
- [ ] Map frequency bands → viseme expression selection
- [ ] Audio device picker in settings

## Phase 5: Polish and export

**Goal:** A complete, shippable desktop app.

- [ ] Undo/redo for rig edits
- [ ] Custom keyboard shortcuts
- [ ] `.rsav` export (pack current rig into archive)
- [ ] `.rsav` import (open and load existing rig)
- [ ] Project save/load (session persistence)
- [ ] App icon, about dialog, basic error handling

## Phase 6 (stretch): Advanced features

- [ ] Custom WGSL shader support per node
- [ ] Procedural visual effects (particles, glow, masks)
- [ ] MIDI/direct-input triggers for animation states
