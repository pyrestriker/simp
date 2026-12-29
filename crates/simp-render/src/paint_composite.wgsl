// SIMP paint composite pass: combines the six three-layer stacks into the
// viewport base colour, surface and emissive textures. During live painting
// the pass is scissored to the changed rectangle and loads texels by integer
// coordinate. Layer textures hold premultiplied alpha; the blend math matches
// the CPU reference composite, including the 4 px island padding around
// coverage.

const PADDING: i32 = 4;

struct CompositeGlobals {
    // x = texture side in pixels.
    resolution: vec4<f32>,
    // Base default colour in sRGB bytes / 255.
    default_base: vec4<f32>,
    // Default roughness, metalness, height and occlusion bytes / 255 in x, y,
    // z and w.
    default_surface: vec4<f32>,
    // Emissive default colour in sRGB bytes / 255.
    default_emissive: vec4<f32>,
    // Per channel and layer slot: x = blend mode, y = opacity.
    // Modes: 0 normal, 1 multiply, 2 add, 3 overlay, 4 erase.
    layers: array<vec4<f32>, 18>,
};

@group(0) @binding(0) var<uniform> g: CompositeGlobals;
// Eighteen layer slices: channel-major then layer index.
@group(0) @binding(1) var layer_tex: texture_2d_array<f32>;
@group(0) @binding(2) var coverage: texture_2d<f32>;

fn layer(coord: vec2<i32>, slot: i32) -> vec4<f32> {
    return textureLoad(layer_tex, coord, slot, 0);
}

fn unpremultiplied(p: vec4<f32>) -> vec3<f32> {
    if (p.a <= 0.0) {
        return vec3<f32>(0.0);
    }
    return clamp(p.rgb / p.a, vec3<f32>(0.0), vec3<f32>(1.0));
}

fn blend_channel(mode: f32, dst: vec3<f32>, src: vec3<f32>, dflt: vec3<f32>) -> vec3<f32> {
    if (mode < 0.5) {
        return src;
    } else if (mode < 1.5) {
        return dst * src;
    } else if (mode < 2.5) {
        return min(dst + src, vec3<f32>(1.0));
    } else if (mode < 3.5) {
        let low = 2.0 * dst * src;
        let high = vec3<f32>(1.0) - 2.0 * (vec3<f32>(1.0) - dst) * (vec3<f32>(1.0) - src);
        return select(high, low, dst < vec3<f32>(0.5));
    } else if (mode < 4.5) {
        return dflt;
    }
    return src;
}

fn quantize(value: vec3<f32>) -> vec3<f32> {
    return floor(clamp(value, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0 + vec3<f32>(0.5)) / 255.0;
}

fn blend_layer(dst: vec3<f32>, p: vec4<f32>, layer: u32, dflt: vec3<f32>) -> vec3<f32> {
    let params = g.layers[layer];
    let alpha = p.a * params.y;
    if (alpha <= 0.0) {
        return dst;
    }
    let blended = blend_channel(params.x, dst, unpremultiplied(p), dflt);
    return quantize(mix(dst, blended, vec3<f32>(alpha)));
}

fn blend_scalar(dst: f32, p: vec4<f32>, layer: u32, dflt: f32) -> f32 {
    let params = g.layers[layer];
    let alpha = p.a * params.y;
    if (alpha <= 0.0) {
        return dst;
    }
    let src = unpremultiplied(p).x;
    let blended = blend_channel(params.x, vec3<f32>(dst), vec3<f32>(src), vec3<f32>(dflt)).x;
    let mixed = clamp(dst * (1.0 - alpha) + blended * alpha, 0.0, 1.0);
    return floor(mixed * 255.0 + 0.5) / 255.0;
}

fn composite_color(coord: vec2<i32>, first: i32, dflt: vec3<f32>) -> vec3<f32> {
    var dst = dflt;
    for (var i: i32 = 0; i < 3; i = i + 1) {
        let slot = first + i;
        dst = blend_layer(dst, layer(coord, slot), u32(slot), dflt);
    }
    return dst;
}

fn composite_scalar(coord: vec2<i32>, first: i32, dflt: f32) -> f32 {
    var dst = dflt;
    for (var i: i32 = 0; i < 3; i = i + 1) {
        let slot = first + i;
        dst = blend_scalar(dst, layer(coord, slot), u32(slot), dflt);
    }
    return dst;
}

fn composite_base(coord: vec2<i32>) -> vec3<f32> {
    return composite_color(coord, 0, g.default_base.rgb);
}

fn composite_rough(coord: vec2<i32>) -> f32 {
    return composite_scalar(coord, 3, g.default_surface.x);
}

fn composite_metal(coord: vec2<i32>) -> f32 {
    return composite_scalar(coord, 6, g.default_surface.y);
}

fn composite_height(coord: vec2<i32>) -> f32 {
    return composite_scalar(coord, 9, g.default_surface.z);
}

fn composite_occlusion(coord: vec2<i32>) -> f32 {
    return composite_scalar(coord, 12, g.default_surface.w);
}

fn composite_emissive(coord: vec2<i32>) -> vec3<f32> {
    return composite_color(coord, 15, g.default_emissive.rgb);
}

struct FullscreenOut {
    @builtin(position) position: vec4<f32>,
};

@vertex
fn vs_composite(@builtin(vertex_index) index: u32) -> FullscreenOut {
    let corners = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    var out: FullscreenOut;
    out.position = vec4<f32>(corners[index], 0.0, 1.0);
    return out;
}

struct CompositeOut {
    @location(0) base: vec4<f32>,
    @location(1) surface: vec4<f32>,
    @location(2) emissive: vec4<f32>,
};

@fragment
fn fs_composite(in: FullscreenOut) -> CompositeOut {
    let coord = vec2<i32>(floor(in.position.xy));
    let size = i32(g.resolution.x);
    var base = g.default_base.rgb;
    var rough = g.default_surface.x;
    var metal = g.default_surface.y;
    var height = g.default_surface.z;
    var occ = g.default_surface.w;
    var emis = g.default_emissive.rgb;
    if (textureLoad(coverage, coord, 0).r > 0.5) {
        base = composite_base(coord);
        rough = composite_rough(coord);
        metal = composite_metal(coord);
        height = composite_height(coord);
        occ = composite_occlusion(coord);
        emis = composite_emissive(coord);
    } else {
        // Live padding: average the covered texels within the bleed radius.
        var sum_base = vec3<f32>(0.0);
        var sum_rough = 0.0;
        var sum_metal = 0.0;
        var sum_height = 0.0;
        var sum_occ = 0.0;
        var sum_emis = vec3<f32>(0.0);
        var count = 0.0;
        for (var dy = -PADDING; dy <= PADDING; dy = dy + 1) {
            for (var dx = -PADDING; dx <= PADDING; dx = dx + 1) {
                let c = coord + vec2<i32>(dx, dy);
                if (c.x < 0 || c.y < 0 || c.x >= size || c.y >= size) {
                    continue;
                }
                if (textureLoad(coverage, c, 0).r <= 0.5) {
                    continue;
                }
                sum_base += composite_base(c);
                sum_rough += composite_rough(c);
                sum_metal += composite_metal(c);
                sum_height += composite_height(c);
                sum_occ += composite_occlusion(c);
                sum_emis += composite_emissive(c);
                count += 1.0;
            }
        }
        if (count > 0.0) {
            base = sum_base / count;
            rough = sum_rough / count;
            metal = sum_metal / count;
            height = sum_height / count;
            occ = sum_occ / count;
            emis = sum_emis / count;
        }
    }
    var out: CompositeOut;
    out.base = vec4<f32>(base, 1.0);
    out.surface = vec4<f32>(rough, metal, height, occ);
    out.emissive = vec4<f32>(emis, 1.0);
    return out;
}
