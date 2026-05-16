# kyoshi

![Rust](https://img.shields.io/badge/rust-%23000000.svg?style=for-the-badge&logo=rust&logoColor=white)
![wgpu](https://img.shields.io/badge/wgpu-GPU%20Engine-222?style=for-the-badge)

A **desktop-only** Rust application for creating, rigging, and previewing procedural 2D avatars. Every aspect of the avatar — states, physics, interactions, appearance — is fully customizable through a native UI, no browser or web-tech involved.

## Overview

kyoshi is a local avatar workshop. Think Spine/Live2D but procedural, physics-driven, and built entirely in Rust. The app is one binary: launch it, rig your avatar, tweak every parameter, see it animate in real time.

No cloud, no browser, no Electron, no web view. The entire stack is native Rust code rendering with **wgpu**.

## Direction

The UI framework is being evaluated. Candidates must:
- Be native Rust (no HTML/CSS/JS)
- Provide a wgpu context (or interoperate cleanly with one) so the avatar viewport renders on the same device as the UI chrome
- Support complex, interactive layouts (dockable panels, inspectors, timelines)

**gpui** (Zed's UI framework) is the leading candidate — it uses wgpu internally and supports embedding custom GPU renderers into its element tree.

## Building

```bash
cargo run --release
```

## Features (target)

- Node-based rigging with parent-child hierarchy
- Procedural secondary motion (spring physics)
- State machine with configurable keyframes and transitions
- Audio-reactive animation (mic input via cpal)
- Real-time preview viewport
- Export/import `.rsav` avatar packages
