// SIMP Vector Base prototype shader: evaluates the Base channel colour from
// shape data textures with the same 4x4 subsample coverage, layer blending and
// 4 px island padding as the CPU reference in simp-core. Every data texture is
// loaded by integer coordinate, so it needs no filtering on WebGPU or WebGL 2.

const DATA_WIDTH: i32 = 256;
const TILE: i32 = 16;

// WebGL 2 compiles GLSL ES 3.00, which has no bitCount or findLSB builtins.
fn bit_count(bits: u32) -> u32 {
    var v = bits;
    v = (v & 0x55555555u) + ((v >> 1u) & 0x55555555u);
    v = (v & 0x33333333u) + ((v >> 2u) & 0x33333333u);
    v = (v & 0x0F0F0F0Fu) + ((v >> 4u) & 0x0F0F0F0Fu);
    v = (v & 0x00FF00FFu) + ((v >> 8u) & 0x00FF00FFu);
    return (v & 0x0000FFFFu) + (v >> 16u);
}

// Sample masks use only the low 16 bits and are non-zero on entry.
fn trailing_zeros(bits: u32) -> u32 {
    var v = bits;
    var index = 0u;
    if ((v & 0x00FFu) == 0u) {
        v = v >> 8u;
        index = index + 8u;
    }
    if ((v & 0x000Fu) == 0u) {
        v = v >> 4u;
        index = index + 4u;
    }
    if ((v & 0x0003u) == 0u) {
        v = v >> 2u;
        index = index + 2u;
    }
    if ((v & 0x0001u) == 0u) {
        index = index + 1u;
    }
    return index;
}

struct Globals {
    // x = texture side in pixels, y = tile grid side, z = tile shape cap.
    resolution: vec4<f32>,
    // Base default colour in sRGB bytes 0..255.
    default_rgb: vec4<f32>,
    // Per layer: x = opacity, y = blend code, z = opaque solid flag.
    layers: array<vec4<f32>, 4>,
};

@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var shapes_tex: texture_2d<f32>;
@group(0) @binding(2) var points_tex: texture_2d<f32>;
@group(0) @binding(3) var counts_tex: texture_2d<u32>;
@group(0) @binding(4) var lists_tex: texture_2d<u32>;
@group(0) @binding(5) var samples_tex: texture_2d<u32>;
@group(0) @binding(6) var coverage_tex: texture_2d<f32>;
@group(0) @binding(7) var fills_tex: texture_2d<f32>;
@group(0) @binding(8) var stops_tex: texture_2d<f32>;

struct Shape {
    // x = kind (0 circle, 1 ellipse, 2 rect, 3 polygon), y = layer,
    // z = opacity, w = radius / x radius / x half size / point offset.
    a: vec4<f32>,
    // x, y = centre, z = sin(rotation), w = cos(rotation).
    b: vec4<f32>,
    // x = y radius / y half size / point count, y..w = bounds min u, min v,
    // max u.
    c: vec4<f32>,
    // x = bounds max v, yzw = fill RGB bytes 0..255.
    d: vec4<f32>,
};

fn data_coords(linear: i32) -> vec2<i32> {
    return vec2<i32>(linear % DATA_WIDTH, linear / DATA_WIDTH);
}

fn load_shape(index: i32) -> Shape {
    let base = index * 4;
    var shape: Shape;
    shape.a = textureLoad(shapes_tex, data_coords(base), 0);
    shape.b = textureLoad(shapes_tex, data_coords(base + 1), 0);
    shape.c = textureLoad(shapes_tex, data_coords(base + 2), 0);
    shape.d = textureLoad(shapes_tex, data_coords(base + 3), 0);
    return shape;
}

fn point_at(linear: i32) -> vec2<f32> {
    let p = textureLoad(points_tex, data_coords(linear), 0);
    return vec2<f32>(p.x, p.y);
}

fn tile_count(tile: i32) -> u32 {
    return textureLoad(counts_tex, data_coords(tile), 0).x;
}

fn tile_shape(tile: i32, slot: i32, cap: i32) -> i32 {
    return i32(textureLoad(lists_tex, data_coords(tile * cap + slot), 0).x);
}

fn sample_mask(shape: Shape, uv: vec2<f32>, step: f32) -> u32 {
    var offsets = array<f32, 4>(-0.375, -0.125, 0.125, 0.375);
    let kind = shape.a.x;
    var mask: u32 = 0u;
    if (kind < 0.5) {
        let c = vec2<f32>(shape.b.x, shape.b.y);
        let r2 = shape.a.w * shape.a.w;
        for (var sy: i32 = 0; sy < 4; sy = sy + 1) {
            let dy = uv.y + offsets[sy] * step - c.y;
            let dy2 = dy * dy;
            for (var sx: i32 = 0; sx < 4; sx = sx + 1) {
                let dx = uv.x + offsets[sx] * step - c.x;
                if (dx * dx + dy2 <= r2) {
                    mask = mask | (1u << u32(sy * 4 + sx));
                }
            }
        }
    } else if (kind < 1.5) {
        let rx = shape.a.w;
        let ry = shape.c.x;
        let sin_r = shape.b.z;
        let cos_r = shape.b.w;
        for (var sy: i32 = 0; sy < 4; sy = sy + 1) {
            let y = uv.y + offsets[sy] * step;
            for (var sx: i32 = 0; sx < 4; sx = sx + 1) {
                let x = uv.x + offsets[sx] * step;
                let dx = x - shape.b.x;
                let dy = y - shape.b.y;
                let lx = (cos_r * dx + sin_r * dy) / rx;
                let ly = (-sin_r * dx + cos_r * dy) / ry;
                if (lx * lx + ly * ly <= 1.0) {
                    mask = mask | (1u << u32(sy * 4 + sx));
                }
            }
        }
    } else if (kind < 2.5) {
        let hx = shape.a.w;
        let hy = shape.c.x;
        let sin_r = shape.b.z;
        let cos_r = shape.b.w;
        for (var sy: i32 = 0; sy < 4; sy = sy + 1) {
            let y = uv.y + offsets[sy] * step;
            for (var sx: i32 = 0; sx < 4; sx = sx + 1) {
                let x = uv.x + offsets[sx] * step;
                let dx = x - shape.b.x;
                let dy = y - shape.b.y;
                let lx = cos_r * dx + sin_r * dy;
                let ly = -sin_r * dx + cos_r * dy;
                if (abs(lx) <= hx && abs(ly) <= hy) {
                    mask = mask | (1u << u32(sy * 4 + sx));
                }
            }
        }
    } else {
        let offset = i32(shape.a.w);
        let count = i32(shape.c.x);
        for (var sy: i32 = 0; sy < 4; sy = sy + 1) {
            let y = uv.y + offsets[sy] * step;
            var winding = array<i32, 4>(0, 0, 0, 0);
            for (var i: i32 = 0; i < count; i = i + 1) {
                let a = point_at(offset + i);
                let b = point_at(offset + ((i + 1) % count));
                let up = a.y <= y && y < b.y;
                let down = b.y <= y && y < a.y;
                if (!up && !down) {
                    continue;
                }
                let ex = b.x - a.x;
                let ey = b.y - a.y;
                for (var sx: i32 = 0; sx < 4; sx = sx + 1) {
                    let x = uv.x + offsets[sx] * step;
                    let cross = ex * (y - a.y) - (x - a.x) * ey;
                    if (up) {
                        if (cross > 0.0) {
                            winding[sx] = winding[sx] + 1;
                        }
                    } else if (cross < 0.0) {
                        winding[sx] = winding[sx] - 1;
                    }
                }
            }
            for (var sx: i32 = 0; sx < 4; sx = sx + 1) {
                if (winding[sx] != 0) {
                    mask = mask | (1u << u32(sy * 4 + sx));
                }
            }
        }
    }
    return mask;
}

fn load_stop(linear: i32) -> vec4<f32> {
    return textureLoad(stops_tex, data_coords(linear), 0);
}

// Fill colour at the pixel centre: solid colours come from the shape record,
// linear and radial gradients mirror `Fill::value_at` and `gradient_value`.
fn fill_color(index: i32, shape: Shape, uv: vec2<f32>) -> vec3<f32> {
    let f0 = textureLoad(fills_tex, data_coords(index * 2), 0);
    let kind = f0.x;
    if (kind < 0.5) {
        return shape.d.yzw;
    }
    let f1 = textureLoad(fills_tex, data_coords(index * 2 + 1), 0);
    var t = 0.0;
    if (kind < 1.5) {
        let begin = vec2<f32>(f0.y, f0.z);
        let finish = vec2<f32>(f0.w, f1.x);
        let d = finish - begin;
        let len2 = d.x * d.x + d.y * d.y;
        if (len2 > 0.0) {
            t = ((uv.x - begin.x) * d.x + (uv.y - begin.y) * d.y) / len2;
        }
    } else {
        let center = vec2<f32>(f0.y, f0.z);
        let dx = uv.x - center.x;
        let dy = uv.y - center.y;
        t = sqrt(dx * dx + dy * dy) / f0.w;
    }
    t = clamp(t, 0.0, 1.0);
    let offset = i32(f1.y);
    let count = i32(f1.z);
    let first = load_stop(offset);
    if (t <= first.x) {
        return first.yzw;
    }
    for (var i: i32 = 1; i < count; i = i + 1) {
        let a = load_stop(offset + i - 1);
        let b = load_stop(offset + i);
        if (t <= b.x) {
            let span = b.x - a.x;
            var local = 0.0;
            if (span > 0.0) {
                local = (t - a.x) / span;
            }
            local = clamp(local, 0.0, 1.0);
            return clamp(
                round_vec3(a.yzw * (1.0 - local) + b.yzw * local),
                vec3<f32>(0.0),
                vec3<f32>(255.0),
            );
        }
    }
    return load_stop(offset + count - 1).yzw;
}

fn touches(shape: Shape, uv: vec2<f32>, half: f32) -> bool {
    return uv.x + half >= shape.c.y
        && uv.x - half <= shape.c.w
        && uv.y + half >= shape.c.z
        && uv.y - half <= shape.d.x;
}

// Round to the nearest byte with ties away from zero, like Rust's
// f32::round. The small bias absorbs the GPU's approximate division: an
// exact .5 tie computed a hair low must still round up. floor(x + 0.5) is not
// enough because the addition itself can round to the wrong side.
const TIE_BIAS: f32 = 0.0005;

fn round_pos(value: f32) -> f32 {
    let biased = value + TIE_BIAS;
    let base = floor(biased);
    return base + step(0.5, biased - base);
}

fn round_vec3(value: vec3<f32>) -> vec3<f32> {
    let biased = value + vec3<f32>(TIE_BIAS);
    let base = floor(biased);
    return base + step(vec3<f32>(0.5), biased - base);
}

fn blend_bytes(mode: f32, dst: f32, src: f32, dflt: f32) -> f32 {
    let d = dst / 255.0;
    let s = src / 255.0;
    var value = s;
    if (mode < 0.5) {
        value = s;
    } else if (mode < 1.5) {
        value = d * s;
    } else if (mode < 2.5) {
        value = min(d + s, 1.0);
    } else if (mode < 3.5) {
        if (d < 0.5) {
            value = 2.0 * d * s;
        } else {
            value = 1.0 - 2.0 * (1.0 - d) * (1.0 - s);
        }
    } else {
        value = dflt / 255.0;
    }
    return clamp(round_pos(value * 255.0), 0.0, 255.0);
}

fn round_byte(value: f32) -> f32 {
    return clamp(round_pos(value), 0.0, 255.0);
}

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

@fragment
fn fs_composite(in: FullscreenOut) -> @location(0) vec4<f32> {
    let coord = vec2<i32>(floor(in.position.xy));
    let res = g.resolution.x;
    let res_i = i32(res);
    let grid = i32(g.resolution.y);
    let cap = i32(g.resolution.z);
    if (coord.x < 0 || coord.y < 0 || coord.x >= res_i || coord.y >= res_i) {
        return vec4<f32>(0.0);
    }
    if (textureLoad(coverage_tex, coord, 0).r < 0.5) {
        // Uncovered texels start at the channel default and stay "unknown"
        // (alpha 0) for the bleed passes.
        return vec4<f32>(g.default_rgb.rgb / 255.0, 0.0);
    }
    let uv = (vec2<f32>(coord) + vec2<f32>(0.5)) / res;
    let step = 1.0 / res;
    let half = 0.5 / res;
    var chart_mask = textureLoad(samples_tex, coord, 0).x;
    if (chart_mask == 0u) {
        chart_mask = 0xFFFFu;
    }
    let chart_count = bit_count(chart_mask);
    let tile = (coord.y / TILE) * grid + (coord.x / TILE);
    let count = i32(tile_count(tile));
    var rgb = g.default_rgb.rgb;
    for (var layer: i32 = 0; layer < 3; layer = layer + 1) {
        let params = g.layers[layer];
        let layer_opacity = params.x;
        if (layer_opacity <= 0.0) {
            continue;
        }
        let opaque_layer = params.z > 0.5;
        var pixel = vec4<f32>(0.0, 0.0, 0.0, 0.0);
        if (opaque_layer) {
            // Opaque solid shapes: the top shape owns each 4x4 subsample, so
            // adjacent shapes share coverage with no seam.
            var samples: array<vec3<f32>, 16>;
            var mask: u32 = 0u;
            for (var i: i32 = count - 1; i >= 0; i = i - 1) {
                if (mask == chart_mask) {
                    break;
                }
                let shape = load_shape(tile_shape(tile, i, cap));
                if (i32(shape.a.y) != layer || !touches(shape, uv, half)) {
                    continue;
                }
                let hits = sample_mask(shape, uv, step) & chart_mask & ~mask;
                if (hits == 0u) {
                    continue;
                }
                var bits = hits;
                loop {
                    if (bits == 0u) {
                        break;
                    }
                    let at = i32(trailing_zeros(bits));
                    samples[at] = shape.d.yzw;
                    bits = bits & (bits - 1u);
                }
                mask = mask | hits;
            }
            let covered = bit_count(mask);
            if (covered == 0u) {
                continue;
            }
            var sum = vec3<f32>(0.0);
            var bits = mask;
            loop {
                if (bits == 0u) {
                    break;
                }
                let at = i32(trailing_zeros(bits));
                sum = sum + samples[at];
                bits = bits & (bits - 1u);
            }
            // Integer averages, like the CPU reference: a GPU reciprocal
            // division could round 2640 / 12 a hair below 220.
            let sum_u = vec3<u32>(sum);
            let pixel_rgb = (sum_u + vec3<u32>(covered / 2u)) / covered;
            let pixel_a = (covered * 255u + chart_count / 2u) / chart_count;
            pixel = vec4<f32>(vec3<f32>(pixel_rgb), f32(pixel_a));
        } else {
            // Mixed or translucent layers composite shape by shape in paint
            // order with the CPU over-pixel rounding at every step.
            for (var i: i32 = 0; i < count; i = i + 1) {
                let shape_index = tile_shape(tile, i, cap);
                let shape = load_shape(shape_index);
                if (i32(shape.a.y) != layer || !touches(shape, uv, half)) {
                    continue;
                }
                let hits = sample_mask(shape, uv, step) & chart_mask;
                if (hits == 0u) {
                    continue;
                }
                let coverage = f32(bit_count(hits)) / f32(chart_count);
                let alpha = clamp(coverage * shape.a.z, 0.0, 1.0);
                if (alpha <= 0.0) {
                    continue;
                }
                let dst_a = pixel.a / 255.0;
                let out_a = alpha + dst_a * (1.0 - alpha);
                if (out_a <= 0.0) {
                    continue;
                }
                let fill = fill_color(shape_index, shape, uv);
                let next_rgb = clamp(
                    round_vec3((fill * alpha + pixel.rgb * dst_a * (1.0 - alpha)) / out_a),
                    vec3<f32>(0.0),
                    vec3<f32>(255.0),
                );
                let next_a = round_byte(out_a * 255.0);
                pixel = vec4<f32>(next_rgb, next_a);
            }
            if (pixel.a == 0.0) {
                continue;
            }
        }
        let src_alpha = pixel.a / 255.0 * layer_opacity;
        if (src_alpha <= 0.0) {
            continue;
        }
        let blended = vec3<f32>(
            blend_bytes(params.y, rgb.x, pixel.x, g.default_rgb.x),
            blend_bytes(params.y, rgb.y, pixel.y, g.default_rgb.y),
            blend_bytes(params.y, rgb.z, pixel.z, g.default_rgb.z),
        );
        rgb = clamp(
            round_vec3(rgb * (1.0 - src_alpha) + blended * src_alpha),
            vec3<f32>(0.0),
            vec3<f32>(255.0),
        );
    }
    return vec4<f32>(rgb / 255.0, 1.0);
}
