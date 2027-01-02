// Draws the finished frame, over a checkerboard where it is transparent.
// The checker colors are canvas constants, independent of the app theme.
struct Params {
    cell: u32,
    pad0: u32,
    pad1: u32,
    pad2: u32,
}

@group(0) @binding(0) var frame_tex: texture_2d<f32>;
@group(0) @binding(1) var<uniform> params: Params;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let color = textureLoad(frame_tex, vec2<i32>(position.xy), 0);
    // A cell of 0 means no checkerboard: the premultiplied color is over black.
    if params.cell == 0u {
        return vec4<f32>(color.rgb, 1.0);
    }
    let cell = vec2<u32>(position.xy) / params.cell;
    var checker = 1.0;
    if (cell.x + cell.y) % 2u == 1u {
        checker = 0.8;
    }
    return vec4<f32>(color.rgb + vec3<f32>(checker) * (1.0 - color.a), 1.0);
}
