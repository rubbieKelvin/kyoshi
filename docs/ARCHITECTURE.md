# Architecture direction: editor first, viewer second

This document captures **how we are building the product right now**, without replacing [`SPEC.md`](SPEC.md). The spec remains the vision (rig model, idle/audio/springs, stream hooks, `.rsav`, marketplace). Here we fix **delivery order** and **stack choices** for the next phase of work.

---

## Current focus: the editor

- **Priority:** Ship an **authoring application** first—rig tree, layer properties, pivots (numeric first, gizmos later), assets, and editing **`RigModel`** / JSON in a **desktop-appropriate** UI.
- **Stack:** **Iced** (`crates/editor`) for the editor shell and tooling—native desktop UI with **`avatar-core`** as the single source of truth for `RigModel` / JSON.
- **Run:** From the workspace root, `cargo run -p editor` launches the rig editor (embedded demo loads on startup; use **Reset to demo** anytime).
- **Shared core:** Keep **`avatar-core`** (or equivalent) as the **engine-agnostic** rig schema (`RigModel`, layers, roles, future package manifest) so the editor and any future viewer agree on data.

The existing **Bevy + egui** prototype in this repo is useful reference and may remain as a **preview playground** until the **Iced** editor owns the workflow; it is **not** the long-term editor host.

---

## Later: stream viewer / runtime

- **After** the editor can create and save rig projects reliably, we add a **separate “viewer” or runtime** that loads the same format and is suitable for **streaming** (latency, overlay, mic-driven behavior per SPEC).
- **Bevy** is **one option** for that viewer (2D hierarchy, ECS, game-style loop). We **may choose a different stack** (e.g. lighter 2D loop, `wgpu`-based, or another Rust approach) if it fits deployment and maintenance better.
- A **future viewer** might **reuse Iced** (e.g. Canvas / GPU preview) if that path proves sufficient; that is optional and separate from the authoring UI.
- **Explicit:** **No commitment** that the final viewer is Bevy. The commitment is: **one clear rig/package format** from the editor, consumed by whatever viewer we pick.

---

## Why this order

- **Editor-first** unblocks artists and iteration on **`RigModel`** and `.rsav`-shaped workflows before investing in stream-time rendering and audio.
- **Iced** plus **native file dialogs** (`rfd` in `crates/editor`) targets a **polished, app-like** desktop feel without coupling the editor to the game engine.
- **Splitting editor and viewer** avoids coupling authoring UX to the stream engine; we only need **data compatibility**, not one monolithic binary.

---

## Desktop / “native app” feel

- Target a **desktop-first** presentation (window chrome, toolbars/menus, **native** Open/Save dialogs, spacing/typography that reads as a real app).
- Packaging (installer, codesigning, auto-update) remains an **implementation detail**; this doc does not mandate a single distribution channel.

---

## Related documents

| Document | Role |
|----------|------|
| [`SPEC.md`](SPEC.md) | Product vision, features, roadmap themes |
| **This file** | Stack and **phase ordering** (editor → viewer; Bevy optional for viewer) |

When the roadmap in `SPEC.md` conflicts with an *engineering* choice (e.g. “egui in Bevy for editor”), treat **this document** as the current build plan and plan a light `SPEC.md` refresh when convenient so both stay aligned.
