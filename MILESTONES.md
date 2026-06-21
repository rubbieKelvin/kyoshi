# MILESTONES.md

High-level roadmap. Each milestone has a detailed implementation plan in `MILESTONES/`.

## Phase 0: UI framework investigation ✅ (completed)

- ✅ Evaluated and selected **gpui** (Zed's UI framework)
- ✅ Project set up with gpui app shell, dockable panels, wgpu interop path

## Phase 1: Engine + render skeleton ✅ (completed)

- ✅ `kyoshi-core` with `Node2D`, transform tree, parent-child cascade, hierarchy solver
- ✅ `kyoshi-render` placeholder (`RenderState`/`GpuSnapshot` types)
- ✅ `.rsav` schema types (V1 `RigDefinition`, `NodeDefinition`, serde roundtrip)

## Phase 2: Rigging workflow 🚧 (in progress)

- ✅ Rig validation, physics sim, animation state machine (engine side)
- ✅ gpui app shell: toolbar, layer sidebar, viewport canvas, inspector, bottom panel
- [x] [[MILESTONES/01-png-sprite-rendering.md|M1: PNG Sprite Rendering]]
- [x] [[MILESTONES/02-viewport-interaction.md|M2: Viewport Interaction]]
- [x] [[MILESTONES/03-interactive-inspector.md|M3: Interactive Inspector & Layer Controls]]
- [x] [[MILESTONES/04-animation-integration.md|M4: Animation State Machine Integration]]
- [ ] [[MILESTONES/05-file-io.md|M5: File I/O — Save & Load .rsav]]
- [ ] [[MILESTONES/06-audio-reactivity.md|M6: Audio Reactivity — PNGTuber MVP]]

## Phase 3: Physics + animation (engine done, UI pending)

- ✅ `PhysicsSim` — Hooke-style springs with semi-implicit Euler
- ✅ `AnimationStateMachine` — state blending with easing
- [ ] UI configurators covered by M3 and M4

## Phase 4: Audio reactivity

- [ ] Covered by M6

## Phase 5: Polish and export

- [ ] Undo/redo, custom shortcuts, app icon — post-MVP
- [ ] Export/import covered by M5

## Phase 6: Advanced features (stretch)

- [ ] Custom WGSL shaders, particles, MIDI triggers — post-MVP
