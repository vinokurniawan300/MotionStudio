// Mirrors src/blend.rs. All textures hold premultiplied sRGB.
struct Params {
    opacity: f32,
    mode: u32,
    pad0: u32,
    pad1: u32,
}

@group(0) @binding(0) var backdrop_tex: texture_2d<f32>;
@group(0) @binding(1) var source_tex: texture_2d<f32>;
@group(0) @binding(2) var<uniform> params: Params;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

fn straight(color: vec4<f32>) -> vec3<f32> {
    if color.a <= 0.0 {
        return vec3<f32>(0.0);
    }
    return color.rgb / color.a;
}

fn mix_colors(mode: u32, cb: vec3<f32>, cs: vec3<f32>) -> vec3<f32> {
    switch mode {
        case 1u: { return cb * cs; }
        case 2u: { return cb + cs - cb * cs; }
        case 3u: {
            let low = 2.0 * cb * cs;
            let high = 1.0 - 2.0 * (1.0 - cb) * (1.0 - cs);
            return select(high, low, cb <= vec3<f32>(0.5));
        }
        case 4u: { return min(cb, cs); }
        case 5u: { return max(cb, cs); }
        case 6u: { return abs(cb - cs); }
        case 7u: { return min(cb + cs, vec3<f32>(1.0)); }
        default: { return cs; }
    }
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(position.xy);
    let backdrop = textureLoad(backdrop_tex, pixel, 0);
    let source = textureLoad(source_tex, pixel, 0) * params.opacity;
    if params.mode == 8u {
        return backdrop * source.a;
    }
    if params.mode == 9u {
        return backdrop * (1.0 - source.a);
    }
    let cb = straight(backdrop);
    let cs = straight(source);
    let mixed = (1.0 - backdrop.a) * cs + backdrop.a * mix_colors(params.mode, cb, cs);
    let rgb = source.a * mixed + (1.0 - source.a) * backdrop.rgb;
    return vec4<f32>(rgb, source.a + backdrop.a * (1.0 - source.a));
}
