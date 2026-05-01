# ARCHITECTURE.md

## 1. System Overview
This project employs a **Cross-Platform Rust Monorepo** pattern. By aggressively separating business logic (`kyoshi-core`), user interface (`kyoshi-ui`), and platform-specific wrappers (`kyoshi-client-desktop` / `kyoshi-client-wasm`), we achieve true "Write Once, Run Anywhere" capabilities without sacrificing native performance.

## 2. Crate Architecture & Responsibilities

### 2.1 `kyoshi-core` (The Engine)
This crate is strictly `#[no_std]` compatible where possible, or completely devoid of UI and OS-level dependencies.
* **Rendering (`wgpu`):** Manages the GPU connection. Uses WGSL shaders to draw textured quads. It exposes a rendering pipeline that takes a scene graph and draws it to a provided texture view.
* **Physics Simulator:** Runs the fixed-timestep loop for the 2D physics engine. Implements Hooke's Law (`F = -kx - cv`) for secondary jiggle dynamics and basic rigid body collision for stream widgets.
* **Animation State Machine:** Manages the active state (e.g., `Idle`, `Speaking`). Calculates interpolated transform matrices for all nodes in the hierarchical rig based on easing curves.
* **Serializer:** Handles packing and unpacking `.rsav` (Rust Stream kyoshi) archives.

### 2.2 `kyoshi-ui` (The Editor)
* **Framework:** `egui` (Immediate Mode GUI).
* **Role:** Constructs the entire visual application. This includes the node-graph hierarchy tree, property inspectors, timeline scrubbers, and the main viewport.
* **Integration:** It passes a rendering context to `kyoshi-core` to draw the kyoshi inside an `egui::Image` or custom rendering callback, allowing the kyoshi to be displayed *inside* the UI.

### 2.3 `kyoshi-client-desktop` (Native Runner)
* **Windowing:** Uses `eframe` (egui framework) configured for transparent, borderless windows (crucial for OBS capture).
* **Audio:** Uses `cpal` to hook directly into the OS audio subsystem. It spawns a high-priority background thread to fill a lock-free ring buffer with PCM data, which is then analyzed for volume (RMS) and pitch (FFT).
* **Networking:** Uses `tokio` to manage async WebSocket connections to Twitch/YouTube.

### 2.4 `kyoshi-client-wasm` (Web Runner)
* **Wasm Bridge:** Uses `wasm-bindgen` to compile the `egui` application into a WebAssembly module.
* **Audio:** JavaScript's `Web Audio API` (`AnalyserNode`) captures the microphone and passes the `Uint8Array` data buffer across the Wasm boundary every animation frame.
* **Networking:** Uses the browser's native `WebSocket` API (via `web-sys`) to listen to stream events.

## 3. Core Data Flows

### The Audio Reactivity Pipeline
1. **Capture:** `cpal` (Desktop) or Web Audio (Wasm) captures a frame of audio.
2. **Analysis:** The audio processor calculates `RMS` (amplitude) and dominant frequency.
3. **Engine Update:** The `kyoshi-core` state machine receives `{ amplitude: 0.8, frequency: 450.0 }`.
4. **Kinematics:** The state machine applies a "Squash and Stretch" matrix transformation to the `Body` node, and maps the frequency to a specific mouth sprite (Viseme).
5. **Render:** The `wgpu` pipeline draws the updated vertices to the screen.

### Animation State Transitions (Lerping)
When the user triggers a transition from `Idle` to `Cheering`:
* The Engine sets `transition_time = 0.0`.
* For `duration` (e.g., 0.3s), every tick, the Engine calculates:
  `CurrentTransform = Lerp(IdleTransform, CheeringTransform, ease_in_out(time))`
* This guarantees fluid, Live2D-like motion without manual in-between framing.

NOTE: This document can be updated this project grows
