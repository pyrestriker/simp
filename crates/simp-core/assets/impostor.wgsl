// SIMP imposter card shader (plain WGSL, no preprocessor directives).
//
// Draws one card quad (2 triangles) from vertex_index: 2 x radius wide,
// centred on the bounding sphere and turned to face the camera. It samples the
// albedo atlas and the normal/depth atlas, blends the three cells that meet at
// a diagonal split, shifts the sample by depth (parallax, clamped), relights
// with the baked normal and the scene light, cuts alpha at 0.5 and writes
// depth at the baked surface.

struct CardGlobals {
    view_proj: mat4x4<f32>,
    // xyz = bounding sphere centre in world space, w = radius in metres.
    center_radius: vec4<f32>,
    // xyz = unit direction from the centre toward the camera, w unused.
    view_dir: vec4<f32>,
    // xyz = camera right in world space, w unused.
    right: vec4<f32>,
    // xyz = camera up in world space, w unused.
    up: vec4<f32>,
    // xyz = unit direction to the light, w = light intensity.
    light: vec4<f32>,
    // x = azimuth views, y = elevation views, z = cell size in pixels,
    // w = flags: bit 0 = cell blend, bit 1 = parallax, bit 2 = full sphere.
    grid: vec4<f32>,
    // x = parallax limit in cell units, y = ambient, z = diffuse, w = specular.
    shade: vec4<f32>,
};

@group(0) @binding(0) var<uniform> g: CardGlobals;
@group(0) @binding(1) var albedo_tex: texture_2d<f32>;
@group(0) @binding(2) var card_sampler: sampler;
@group(0) @binding(3) var normal_depth_tex: texture_2d<f32>;

const GUTTER_PX: f32 = 4.0;

struct CardOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) local: vec2<f32>,
};

struct CardFragment {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

@vertex
fn vs_card(@builtin(vertex_index) index: u32) -> CardOut {
    // Two triangles: (-1,-1) (1,-1) (1,1) and (-1,-1) (1,1) (-1,1).
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(1.0, -1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, 1.0),
    );
    let local = corners[index];
    let radius = g.center_radius.w;
    let world = g.center_radius.xyz
        + g.right.xyz * (local.x * radius)
        + g.up.xyz * (local.y * radius);
    var out: CardOut;
    out.clip = g.view_proj * vec4<f32>(world, 1.0);
    out.local = local;
    return out;
}

// Unit direction of the cell column/row, matching the SIMP bake:
// azimuth centres at column / views_x turns, elevation centres at half steps
// over the upper hemisphere or the full sphere.
fn cell_direction(col: f32, row: f32) -> vec3<f32> {
    let views = max(g.grid.xy, vec2<f32>(1.0, 1.0));
    let azimuth = 6.283185307179586 * col / views.x;
    let hemi = 1.5707963267948966 * (row + 0.5) / views.y;
    let full = -1.5707963267948966 + 3.141592653589793 * (row + 0.5) / views.y;
    let elevation = select(hemi, full, (u32(g.grid.w) & 4u) != 0u);
    return vec3<f32>(
        cos(elevation) * sin(azimuth),
        sin(elevation),
        cos(elevation) * cos(azimuth),
    );
}

struct CellBasis {
    right: vec3<f32>,
    up: vec3<f32>,
    dir: vec3<f32>,
};

// Orthonormal frame of one card cell, matching the bake: right = Y x dir
// (X at the poles), up = dir x right.
fn cell_basis(direction: vec3<f32>) -> CellBasis {
    let d = normalize(direction);
    var r = cross(vec3<f32>(0.0, 1.0, 0.0), d);
    if (dot(r, r) < 1.0e-6) {
        r = vec3<f32>(1.0, 0.0, 0.0);
    } else {
        r = normalize(r);
    }
    let u = normalize(cross(d, r));
    var out: CellBasis;
    out.right = r;
    out.up = u;
    out.dir = d;
    return out;
}

// Exact texel reads for the fixed-point search: bilinear depth at a silhouette
// blends with background and would invent surface points off the model.
fn load_albedo(uv: vec2<f32>) -> vec4<f32> {
    let dims = vec2<i32>(textureDimensions(albedo_tex));
    let pix = clamp(
        vec2<i32>(floor(uv * vec2<f32>(dims))),
        vec2<i32>(0),
        dims - vec2<i32>(1),
    );
    return textureLoad(albedo_tex, pix, 0);
}

fn load_nd(uv: vec2<f32>) -> vec4<f32> {
    let dims = vec2<i32>(textureDimensions(normal_depth_tex));
    let pix = clamp(
        vec2<i32>(floor(uv * vec2<f32>(dims))),
        vec2<i32>(0),
        dims - vec2<i32>(1),
    );
    return textureLoad(normal_depth_tex, pix, 0);
}

fn wrap_col(col: f32) -> f32 {
    let n = max(g.grid.x, 1.0);
    return col - n * floor(col / n);
}

fn atlas_uv(col: f32, row: f32, cell_uv: vec2<f32>) -> vec2<f32> {
    let views = max(g.grid.xy, vec2<f32>(1.0, 1.0));
    let c = wrap_col(col);
    let r = clamp(row, 0.0, views.y - 1.0);
    return vec2<f32>((c + cell_uv.x) / views.x, (r + cell_uv.y) / views.y);
}

// Fixed-point search for one cell: reproject the candidate point into the
// cell, move it to that cell's baked depth and accept only a covered texel
// with a small depth residual. Returns the frontmost valid t, or
// FIXED_POINT_MISS when no start height lands on the model.
const FIXED_POINT_MISS: f32 = -1.0e9;
const FALLBACK_MIN_DOT: f32 = 0.70;

fn cell_fixed_point(
    col: f32,
    row: f32,
    q_rel: vec3<f32>,
    dir: vec3<f32>,
    lo: vec2<f32>,
    hi: vec2<f32>,
    uv_scale: f32,
    radius: f32,
    min_dot: f32,
) -> f32 {
    let cb = cell_basis(cell_direction(col, row));
    if (dot(cb.dir, dir) < min_dot) {
        return FIXED_POINT_MISS;
    }
    let denom = max(dot(dir, cb.dir), 1.0e-4);
    var cands = array<f32, 11>(-0.25, -0.125, 0.0, 0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875, 1.0);
    var best = FIXED_POINT_MISS;
    for (var j = 0u; j < 11u; j = j + 1u) {
        var tt = cands[j] * radius;
        for (var iter = 0u; iter < 12u; iter = iter + 1u) {
            let pp_rel = q_rel + dir * tt;
            let uv_raw = vec2<f32>(
                0.5 + dot(pp_rel, cb.right) * uv_scale,
                0.5 - dot(pp_rel, cb.up) * uv_scale,
            );
            if (any(uv_raw < lo) || any(uv_raw > hi)) {
                break;
            }
            let uv = clamp(uv_raw, lo, hi);
            let tex = atlas_uv(col, row, uv);
            if (load_albedo(tex).a < 0.5) {
                break;
            }
            let dp = load_nd(tex).a;
            let target_z = (0.5 - dp) * 2.0 * radius;
            let next_t = clamp(
                (target_z - dot(q_rel, cb.dir)) / denom,
                -radius,
                radius,
            );
            let step = next_t - tt;
            tt = next_t;
            if (abs(step) < 0.002 * radius) {
                break;
            }
        }
        // Accept only a fixed point that lands on covered geometry inside the
        // cell's gutter, without clamping.
        let fp_rel = q_rel + dir * tt;
        let fuv_raw = vec2<f32>(
            0.5 + dot(fp_rel, cb.right) * uv_scale,
            0.5 - dot(fp_rel, cb.up) * uv_scale,
        );
        if (any(fuv_raw < lo) || any(fuv_raw > hi)) {
            continue;
        }
        let ftex = atlas_uv(col, row, fuv_raw);
        let fa = load_albedo(ftex);
        let fd = load_nd(ftex).a;
        let residual = abs(
            dot(fp_rel, cb.dir) - (0.5 - fd) * 2.0 * radius,
        );
        if (fa.a >= 0.5 && residual < 0.01 * radius) {
            if (best == FIXED_POINT_MISS || tt > best) {
                best = tt;
            }
        }
    }
    return best;
}

@fragment
fn fs_card(in: CardOut) -> CardFragment {
    let views = max(g.grid.xy, vec2<f32>(1.0, 1.0));
    let flags = u32(g.grid.w);
    let blend = ((flags & 1u) != 0u) && (views.x * views.y > 1.5);
    let parallax = ((flags & 2u) != 0u) && blend;
    let is_full = (flags & 4u) != 0u;
    let inset = clamp(GUTTER_PX / max(g.grid.z, 1.0), 0.0, 0.45);
    let dir = normalize(g.view_dir.xyz);

    // Position on the card mapped into one cell, v down.
    let screen_uv = vec2<f32>(in.local.x * 0.5 + 0.5, 0.5 - in.local.y * 0.5);
    let lo = vec2<f32>(inset);
    let hi = vec2<f32>(1.0 - inset);
    var sample_uv = clamp(
        vec2<f32>(
            inset + screen_uv.x * (1.0 - 2.0 * inset),
            inset + screen_uv.y * (1.0 - 2.0 * inset),
        ),
        lo,
        hi,
    );

    var weights = array<f32, 3>(1.0, 0.0, 0.0);
    var cols = array<f32, 3>(0.0, 0.0, 0.0);
    var rows = array<f32, 3>(0.0, 0.0, 0.0);

    if (blend) {
        let az = atan2(dir.x, dir.z);
        var u = az / 6.283185307179586;
        if (u < 0.0) {
            u = u + 1.0;
        }
        let gx = u * views.x;
        let el = asin(clamp(dir.y, -1.0, 1.0));
        let hemi_gy = el / 1.5707963267948966 * views.y - 0.5;
        let full_gy = (el + 1.5707963267948966) / 3.141592653589793 * views.y - 0.5;
        let gy = clamp(select(hemi_gy, full_gy, is_full), 0.0, max(views.y - 1.0, 0.0));
        let c0 = floor(gx);
        let r0 = floor(gy);
        let fx = gx - c0;
        let fy = gy - r0;
        let c1 = c0 + 1.0;
        let r1 = min(r0 + 1.0, views.y - 1.0);
        if (fx + fy <= 1.0) {
            weights[0] = 1.0 - fx - fy;
            weights[1] = fx;
            weights[2] = fy;
            cols[0] = c0;
            cols[1] = c1;
            cols[2] = c0;
            rows[0] = r0;
            rows[1] = r0;
            rows[2] = r1;
        } else {
            weights[0] = fx + fy - 1.0;
            weights[1] = 1.0 - fy;
            weights[2] = 1.0 - fx;
            cols[0] = c1;
            cols[1] = c1;
            cols[2] = c0;
            rows[0] = r1;
            rows[1] = r0;
            rows[2] = r1;
        }
    }

    let radius = g.center_radius.w;
    let limit = max(g.shade.x, 0.0);
    // Q is the point on the card plane; P = Q + dir * t is the surface point
    // that projects to it. Reproject P into each cell so blended views line up.
    let center = g.center_radius.xyz;
    let q = center
        + g.right.xyz * (in.local.x * radius)
        + g.up.xyz * (in.local.y * radius);
    let q_rel = q - center;
    let uv_scale = (1.0 - 2.0 * inset) / (2.0 * radius);
    var t = 0.0;
    var found = false;
    var fallback = false;
    if (parallax) {
        // Find a surface point on the true view ray Q + dir * t. Try the
        // blended cells in weight order (nearest first) and start heights;
        // at the silhouette the nearest cell can be empty where another
        // blended cell still sees the surface. Keep the frontmost fixed
        // point, because a ray can also meet hidden faces further back.
        var order = array<u32, 3>(0u, 1u, 2u);
        if (weights[order[1]] > weights[order[0]]) {
            let tmp = order[0];
            order[0] = order[1];
            order[1] = tmp;
        }
        if (weights[order[2]] > weights[order[1]]) {
            let tmp = order[1];
            order[1] = order[2];
            order[2] = tmp;
        }
        if (weights[order[1]] > weights[order[0]]) {
            let tmp = order[0];
            order[0] = order[1];
            order[1] = tmp;
        }
        for (var k = 0u; k < 3u; k = k + 1u) {
            let ci = order[k];
            if (weights[ci] <= 0.0) {
                continue;
            }
            let hit = cell_fixed_point(
                cols[ci],
                rows[ci],
                q_rel,
                dir,
                lo,
                hi,
                uv_scale,
                radius,
                0.0,
            );
            if (hit != FIXED_POINT_MISS && (!found || hit > t)) {
                t = hit;
                found = true;
            }
        }
        if (!found) {
            // Fallback: search every cell near the true view direction so a
            // grazing silhouette pixel can still use a cell that sees it.
            var any_alpha = false;
            for (var r = 0u; r < u32(views.y); r = r + 1u) {
                for (var c = 0u; c < u32(views.x); c = c + 1u) {
                    if (load_albedo(atlas_uv(f32(c), f32(r), sample_uv)).a >= 0.5) {
                        any_alpha = true;
                    }
                }
            }
            if (!any_alpha) {
                discard;
            }
            var fallback_col = 0.0;
            var fallback_row = 0.0;
            for (var r = 0u; r < u32(views.y); r = r + 1u) {
                for (var c = 0u; c < u32(views.x); c = c + 1u) {
                    let hit = cell_fixed_point(
                        f32(c),
                        f32(r),
                        q_rel,
                        dir,
                        lo,
                        hi,
                        uv_scale,
                        radius,
                        FALLBACK_MIN_DOT,
                    );
                    if (hit != FIXED_POINT_MISS && (!found || hit > t)) {
                        t = hit;
                        found = true;
                        fallback = true;
                        fallback_col = f32(c);
                        fallback_row = f32(r);
                    }
                }
            }
            if (!found) {
                discard;
            }
            weights[0] = 1.0;
            weights[1] = 0.0;
            weights[2] = 0.0;
            cols[0] = fallback_col;
            cols[1] = fallback_col;
            cols[2] = fallback_col;
            rows[0] = fallback_row;
            rows[1] = fallback_row;
            rows[2] = fallback_row;
        }
    }
    let p = q + dir * t;
    let p_rel = p - center;

    var albedo = vec4<f32>(0.0);
    var normal_sum = vec3<f32>(0.0);
    var depth_sum = 0.0;
    var wsum = 0.0;
    var max_alpha = 0.0;
    for (var i = 0u; i < 3u; i = i + 1u) {
        let w = weights[i];
        if (w <= 0.0) {
            continue;
        }
        let cb = cell_basis(cell_direction(cols[i], rows[i]));
        var cell_uv = sample_uv;
        if (parallax) {
            let projected = vec2<f32>(
                0.5 + dot(p_rel, cb.right) * uv_scale,
                0.5 - dot(p_rel, cb.up) * uv_scale,
            );
            if (fallback) {
                cell_uv = clamp(projected, lo, hi);
            } else {
                let shift = projected - sample_uv;
                let len = length(shift);
                let limited = select(
                    shift,
                    shift * (limit / max(len, 1.0e-6)),
                    len > limit,
                );
                cell_uv = clamp(sample_uv + limited, lo, hi);
            }
        }
        let uv = atlas_uv(cols[i], rows[i], cell_uv);
        let a = textureSample(albedo_tex, card_sampler, uv);
        let nd = textureSample(normal_depth_tex, card_sampler, uv);
        // A cell only contributes if its depth map agrees with the surface
        // point P: otherwise it shows a different face at that projection.
        let normal = normalize(nd.rgb * 2.0 - 1.0);
        var seen = true;
        if (parallax && !fallback) {
            let expected = 0.5 - dot(p_rel, cb.dir) / (2.0 * radius);
            let near_d = load_nd(atlas_uv(cols[i], rows[i], cell_uv)).a;
            seen = abs(near_d - expected) <= 0.035;
        }
        // Downweight cells that see the surface point edge-on: their texel
        // filter mixes neighbouring faces and would speckle the edge.
        let facing = max(dot(normal, cb.dir), 0.0);
        let face_w = smoothstep(0.03, 0.3, facing);
        let a_eff = select(0.0, a.a * face_w, seen);
        max_alpha = max(max_alpha, select(0.0, a.a, seen));
        // Weight covered cells more, so one empty view at the silhouette does
        // not erase the whole pixel.
        let covered_w = w * a_eff;
        wsum = wsum + covered_w;
        albedo = albedo + a * covered_w;
        normal_sum = normal_sum + normal * covered_w;
        depth_sum = depth_sum + nd.a * covered_w;
    }
    if (max_alpha < 0.5 || wsum <= 1.0e-5) {
        discard;
    }
    albedo = albedo / wsum;
    normal_sum = normal_sum / wsum;
    depth_sum = depth_sum / wsum;

    let n = normalize(normal_sum);
    let l = normalize(g.light.xyz);
    let h = normalize(l + dir);
    let diffuse = max(dot(n, l), 0.0);
    let spec = pow(max(dot(n, h), 0.0), 8.0);
    let shade = g.shade.y + g.shade.z * diffuse + g.shade.w * spec;
    let rgb = clamp(albedo.rgb * (shade * g.light.w), vec3<f32>(0.0), vec3<f32>(1.0));

    let z = select((0.5 - clamp(depth_sum, 0.0, 1.0)) * 2.0 * radius, t, parallax);
    let world = q + dir * z;
    let clip = g.view_proj * vec4<f32>(world, 1.0);
    var out: CardFragment;
    out.color = vec4<f32>(rgb, 1.0);
    out.depth = clamp(clip.z / max(abs(clip.w), 1.0e-6), 0.0, 1.0);
    return out;
}
