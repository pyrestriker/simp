// SIMP Vector Base prototype: 4 px island padding bleed for the shader Base
// texture. It matches simp_core::paint::bleed_padding: every pass averages the
// known 8-neighbours of the previous pass. Alpha carries the known flag until
// the final pass writes 1.0 everywhere. Neighbour sums use integer bytes so a
// GPU reciprocal division can never tip an exact average down by one.

@group(0) @binding(0) var src_tex: texture_2d<f32>;

struct FullscreenOut {
    @builtin(position) position: vec4<f32>,
};

@vertex
fn vs_fullscreen(@builtin(vertex_index) index: u32) -> FullscreenOut {
    let corners = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    var out: FullscreenOut;
    out.position = vec4<f32>(corners[index], 0.0, 1.0);
    return out;
}

fn byte3(value: vec3<f32>) -> vec3<u32> {
    let base = floor(value);
    return vec3<u32>(base + step(vec3<f32>(0.5), value - base));
}

fn bleed(pos: vec2<f32>, finish: bool) -> vec4<f32> {
    let coord = vec2<i32>(floor(pos));
    let dims = textureDimensions(src_tex);
    let center = textureLoad(src_tex, coord, 0);
    var rgb = center.rgb;
    var alpha = 0.0;
    if (center.a >= 0.5) {
        alpha = 1.0;
    } else {
        var sum = vec3<u32>(0u);
        var count = 0u;
        for (var dy: i32 = -1; dy <= 1; dy = dy + 1) {
            for (var dx: i32 = -1; dx <= 1; dx = dx + 1) {
                if (dx == 0 && dy == 0) {
                    continue;
                }
                let p = coord + vec2<i32>(dx, dy);
                if (p.x < 0 || p.y < 0 || p.x >= i32(dims.x) || p.y >= i32(dims.y)) {
                    continue;
                }
                let neighbor = textureLoad(src_tex, p, 0);
                if (neighbor.a < 0.5) {
                    continue;
                }
                sum = sum + byte3(neighbor.rgb * 255.0);
                count = count + 1u;
            }
        }
        if (count > 0u) {
            rgb = vec3<f32>(sum / count) / 255.0;
            alpha = 1.0;
        }
    }
    if (finish) {
        alpha = 1.0;
    }
    return vec4<f32>(rgb, alpha);
}

@fragment
fn fs_bleed(in: FullscreenOut) -> @location(0) vec4<f32> {
    return bleed(in.position.xy, false);
}

@fragment
fn fs_bleed_final(in: FullscreenOut) -> @location(0) vec4<f32> {
    return bleed(in.position.xy, true);
}
