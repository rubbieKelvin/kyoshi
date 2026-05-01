//! kyoshi-core: rendering, physics, and state-machine engine.
//!
//! Phase 1 only carries a placeholder `RenderState`. The real wgpu device,
//! queue, surface, and pipeline will be wired up in later phases.

pub struct RenderState {
    // device: wgpu::Device,
    // queue: wgpu::Queue,
    // pipeline: wgpu::RenderPipeline,
}

impl RenderState {
    /// Construct a placeholder render state.
    /// Real GPU resources will be acquired here once we own a surface.
    pub fn new() -> Self {
        return Self {};
    }
}

impl Default for RenderState {
    fn default() -> Self {
        return Self::new();
    }
}
