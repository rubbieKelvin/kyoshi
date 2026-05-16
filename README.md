# kyoshi

![Rust](https://img.shields.io/badge/rust-%23000000.svg?style=for-the-badge&logo=rust&logoColor=white)
![WebAssembly](https://img.shields.io/badge/WebAssembly-654FF0?style=for-the-badge&logo=webassembly&logoColor=white)
![Tauri](https://img.shields.io/badge/Tauri-24c8db?style=for-the-badge&logo=tauri&logoColor=white)
![wgpu](https://img.shields.io/badge/wgpu-GPU%20Engine-222?style=for-the-badge)

A high-performance VTubing and interactive stream ecosystem: a **Rust `wgpu` engine** shared across targets, a **web-first editor and marketplace**, and a **thin native companion** for low-latency capture and OBS-oriented workflows.

## Overview

kyoshi bridges the gap between rigid PNGtubing and complex, expensive Live2D setups. It provides a workspace for rigging procedural 2D kyoshis and a runtime where stream events (chat, alerts) physically interact with the avatar.

The project uses a **monorepo** with three deployment ideas:

1. **Thin native companion (Tauri + Cosmic UI):** Local app for transparent overlay windows, **low-latency microphone capture** (`cpal`), and **local IPC** so OBS scripts, plugins, and other desktop tools can control or observe the runtime without round-trips to the cloud.
2. **Web editor and marketplace:** Wasm (and/or hosted web UI) so users can discover, edit, and package kyoshis without a full native install.
3. **Shared engine (`kyoshi-core`):** One simulation and rendering core consumed by the companion and browser builds.

## Features

* **Procedural physics:** Secondary motion (springs) for hair, clothing, and accessories.
* **Animation state machine:** Keyframed states with smooth blended transitions.
* **Audio-driven kinematics:** Volume-driven deformations and FFT-based viseme-style mouth selection.
* **Interactive stream layer:** Widgets and chat-driven objects colliding in a 2D physics sandbox.

## Getting started (local development)

**Prerequisites:** [Rust](https://rustup.rs/) (`stable`). For the web client, install [`wasm-pack`](https://rustwasm.github.io/wasm-pack/).

**Run the current native desktop runner** (egui / `eframe`; migrating toward the Tauri companion):

```bash
cargo run -p kyoshi-client-desktop --release
```

**Run the Wasm client** (after build, serve `pkg/` with any static file server):

```bash
cargo install wasm-pack
wasm-pack build crates/kyoshi-client-wasm --target web
```

**Tauri companion** (once the app is scaffolded in-repo):

```bash
# Example; exact package path may differ after integration.
npm install
npm run tauri dev
```

See `ARCHITECTURE.md` for how the companion, web surfaces, and **local IPC** fit together.
