//! Textured-quad pipeline used by the editor viewport.
//!
//! The pipeline is built once with [`ViewportCanvas::new`] and then reused
//! across frames. Hosts queue new RGBA bitmaps via [`ViewportCanvas::queue_preview_upload`];
//! the actual `wgpu::Texture` and bind group rebuilds happen inside
//! [`ViewportCanvas::prepare`] so they can borrow the same `Device` / `Queue`
//! the host already owns.
//!
//! All dynamic state (pending upload, current texture/bind group/size) lives
//! behind a `Mutex` so the type can be stored as a single `Arc<ViewportCanvas>`
//! across the host's render-callback boundary without exposing `&mut self`.

use std::num::NonZeroU64;
use std::sync::{Arc, Mutex};

use bytemuck::{Pod, Zeroable};

/// GPU-facing uniform laid out to match `viewport.wgsl`.
///
/// Padding fields are explicit so the buffer stays at 32 bytes regardless of
/// host alignment rules.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct ViewportUniforms {
    viewport_size: [f32; 2],
    image_size: [f32; 2],
    has_image: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
}

const VIEWPORT_UNIFORM_SIZE: u64 = std::mem::size_of::<ViewportUniforms>() as u64;

/// Constructor parameters for [`ViewportCanvas::new`].
///
/// Exposed as a struct so the call site can read each parameter by name; this
/// matters more than usual because we will likely grow MSAA / depth options
/// here in a follow-up pass.
#[derive(Debug, Clone, Copy)]
pub struct ViewportCanvasConfig {
    /// Color attachment format the host will render this canvas into. Must match
    /// the surface/texture the egui-wgpu (or other) renderer is targeting.
    pub target_format: wgpu::TextureFormat,
}

/// One pending RGBA upload waiting to be turned into a `wgpu::Texture`.
#[derive(Clone)]
pub struct PreviewUpload {
    /// Tightly-packed RGBA8 pixel data in row-major order, top-left origin.
    pub rgba: Arc<Vec<u8>>,
    /// Pixel width of the bitmap.
    pub width: u32,
    /// Pixel height of the bitmap.
    pub height: u32,
}

/// All dynamic GPU state for the preview image, guarded by [`ViewportCanvas::dynamic`].
struct DynamicState {
    pending_upload: Option<PreviewUpload>,
    image_size: Option<(u32, u32)>,
    image_bind_group: Option<wgpu::BindGroup>,
    /// Held purely to keep the texture alive while `image_bind_group` references it.
    /// Rebuilt whenever a new `pending_upload` arrives with different dimensions.
    _image_texture: Option<wgpu::Texture>,
    _image_view: Option<wgpu::TextureView>,
}

/// Textured-quad pipeline + dynamic preview state for the editor viewport.
pub struct ViewportCanvas {
    pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform_buffer: wgpu::Buffer,
    placeholder_bind_group: wgpu::BindGroup,
    dynamic: Mutex<DynamicState>,
}

impl ViewportCanvas {
    /// Build the pipeline plus a 1x1 placeholder texture so [`Self::paint`] is
    /// always safe to call (even before the first PNG drop).
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, config: ViewportCanvasConfig) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kyoshi-viewport-canvas:shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/viewport.wgsl").into()),
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("kyoshi-viewport-canvas:sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        let bind_group_layout = create_bind_group_layout(device);

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kyoshi-viewport-canvas:uniforms"),
            size: VIEWPORT_UNIFORM_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kyoshi-viewport-canvas:pipeline-layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("kyoshi-viewport-canvas:pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.target_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        // 1x1 transparent texture so the bind group is always populated even when
        // we have no real image yet; the shader skips sampling via `has_image == 0`.
        let placeholder_texture = create_rgba_texture(device, 1, 1, "viewport-canvas:placeholder");
        write_rgba_pixels(queue, &placeholder_texture, &[0u8, 0, 0, 0], 1, 1);
        let placeholder_view =
            placeholder_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let placeholder_bind_group = create_bind_group(
            device,
            &bind_group_layout,
            &uniform_buffer,
            &placeholder_view,
            &sampler,
            "viewport-canvas:placeholder-bind-group",
        );

        return Self {
            pipeline,
            bind_group_layout,
            sampler,
            uniform_buffer,
            placeholder_bind_group,
            dynamic: Mutex::new(DynamicState {
                pending_upload: None,
                image_size: None,
                image_bind_group: None,
                _image_texture: Some(placeholder_texture),
                _image_view: Some(placeholder_view),
            }),
        };
    }

    /// Stores a pending RGBA upload. The actual texture (re)creation happens in
    /// [`Self::prepare`] so we never touch the device from arbitrary threads.
    pub fn queue_preview_upload(&self, rgba: Arc<Vec<u8>>, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        let expected_len = (width as usize)
            .checked_mul(height as usize)
            .and_then(|pixels| pixels.checked_mul(4));
        if expected_len != Some(rgba.len()) {
            log::warn!(
                "viewport canvas: ignoring RGBA upload with mismatched length ({} bytes for {}x{})",
                rgba.len(),
                width,
                height,
            );
            return;
        }
        let mut state = self.dynamic.lock().expect("viewport canvas mutex poisoned");
        state.pending_upload = Some(PreviewUpload {
            rgba,
            width,
            height,
        });
    }

    /// Consumes any pending upload, refreshes the uniform buffer with the
    /// current viewport size, and prepares bind groups for [`Self::paint`].
    /// Must be called every frame **before** [`Self::paint`].
    pub fn prepare(&self, device: &wgpu::Device, queue: &wgpu::Queue, viewport_size_px: [u32; 2]) {
        let mut state = self.dynamic.lock().expect("viewport canvas mutex poisoned");

        if let Some(upload) = state.pending_upload.take() {
            self.apply_upload(device, queue, &mut state, upload);
        }

        let image_size = state
            .image_size
            .map(|(w, h)| [w as f32, h as f32])
            .unwrap_or([1.0, 1.0]);
        let has_image = if state.image_bind_group.is_some() {
            1u32
        } else {
            0u32
        };
        let uniforms = ViewportUniforms {
            viewport_size: [
                viewport_size_px[0].max(1) as f32,
                viewport_size_px[1].max(1) as f32,
            ],
            image_size,
            has_image,
            _pad0: 0,
            _pad1: 0,
            _pad2: 0,
        };
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));
    }

    /// Issue draw commands into the host's render pass. Must be called after
    /// [`Self::prepare`] in the same frame. The host should set the viewport
    /// rect/scissor to the canvas region before calling this.
    pub fn paint(&self, render_pass: &mut wgpu::RenderPass<'static>) {
        let state = self.dynamic.lock().expect("viewport canvas mutex poisoned");
        let bind_group = state
            .image_bind_group
            .as_ref()
            .unwrap_or(&self.placeholder_bind_group);
        render_pass.set_pipeline(&self.pipeline);
        render_pass.set_bind_group(0, Some(bind_group), &[]);
        render_pass.draw(0..6, 0..1);
    }

    /// Helper used by [`Self::prepare`] to (re)create the texture + bind group
    /// from a freshly-uploaded RGBA buffer.
    fn apply_upload(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        state: &mut DynamicState,
        upload: PreviewUpload,
    ) {
        let texture = create_rgba_texture(
            device,
            upload.width,
            upload.height,
            "viewport-canvas:preview",
        );
        write_rgba_pixels(queue, &texture, &upload.rgba, upload.width, upload.height);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = create_bind_group(
            device,
            &self.bind_group_layout,
            &self.uniform_buffer,
            &view,
            &self.sampler,
            "viewport-canvas:preview-bind-group",
        );
        state.image_size = Some((upload.width, upload.height));
        state.image_bind_group = Some(bind_group);
        state._image_texture = Some(texture);
        state._image_view = Some(view);
    }
}

fn create_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    return device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("kyoshi-viewport-canvas:bind-group-layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: NonZeroU64::new(VIEWPORT_UNIFORM_SIZE),
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });
}

fn create_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniform_buffer: &wgpu::Buffer,
    view: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
    label: &str,
) -> wgpu::BindGroup {
    return device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    });
}

fn create_rgba_texture(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    label: &str,
) -> wgpu::Texture {
    return device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
}

fn write_rgba_pixels(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    pixels: &[u8],
    width: u32,
    height: u32,
) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        pixels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * width),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
}
