// The map's dust: a small picture at each galaxy point, at the picture's
// own size on the original's 800 by 600 screen whatever the zoom.

struct View {
    center: vec2<f32>,
    zoom: f32,
    // Window pixels to one of the original's.
    scale: f32,
    half: vec2<f32>,
    _pad2: vec2<f32>,
};

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var pick: sampler;

struct Speck {
    @location(0) at: vec2<f32>,
    @location(1) alpha: f32,
    @location(2) picture: u32,
};

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) alpha: f32,
};

@vertex
fn vs(@builtin(vertex_index) vi: u32, s: Speck) -> Out {
    let c = vec2<f32>(f32(vi & 1u), f32(vi >> 1u));
    let size = 8.0 * view.scale;
    // The corner on a whole pixel, as the original places it.
    let corner = round((s.at - view.center) * view.zoom + view.half - vec2<f32>(size * 0.5));
    let px = corner + c * size - view.half;
    var out: Out;
    out.clip = vec4<f32>(px.x / view.half.x, -px.y / view.half.y, 0.0, 1.0);
    // The three pictures side by side; their edges are clear.
    out.uv = vec2<f32>((f32(s.picture) + c.x) / 3.0, c.y);
    out.alpha = s.alpha;
    return out;
}

@fragment
fn fs(i: Out) -> @location(0) vec4<f32> {
    let c = textureSample(atlas, pick, i.uv);
    return vec4<f32>(c.rgb, min(c.a * i.alpha, 1.0));
}
