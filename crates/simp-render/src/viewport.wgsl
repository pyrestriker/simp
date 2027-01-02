// SIMP viewport shader: a lit painted mesh pass, a double-sided hair pass and
// an unlit grid pass.

struct Globals {
    view_proj: mat4x4<f32>,
    // Model matrix. The grid keeps it at identity.
    model: mat4x4<f32>,
    // xyz = direction to the light, w unused.
    light: vec4<f32>,
    // rgb = colour, a = alpha.
    color: vec4<f32>,
    // x = has_paint, y = height_view, z = grid fade start, w = grid half extent.
    params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> g: Globals;
@group(1) @binding(0) var base_tex: texture_2d<f32>;
@group(1) @binding(1) var surface_tex: texture_2d<f32>;
@group(1) @binding(2) var paint_sampler: sampler;
@group(1) @binding(3) var emissive_tex: texture_2d<f32>;

struct MeshOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) world_pos: vec3<f32>,
};

@vertex
fn vs_mesh(
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
) -> MeshOut {
    var out: MeshOut;
    let world = g.model * vec4<f32>(pos, 1.0);
    out.world_pos = world.xyz;
    out.world_normal = (g.model * vec4<f32>(normal, 0.0)).xyz;
    out.uv = uv;
    out.clip = g.view_proj * world;
    return out;
}

fn shade_plain(color: vec3<f32>, normal: vec3<f32>) -> vec4<f32> {
    let n = normalize(normal);
    let l = normalize(g.light.xyz);
    let diffuse = clamp(dot(n, l) * 0.5 + 0.5, 0.0, 1.0);
    let view_dir = vec3<f32>(0.0, 0.6, 1.0);
    let rim = pow(1.0 - clamp(dot(n, view_dir), 0.0, 1.0), 3.0) * 0.25;
    let shade = 0.25 + diffuse * 0.75;
    return vec4<f32>(color * shade + rim, 1.0);
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let low = c / 12.92;
    let high = pow((c + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4));
    return select(high, low, c <= vec3<f32>(0.04045));
}

fn shade_mesh(normal: vec3<f32>, world_pos: vec3<f32>, uv: vec2<f32>) -> vec4<f32> {
    if g.params.x < 0.5 {
        return shade_plain(g.color.rgb, normal);
    }
    // The base texture stores sRGB bytes so the composite pass can match the
    // CPU blend math; decode here before lighting.
    let base = vec4<f32>(srgb_to_linear(textureSample(base_tex, paint_sampler, uv).rgb), 1.0);
    let surface = textureSample(surface_tex, paint_sampler, uv);
    let rough = clamp(surface.r, 0.04, 1.0);
    let metal = clamp(surface.g, 0.0, 1.0);
    let height = surface.b;
    let occlusion = clamp(surface.a, 0.0, 1.0);
    if g.params.y > 0.5 {
        return vec4<f32>(vec3<f32>(height), 1.0);
    }
    let emissive = srgb_to_linear(textureSample(emissive_tex, paint_sampler, uv).rgb);

    // Reconstruct a tangent frame from screen-space derivatives of position
    // and UV, then tilt the normal from height differences in neighbouring
    // texels. This gives viewport bump shading without a third texture.
    let n = normalize(normal);
    let dp1 = dpdx(world_pos);
    let dp2 = dpdy(world_pos);
    let duv1 = dpdx(uv);
    let duv2 = dpdy(uv);
    let det = duv1.x * duv2.y - duv2.x * duv1.y;
    var t = vec3<f32>(0.0);
    var b = vec3<f32>(0.0);
    if abs(det) > 1.0e-8 {
        t = normalize((dp1 * duv2.y - dp2 * duv1.y) / det);
        b = normalize((dp2 * duv1.x - dp1 * duv2.x) / det);
    }
    let dims_u = textureDimensions(surface_tex);
    let dims = max(vec2<f32>(f32(dims_u.x), f32(dims_u.y)), vec2<f32>(1.0, 1.0));
    let step_uv = vec2<f32>(1.0, 0.0) / dims;
    let dhdu = textureSample(surface_tex, paint_sampler, clamp(uv + step_uv, vec2<f32>(0.0), vec2<f32>(1.0))).b
        - textureSample(surface_tex, paint_sampler, clamp(uv - step_uv, vec2<f32>(0.0), vec2<f32>(1.0))).b;
    let dhdv = textureSample(surface_tex, paint_sampler, clamp(uv + vec2<f32>(0.0, step_uv.x), vec2<f32>(0.0), vec2<f32>(1.0))).b
        - textureSample(surface_tex, paint_sampler, clamp(uv - vec2<f32>(0.0, step_uv.x), vec2<f32>(0.0), vec2<f32>(1.0))).b;
    let bump = 6.0;
    var bumped = n;
    if length(t) > 0.5 && length(b) > 0.5 {
        bumped = normalize(n + t * (-dhdu * bump) + b * (-dhdv * bump));
    }

    let l = normalize(g.light.xyz);
    let diffuse = clamp(dot(bumped, l) * 0.5 + 0.5, 0.0, 1.0);
    let ambient = (0.25 + diffuse * 0.75) * occlusion;
    let view_dir = normalize(vec3<f32>(0.0, 0.6, 1.0));
    let half_dir = normalize(l + view_dir);
    let spec_power = mix(4.0, 96.0, 1.0 - rough);
    let spec = pow(clamp(dot(bumped, half_dir), 0.0, 1.0), spec_power) * (1.0 - rough) * 0.6;
    let rim = pow(1.0 - clamp(dot(bumped, view_dir), 0.0, 1.0), 3.0) * 0.2;
    let spec_color = mix(vec3<f32>(1.0), base.rgb, metal);
    let rgb =
        base.rgb * ambient * (1.0 - metal * 0.35) + spec_color * spec + rim + emissive;
    return vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}

@fragment
fn fs_mesh(in: MeshOut) -> @location(0) vec4<f32> {
    return shade_mesh(in.world_normal, in.world_pos, in.uv);
}

// Hair ribbons are open strips, so flip the normal when the back face shows.
@fragment
fn fs_mesh_double(
    in: MeshOut,
    @builtin(front_facing) front: bool,
) -> @location(0) vec4<f32> {
    let n = select(-in.world_normal, in.world_normal, front);
    return shade_plain(g.color.rgb, n);
}

struct LineOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
};

@vertex
fn vs_line(@location(0) pos: vec3<f32>) -> LineOut {
    var out: LineOut;
    out.world_pos = pos;
    out.clip = g.view_proj * vec4<f32>(pos, 1.0);
    return out;
}

@fragment
fn fs_line(in: LineOut) -> @location(0) vec4<f32> {
    // Fade the square grid to zero at its own edge. A radial fade cuts the
    // corners early and leaves the edge lines visible, which makes the flat
    // floor look curved when zoomed out.
    let edge = max(abs(in.world_pos.x), abs(in.world_pos.z));
    let fade = 1.0 - smoothstep(g.params.z, g.params.w, edge);
    return vec4<f32>(g.color.rgb, g.color.a * fade);
}
