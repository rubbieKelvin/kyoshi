# ARCHITECTURE.md

## 1. System Overview
This project uses a modern web-first hybrid architecture. The application is a web app utilizing a standard frontend framework for the UI, and a high-performance Rust engine compiled to WebAssembly (Wasm) for 2D rendering and physics.

## 2. High-Level Architecture Diagram
* **Frontend Shell (HTML/CSS/JS):** Built with a modern framework (e.g., React, Svelte). Handles the Editor UI, timelines, property inspectors, and the Marketplace.
* **The Bridge (`wasm-bindgen`):** Facilitates high-speed communication between the JavaScript DOM environment and the Rust Wasm engine.
* **Core Engine (Rust / Wasm):** Manages the scene graph, hierarchical transformations, Hooke's Law spring physics, and procedural geometry.
* **Rendering (`wgpu`):** The Rust engine uses `wgpu` to draw directly to a `<canvas>` element via WebGPU (with WebGL2 fallback).

## 3. Component Breakdown

### A. Web Frontend (The Shell)
* **`EditorUI`:** Manages drag-and-drop file imports, visual node trees, and the property sliders (stiffness, damping, scaling).
* **`OverlayMode`:** A specific routing view (`/overlay`) that hides all UI and displays a 100% viewport, transparent `<canvas>` for OBS Browser Source integration.
* **`AudioCapture` (Web Audio API):** Requests microphone permissions, captures PCM data via an `AnalyserNode`, and calculates basic FFT.
* **`StreamClient` (WebSockets):** Connects to Twitch/YouTube chats to listen for commands and alerts.

### B. Rust/Wasm Engine (The Core)
* **`ffi_bridge.rs`:** Exposes functions to JavaScript via `#[wasm_bindgen]` (e.g., `update_audio_data()`, `spawn_chat_entity()`, `set_physics_params()`).
* **`scene_graph.rs`:** Manages the parent-child node hierarchy (Body -> Head -> Hair). Automatically calculates transform matrices for all children when a parent moves.
* **`physics_sim.rs`:** Runs the procedural animation logic. Calculates spring dynamics (`F = -kx - cv`) and procedural sine-wave idling.
* **`renderer.rs` (`wgpu`):** Manages GPU buffers, shaders (WGSL), and draws the quads/textures to the canvas.

## 4. Data Flow Pipelines

### Audio-to-Animation Pipeline
1. **JavaScript:** `AnalyserNode` gets microphone volume and frequency data.
2. **Bridge:** `requestAnimationFrame` loop calls `wasm_engine.update_audio(volume, dominant_frequency)`.
3. **Rust:** Translates `volume` into a Y-axis translation (Squash/Stretch) and `dominant_frequency` into a lip-sync viseme state.
4. **Rust (`wgpu`):** Renders the updated frame to the canvas.

### Stream Event Pipeline
1. **JavaScript:** WebSocket receives `!drop` command from Twitch.
2. **Bridge:** JS calls `wasm_engine.trigger_event("drop", "username")`.
3. **Rust:** Instantiates a 2D physics rigid body into the engine space. The engine calculates gravity and collisions against the Avatar's collision mesh.
