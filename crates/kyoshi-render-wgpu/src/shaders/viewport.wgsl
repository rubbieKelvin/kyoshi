// Fullscreen-quad fragment shader for the Kyoshi viewport canvas.
//
// The host (eg. egui-wgpu paint callback) sets the viewport rect for us; this
// pipeline only ever draws a clip-space quad. When `has_image` is zero we fill
// the rect with a subtle dark checkerboard so the user can tell the canvas is
// alive even with no asset loaded. Otherwise we sample the preview texture
// using "fit" framing (letterbox/pillarbox) inside the rect.

struct Uniforms {
    viewport_size: vec2<f32>,
    image_size: vec2<f32>,
    has_image: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
}

@group(0) @binding(0)
var<uniform> uniforms: Uniforms;

@group(0) @binding(1)
var image_texture: texture_2d<f32>;

@group(0) @binding(2)
var image_sampler: sampler;

struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var positions = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>(-1.0,  1.0),
        vec2<f32>(-1.0,  1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
    );
    let pos = positions[vid];

    var out: VsOut;
    out.position = vec4<f32>(pos, 0.0, 1.0);
    // Map clip-space [-1, 1] to UV [0, 1] with Y flipped to match image origin.
    out.uv = vec2<f32>(pos.x * 0.5 + 0.5, 1.0 - (pos.y * 0.5 + 0.5));
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let bg = vec4<f32>(0.06, 0.07, 0.08, 1.0);

    if (uniforms.has_image == 0u) {
        // Soft checkerboard placeholder; values stay close to the editor theme.
        let cell = floor(in.uv * 16.0);
        let alt = (u32(cell.x) + u32(cell.y)) % 2u;
        let shade = select(0.07, 0.10, alt == 0u);
        return vec4<f32>(shade, shade, shade, 1.0);
    }

    let viewport_size = max(uniforms.viewport_size, vec2<f32>(1.0, 1.0));
    let image_size = max(uniforms.image_size, vec2<f32>(1.0, 1.0));
    let viewport_aspect = viewport_size.x / viewport_size.y;
    let image_aspect = image_size.x / image_size.y;

    var scale: vec2<f32>;
    if (image_aspect > viewport_aspect) {
        // Image wider than viewport: shrink vertical to letterbox top/bottom.
        scale = vec2<f32>(1.0, viewport_aspect / image_aspect);
    } else {
        // Image taller than viewport: shrink horizontal to pillarbox sides.
        scale = vec2<f32>(image_aspect / viewport_aspect, 1.0);
    }

    let centered_uv = (in.uv - vec2<f32>(0.5, 0.5)) / scale + vec2<f32>(0.5, 0.5);
    if (centered_uv.x < 0.0 || centered_uv.x > 1.0 ||
        centered_uv.y < 0.0 || centered_uv.y > 1.0) {
        return bg;
    }

    return textureSample(image_texture, image_sampler, centered_uv);
}
