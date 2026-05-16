# ARCHITECTURE.md

## 1. System overview

A single desktop binary. No browser, no server, no Wasm target. The app is split into crates for separation of concerns, but everything compiles into one native executable.

```
kyoshi (binary)
├── kyoshi-core     — simulation, animation, physics, file format
├── kyoshi-render   — wgpu pipelines, scene graph → GPU
└── kyoshi-ui       — native UI (gpui or equivalent)
```

### GUI framework constraints

The UI crate **must**:
1. Be written in Rust — no HTML, JS, or web views.
2. Provide or interoperate with a **`wgpu`** `Device`/`Queue`/`Surface` so the avatar preview is rendered natively inside the app window, not captured or composited from an external process.
3. Support complex desktop UX: dockable panels, tree views, property inspectors, timeline scrubbing.

**gpui** meets all three: it renders via wgpu internally and allows custom `wgpu` element painting. Investigations underway.

## 2. Crate architecture

### 2.1 `kyoshi-core` (engine)

UI-free, platform-agnostic simulation kernel.

- **Scene graph:** hierarchical `Node2D` tree with local/global transforms.
- **Physics:** fixed-timestep Hooke-style secondary motion (stiffness/damping per node).
- **Animation:** state machine with keyframe-defined poses and interpolated transitions.
- **Audio analysis:** RMS amplitude and frequency band extraction (accepts raw PCM; actual capture lives in the UI layer).
- **Serialization:** `.rsav` — a ZIP of `rig.json` + PNG assets + optional custom WGSL.

### 2.2 `kyoshi-render` (wgpu)

Translate the scene graph into draw calls. Single GPU context, single window surface.

- Manages wgpu `Device`, `Queue`, `Surface`.
- Builds pipelines for textured quads, masks, post-processing.
- Exposes a `Renderer` that takes a `&SceneGraph` and produces a frame.

### 2.3 `kyoshi-ui` (application shell)

The user-facing app. Architecture depends on the chosen framework (gpui being evaluated):

- **Windowing and event loop:** Provided by the framework.
- **Layout:** Dockable panels — viewport (hosts `kyoshi-render`), hierarchy tree, inspector, timeline, asset browser.
- **Viewport embedding:** The avatar preview is a custom GPU element that shares the framework's wgpu context and renders `kyoshi-render` output into a panel rect.
- **Audio capture:** cpal driven by the UI event loop, feeding PCM into `kyoshi-core` for analysis.
- **File I/O:** Open/save `.rsav` via native file dialogs.

## 3. Core data flows

### Rigging workflow

1. User imports PNGs via the asset browser.
2. User creates nodes and parents them (hierarchy panel).
3. User assigns assets, configures transforms, enables physics (inspector panel).
4. User defines animation states and keyframes (timeline panel).
5. The viewport continuously renders the live scene graph via `kyoshi-render`.

### Audio reactivity

1. `cpal` captures microphone PCM (UI layer).
2. PCM chunks are sent to `kyoshi-core` for RMS/FFT analysis.
3. Engine maps amplitude → squash/stretch, frequency → viseme selection.
4. `kyoshi-render` draws the resulting frame.

### State transitions

States define per-node transforms. Transitions interpolate over a configurable duration with easing. No hand-authored in-betweens needed.
