# Interactive Rust-Based Stream Avatar Engine. Product & Technical Specification

This document is the single source of truth for scope, phased delivery, and technical direction. Implementation details evolve in code and architecture notes.


## 1. Vision & Problem Statement

**Vision:** Build a streaming avatar system that sits between rigid PNGtubing (volume → static swaps) and full Live2D (heavy authoring + runtime cost): a **layered 2D hierarchical rig** with **procedural animation**, **lightweight physics**, and **deep stream API** integration, **high performance and low latency** via Rust.

**Success looks like:** A fluid “Live2D-lite” avatar that reacts to voice and stream events (chat, alerts, donations) in real time, with an optional **visual rig editor**, **shareable avatar packages**, and a path toward a **marketplace** and **advanced overlay/BRB** experiences.

---

## 2. Goals & Non-Goals

### Goals

- Orthographic 2D rendering with a clear **transform hierarchy** (parent → child layers).
- **Procedural idle** motion: breathing, blink, squash/stretch when speaking.
- **Audio-driven** mouth (MVP: RMS → viseme buckets; later: FFT → phoneme-ish shapes).
- **Spring secondary motion** on selected layers (damped Hooke).
- **Stream integrations** (Twitch / YouTube / StreamElements-style events) driving avatar 'tamagotchi' behaviors.
- **In-app editor** (egui): rig tree, pivots, physics tuning, live preview.
- **`.rsav` package format**: assets + config, drag-and-drop install.
- **Discover / marketplace** story: start with open community index (e.g. GitHub); later optional paid backend.

### Non-Goals (initially)

- Full Live2D Cubism compatibility.
- Heavy rigid-body or cloth simulation (springs only by design).
- Hosting payments or user accounts until a dedicated backend phase.

---

## 3. Technical Stack

| Area | Choice | Role |
|------|--------|------|
| Language | Rust | Safety, real-time performance, single binary |
| Runtime / ECS | Bevy | 2D sprites, transform tree, systems |
| Audio in | cpal | Low-latency mic capture |
| Analysis | rustfft | FFT for advanced lip-sync (phase 2) |
| Async / I/O | tokio | WebSockets, HTTP, background services |
| HTTP / WS client | reqwest, tungstenite | Platform APIs |
| Editor UI | bevy_egui / egui | Immediate-mode editor on top of the game window |

**Optional / later:** `axum` or `actix-web` for marketplace API; `obs-websocket` for OBS “stream director” ideas.

---

## 4. Core Concepts

### 4.1 Hierarchical rig (transform tree)

Discrete **layers** with **parent–child** transforms. Children inherit parent motion.

**Reference hierarchy (configurable in product, not fixed art):**

- **Base body** (root): anchor for breathing / bounce  
  - **Head**: vertical motion for speech, rotation for tracking  
  - **Hair back**: spring physics  
  - **Eyes**: blink + gaze  
  - **Mouth**: viseme / sprite set  
  - **Hair front & accessories**: springs  

### 4.2 Procedural animation

| System | Behavior |
|--------|----------|
| Breathing | \( \text{Scale}_y(t) = 1 + A \sin(2\pi f t) \) on base (small \(A\), low \(f\)) |
| Blink | Random 3–6 s; eyes scale Y → 0 → 1 over ~150 ms |
| Speak squash/stretch | RMS spike → head translate + body squash/stretch; **lerp** over frames |

### 4.3 Spring physics (secondary motion)

Damped spring: \( F = -k x - c v \)  
Tune **stiffness `k`**, **damping `c`**, per layer in editor.

### 4.4 Lip sync

- **Phase 1 (MVP):** RMS → 3–4 mouth sprites (closed / small / wide / …).  
- **Phase 2:** FFT bands → vowel/consonant-ish viseme selection.

### 4.5 Stream “tamagotchi” mechanics

- Alerts as **physical objects** in the avatar scene (e.g. bounce off head).  
- Chat commands (e.g. `!pat`) → scripted interactions (squish, expression).  
- **State overrides:** big events force short **celebration** loops over mic-driven state.

---

## 5. Editor (“Canvas”)

- **Visual rig builder:** import PNGs, parent/child tree (drag–drop target).  
- **Pivot tool:** per-layer rotation/hinge origin.  
- **Physics sliders:** `k`, `c`, test jiggle / live mic.  
- Delivered as **egui** panels inside the same Bevy window as the 2D view.

---

## 6. Avatar package: `.rsav`

- **Contents:** PNGs + **JSON rig config** (and metadata), packaged (e.g. zip) as `.rsav`.  
- **Install:** drag–drop into app window → unpack and load.  
- Format is **open** (document schema in `avatar-core` / `docs/` as it stabilizes).

---

## 7. Marketplace & distribution

1. **Phase A:** Community registry (e.g. GitHub-hosted list) → in-app **Discover**.  
2. **Phase B:** Paid listings, platform fee, dedicated Rust web service (axum/actix).

---

## 8. Advanced overlay / BRB ideas (backlog)

Captured as **future product pillars**, not MVP blockers:

| Idea | Notes |
|------|--------|
| Playable BRB | Chat-driven mini-games (plinko, tug-of-war) with physics |
| Physical tip jar | Coins/gems in a jar; overflow spill |
| Voice “stream director” | Thresholds → OBS scenes/filters; bleep + overlay gag |
| Environmental chat | Chat rate → weather; paintball splats, wipers |
| Transparent desktop pet | Transparent window; critters on game/taskbar |

Prioritize only after core avatar + one platform integration is stable.

---

## 9. Roadmap to MVP (engineering order)

Aligned with incremental vertical slices:

1. **Bootstrap:** Rust workspace, Bevy, orthographic 2D camera.  
2. **Rig scene:** Transform tree + layered PNGs (base, head, face).  
3. **Idle systems:** Breathing + blink.  
4. **Audio:** cpal → RMS → head motion + body squash/stretch.  
5. **Springs:** Hooke component on hair (or designated) layers.  
6. **Polish:** Basic UI shell for debug; document `.rsav` draft schema.

**Post-MVP (ordering TBD):** Iced desktop rig editor (`crates/editor`; see [`ARCHITECTURE.md`](ARCHITECTURE.md)), one stream API (e.g. Twitch events), `.rsav` pack/unpack, Discover tab.

**Stack note:** The **editor** is a **Rust / Iced** desktop app; a **viewer/runtime** for streaming may follow and **may or may not** use Bevy (and may reuse Iced for preview). See [`ARCHITECTURE.md`](ARCHITECTURE.md) for the current build order and rationale.

---

## 10. Risks & constraints

- **Compile time:** Bevy + full features can be slow; use feature flags / `default-features = false` where practical.  
- **Latency:** Audio path must stay off blocking hot paths; consider dedicated threads / channels into ECS.  
- **Scope creep:** BRB/marketplace/backend are explicitly phased.  
- **Cross-platform:** cpal + winit behaviors differ; test macOS/Windows early.

---

## 11. Glossary

| Term | Meaning |
|------|---------|
| Rig | Layer tree + pivots + physics + viseme bindings |
| Viseme | Mouth shape / sprite for a speech visual |
| `.rsav` | Packaged avatar project for this engine |
