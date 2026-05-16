# SPEC.md

## 1. Product vision

Provide a lightweight kyoshi and stream-overlay ecosystem. Creators build procedural, physics-driven kyoshis in a **web-accessible editor**, share them through an integrated **marketplace**, and stream using a **thin native companion** optimized for **latency** and **OS-level integration** (audio devices, transparent windows).

## 2. Target audience

1. **VTubers / PNGtubers:** Streamers who want expressive kyoshis without the CPU cost profile of heavier Live2D-style pipelines.
2. **Overlay designers / artists:** Creators who sell interactive widgets and kyoshis on the marketplace.

## 3. Functional requirements

### 3.1. The editor workspace (`kyoshi-ui`)

* **Hierarchical rigging:** Drag-and-drop parenting for image layers (e.g. `HairBack.png` under `Head`).
* **Physics configurator:** Live sliders for stiffness and damping with immediate viewport feedback (e.g. “Test Bounce”).
* **Timeline / state editor:** Define states; keyframe scale, rotation, and translation per layer.

### 3.2. The runtime engine

* **Mic-driven animation:** Scaling and stretching from input level.
* **Lip sync (visemes):** Mouth sprites driven by simple frequency / band thresholds.
* **Secondary motion:** Child nodes (hair, accessories) lag and oscillate via Hooke-style dynamics.

### 3.3. Interactive stream environment

* **Physics sandbox:** The overlay is a bounded 2D physics world.
* **Alerts as objects:** Followers/donations appear as bodies that collide with the kyoshi.
* **Chat commands:** Viewers trigger drops (e.g. `!bonk`) that spawn entities.

### 3.4. Thin native companion (Tauri + Cosmic UI)

* **Role:** Primary surface for **streaming-grade** microphone capture, **transparent overlay** windows, and **local control** of the runtime—without forcing every user through a heavyweight all-Rust desktop editor.
* **UI:** **Cosmic UI** for companion chrome (settings, audio devices, connection status, diagnostics).
* **OBS-oriented integration:** Prefer **local IPC** on the machine running kyoshi (see §4.3)—same-host automation and OBS-adjacent tooling first; Browser Source remains an optional capture path, not the only integration story.

## 4. Technical specifications

### 4.1. The `.rsav` file format

Primary marketplace artifact: a ZIP archive containing:

1. `rig.json`: Nodes, states, physics parameters.
2. `/assets/`: PNG sources and optional custom `.wgsl` shaders.

**Example `rig.json` schema segment:**

```json
{
  "version": "1.0",
  "nodes": [
    {
      "id": "head",
      "parent": "body",
      "asset": "head_base.png",
      "transform": { "x": 0, "y": -120, "scale": 1.0 }
    },
    {
      "id": "hair_front",
      "parent": "head",
      "asset": "hair.png",
      "physics": {
        "enabled": true,
        "stiffness": 0.15,
        "damping": 0.8
      }
    }
  ],
  "states": { ... }
}
```

### 4.2. Performance constraints

* **Companion / desktop runtime:** Target 60 FPS with low overhead on a typical modern CPU so streaming and games are not starved.
* **Web editor:** Initial load target on the order of a few seconds; keep the Wasm payload lean (exact budget can be tightened as shipping approaches).

### 4.3. Local IPC (OBS integration direction)

* **Goal:** Allow trusted **same-machine** clients (scripts, small services, future OBS-facing helpers) to **discover**, **subscribe**, and **send control commands** to the companion without exposing the engine on the public internet by default.
* **Transport:** Loopback-first (e.g. WebSocket or HTTP on `127.0.0.1`; platform pipes/sockets as needed). Exact schema (JSON-RPC, REST, or framed messages) is an implementation detail to be documented alongside the first shipped IPC revision.
* **Security:** Bind to localhost; optional shared secret or token for processes on the same host; document threat model (malware on the same user session remains in scope for desktop apps).

This document can be updated as the project grows.
