//! Tree generators: bushy tree, leafy tree and pine.

use std::f32::consts::TAU;

use glam::Vec3;

use super::{Builder, Rng, trunk_point_at_height};
use crate::hair::{Hair, HairModel, HairSettings};
use crate::mesh::{FaceId, Mesh, Selection};

pub(super) fn tree(builder: &mut Builder, rng: &mut Rng) {
    let height = rng.range(0.62, 0.78);
    let lean_x = rng.range(-0.05, 0.05);
    let lean_z = rng.range(-0.05, 0.05);
    let girth = rng.range(0.86, 1.15);
    let trunk = [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(
            0.04 * height + lean_x * 0.30 + rng.range(-0.03, 0.03),
            height * 0.37,
            lean_z * 0.30 + rng.range(-0.03, 0.03),
        ),
        Vec3::new(
            -0.02 + lean_x * 0.65 + rng.range(-0.03, 0.03),
            height * 0.74,
            lean_z * 0.65 + rng.range(-0.03, 0.03),
        ),
        Vec3::new(lean_x, height, lean_z),
    ];
    builder.add_tube(
        &trunk,
        &[0.10 * girth, 0.085 * girth, 0.07 * girth, 0.055 * girth],
        6,
    );
    let mut tips = vec![Vec3::new(lean_x, height + 0.10, lean_z)];
    let branches = 3;
    let start_angle = rng.range(0.0, TAU);
    for index in 0..branches {
        let angle = start_angle + index as f32 * TAU / branches as f32 + rng.range(-0.45, 0.45);
        let direction = Vec3::new(angle.cos(), 0.0, angle.sin());
        let start_t = rng.range(0.55, 0.78);
        let start = Vec3::new(lean_x * start_t, height * start_t, lean_z * start_t);
        let length = rng.range(0.26, 0.42);
        let lift = rng.range(0.14, 0.32);
        let middle = start + direction * (length * 0.55) + Vec3::Y * (lift * 0.42);
        let end = start + direction * length + Vec3::Y * lift;
        builder.add_tube(&[start, middle, end], &[0.05, 0.035, 0.02], 5);
        tips.push(end);
    }
    for (index, tip) in tips.iter().enumerate() {
        let radius = rng.range(0.20, 0.34) * if index == 0 { 1.1 } else { 0.9 };
        let center = *tip
            + Vec3::new(
                rng.range(-0.07, 0.07),
                radius * rng.range(0.25, 0.50),
                rng.range(-0.07, 0.07),
            );
        builder.add_ellipsoid(
            center,
            Vec3::new(radius, radius * rng.range(0.75, 1.0), radius),
            0,
        );
    }
}

/// Bare trunk, four to six upward branches with one fork each, and a top
/// leader. Branch count, height, spread, angles, forks and the leader lean
/// all follow the seed. Returns the branch ends before grounding and scaling
/// so the caller can grow leaf guides there after the mesh is finished.
pub(super) fn leafy_tree(builder: &mut Builder, rng: &mut Rng) -> Vec<Vec3> {
    let trunk_h = rng.range(0.50, 0.66);
    let girth = rng.range(0.82, 1.16);
    let lean_x = rng.range(-0.07, 0.07);
    let lean_z = rng.range(-0.07, 0.07);
    let trunk = [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(
            lean_x * 0.25 + rng.range(-0.025, 0.025),
            trunk_h * 0.25,
            lean_z * 0.25 + rng.range(-0.025, 0.025),
        ),
        Vec3::new(
            lean_x * 0.50 + rng.range(-0.025, 0.025),
            trunk_h * 0.50,
            lean_z * 0.50 + rng.range(-0.025, 0.025),
        ),
        Vec3::new(
            lean_x * 0.78 + rng.range(-0.02, 0.02),
            trunk_h * 0.78,
            lean_z * 0.78 + rng.range(-0.02, 0.02),
        ),
        Vec3::new(lean_x, trunk_h, lean_z),
    ];
    builder.add_tube(
        &trunk,
        &[
            0.095 * girth,
            0.082 * girth,
            0.068 * girth,
            0.052 * girth,
            0.036 * girth,
        ],
        7,
    );
    let branches = 4 + (rng.unit() * 3.0) as usize;
    let spread = rng.range(0.80, 1.22);
    let start_angle = rng.range(0.0, TAU);
    let mut tips = Vec::new();
    for index in 0..branches {
        let slot = if branches == 1 {
            0.5
        } else {
            index as f32 / (branches - 1) as f32
        };
        let height_t = (0.40 + 0.52 * slot + rng.range(-0.03, 0.03)).clamp(0.36, 0.97);
        let start = trunk_point_at_height(&trunk, trunk_h * height_t);
        let angle = start_angle + index as f32 * 2.399_963 + rng.range(-0.32, 0.32);
        let direction = Vec3::new(angle.cos(), 0.0, angle.sin());
        let length = (0.36 - 0.13 * slot) * spread * rng.range(0.82, 1.16);
        let lift = (0.15 + 0.06 * slot) * rng.range(0.78, 1.28);
        let middle = start + direction * (length * 0.45) + Vec3::Y * (lift * 0.42);
        let end = start + direction * length + Vec3::Y * lift;
        builder.add_tube(
            &[start, middle, end],
            &[0.042 * girth, 0.026 * girth, 0.011 * girth],
            5,
        );
        tips.push(end);

        let fork_base = start + direction * (length * 0.58) + Vec3::Y * (lift * 0.62);
        let fork_angle = angle + if index % 2 == 0 { 0.9 } else { -0.9 } + rng.range(-0.45, 0.45);
        let fork_direction = Vec3::new(fork_angle.cos(), 0.0, fork_angle.sin());
        let fork_length = length * rng.range(0.34, 0.66);
        let fork_lift = rng.range(0.42, 0.80);
        let fork_middle = fork_base
            + fork_direction * (fork_length * 0.45)
            + Vec3::Y * (fork_length * fork_lift * 0.45);
        let fork_end =
            fork_base + fork_direction * fork_length + Vec3::Y * (fork_length * fork_lift);
        builder.add_tube(
            &[fork_base, fork_middle, fork_end],
            &[0.024 * girth, 0.016 * girth, 0.008 * girth],
            4,
        );
        tips.push(fork_end);
    }
    let leader_middle = trunk[4]
        + Vec3::new(
            rng.range(-0.07, 0.07),
            rng.range(0.07, 0.12),
            rng.range(-0.07, 0.07),
        );
    let leader_end = trunk[4]
        + Vec3::new(
            rng.range(-0.09, 0.09),
            rng.range(0.16, 0.27),
            rng.range(-0.09, 0.09),
        );
    builder.add_tube(
        &[trunk[4], leader_middle, leader_end],
        &[0.032 * girth, 0.022 * girth, 0.010 * girth],
        5,
    );
    tips.push(leader_end);
    tips
}

/// Grow the leafy tree foliage on faces near each branch end with the same Hair
/// leaf model and scatter that `hair.grow` uses.
pub(super) fn leafy_tree_hair(
    mesh: &Mesh,
    tips: &[Vec3],
    seed: u32,
    size: f32,
) -> Result<Hair, String> {
    let reach = 0.085 * size;
    let mut faces = Vec::new();
    for index in 0..mesh.face_count() {
        let face = FaceId::new(index as u32);
        let verts = mesh.face_verts(face);
        if verts.is_empty() {
            continue;
        }
        let center = verts
            .iter()
            .map(|&vert| mesh.position(vert))
            .fold(Vec3::ZERO, |sum, point| sum + point)
            / verts.len() as f32;
        if tips.iter().any(|tip| center.distance(*tip) <= reach) {
            faces.push(face);
        }
    }
    let mut style_rng = Rng::new(seed.wrapping_add(0x51ed_270b));
    let leaf_length = style_rng.range(0.14, 0.24);
    let leaf_curl = style_rng.range(0.06, 0.28);
    let leaf_roughness = style_rng.range(0.76, 0.90);
    let leaf_stiffness = style_rng.range(0.68, 0.88);
    let tint = style_rng.range(0.0, 1.0);
    let color = [
        (0x3e as f32 + (0x62 - 0x3e) as f32 * tint) as u8,
        (0x84 as f32 + (0xa8 - 0x84) as f32 * tint) as u8,
        (0x2a as f32 + (0x4c - 0x2a) as f32 * tint) as u8,
    ];
    let settings = HairSettings {
        count: 96,
        segments: 4,
        length: (leaf_length * size).clamp(0.01, 2.0),
        width: (0.045 * size).clamp(0.002, 0.05),
        curl: leaf_curl,
        seed,
        color,
        roughness: leaf_roughness,
        model: HairModel::Leaves,
        stiffness: leaf_stiffness,
    };
    let mut hair = Hair::new(settings);
    if faces.len() < tips.len() {
        return Err("leafy_tree found too few branch-end faces for leaves".into());
    }
    hair.grow(mesh, &Selection::faces(faces))
        .map_err(|error| format!("leafy_tree foliage: {error}"))?;
    if hair.ribbon_problem().is_some() {
        return Err("leafy_tree produced bad leaf ribbons".into());
    }
    Ok(hair)
}

pub(super) fn pine(builder: &mut Builder, rng: &mut Rng) {
    let height = rng.range(0.86, 1.16);
    let base_r = rng.range(0.30, 0.44);
    let girth = rng.range(0.85, 1.18);
    let lean_x = rng.range(-0.04, 0.04);
    let lean_z = rng.range(-0.04, 0.04);
    let trunk = [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(lean_x * 0.4, height * 0.45, lean_z * 0.4),
        Vec3::new(lean_x, height * 0.92, lean_z),
    ];
    builder.add_tube(&trunk, &[0.075 * girth, 0.055 * girth, 0.025 * girth], 6);
    let tiers = 3 + (rng.unit() * 3.0) as usize;
    let crown_start = rng.range(0.20, 0.30);
    let crown_span = rng.range(0.42, 0.52);
    for index in 0..tiers {
        let t = index as f32 / (tiers - 1) as f32;
        let base_y = height * (crown_start + crown_span * t);
        let radius = base_r * (1.0 - 0.56 * t) * rng.range(0.88, 1.12);
        let cone_h = height * rng.range(0.20, 0.28) * (1.0 - 0.18 * t);
        let offset = Vec3::new(
            lean_x * t + rng.range(-0.015, 0.015),
            base_y,
            lean_z * t + rng.range(-0.015, 0.015),
        );
        builder.add_cone(
            offset,
            Vec3::new(offset.x, offset.y + cone_h, offset.z),
            radius,
            7,
        );
    }
}
