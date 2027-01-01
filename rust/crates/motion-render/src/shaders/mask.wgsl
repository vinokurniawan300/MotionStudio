// The pipeline multiplies the destination by the alpha returned here.
struct Params {
    inverted: u32,
    pad0: u32,
    pad1: u32,
    pad2: u32,
}

@group(0) @binding(0) var coverage_tex: texture_2d<f32>;
@group(0) @binding(1) var<uniform> params: Params;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    var k = textureLoad(coverage_tex, vec2<i32>(position.xy), 0).a;
    if params.inverted != 0u {
        k = 1.0 - k;
    }
    return vec4<f32>(0.0, 0.0, 0.0, k);
}
