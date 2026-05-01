//! kyoshi-render-wgpu: GPU rendering for the Kyoshi viewport.
//!
//! This crate is intentionally **UI-framework agnostic** (no `egui` / `eframe`
//! dependency). Higher-level shells own the windowing surface and feed us raw
//! [`wgpu`] handles plus the swapchain target format. The current entry point
//! is [`viewport_canvas::ViewportCanvas`], a textured-quad pipeline used by the
//! editor's central preview rect.
//!
//! Pipelines, shaders, and bind groups created here are owned by the caller
//! (typically wrapped in an `Arc` and stashed in the host's render-callback
//! resource map). The render crate never touches the swapchain or surface; the
//! caller is responsible for setting the viewport rect / scissor before
//! invoking [`ViewportCanvas::paint`].

pub mod viewport_canvas;

pub use viewport_canvas::{PreviewUpload, ViewportCanvas, ViewportCanvasConfig};
