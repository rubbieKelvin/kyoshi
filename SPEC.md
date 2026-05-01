# SPEC.md

## 1. Product Vision
A web-first, high-performance streaming avatar engine and interactive overlay ecosystem. By combining the accessibility of the web with the power of WebGPU and Rust, it provides a "zero-installation" professional VTubing and widget platform. Streamers simply build their avatar in the browser and paste a URL into OBS.

## 2. Target Audience
* **Streamers:** Looking for lightweight, interactive avatars and stream widgets (tip jars, mini-games) without the heavy CPU load of traditional desktop apps.
* **Artists:** Needing a sophisticated procedural rigging tool with a built-in marketplace to sell their creations.

## 3. Core Features & Specifications

### 3.1. The Canvas (Web Editor)
* **Drag-and-Drop Rigging:** Import separated PNGs and visually construct a hierarchical skeleton.
* **Procedural Shapes:** Generate vector shapes (circles, squares, custom polygons) natively in the engine, offloading geometry calculations to Wasm.
* **Physics Configurator:** UI sliders mapped directly to the Wasm physics engine for real-time adjustments to stiffness and damping.

### 3.2. Avatar Engine Runtime (`wgpu`)
* **Audio Reactivity:** "Squash and Stretch" body dynamics and frequency-mapped visemes (lip-sync).
* **Spring Physics:** Real-time calculation of secondary motion (hair jiggle, accessory bounce) using damped Hooke's Law.
* **Custom Shaders:** Apply WGSL shaders to the avatar (e.g., glowing outlines, drop shadows).

### 3.3. OBS Integration & Stream Widgets
* **Transparent Browser Source:** A dedicated `/overlay` route that renders the `wgpu` canvas with a transparent background.
* **Interactive Chat Elements:** Chat commands and donations drop as physical objects into the `wgpu` canvas, colliding with the avatar.

### 3.4. The `.rsav` Ecosystem
* Avatars and settings are bundled into an `.rsav` (Rust Stream Avatar) archive format.
* The web platform hosts a community marketplace to browse and load `.rsav` files seamlessly into the web editor.
