# Stream Avatar Engine

![Rust](https://img.shields.io/badge/rust-%23000000.svg?style=for-the-badge&logo=rust&logoColor=white)
![WebAssembly](https://img.shields.io/badge/WebAssembly-654FF0?style=for-the-badge&logo=webassembly&logoColor=white)
![Godot Alternative](https://img.shields.io/badge/wgpu%20+%20egui-Custom%20Engine-blue?style=for-the-badge)

A high-performance, next-generation VTubing and interactive stream ecosystem built purely in Rust using `wgpu` and `egui`.

## Overview
Stream Avatar Engine bridges the gap between rigid PNGtubing and complex, expensive Live2D setups. It provides an integrated, platform-agnostic workspace for rigging procedural 2D avatars, and an interactive runtime where live stream events (chat commands, donations) physically interact with the streamer's avatar in real-time.

The project utilizes a **Monorepo architecture** to deploy to two primary targets from a single shared codebase:
1. **Desktop Stream Client:** A native, extremely lightweight local app with zero-latency hardware audio capture (`cpal`) and transparent window support for OBS.
2. **Web Editor & Marketplace:** A WebAssembly (Wasm) build that runs directly in the browser, allowing users to discover, edit, and build avatars without installing any software.

## Features
* **Procedural Physics:** Built-in secondary motion (spring physics) for hair, clothing, and accessories.
* **Animation State Machine:** Custom, keyframable states (Idle, Talking, Cheering) with automatic buttery-smooth transition blending (Lerping).
* **Audio-Driven Kinematics:** Squash and stretch body deformations based on volume, and FFT-driven viseme mapping for lip-syncing.
* **Interactive Chat Elements:** Stream widgets (tip jars, drop mechanics) run on an internal 2D physics engine, allowing chat to physically interact with the avatar.

## Repository Structure
```
```text?code_stdout&code_event_index=2
Highly detailed documentation files generated successfully.

```text
stream_avatar_project/
├── Cargo.toml                  # Workspace definition
├── crates/
│   ├── avatar_core/            # NO UI: wgpu renderer, physics math, state machine
│   ├── avatar_ui/              # NO PLATFORM: Shared egui interface (timelines, canvas)
│   ├── client_desktop/         # NATIVE: Wraps UI with eframe, cpal audio, OBS transparency
│   └── client_wasm/            # WEB: Wraps UI with eframe/wasm-bindgen, WebAudio API
└── web_marketplace/            # Next.js/SvelteKit frontend for user accounts & .rsav hosting
```

## Getting Started (Local Development)
**Prerequisites:** Install the [Rust Toolchain](https://rustup.rs/).

**Run the Desktop Client:**
```bash
cargo run --bin client_desktop --release
```

**Run the Web Client:**
Ensure you have `wasm-pack` installed.
```bash
cargo install wasm-pack
wasm-pack build crates/client_wasm --target web
# Serve the resulting pkg/ directory using any HTTP server
```
