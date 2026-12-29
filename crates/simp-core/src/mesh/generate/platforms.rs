//! Platform generators.

use std::f32::consts::TAU;

use glam::{Quat, Vec3};

use super::{Builder, Rng};

pub(super) fn platform(builder: &mut Builder, rng: &mut Rng) {
    let half_w = rng.range(0.34, 0.60);
    let half_d = rng.range(0.26, 0.48);
    let height = rng.range(0.28, 0.58);
    let thick = rng.range(0.04, 0.10);
    builder.add_block(
        Vec3::new(0.0, height - thick * 0.5, 0.0),
        Vec3::new(half_w, thick * 0.5, half_d),
    );
    builder.add_block(
        Vec3::new(0.0, height - thick - 0.02, 0.0),
        Vec3::new(half_w * 0.9, 0.02, half_d * 0.9),
    );
    let leg_r = rng.range(0.042, 0.075);
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            let leg_x = half_w * 0.78 * sx;
            let leg_z = half_d * 0.75 * sz;
            let leg_h = height - thick - 0.04;
            builder.add_block(
                Vec3::new(leg_x, leg_h * 0.5, leg_z),
                Vec3::new(leg_r, leg_h * 0.5, leg_r),
            );
            let foot = rng.range(0.06, 0.11);
            builder.add_ellipsoid(
                Vec3::new(leg_x, 0.035, leg_z),
                Vec3::new(foot, 0.04, foot),
                0,
            );
        }
    }
    if rng.unit() < 0.65 {
        builder.add_block(
            Vec3::new(0.0, height * rng.range(0.38, 0.58), 0.0),
            Vec3::new(
                half_w * rng.range(0.62, 0.82),
                0.025,
                half_d * rng.range(0.60, 0.80),
            ),
        );
    }
    let brace_y = rng.range(0.10, 0.28);
    for sz in [-1.0f32, 1.0] {
        builder.add_block(
            Vec3::new(0.0, brace_y, half_d * 0.75 * sz),
            Vec3::new(half_w * 0.78, 0.03, 0.03),
        );
    }
}

pub(super) fn stepped_platform(builder: &mut Builder, rng: &mut Rng) {
    let tiers = 3;
    let mut y = 0.0;
    for tier in 0..tiers {
        let scale = 1.0 - 0.22 * tier as f32;
        let half_w = rng.range(0.44, 0.52) * scale;
        let half_d = rng.range(0.36, 0.42) * scale;
        let step_h = rng.range(0.10, 0.15);
        y += step_h;
        let offset = rng.range(-0.03, 0.03) * tier as f32;
        builder.add_block(
            Vec3::new(offset, y - step_h * 0.5, offset * 0.5),
            Vec3::new(half_w, step_h * 0.5, half_d),
        );
        if tier == tiers - 1 {
            for sx in [-1.0f32, 1.0] {
                for sz in [-1.0f32, 1.0] {
                    let x = offset + sx * half_w * 0.8;
                    let z = offset * 0.5 + sz * half_d * 0.8;
                    builder.add_cone(
                        Vec3::new(x, y, z),
                        Vec3::new(x, y + rng.range(0.04, 0.07), z),
                        0.035,
                        5,
                    );
                }
            }
        }
    }
}

pub(super) fn ramp_platform(builder: &mut Builder, rng: &mut Rng) {
    let height = rng.range(0.30, 0.68);
    let half_w = rng.range(0.20, 0.38);
    let half_d = rng.range(0.16, 0.32);
    let thick = rng.range(0.04, 0.08);
    let deck_z = rng.range(-0.36, -0.10);
    builder.add_block(
        Vec3::new(0.0, height - thick * 0.5, deck_z),
        Vec3::new(half_w, thick * 0.5, half_d),
    );
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            let leg_h = height - thick - 0.04;
            builder.add_block(
                Vec3::new(sx * half_w * 0.78, leg_h * 0.5, deck_z + sz * half_d * 0.75),
                Vec3::new(0.05, leg_h * 0.5, 0.05),
            );
        }
    }
    let ramp_w = half_w * rng.range(0.68, 0.98);
    let top_z = deck_z + half_d;
    let run = rng.range(0.28, 0.86);
    let slope = height.atan2(run);
    let ramp_len = (height * height + run * run).sqrt();
    let rotation = Quat::from_rotation_x(slope);
    let center = Vec3::new(0.0, height * 0.5 + 0.005, top_z + run * 0.5);
    builder.add_box(center, Vec3::new(ramp_w, 0.035, ramp_len * 0.5), rotation);
    for sx in [-1.0f32, 1.0] {
        builder.add_box(
            center + Vec3::new(sx * ramp_w * 0.92, 0.05, 0.0),
            Vec3::new(0.022, 0.025, ramp_len * 0.5),
            rotation,
        );
        // Round post caps at the back of the deck.
        builder.add_ellipsoid(
            Vec3::new(sx * half_w * 0.78, height + 0.06, deck_z - half_d * 0.75),
            Vec3::splat(rng.range(0.05, 0.09)),
            0,
        );
    }
}

pub(super) fn round_platform(builder: &mut Builder, rng: &mut Rng) {
    let base_r = rng.range(0.38, 0.62);
    let top_r = base_r * rng.range(0.52, 0.78);
    let h1 = rng.range(0.08, 0.22);
    let h2 = rng.range(0.08, 0.22);
    let h3 = rng.range(0.06, 0.20);
    builder.add_tube(
        &[Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, h1, 0.0)],
        &[base_r * 1.02, base_r],
        10,
    );
    builder.add_tube(
        &[Vec3::new(0.0, h1, 0.0), Vec3::new(0.0, h1 + h2, 0.0)],
        &[base_r * 0.84, base_r * 0.80],
        10,
    );
    let top_y = h1 + h2 + h3;
    builder.add_tube(
        &[Vec3::new(0.0, h1 + h2, 0.0), Vec3::new(0.0, top_y, 0.0)],
        &[top_r, top_r * 0.94],
        10,
    );
    let posts = 4 + (rng.unit() * 5.0) as usize;
    for index in 0..posts {
        let angle = index as f32 * TAU / posts as f32 + rng.range(-0.12, 0.12);
        let r = top_r * rng.range(0.62, 0.82);
        let x = angle.cos() * r;
        let z = angle.sin() * r;
        let post_h = rng.range(0.05, 0.16);
        let post_r = rng.range(0.025, 0.045);
        builder.add_tube(
            &[Vec3::new(x, top_y, z), Vec3::new(x, top_y + post_h, z)],
            &[post_r, post_r * 0.86],
            5,
        );
        builder.add_ellipsoid(
            Vec3::new(x, top_y + post_h + 0.02, z),
            Vec3::splat(rng.range(0.03, 0.055)),
            0,
        );
    }
}

pub(super) fn floating_platform(builder: &mut Builder, rng: &mut Rng) {
    let radius = rng.range(0.32, 0.64);
    let top_y = rng.range(0.42, 0.82);
    let thick = rng.range(0.06, 0.14);
    let sides = 6 + (rng.unit() * 5.0) as usize;
    builder.add_tube(
        &[
            Vec3::new(0.0, top_y - thick, 0.0),
            Vec3::new(0.0, top_y - 0.02, 0.0),
            Vec3::new(0.0, top_y, 0.0),
        ],
        &[radius * 0.94, radius, radius * 0.9],
        sides,
    );
    builder.add_cone(
        Vec3::new(0.0, top_y - thick, 0.0),
        Vec3::new(0.0, top_y - thick - radius * rng.range(0.40, 0.72), 0.0),
        radius * rng.range(0.60, 0.86),
        sides as u32,
    );
    let rocks = 3 + (rng.unit() * 3.0) as usize;
    for index in 0..rocks {
        let angle = index as f32 * TAU / rocks as f32 + rng.range(-0.20, 0.20);
        let r = radius * rng.range(0.48, 0.74);
        let x = angle.cos() * r;
        let z = angle.sin() * r;
        let base_y = top_y - thick - rng.range(0.02, 0.10);
        let drop = rng.range(0.08, 0.36);
        builder.add_cone(
            Vec3::new(x, base_y, z),
            Vec3::new(x, base_y - drop, z),
            rng.range(0.045, 0.10),
            5,
        );
        builder.add_ellipsoid(
            Vec3::new(x, base_y - drop - 0.01, z),
            Vec3::splat(rng.range(0.025, 0.05)),
            0,
        );
    }
    let posts = 4 + (rng.unit() * 5.0) as usize;
    for index in 0..posts {
        let angle = index as f32 * TAU / posts as f32;
        let r = radius * rng.range(0.68, 0.88);
        let x = angle.cos() * r;
        let z = angle.sin() * r;
        let h = rng.range(0.05, 0.17);
        let post_r = rng.range(0.022, 0.038);
        builder.add_tube(
            &[Vec3::new(x, top_y, z), Vec3::new(x, top_y + h, z)],
            &[post_r, post_r * 0.84],
            5,
        );
    }
}

pub(super) fn bridge_platform(builder: &mut Builder, rng: &mut Rng) {
    let length = rng.range(0.55, 0.75);
    let half_w = rng.range(0.22, 0.28);
    let deck_y = rng.range(0.32, 0.42);
    let thick = 0.06;
    let planks = 5;
    let plank_len = length * 2.0 / planks as f32;
    for index in 0..planks {
        let z = -length + plank_len * (index as f32 + 0.5);
        let yaw = rng.range(-0.03, 0.03);
        builder.add_box(
            Vec3::new(0.0, deck_y - thick * 0.5, z),
            Vec3::new(half_w, thick * 0.5, plank_len * 0.42),
            Quat::from_rotation_y(yaw),
        );
    }
    for sx in [-1.0f32, 1.0] {
        builder.add_block(
            Vec3::new(sx * half_w * 0.8, deck_y - thick - 0.03, 0.0),
            Vec3::new(0.05, 0.035, length),
        );
        for sz in [-1.0f32, 1.0] {
            let post_h = rng.range(0.28, 0.36);
            let x = sx * half_w * 0.92;
            let z = sz * (length - 0.06);
            builder.add_block(
                Vec3::new(x, deck_y + post_h * 0.5, z),
                Vec3::new(0.04, post_h * 0.5, 0.04),
            );
            builder.add_ellipsoid(
                Vec3::new(x, deck_y + post_h + 0.02, z),
                Vec3::splat(0.04),
                0,
            );
            let leg_h = deck_y - thick - 0.06;
            builder.add_block(
                Vec3::new(sx * half_w * 0.8, leg_h * 0.5, sz * (length - 0.12)),
                Vec3::new(0.05, leg_h * 0.5, 0.05),
            );
        }
        builder.add_block(
            Vec3::new(sx * half_w * 0.92, deck_y + 0.24, 0.0),
            Vec3::new(0.025, 0.025, length),
        );
    }
}
