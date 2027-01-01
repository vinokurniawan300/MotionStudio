// One pass of a layer effect; mirrors src/effects.rs. Premultiplied sRGB.
// mode 0: blur      a = (direction x, direction y, radius px, -)
// mode 1: exposure  a = (exposure, gamma, -, -)
// mode 2: tiles     a = (cell x, y, width, height), b = (offset x, y, mirror, -)
// mode 3: glow      a = (intensity, -, -, -), second_tex = blurred input
struct Params {
    mode: u32,
    pad0: u32,
    pad1: u32,
    pad2: u32,
    a: vec4<f32>,
    b: vec4<f32>,
}

@group(0) @binding(0) var input_tex: texture_2d<f32>;
@group(0) @binding(1) var second_tex: texture_2d<f32>;
@group(0) @binding(2) var<uniform> params: Params;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

fn load_clamped(pixel: vec2<i32>) -> vec4<f32> {
    let last = vec2<i32>(textureDimensions(input_tex)) - vec2<i32>(1);
    return textureLoad(input_tex, clamp(pixel, vec2<i32>(0), last), 0);
}

// At most 32 taps per side; larger radii skip pixels.
fn blur(position: vec2<f32>) -> vec4<f32> {
    let radius = params.a.z;
    let sigma = max(radius / 2.0, 0.5);
    let taps = min(i32(ceil(radius)), 32);
    let stride = max(radius / 32.0, 1.0);
    var sum = vec4<f32>(0.0);
    var total = 0.0;
    for (var i = -taps; i <= taps; i += 1) {
        let distance = f32(i) * stride;
        let weight = exp(-(distance * distance) / (2.0 * sigma * sigma));
        let pixel = vec2<i32>(floor(position + params.a.xy * distance));
        sum += load_clamped(pixel) * weight;
        total += weight;
    }
    return sum / total;
}

fn exposure_gamma(color: vec4<f32>) -> vec4<f32> {
    if color.a <= 0.0 {
        return vec4<f32>(0.0);
    }
    let exposed = clamp(color.rgb / color.a * exp2(params.a.x), vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(pow(exposed, vec3<f32>(1.0 / params.a.y)) * color.a, color.a);
}

fn tiles(position: vec2<f32>) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(input_tex));
    let local = (position / size - params.a.xy) / params.a.zw - params.b.xy;
    let index = floor(local);
    var part = local - index;
    if params.b.z > 0.5 {
        let odd = abs(index - 2.0 * floor(index / 2.0));
        part = select(part, vec2<f32>(1.0) - part, odd > vec2<f32>(0.5));
    }
    let uv = params.a.xy + part * params.a.zw;
    return load_clamped(vec2<i32>(uv * size));
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(position.xy);
    let original = textureLoad(input_tex, pixel, 0);
    let second = textureLoad(second_tex, pixel, 0);
    switch params.mode {
        case 0u: { return blur(position.xy); }
        case 1u: { return exposure_gamma(original); }
        case 2u: { return tiles(position.xy); }
        default: { return min(original + second * params.a.x, vec4<f32>(1.0)); }
    }
}
