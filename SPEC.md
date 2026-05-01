# SPEC.md

## 1. Product Vision
To provide the definitive lightweight kyoshi and stream-overlay ecosystem. It empowers creators to build procedural, physics-driven kyoshis via a web editor, share them via an integrated marketplace, and stream with them using a zero-latency native desktop client.

## 2. Target Audience
1. **VTubers / PNGtubers:** Streamers who want expressive kyoshis without the high CPU usage of Live2D/VTubeStudio.
2. **Overlay Designers / Artists:** Creators who want to sell interactive stream widgets (tip jars, physical chat toys) and kyoshis on the marketplace.

## 3. Functional Requirements

### 3.1. The Editor Workspace (`kyoshi-ui`)
* **Hierarchical Rigging:** Drag-and-drop interface to parent image layers (e.g., dragging `HairBack.png` under the `Head` node).
* **Physics Configurator:** Live UI sliders for `Stiffness` and `Damping` that immediately reflect on the kyoshi in the viewport when "Test Bounce" is clicked.
* **Timeline / State Editor:** An interface to define custom states. Users can set keyframes for scale, rotation, and translation for each image layer.

### 3.2. The Runtime Engine
* **Mic-Driven Animation:** Automatic scaling/stretching based on input volume.
* **Lip Sync (Visemes):** Support for replacing mouth sprites based on basic frequency thresholds.
* **Secondary Motion:** The engine must automatically lag and bounce child nodes (hair, accessories) when their parent nodes move, based on Hooke's Law.

### 3.3. Interactive Stream Environment
* **Physics Sandbox:** The stream overlay is a bounded 2D physics world.
* **Alerts as Objects:** New followers/donations drop as 2D objects that collide with the kyoshi's bounding box.
* **Chat Commands:** Support for viewers typing `!bonk` to drop a specific item on the kyoshi.

## 4. Technical Specifications

### 4.1. The `.rsav` File Format
The primary artifact shared on the marketplace. It is a ZIP archive containing:
1. `rig.json`: The layout of nodes, states, and physics parameters.
2. `/assets/`: The raw `.png` images and custom `.wgsl` shaders.

**Example `rig.json` Schema Segment:**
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

### 4.2. Performance Constraints
* **Desktop Client:** Must maintain 60fps at < 5% CPU utilization on a standard modern CPU, ensuring no impact on the user's game performance.
* **Web Client:** Must load under 3 seconds (optimized Wasm binary size < 5MB).

NOTE: This document can be updated this project grows
