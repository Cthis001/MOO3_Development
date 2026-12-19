// The map's shapes, one instanced quad each: discs and rings are cut
// round in the fragment shader, lines are quads along the segment.

struct View {
    // The galaxy point at the window's centre.
    center: vec2<f32>,
    // Pixels per parsec.
    zoom: f32,
    _pad: f32,
    // Half the window, in pixels.
    half: vec2<f32>,
    _pad2: vec2<f32>,
};

@group(0) @binding(0) var<uniform> view: View;

struct Shape {
    @location(0) a: vec2<f32>,
    @location(1) b: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) size: f32,
    // 0 disc, 1 ring, 2 line.
    @location(4) kind: u32,
};

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) size: f32,
    @location(3) @interpolate(flat) kind: u32,
};

@vertex
fn vs(@builtin(vertex_index) vi: u32, s: Shape) -> Out {
    var corners = array<vec2<f32>, 4>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0),
        vec2<f32>(-1.0, 1.0), vec2<f32>(1.0, 1.0));
    let c = corners[vi];
    let pa = (s.a - view.center) * view.zoom;
    var px: vec2<f32>;
    var local: vec2<f32>;
    if (s.kind == 2u) {
        let pb = (s.b - view.center) * view.zoom;
        var dir = pb - pa;
        let len = length(dir);
        if (len > 0.0001) {
            dir = dir / len;
        } else {
            dir = vec2<f32>(1.0, 0.0);
        }
        let n = vec2<f32>(-dir.y, dir.x);
        let end = select(pa, pb, c.x > 0.0);
        px = end + n * c.y * (s.size * 0.5 + 0.5);
        local = vec2<f32>(0.0, c.y * (s.size * 0.5 + 0.5));
    } else {
        let r = s.size + 1.5;
        px = pa + c * r;
        local = c * r;
    }
    var out: Out;
    // The galaxy's y grows down the screen, as in the original.
    out.clip = vec4<f32>(px.x / view.half.x, -px.y / view.half.y, 0.0, 1.0);
    out.local = local;
    out.color = s.color;
    out.size = s.size;
    out.kind = s.kind;
    return out;
}

@fragment
fn fs(i: Out) -> @location(0) vec4<f32> {
    var alpha = 1.0;
    if (i.kind == 0u) {
        alpha = clamp(i.size - length(i.local) + 0.5, 0.0, 1.0);
    } else if (i.kind == 1u) {
        alpha = clamp(1.25 - abs(length(i.local) - i.size), 0.0, 1.0);
    } else {
        alpha = clamp(i.size * 0.5 - abs(i.local.y) + 0.5, 0.0, 1.0);
    }
    if (alpha <= 0.0) {
        discard;
    }
    return vec4<f32>(i.color.rgb, i.color.a * alpha);
}
