# ARCHITECTURE.md

## 1. System Overview
This project uses a hybrid architecture leveraging **Godot Engine** for rendering and UI, and **Rust** for high-performance audio processing, stream networking, and procedural geometry calculations. The two environments communicate via **`gdext`** (Godot Rust bindings).

## 2. High-Level Architecture Diagram
* **Frontend / UI Layer (Godot):** Built using standard Godot Control nodes. Handles the Canvas Editor, Timeline, Node Graphs, and Marketplace UI.
* **Rendering & Physics Layer (Godot):** Uses `Node2D`, `Polygon2D`, `Skeleton2D`, and Godot's built-in 2D physics engine for collisions and rigid bodies.
* **FFI Bridge (`gdext`):** Compiles the Rust backend into a dynamic library (`.dll` / `.so` / `.dylib`) loaded natively by Godot as a GDExtension.
* **Backend Core (Rust):** Handles system-level hardware capture, heavy mathematical computations, and asynchronous networking.

## 3. Component Breakdown

### A. Rust Core Modules (Backend)
* **`audio_capture` (`cpal`):** Listens to the selected microphone on a dedicated thread, writing raw PCM data to a lock-free ring buffer.
* **`audio_analyzer` (`rustfft`):** Reads the audio buffer, calculating Root Mean Square (RMS) for amplitude, and performs Fast Fourier Transform (FFT) to extract frequency bands for phoneme mapping (visemes).
* **`stream_client` (`tokio` + `reqwest` / `tungstenite`):** Maintains asynchronous WebSocket connections to Twitch/YouTube/StreamElements. Pushes incoming events (chat, subs, donos) into an event queue.
* **`geometry_engine`:** Handles procedural boolean operations for shapes drawn in the Godot Editor and calculates optimal convex hulls for collision meshes.
* **`file_manager`:** Handles packing and unpacking of `.rsav` files (ZIP archives) and serializing/deserializing JSON configurations.

### B. Godot Modules (Frontend & Runtime)
* **`EditorUI` Scene:** Contains the Canvas, Toolbar (drawing shapes), Rigging Tree, and Timeline (`GraphEdit` and `AnimationPlayer`).
* **`MarketplaceUI` Scene:** Fetches and displays a grid of downloadable `.rsav` models via HTTP requests.
* **`StreamOverlay` Scene:** A transparent, borderless window scene captured by OBS. Contains the active Avatar rig and the physical 2D environment (tip jars, drop zones).
* **`AvatarRig` Node:** A hierarchical tree of `Sprite2D` or `Polygon2D` nodes controlled by `gdext` scripts.

## 4. Data Flow Pipelines

### Audio-to-Animation Pipeline
1. **Hardware:** Mic detects voice.
2. **Rust (`cpal`):** Captures PCM frame.
3. **Rust (`rustfft`):** Calculates amplitude = `0.85`, dominant freq = `400Hz` (vowel "A").
4. **Rust -> Godot (`gdext`):** Passes struct `{ volume: 0.85, viseme: "A" }` to Godot's `_process` loop.
5. **Godot (`AvatarRig`):** Linearly interpolates (Lerp) the Head's Y-position upwards, and swaps the Mouth sprite to "A".

### Stream Event Pipeline (Tamagotchi / Alerts)
1. **Network:** User types `!drop` in Twitch chat.
2. **Rust (`tokio`):** Parses WebSocket message.
3. **Rust -> Godot (`gdext`):** Emits signal `on_chat_command("drop", "username")`.
4. **Godot (`StreamOverlay`):** Instantiates a `RigidBody2D` (a ball with "username" text) at the top of the screen. Godot's physics engine handles the gravity and collisions against the Avatar.

## 5. Threading Model
* **Main Thread (Godot):** Handles rendering, UI events, and standard physics ticking.
* **Audio Thread (Rust):** High-priority thread strictly for low-latency `cpal` audio buffering.
* **Async Worker Threads (Rust/Tokio):** Handles HTTP polling, WebSocket connections, and heavy geometry crunching so the Godot main thread never drops below 60/120 FPS.
