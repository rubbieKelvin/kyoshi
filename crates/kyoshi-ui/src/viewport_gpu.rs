//! egui-wgpu glue around [`kyoshi_render_wgpu::ViewportCanvas`].
//!
//! [`ViewportGpuBridge::new`] is the only function in `kyoshi-ui` that talks
//! directly to `egui_wgpu`. Everything below it (the panel code, the asset
//! loader, etc.) only deals with our own bridge type, which means the future
//! switch away from egui boils down to swapping this file out.

use std::sync::Arc;

use eframe::egui_wgpu;
use kyoshi_render_wgpu::{ViewportCanvas, ViewportCanvasConfig};

/// Wrapper that lets us look up the shared [`ViewportCanvas`] in egui-wgpu's
/// [`egui_wgpu::CallbackResources`] type map without a name collision.
struct SharedViewportCanvas {
    canvas: Arc<ViewportCanvas>,
}

/// Owns the shared [`ViewportCanvas`] and exposes the small surface the rest
/// of the editor needs (texture uploads, building paint callbacks).
pub struct ViewportGpuBridge {
    canvas: Arc<ViewportCanvas>,
}

impl ViewportGpuBridge {
    /// Build the bridge from `eframe`'s render state, registering the shared
    /// canvas into egui-wgpu's callback resource map. Returns `None` if the
    /// host is not running on the wgpu backend.
    pub fn from_render_state(render_state: &egui_wgpu::RenderState) -> Self {
        let canvas = ViewportCanvas::new(
            &render_state.device,
            &render_state.queue,
            ViewportCanvasConfig {
                target_format: render_state.target_format,
            },
        );
        let shared = Arc::new(canvas);

        // Stored once; the paint callback fishes it back out by type id.
        render_state
            .renderer
            .write()
            .callback_resources
            .insert(SharedViewportCanvas {
                canvas: shared.clone(),
            });

        return Self { canvas: shared };
    }

    /// Push a freshly-decoded RGBA8 bitmap into the shared canvas. The actual
    /// `wgpu::Texture` (re)creation is deferred to the next frame's `prepare`
    /// pass so we never touch the device from arbitrary threads.
    pub fn update_preview_rgba(&self, rgba: Arc<Vec<u8>>, width: u32, height: u32) {
        self.canvas.queue_preview_upload(rgba, width, height);
    }

    /// Build the `egui` paint callback that draws the canvas inside `rect`.
    pub fn paint_callback(&self, rect: egui::Rect) -> egui::PaintCallback {
        return egui_wgpu::Callback::new_paint_callback(rect, ViewportPaintCallback);
    }
}

/// Zero-sized callback type whose `prepare` / `paint` look up the shared
/// canvas in `callback_resources` and forward to it.
struct ViewportPaintCallback;

impl egui_wgpu::CallbackTrait for ViewportPaintCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen_descriptor: &egui_wgpu::ScreenDescriptor,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(shared) = callback_resources.get::<SharedViewportCanvas>() {
            shared
                .canvas
                .prepare(device, queue, screen_descriptor.size_in_pixels);
        }
        return Vec::new();
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &egui_wgpu::CallbackResources,
    ) {
        if let Some(shared) = callback_resources.get::<SharedViewportCanvas>() {
            shared.canvas.paint(render_pass);
        }
    }
}
