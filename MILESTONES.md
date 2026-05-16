# MILESTONES.md

## Phase 0: Thin companion scaffold (Tauri + Cosmic UI)

**Goal:** Land the native shell that will own low-latency capture and local IPC.

* [ ] Add Tauri application skeleton (workspace layout, dev/build scripts).
* [ ] Integrate **Cosmic UI** for companion chrome (settings shell, placeholder panels).
* [ ] Prove **transparent / overlay-friendly** window configuration on target OSes.
* [ ] Stand up **loopback IPC** (ping/pong or health endpoint; version string)—foundation for OBS-facing tooling.

## Phase 1: Engine foundation and monorepo

**Goal:** Solidify **`kyoshi-core`** / **`kyoshi-render-wgpu`** and basic cross-target builds.

* [ ] Keep Cargo workspace (`kyoshi-core`, `kyoshi-ui`, `kyoshi-client-desktop`, `kyoshi-client-wasm`, render crate).
* [ ] Implement basic **`wgpu`** pipeline (textured quad) in **`kyoshi-core`** / render crate.
* [ ] Ensure native and Wasm targets still compile (desktop runner may coexist with Tauri during migration).
* [ ] Wire companion to embed **`kyoshi-core`** viewport (minimal: clear color → textured quad).

## Phase 2: Scene graph and physics

**Goal:** Hierarchical rig and spring dynamics.

* [ ] **`Node2D`** with local/global transforms.
* [ ] Parent-child transform cascade.
* [ ] **`PhysicsSim`:** `F = -kx - cv` on designated nodes.
* [ ] Hardcoded test rig to validate jiggle visually.

## Phase 3: Editor UI (`egui`)

**Goal:** Authoring tools for kyoshis.

* [ ] Main layout: viewport, hierarchy, inspector.
* [ ] Drag-and-drop PNG → **`wgpu`** textures.
* [ ] Live physics sliders bound to **`kyoshi-core`**.
* [ ] State machine editor panel.

## Phase 4: Audio reactivity and companion polish

**Goal:** Mic-driven motion where latency matters; **IPC-first** OBS story.

* [ ] **`cpal`** in the **Tauri companion** (migrate from legacy desktop as needed).
* [ ] RMS → squash/stretch; frequency → viseme mapping.
* [ ] Document and stabilize **local IPC** schema for control/events (same-host token/auth story).
* [ ] Transparent overlay validated with OBS workflows (**IPC + optional** Browser Source capture).

## Phase 5: Wasm and Web Audio

**Goal:** Editor/runtime parity in the browser for reach.

* [ ] Web Audio bridge via **`wasm-bindgen`** for **`kyoshi-client-wasm`**.
* [ ] Mic permission UX.
* [ ] `.rsav` pack/export and browser download.

## Phase 6: Stream interactivity and marketplace

**Goal:** Interactive overlay ecosystem and distribution.

* [ ] Rigid bodies, bounds, gravity for widget physics.
* [ ] Twitch/YouTube listeners (Tokio / browser WebSocket).
* [ ] Chat commands → spawn entities.
* [ ] Marketplace frontend (e.g. React/Next.js) for `.rsav` discovery and downloads.

This document can be updated as the project grows.
