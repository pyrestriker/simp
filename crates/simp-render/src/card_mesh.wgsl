// SIMP imposter card reference mesh shader: draws the mesh and hair triangles
// with the same lighting terms as the card shader, for `simp check --card` and
// the export preview.

struct MeshGlobals {
    view_proj: mat4x4<f32>,
    // rgb = linear base colour, a unused.
    color: vec4<f32>,
    // xyz = unit direction to the light, w = light intensity.
    light: vec4<f32>,
    // xyz = unit direction from the centre toward the camera, w unused.
    view_dir: vec4<f32>,
    // x = ambient, y = diffuse, z = specular, w = shininess.
    shade: vec4<f32>,
    // x = double sided (hair ribbons), y..w unused.
    flags: vec4<f32>,
};

@group(0) @binding(0) var<uniform> m: MeshGlobals;

struct MeshOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
};

@vertex
fn vs_mesh(
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
) -> MeshOut {
    var out: MeshOut;
    out.clip = m.view_proj * vec4<f32>(pos, 1.0);
    out.normal = normal;
    return out;
}

@fragment
fn fs_mesh(in: MeshOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var n = normalize(in.normal);
    if (m.flags.x > 0.5 && !front) {
        n = -n;
    }
    let l = normalize(m.light.xyz);
    let v = normalize(m.view_dir.xyz);
    let h = normalize(l + v);
    let diffuse = max(dot(n, l), 0.0);
    let spec = pow(max(dot(n, h), 0.0), m.shade.w);
    let shade = m.shade.x + m.shade.y * diffuse + m.shade.z * spec;
    let rgb = clamp(m.color.rgb * (shade * m.light.w), vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(rgb, 1.0);
}
