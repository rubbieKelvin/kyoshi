//! GPU/render context kept separate from rig logic.
//!
//! This module exposes a small, **UI-framework agnostic** snapshot of the
//! shared `wgpu` device/queue plus the swapchain target format. The host
//! application (eg. `kyoshi-ui` running inside `eframe`) clones these handles
//! out of whatever rendering backend it owns and stuffs them in here so the
//! engine and renderer crates can build pipelines without depending on the
//! windowing layer.
//!
//! Only the snapshot lives here; concrete pipelines (eg. the viewport canvas)
//! still live in `kyoshi-render-wgpu` until we have reason to centralise them.

/// Optional handle to the host's wgpu rendering context.
///
/// Populated by the UI shell once the swapchain is up. Consumers should treat
/// `None` as "headless / GPU not yet available" and gracefully fall back to a
/// CPU placeholder.
#[derive(Clone)]
pub struct GpuSnapshot {
    /// Shared device used to allocate pipelines, buffers, and textures.
    pub device: wgpu::Device,
    /// Queue used to submit command buffers and texture uploads.
    pub queue: wgpu::Queue,
    /// Color attachment format the swapchain / target texture is using; render
    /// pipelines must declare a matching `ColorTargetState`.
    pub surface_format: wgpu::TextureFormat,
}

impl std::fmt::Debug for GpuSnapshot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        return f
            .debug_struct("GpuSnapshot")
            .field("surface_format", &self.surface_format)
            .finish_non_exhaustive();
    }
}

/// Container for the engine's GPU-related state.
///
/// Kept as a struct (rather than a free function returning `GpuSnapshot`) so we
/// can grow it later with engine-owned pipelines / textures without breaking
/// the public surface again.
#[derive(Default)]
pub struct RenderState {
    snapshot: Option<GpuSnapshot>,
}

impl RenderState {
    /// Construct an empty render state. The GPU snapshot can be attached later
    /// via [`Self::attach_from_wgpu`].
    pub fn new() -> Self {
        return Self { snapshot: None };
    }

    /// Attach a freshly-cloned wgpu device/queue/format triple. Called by the
    /// UI shell once `eframe` (or an equivalent host) hands us its render state.
    pub fn attach_from_wgpu(
        &mut self,
        device: wgpu::Device,
        queue: wgpu::Queue,
        surface_format: wgpu::TextureFormat,
    ) {
        self.snapshot = Some(GpuSnapshot {
            device,
            queue,
            surface_format,
        });
    }

    /// Borrow the GPU snapshot if it has been attached.
    pub fn snapshot(&self) -> Option<&GpuSnapshot> {
        return self.snapshot.as_ref();
    }

    /// Whether a GPU snapshot is currently attached.
    pub fn has_gpu(&self) -> bool {
        return self.snapshot.is_some();
    }
}
