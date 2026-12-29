//! Sea life generators: coral, shells, fish, octopus and squid.

use std::f32::consts::TAU;

use glam::{Quat, Vec3};

use super::{Builder, Rng};

pub(super) fn coral(builder: &mut Builder, rng: &mut Rng) {
    let base_top = Vec3::new(0.0, 0.28, 0.0);
    builder.add_tube(
        &[
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.02, 0.14, 0.0),
            base_top,
        ],
        &[0.09, 0.075, 0.06],
        5,
    );
    let branches = 5;
    for index in 0..branches {
        let angle = index as f32 * TAU / branches as f32 + rng.range(-0.35, 0.35);
        let direction = Vec3::new(angle.cos(), 0.0, angle.sin());
        let start = base_top + direction * 0.02 + Vec3::Y * rng.range(-0.02, 0.04);
        let length = rng.range(0.28, 0.42);
        let lift = rng.range(0.25, 0.42);
        let p1 = start + direction * (length * 0.35) + Vec3::Y * (lift * 0.45);
        let p2 = start + direction * (length * 0.65) + Vec3::Y * (lift * 0.85);
        let p3 = start + direction * length + Vec3::Y * lift;
        builder.add_tube(&[start, p1, p2, p3], &[0.05, 0.04, 0.03, 0.018], 4);
        let side_angle = angle + rng.range(0.5, 1.0) * if index % 2 == 0 { 1.0 } else { -1.0 };
        let side_direction = Vec3::new(side_angle.cos(), 0.0, side_angle.sin());
        let twig_end =
            p1 + side_direction * rng.range(0.12, 0.20) + Vec3::Y * rng.range(0.10, 0.18);
        builder.add_tube(&[p1, twig_end], &[0.03, 0.015], 4);
    }
}

pub(super) fn shell(builder: &mut Builder, rng: &mut Rng) {
    let radius = rng.range(0.34, 0.58);
    let height = rng.range(0.12, 0.32);
    let ribs = 6 + (rng.unit() * 4.0) as usize;
    let opening = rng.range(0.80, 1.30);
    let tilt = Quat::from_rotation_x(rng.range(-0.22, 0.22))
        * Quat::from_rotation_z(rng.range(-0.22, 0.22));
    builder.add_shell(Vec3::ZERO, radius, height, ribs, opening, tilt);
    let pearl = rng.range(0.04, 0.09);
    builder.add_ellipsoid(
        Vec3::new(
            rng.range(-0.04, 0.04),
            height * rng.range(0.30, 0.60),
            rng.range(0.0, 0.06),
        ),
        Vec3::new(pearl, pearl * 0.7, pearl * 0.65),
        0,
    );
}

pub(super) fn spiral_shell(builder: &mut Builder, rng: &mut Rng) {
    let turns = 2.15 + rng.range(0.0, 0.25);
    let phase = rng.range(0.0, TAU);
    let steps = 14;
    let mut points = Vec::new();
    let mut radii = Vec::new();
    for index in 0..=steps {
        let t = index as f32 / steps as f32;
        let angle = phase + t * turns * TAU;
        let path_radius = 0.05 + 0.20 * t;
        let y = 0.06 + 0.18 * t;
        points.push(Vec3::new(
            angle.cos() * path_radius,
            y,
            angle.sin() * path_radius,
        ));
        radii.push(0.03 + 0.06 * t);
    }
    builder.add_tube(&points, &radii, 5);
}

pub(super) fn fish(builder: &mut Builder, rng: &mut Rng) {
    let body_rx = rng.range(0.10, 0.18);
    let body_ry = rng.range(0.11, 0.22);
    let body_rz = rng.range(0.24, 0.42);
    let body_y = body_ry + rng.range(0.06, 0.16);
    builder.add_ellipsoid(
        Vec3::new(0.0, body_y, 0.0),
        Vec3::new(body_rx, body_ry, body_rz),
        0,
    );
    let tail_len = rng.range(0.10, 0.22);
    let tail_h = rng.range(0.10, 0.20);
    let tail_angle = rng.range(-0.35, 0.35);
    let tail_dir = Vec3::new(tail_angle.sin(), 0.0, -tail_angle.cos());
    let reach = builder.ellipsoid_extent();
    let tail_base = Vec3::new(0.0, body_y, -body_rz * reach * 0.88);
    builder.add_diamond(
        tail_base + tail_dir * tail_len,
        tail_dir,
        Vec3::Y,
        tail_len,
        tail_h,
        0.02,
    );
    let dorsal_h = rng.range(0.06, 0.16);
    let dorsal_sweep = rng.range(-0.20, 0.14);
    builder.add_diamond(
        Vec3::new(0.0, body_y + body_ry + dorsal_h * 0.35, dorsal_sweep * 0.5),
        Vec3::Y,
        Vec3::Z,
        dorsal_h,
        body_rz * rng.range(0.28, 0.42),
        0.02,
    );
    for side in [-1.0, 1.0] {
        let fin_len = rng.range(0.06, 0.13);
        let fin_w = rng.range(0.05, 0.10);
        let fin_tilt = rng.range(-0.45, -0.15);
        builder.add_diamond(
            Vec3::new(
                side * body_rx * 0.85,
                body_y - body_ry * 0.25,
                body_rz * 0.10,
            ),
            Vec3::new(side * 0.7, fin_tilt, 0.25).normalize(),
            Vec3::Z,
            fin_len,
            fin_w,
            0.015,
        );
        let eye_at = Vec3::new(
            side * body_rx * 0.78,
            body_y + body_ry * 0.42,
            body_rz * 0.62,
        );
        builder.add_ellipsoid(eye_at, Vec3::splat(rng.range(0.018, 0.032)), 0);
    }
}

pub(super) fn octopus(builder: &mut Builder, rng: &mut Rng) {
    let bulk = rng.range(0.82, 1.20);
    let head_w = rng.range(0.16, 0.25) * bulk;
    let head_h = rng.range(0.18, 0.28) * bulk;
    let head_y = 0.30 * bulk + head_h;
    let head = Vec3::new(0.0, head_y, 0.0);
    builder.add_ellipsoid(head, Vec3::new(head_w, head_h, head_w), 1);
    for side in [-1.0, 1.0] {
        builder.add_ellipsoid(
            Vec3::new(side * head_w * 0.40, head_y + head_h * 0.16, head_w * 0.86),
            Vec3::new(0.03, 0.03, 0.03) * rng.range(0.8, 1.2),
            0,
        );
    }
    let arm_len = rng.range(0.26, 0.48) * bulk;
    let arm_r = rng.range(0.04, 0.06) * bulk;
    let droop = rng.range(0.16, 0.34) * bulk;
    let ground_y = 0.02;
    for index in 0..8 {
        let angle = index as f32 * TAU / 8.0 + rng.range(-0.20, 0.20);
        let direction = Vec3::new(angle.cos(), 0.0, angle.sin());
        let start = Vec3::new(
            direction.x * head_w * 0.58,
            head_y - head_h * 0.68,
            direction.z * head_w * 0.58,
        );
        let length = arm_len * rng.range(0.76, 1.22);
        let curl = rng.range(-0.10, 0.10);
        let end = Vec3::new(
            start.x + direction.x * length + curl * 2.0,
            ground_y,
            start.z + direction.z * length + curl * 1.2,
        );
        let p1 = start.lerp(end, 0.35) + Vec3::new(curl, droop * 0.16 + 0.02, curl * 0.5);
        let p2 = start.lerp(end, 0.70) + Vec3::new(curl * 1.5, droop * 0.08, curl);
        let leg_start = builder.position_count();
        builder.add_tube(
            &[start, p1, p2, end],
            &[arm_r, arm_r * 0.84, arm_r * 0.62, arm_r * 0.34],
            4,
        );
        builder.settle_y_since(leg_start, ground_y);
    }
}

pub(super) fn squid(builder: &mut Builder, rng: &mut Rng) {
    let bulk = rng.range(0.82, 1.24);
    let mantle_h = rng.range(0.16, 0.27) * bulk;
    let mantle_w = rng.range(0.10, 0.17) * bulk;
    let mantle_y = 0.36 * bulk + mantle_h;
    let mantle = Vec3::new(0.0, mantle_y, -0.05 * bulk);
    builder.add_ellipsoid(mantle, Vec3::new(mantle_w, mantle_h, mantle_w * 1.25), 0);
    let head_r = rng.range(0.075, 0.12) * bulk;
    let head = Vec3::new(0.0, mantle_y - mantle_h * 0.78, 0.11 * bulk);
    builder.add_ellipsoid(head, Vec3::splat(head_r), 0);
    let fin_len = rng.range(0.08, 0.18) * bulk;
    let fin_w = rng.range(0.06, 0.11) * bulk;
    let fin_tilt = rng.range(0.45, 0.95);
    for side in [-1.0, 1.0] {
        builder.add_diamond(
            mantle + Vec3::new(side * mantle_w * 0.62, mantle_h * 0.34, -0.01),
            Vec3::new(side * 0.5, fin_tilt, -0.25).normalize(),
            Vec3::Z,
            fin_len,
            fin_w,
            0.015,
        );
    }
    let arm_len = rng.range(0.18, 0.36) * bulk;
    let spread = rng.range(0.8, 1.25);
    for index in 0..8 {
        let angle = index as f32 * TAU / 8.0 + rng.range(-0.22, 0.22);
        let direction = Vec3::new(angle.cos(), 0.0, angle.sin());
        let start = Vec3::new(
            direction.x * head_r * 0.6,
            head.y - head_r * 0.6,
            head.z + 0.04 + direction.z * head_r * 0.5,
        );
        let length = arm_len * rng.range(0.72, 1.18);
        let forward = rng.range(0.10, 0.32) * spread;
        let p1 =
            start + direction * (length * 0.4) + Vec3::new(0.0, -length * 0.18, length * forward);
        let p2 = start
            + direction * (length * 0.8)
            + Vec3::new(0.0, -length * 0.48, length * forward * 2.0);
        builder.add_tube(
            &[start, p1, p2],
            &[0.03 * bulk, 0.022 * bulk, 0.01 * bulk],
            4,
        );
    }
    let tentacle_len = rng.range(0.28, 0.52) * bulk;
    for side in [-1.0, 1.0] {
        let start = Vec3::new(side * head_r * 0.55, head.y - head_r * 0.5, head.z + 0.02);
        let p1 = start
            + Vec3::new(
                side * 0.10 * bulk,
                -tentacle_len * 0.34,
                tentacle_len * 0.25,
            );
        let p2 = start
            + Vec3::new(
                side * rng.range(0.14, 0.22) * bulk,
                -tentacle_len * 0.85,
                tentacle_len * rng.range(0.55, 0.75),
            );
        builder.add_tube(
            &[start, p1, p2],
            &[0.025 * bulk, 0.018 * bulk, 0.008 * bulk],
            4,
        );
    }
}
