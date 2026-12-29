//! Small animal generators: snake, spider, insect and bird.

use std::f32::consts::TAU;

use glam::Vec3;

use super::super::{Builder, Rng};

pub(in crate::mesh::generate) fn snake(builder: &mut Builder, rng: &mut Rng) {
    let steps = 8 + (rng.unit() * 7.0) as usize;
    let phase = rng.range(0.0, TAU);
    let length = rng.range(0.70, 1.45);
    let amplitude = rng.range(0.08, 0.30);
    let waves = rng.range(0.9, 2.4);
    let thickness = rng.range(0.70, 1.40);
    let mut points = Vec::new();
    let mut radii = Vec::new();
    for index in 0..=steps {
        let t = index as f32 / steps as f32;
        let z = -length * 0.5 + length * t;
        let x = (t * TAU * waves + phase).sin() * amplitude * (0.4 + 0.6 * t);
        let y = 0.08 * thickness + 0.02 * thickness * (t * TAU * 2.0).sin();
        points.push(Vec3::new(x, y, z));
        let radius = if t < 0.25 {
            0.025 + (t / 0.25) * 0.045
        } else if t < 0.8 {
            0.07
        } else {
            0.07 + ((t - 0.8) / 0.2) * 0.015
        };
        radii.push(radius * thickness);
    }
    builder.add_tube(&points, &radii, 6);
    let head = points[steps];
    builder.add_ellipsoid(
        head + Vec3::new(0.0, 0.02 * thickness, 0.08 * thickness),
        Vec3::new(0.09, 0.07, 0.12) * thickness,
        0,
    );
    for side in [-1.0, 1.0] {
        builder.add_ellipsoid(
            head + Vec3::new(side * 0.055 * thickness, 0.06 * thickness, 0.13 * thickness),
            Vec3::splat(0.022 * thickness),
            0,
        );
    }
}

pub(in crate::mesh::generate) fn spider(builder: &mut Builder, rng: &mut Rng) {
    let bulk = rng.range(0.80, 1.24);
    let body_y = rng.range(0.28, 0.38) * bulk;
    let abdomen = Vec3::new(
        rng.range(0.14, 0.21),
        rng.range(0.11, 0.16),
        rng.range(0.17, 0.26),
    ) * bulk;
    let cephalo = Vec3::new(
        rng.range(0.09, 0.14),
        rng.range(0.08, 0.12),
        rng.range(0.10, 0.16),
    ) * bulk;
    let abdomen_z = rng.range(-0.24, -0.14) * bulk;
    let cephalo_z = abdomen_z + abdomen.z * 0.62 + cephalo.z * 0.45;
    builder.add_ellipsoid(Vec3::new(0.0, body_y, abdomen_z), abdomen, 0);
    builder.add_ellipsoid(Vec3::new(0.0, body_y - 0.02 * bulk, cephalo_z), cephalo, 0);
    let leg_spread = rng.range(0.26, 0.42) * bulk;
    let leg_lift = rng.range(0.08, 0.22) * bulk;
    for side in [-1.0, 1.0] {
        for index in 0..4 {
            let z = cephalo_z + (index as f32 - 1.5) * rng.range(0.035, 0.065) * bulk;
            let hip = Vec3::new(side * cephalo.x * 0.65, body_y, z);
            let knee = Vec3::new(
                side * (cephalo.x * 0.65 + leg_spread * rng.range(0.55, 0.78)),
                body_y + leg_lift * rng.range(0.85, 1.2),
                z + (index as f32 - 1.5) * 0.04,
            );
            let foot = Vec3::new(
                side * (cephalo.x * 0.65 + leg_spread * rng.range(0.9, 1.2)),
                0.02,
                z + (index as f32 - 1.5) * 0.075,
            );
            let start = builder.position_count();
            builder.add_tube(
                &[hip, knee, foot],
                &[0.026 * bulk, 0.019 * bulk, 0.010 * bulk],
                4,
            );
            builder.settle_y_since(start, 0.02);
        }
    }
}

pub(in crate::mesh::generate) fn insect(builder: &mut Builder, rng: &mut Rng) {
    let bulk = rng.range(0.80, 1.25);
    let body_y = rng.range(0.24, 0.34) * bulk;
    let abdomen = Vec3::new(
        rng.range(0.075, 0.13),
        rng.range(0.065, 0.11),
        rng.range(0.12, 0.21),
    ) * bulk;
    let thorax = Vec3::new(
        rng.range(0.07, 0.11),
        rng.range(0.06, 0.10),
        rng.range(0.08, 0.13),
    ) * bulk;
    let head = Vec3::new(
        rng.range(0.055, 0.09),
        rng.range(0.05, 0.085),
        rng.range(0.06, 0.10),
    ) * bulk;
    let abdomen_z = rng.range(-0.27, -0.17) * bulk;
    builder.add_ellipsoid(Vec3::new(0.0, body_y, abdomen_z), abdomen, 0);
    let thorax_center = Vec3::new(0.0, body_y, abdomen_z + abdomen.z * 0.72 + thorax.z * 0.35);
    builder.add_ellipsoid(thorax_center, thorax, 0);
    let head_center = Vec3::new(
        rng.range(-0.01, 0.01),
        body_y + rng.range(-0.02, 0.04) * bulk,
        thorax_center.z + thorax.z * 0.78 + head.z * 0.55,
    );
    builder.add_ellipsoid(head_center, head, 0);
    for side in [-1.0, 1.0] {
        for index in 0..3 {
            let z = thorax_center.z + (index as f32 - 1.0) * rng.range(0.045, 0.075) * bulk;
            let hip = Vec3::new(side * thorax.x * 0.65, body_y - thorax.y * 0.1, z);
            let knee = Vec3::new(
                side * thorax.x * (1.15 + rng.range(0.1, 0.5)),
                body_y + rng.range(0.02, 0.12) * bulk,
                z + (index as f32 - 1.0) * 0.035,
            );
            let foot = Vec3::new(
                side * (0.26 + rng.range(-0.04, 0.08)) * bulk,
                0.02,
                z + (index as f32 - 1.0) * 0.075,
            );
            let start = builder.position_count();
            builder.add_tube(
                &[hip, knee, foot],
                &[0.018 * bulk, 0.013 * bulk, 0.008 * bulk],
                4,
            );
            builder.settle_y_since(start, 0.02);
        }
        let antenna_len = rng.range(0.10, 0.22) * bulk;
        let start = Vec3::new(
            side * head.x * 0.45,
            head_center.y + head.y * 0.45,
            head_center.z + head.z * 0.45,
        );
        let middle = start
            + Vec3::new(
                side * rng.range(0.04, 0.09) * bulk,
                antenna_len * 0.5,
                antenna_len * 0.35,
            );
        let end = middle
            + Vec3::new(
                side * rng.range(0.03, 0.08) * bulk,
                antenna_len * 0.3,
                antenna_len * 0.4,
            );
        builder.add_tube(
            &[start, middle, end],
            &[0.012 * bulk, 0.009 * bulk, 0.004 * bulk],
            4,
        );
        let wing_len = rng.range(0.14, 0.26) * bulk;
        let wing_w = rng.range(0.06, 0.10) * bulk;
        let wing_angle = rng.range(-0.95, -0.35);
        let wing_base = Vec3::new(
            side * thorax.x * 0.55,
            body_y + thorax.y * 0.55,
            thorax_center.z - thorax.z * 0.10,
        );
        let wing_dir = Vec3::new(side * 0.35, rng.range(0.05, 0.25), wing_angle).normalize();
        builder.add_diamond(
            wing_base + wing_dir * (wing_len * 0.5),
            wing_dir,
            Vec3::Y,
            wing_len * 0.5,
            wing_w * 0.5,
            0.008,
        );
    }
}

pub(in crate::mesh::generate) fn bird(builder: &mut Builder, rng: &mut Rng) {
    let bulk = rng.range(0.82, 1.22);
    let body_len = rng.range(0.20, 0.32);
    let body_h = rng.range(0.13, 0.20) * bulk;
    let body_w = rng.range(0.11, 0.17) * bulk;
    let leg_len = rng.range(0.20, 0.36);
    let body_y = 0.06 + leg_len + body_h * 0.45;
    builder.add_ellipsoid(
        Vec3::new(0.0, body_y, 0.0),
        Vec3::new(body_w, body_h, body_len),
        0,
    );
    let head_r = rng.range(0.07, 0.12) * bulk;
    let neck_len = rng.range(0.04, 0.14);
    let head = Vec3::new(
        rng.range(-0.02, 0.02),
        body_y + body_h * 0.65 + neck_len + head_r * 0.55,
        body_len * 0.72 + head_r * 0.4,
    );
    builder.add_ellipsoid(head, Vec3::new(head_r, head_r, head_r * 1.05), 0);
    builder.add_tube(
        &[
            Vec3::new(0.0, body_y + body_h * 0.35, body_len * 0.45),
            head - Vec3::new(0.0, head_r * 0.25, head_r * 0.45),
        ],
        &[body_w * 0.45, body_w * 0.34],
        5,
    );
    let beak_len = rng.range(0.08, 0.20);
    let beak_r = rng.range(0.032, 0.06);
    let beak_drop = rng.range(-0.02, 0.06);
    builder.add_cone(
        head + Vec3::new(0.0, -0.01, head_r * 0.82),
        head + Vec3::new(0.0, -0.01 - beak_drop, head_r * 0.82 + beak_len),
        beak_r,
        5,
    );
    let wing_len = rng.range(0.16, 0.34);
    let wing_depth = rng.range(0.14, 0.24);
    let wing_sweep = rng.range(-0.55, 0.15);
    for side in [-1.0, 1.0] {
        let wing_dir = Vec3::new(side * 0.75, rng.range(-0.05, 0.35), wing_sweep).normalize();
        let wing_base = Vec3::new(
            side * body_w * 0.62,
            body_y + body_h * 0.20,
            -body_len * 0.05,
        );
        builder.add_diamond(
            wing_base + wing_dir * (wing_len * 0.45),
            wing_dir,
            Vec3::Z,
            wing_len * 0.5,
            wing_depth * 0.5,
            0.022,
        );
        let eye_r = rng.range(0.016, 0.026);
        builder.add_ellipsoid(
            head + Vec3::new(side * head_r * 0.62, head_r * 0.30, head_r * 0.84),
            Vec3::splat(eye_r),
            0,
        );
        let foot_x = side * body_w * rng.range(0.45, 0.70);
        let hip = Vec3::new(side * body_w * 0.40, body_y - body_h * 0.55, 0.02);
        let foot_z = body_len * rng.range(0.05, 0.22);
        let foot_forward = rng.range(0.25, 0.45);
        let foot_len = rng.range(0.04, 0.07);
        let foot = Vec3::new(foot_x, 0.02, foot_z + foot_len * foot_forward);
        let start = builder.position_count();
        builder.add_tube(&[hip, Vec3::new(foot_x, 0.03, foot_z)], &[0.024, 0.014], 4);
        builder.add_ellipsoid(foot, Vec3::new(0.035 * bulk, 0.02, foot_len), 0);
        builder.settle_y_since(start, 0.02);
    }
    let tail_len = rng.range(0.16, 0.34);
    let tail_w = rng.range(0.12, 0.22);
    let tail_up = rng.range(-0.10, 0.25);
    let reach = builder.ellipsoid_extent();
    let tail_axis = Vec3::new(0.0, tail_up, -1.0).normalize();
    let tail_base = Vec3::new(0.0, body_y + body_h * 0.05, -body_len * reach * 0.80);
    builder.add_diamond(
        tail_base + tail_axis * (tail_len * 0.5),
        tail_axis,
        Vec3::X,
        tail_len * 0.5,
        tail_w * 0.5,
        0.02,
    );
}
