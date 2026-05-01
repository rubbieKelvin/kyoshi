# MILESTONE.md

## Phase 1: Engine Foundation & Monorepo Setup
**Goal:** Establish the cross-platform Rust architecture and render a basic `wgpu` shape.
* [ ] Initialize Cargo workspace (`avatar_core`, `avatar_ui`, `client_desktop`, `client_wasm`).
* [ ] Set up `eframe` windowing in `client_desktop`.
* [ ] Implement basic `wgpu` rendering pipeline in `avatar_core` (render a textured quad).
* [ ] Ensure the app compiles and runs in both Native and WebAssembly targets.

## Phase 2: The Scene Graph & Physics Math
**Goal:** Build the hierarchical rig system.
* [ ] Implement `Node2D` struct with local and global transform matrices.
* [ ] Implement parent-child coordinate cascading (when the body moves, the head moves).
* [ ] Implement `PhysicsSim`: apply `F = -kx - cv` to designated nodes.
* [ ] Create a hardcoded test rig to verify "jiggle" mechanics visually.

## Phase 3: The `egui` Editor UI
**Goal:** Build the visual tools for users to assemble avatars.
* [ ] Build the Main Layout (Viewport center, Hierarchy left, Inspector right).
* [ ] Implement drag-and-drop file loading (parsing PNGs into `wgpu` textures).
* [ ] Bind UI sliders (Stiffness, Damping) to `avatar_core` state variables in real-time.
* [ ] Create the State Machine editor panel (adding states and tweaking transform offsets).

## Phase 4: Audio Reactivity & Desktop Polish
**Goal:** Make the avatar respond to the microphone locally.
* [ ] Integrate `cpal` in `client_desktop` to capture microphone PCM data.
* [ ] Implement RMS (volume) calculation and pass it to the engine.
* [ ] Map engine volume to the root node's Y-axis scaling (Squash & Stretch).
* [ ] Configure OS-specific window settings for transparent background (OBS compatibility).

## Phase 5: WebAssembly Polish & WebAudio
**Goal:** Achieve feature parity on the web.
* [ ] Implement the `Web Audio API` bridge via `wasm-bindgen` for `client_wasm`.
* [ ] Handle browser permission flows (user must click to enable mic).
* [ ] Implement `.rsav` packaging (zipping JSON and images) and allow browser downloads.

## Phase 6: Stream Interactivity & Marketplace
**Goal:** Turn the overlay into an interactive ecosystem.
* [ ] Add rigid body physics (gravity, collision boundaries) to the `wgpu` space.
* [ ] Implement Twitch/YouTube WebSocket listeners.
* [ ] Map chat commands (`!drop`) to spawn physical entities that interact with the avatar.
* [ ] Build the `web_marketplace` frontend (React/Next.js) to host `.rsav` downloads.
