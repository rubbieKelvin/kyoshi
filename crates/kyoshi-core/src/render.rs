//! Placeholder GPU/render context kept separate from rig logic.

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
