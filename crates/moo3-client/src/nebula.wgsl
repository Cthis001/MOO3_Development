// The nebulae's cloud faces: galaxy-point triangles showing one of the
// twelve nebula pictures (a 4 x 3 atlas), adding their light to the map.

struct View {
    center: vec2<f32>,
    zoom: f32,
    _pad: f32,
    half: vec2<f32>,
    _pad2: vec2<f32>,
};

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var pick: sampler;

struct Corner {
    @location(0) at: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) alpha: f32,
    @location(3) picture: u32,
};

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) alpha: f32,
};

@vertex
fn vs(c: Corner) -> Out {
    let px = (c.at - view.center) * view.zoom;
    // A half pixel in from each picture's edge, so its neighbours in the
    // atlas never bleed in.
    let inset = 0.5 / 256.0;
    let uv = clamp(c.uv, vec2<f32>(inset), vec2<f32>(1.0 - inset));
    let tile = vec2<f32>(f32(c.picture % 4u), f32(c.picture / 4u));
    var out: Out;
    // The galaxy's y grows down the screen, as in the original.
    out.clip = vec4<f32>(px.x / view.half.x, -px.y / view.half.y, 0.0, 1.0);
    out.uv = (tile + uv) / vec2<f32>(4.0, 3.0);
    out.alpha = c.alpha;
    return out;
}

@fragment
fn fs(i: Out) -> @location(0) vec4<f32> {
    // The atlas holds the pictures' own values (not linear light); the
    // original adds them as they are, so the light is worked out there
    // and then made linear for the sRGB target.
    let c = textureSample(atlas, pick, i.uv).rgb * i.alpha;
    let lin = select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
    return vec4<f32>(lin, 0.0);
}
