// A picture drawn at a pixel rectangle over the map (top-left origin).

struct Place {
    // x, y, width, height in pixels.
    rect: vec4<f32>,
    // The target's size in pixels.
    screen: vec2<f32>,
    _pad: vec2<f32>,
};

@group(0) @binding(0) var<uniform> place: Place;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var smooth_: sampler;

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> Out {
    var corners = array<vec2<f32>, 4>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0),
        vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 1.0));
    let c = corners[vi];
    let px = place.rect.xy + c * place.rect.zw;
    var out: Out;
    out.clip = vec4<f32>(px.x / place.screen.x * 2.0 - 1.0, 1.0 - px.y / place.screen.y * 2.0, 0.0, 1.0);
    out.uv = c;
    return out;
}

@fragment
fn fs(i: Out) -> @location(0) vec4<f32> {
    return textureSample(picture, smooth_, i.uv);
}
