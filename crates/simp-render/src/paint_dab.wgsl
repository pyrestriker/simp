// SIMP paint dab pass: instanced screen-aligned quads drawn into one paint
// layer texture. Layer textures hold premultiplied alpha, so the over pipeline
// blends one / one-minus-source-alpha and the erase pipeline blends zero /
// one-minus-source-alpha.

struct DabGlobals {
    // x = texture side in pixels.
    resolution: vec4<f32>,
};

@group(0) @binding(0) var<uniform> g: DabGlobals;
@group(0) @binding(1) var coverage: texture_2d<f32>;

struct DabOut {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) center: vec2<f32>,
    @location(1) @interpolate(flat) radius: f32,
    @location(2) @interpolate(flat) hardness: f32,
    @location(3) @interpolate(flat) alpha: f32,
    @location(4) @interpolate(flat) color: vec3<f32>,
};

@vertex
fn vs_dab(
    @location(0) corner: vec2<f32>,
    @location(1) center: vec2<f32>,
    @location(2) radius: f32,
    @location(3) hardness: f32,
    @location(4) alpha: f32,
    @location(5) color: vec3<f32>,
) -> DabOut {
    var out: DabOut;
    let pixel = center + corner * radius;
    let ndc = vec2<f32>(
        pixel.x / g.resolution.x * 2.0 - 1.0,
        1.0 - pixel.y / g.resolution.y * 2.0,
    );
    out.position = vec4<f32>(ndc, 0.0, 1.0);
    out.center = center;
    out.radius = radius;
    out.hardness = hardness;
    out.alpha = alpha;
    out.color = color;
    return out;
}

fn dab_alpha(in: DabOut) -> f32 {
    // In the fragment stage position.xy is the framebuffer pixel centre.
    let coord = vec2<i32>(floor(in.position.xy));
    let size = vec2<i32>(i32(g.resolution.x), i32(g.resolution.x));
    if (coord.x < 0 || coord.y < 0 || coord.x >= size.x || coord.y >= size.y) {
        return 0.0;
    }
    if (textureLoad(coverage, coord, 0).r < 0.5) {
        return 0.0;
    }
    let dist = length(in.position.xy - in.center);
    if (in.radius <= 0.0 || dist > in.radius) {
        return 0.0;
    }
    let t = dist / in.radius;
    var falloff = 1.0;
    if (t > in.hardness) {
        if (in.hardness >= 1.0) {
            falloff = 0.0;
        } else {
            let x = clamp((t - in.hardness) / (1.0 - in.hardness), 0.0, 1.0);
            falloff = 1.0 - x * x * (3.0 - 2.0 * x);
        }
    }
    return in.alpha * falloff;
}

@fragment
fn fs_dab(in: DabOut) -> @location(0) vec4<f32> {
    let alpha = dab_alpha(in);
    if (alpha <= 0.0) {
        discard;
    }
    return vec4<f32>(in.color * alpha, alpha);
}

@fragment
fn fs_dab_erase(in: DabOut) -> @location(0) vec4<f32> {
    let alpha = dab_alpha(in);
    if (alpha <= 0.0) {
        discard;
    }
    return vec4<f32>(0.0, 0.0, 0.0, alpha);
}
