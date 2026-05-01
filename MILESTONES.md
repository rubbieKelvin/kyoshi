# MILESTONE.md

## Phase 1: The Wasm/wgpu Foundation
**Goal:** Prove the core tech stack and rendering pipeline.
* [ ] Set up Rust `cdylib` library with `wasm-bindgen` and `wgpu`.
* [ ] Set up a basic web frontend (Vite + React/Svelte).
* [ ] Successfully render a `wgpu` colored triangle to an HTML5 `<canvas>` via Wasm.
* [ ] Expose a basic JavaScript-to-Rust function (e.g., changing the triangle's color via an HTML button).

## Phase 2: The Avatar Engine (Rust Core)
**Goal:** Build the 2D scene graph and physics engine.
* [ ] Implement a basic hierarchical Scene Graph (parent/child transforms).
* [ ] Render 2D textured quads (sprites) using `wgpu`.
* [ ] Implement the `PhysicsSim` module (Hooke's Law for jiggle physics).
* [ ] Expose an update loop so JavaScript's `requestAnimationFrame` can tick the Rust engine.

## Phase 3: Audio & Reactivity
**Goal:** Make the avatar respond to the microphone.
* [ ] Implement JS Web Audio API to capture microphone input.
* [ ] Extract RMS (volume) and pass it to the Wasm engine per frame.
* [ ] Map volume data in Rust to Y-axis scaling (Squash & Stretch).
* [ ] (Optional MVP) Extract basic FFT frequency bands to map to 3 distinct mouth sprites.

## Phase 4: The Editor UI
**Goal:** Build the visual tools for users to assemble avatars.
* [ ] Build the UI shell: properties panel, hierarchy tree, and canvas viewport.
* [ ] Implement drag-and-drop file loading (parsing images into `wgpu` textures).
* [ ] Bind UI sliders (Stiffness, Damping) to Wasm state variables in real-time.
* [ ] Create the `/overlay` routing view (hiding the UI for OBS).

## Phase 5: Stream Interactivity & Physics Integration
**Goal:** Turn the overlay into a playable sandbox.
* [ ] Implement Twitch/YouTube WebSocket listener in the frontend.
* [ ] Add rigid body physics to the Wasm engine (gravity, basic bounding box collisions).
* [ ] Map chat commands (`!drop`) to spawn physical entities in the Wasm canvas.

## Phase 6: Packaging & Marketplace (V1 Release)
**Goal:** Allow users to save, share, and discover avatars.
* [ ] Implement `.rsav` packaging (zipping JSON configs and base64/binary image data).
* [ ] Implement loading/parsing `.rsav` files in the browser.
* [ ] Build a basic marketplace UI grid to fetch pre-made avatars from a server.
