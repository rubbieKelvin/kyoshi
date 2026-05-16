# ARCHITECTURE.md

## 1. System overview

The repo stays a **Rust-first monorepo**: **`kyoshi-core`** holds simulation and rendering; **`kyoshi-ui`** drives editor UX today (**egui**); **`kyoshi-client-wasm`** ships editor/runtime pieces to the browser; the **thin native companion** is moving to **Tauri** with **Cosmic UI** for shell surfaces (settings, devices, status), while **local IPC** connects OBS-oriented tooling and same-host automation without cloud round-trips.

Goals:

* **Reach:** Web/Wasm for editor and marketplace flows.
* **Latency and OS integration:** Companion handles **cpal** capture, transparent windows, and **loopback IPC**.
* **One engine:** Shared logic stays in **`kyoshi-core`** (and **`kyoshi-render-wgpu`** where split).

## 2. Crate architecture and responsibilities

### 2.1 `kyoshi-core` (engine)

Stays UI-free and platform-agnostic where practical.

* **Rendering contracts (`wgpu`):** Scene graph → textured quads via WGSL; renders into a caller-provided surface.
* **Physics:** Fixed timestep; Hooke-style secondary motion; rigid bodies for stream widgets.
* **Animation:** State machine with interpolated transforms.
* **Serializer:** Pack/unpack `.rsav` archives.

### 2.2 `kyoshi-render-wgpu`

GPU-oriented helpers built on **`kyoshi-core`** (pipeline glue, resource lifetime patterns).

### 2.3 `kyoshi-ui` (editor)

* **Framework:** **egui** (immediate-mode).
* **Role:** Hierarchy, inspectors, timeline, viewport embedding via **`kyoshi-core`** callbacks.

### 2.4 `kyoshi-client-desktop` (legacy / transitional native runner)

* Today: **eframe** + transparent-friendly windowing, **cpal**, async chat integrations (**tokio**).
* **Direction:** Capabilities migrate into the **Tauri companion**; this crate may shrink, wrap shared libraries, or remain as a developer runner until the companion fully replaces it.

### 2.5 `kyoshi-client-wasm` (web runner)

* **Wasm:** **wasm-bindgen** bridging into **`kyoshi-ui`** / engine.
* **Audio:** Web Audio (**AnalyserNode** or worklets as complexity grows).
* **Networking:** **web-sys** WebSockets for stream platforms.

### 2.6 Thin native companion (Tauri + Cosmic UI)

* **Tauri:** Native shell, packaging, and secure bridge to OS APIs (audio devices, windows, filesystem where allowed).
* **Cosmic UI:** Companion **chrome**—not necessarily the full kyoshi editor (which may stay Wasm/web or embedded web views depending on product choices).
* **Runtime embedding:** The companion hosts **`kyoshi-core`** (same as desktop/Wasm) for the streaming overlay and ties **cpal** analysis into the engine.

## 3. Local IPC (OBS integration direction)

The companion exposes a **localhost-only** control and telemetry plane:

* **Consumers:** OBS scripts/plugins, local dashboards, automation, future first-party helpers.
* **Shape:** Versioned message protocol over loopback WebSocket and/or HTTP (exact choice TBD); **never** bound to all interfaces by default.
* **Semantics:** Subscribe to engine events (state, audio levels), trigger rig actions, hot-reload assets—bounded by explicit capability flags as the protocol hardens.

This replaces “OBS integration = Browser Source only” with **first-class same-machine integration**, while Browser Source capture remains valid for users who prefer it.

## 4. Core data flows

### Audio reactivity

1. **Capture:** **cpal** (companion / legacy desktop) or Web Audio (browser).
2. **Analysis:** RMS and frequency features.
3. **Engine:** **`kyoshi-core`** consumes `{ amplitude, frequency bands }` and drives viseme selection and squash/stretch.
4. **Render:** **`wgpu`** draws the scene.

### Animation blending

State transitions interpolate transforms over a duration (e.g. ease-in-out), avoiding hand-authored in-betweens.

This document can be updated as the project grows.
