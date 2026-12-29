//! Everyday item generators.

use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec3};

use super::{Builder, Rng};

pub(super) fn mug(builder: &mut Builder, rng: &mut Rng) {
    let radius = rng.range(0.12, 0.22);
    let height = rng.range(0.26, 0.48);
    builder.add_tube(
        &[
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, height * 0.18, 0.0),
            Vec3::new(0.0, height * 0.88, 0.0),
            Vec3::new(0.0, height, 0.0),
        ],
        &[radius * 0.88, radius, radius, radius * 0.94],
        10,
    );
    let handle_y = height * rng.range(0.42, 0.58);
    let handle_r = height * rng.range(0.20, 0.36);
    let handle_grip = rng.range(0.026, 0.042);
    let mut points = Vec::new();
    for index in 0..5 {
        let t = index as f32 / 4.0;
        let angle = -std::f32::consts::FRAC_PI_2 + PI * t;
        points.push(Vec3::new(
            radius * 0.86 + handle_r * angle.cos(),
            handle_y + handle_r * angle.sin(),
            0.0,
        ));
    }
    builder.add_tube(
        &points,
        &[
            handle_grip * 1.1,
            handle_grip,
            handle_grip * 0.94,
            handle_grip,
            handle_grip * 1.1,
        ],
        6,
    );
}

pub(super) fn plate(builder: &mut Builder, rng: &mut Rng) {
    let count = 2 + (rng.unit() * 3.0) as usize;
    let rim = rng.range(0.30, 0.52);
    let step = rng.range(0.03, 0.065);
    let thickness = rng.range(0.026, 0.055);
    for index in 0..count {
        let y = 0.005 + index as f32 * step;
        let r = rim - index as f32 * rng.range(0.006, 0.030);
        let offset_x = rng.range(-0.025, 0.025);
        let offset_z = rng.range(-0.025, 0.025);
        builder.add_tube(
            &[
                Vec3::new(offset_x, y, offset_z),
                Vec3::new(offset_x, y + thickness, offset_z),
                Vec3::new(offset_x, y + thickness * 0.8, offset_z),
            ],
            &[r * 0.55, r, r * 0.78],
            10,
        );
    }
}

pub(super) fn book(builder: &mut Builder, rng: &mut Rng) {
    let width = rng.range(0.30, 0.36);
    let height = rng.range(0.42, 0.50);
    let thick = rng.range(0.06, 0.09);
    builder.add_block(
        Vec3::new(0.0, height * 0.5, 0.0),
        Vec3::new(
            width * 0.5 - 0.02,
            height * 0.5 - 0.025,
            thick * 0.5 - 0.015,
        ),
    );
    builder.add_block(
        Vec3::new(0.0, height * 0.5, -thick * 0.5 + 0.010),
        Vec3::new(width * 0.5 + 0.005, height * 0.5 + 0.008, 0.010),
    );
    let open = rng.range(0.06, 0.22);
    builder.add_box(
        Vec3::new(width * 0.02, height * 0.5, thick * 0.5 - 0.010),
        Vec3::new(width * 0.5 + 0.005, height * 0.5 + 0.008, 0.010),
        Quat::from_rotation_y(open),
    );
    builder.add_block(
        Vec3::new(-width * 0.5 - 0.005, height * 0.5, 0.0),
        Vec3::new(0.018, height * 0.5 + 0.008, thick * 0.5 + 0.006),
    );
    // Round medallion on the front cover.
    builder.add_ellipsoid(
        Vec3::new(0.0, height * 0.55, thick * 0.5 + 0.012),
        Vec3::new(0.06, 0.06, 0.012),
        0,
    );
    builder.add_diamond(
        Vec3::new(rng.range(-0.04, 0.04), height + 0.04, 0.01),
        Vec3::Y,
        Vec3::X,
        0.06,
        0.028,
        0.006,
    );
}

pub(super) fn lamp(builder: &mut Builder, rng: &mut Rng) {
    let base_r = rng.range(0.13, 0.24);
    let base_t = rng.range(0.04, 0.09);
    builder.add_tube(
        &[
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, base_t * 0.8, 0.0),
            Vec3::new(0.0, base_t, 0.0),
        ],
        &[base_r, base_r * 0.88, base_r * 0.35],
        10,
    );
    let stem_top = rng.range(0.38, 0.64);
    let bend = Vec3::new(rng.range(-0.07, 0.07), 0.0, rng.range(-0.07, 0.07));
    builder.add_tube(
        &[
            Vec3::new(0.0, base_t, 0.0),
            Vec3::new(bend.x * 0.5, stem_top * 0.55, bend.z * 0.5),
            Vec3::new(bend.x, stem_top, bend.z),
        ],
        &[0.035, 0.028, 0.022],
        6,
    );
    builder.add_ellipsoid(
        Vec3::new(bend.x * 0.5, stem_top * 0.55, bend.z * 0.5),
        Vec3::splat(0.05),
        0,
    );
    let shade_r = rng.range(0.20, 0.36);
    let shade_h = rng.range(0.18, 0.36);
    builder.add_tube(
        &[
            Vec3::new(bend.x, stem_top - 0.03, bend.z),
            Vec3::new(bend.x, stem_top + shade_h * 0.35, bend.z),
            Vec3::new(bend.x, stem_top + shade_h, bend.z),
        ],
        &[shade_r, shade_r * 0.72, shade_r * 0.42],
        10,
    );
    builder.add_ellipsoid(
        Vec3::new(bend.x, stem_top + shade_h + 0.035, bend.z),
        Vec3::splat(0.032),
        0,
    );
}

pub(super) fn clock(builder: &mut Builder, rng: &mut Rng) {
    let radius = rng.range(0.22, 0.36);
    let center_y = radius + 0.08;
    let depth = rng.range(0.06, 0.12);
    builder.add_tube(
        &[
            Vec3::new(0.0, center_y, -depth * 0.5),
            Vec3::new(0.0, center_y, depth * 0.5),
        ],
        &[radius, radius],
        12,
    );
    builder.add_tube(
        &[
            Vec3::new(0.0, center_y, depth * 0.5 - 0.01),
            Vec3::new(0.0, center_y, depth * 0.5 + 0.025),
        ],
        &[radius * 0.84, radius * 0.80],
        12,
    );
    let hour_angle = rng.range(0.0, TAU);
    let minute_angle = rng.range(0.0, TAU);
    for (angle, length, half_w) in [
        (hour_angle, radius * rng.range(0.30, 0.46), 0.022),
        (minute_angle, radius * rng.range(0.48, 0.68), 0.015),
    ] {
        let direction = Vec3::new(angle.sin(), angle.cos(), 0.0);
        let side = Vec3::new(angle.cos(), -angle.sin(), 0.0);
        let center = Vec3::new(0.0, center_y, depth * 0.5 + 0.045) + direction * (length * 0.5);
        builder.add_diamond(center, direction, side, length * 0.5, half_w, 0.012);
    }
    builder.add_ellipsoid(
        Vec3::new(0.0, center_y, depth * 0.5 + 0.05),
        Vec3::new(0.032, 0.032, 0.025),
        0,
    );
    let bell_tilt = rng.range(0.2, 0.7);
    let bell_scale = rng.range(0.72, 1.22);
    for side in [-1.0f32, 1.0] {
        let base = Vec3::new(side * radius * 0.55, center_y + radius * 0.80, -0.01);
        let tip = base
            + Quat::from_rotation_z(-side * bell_tilt)
                * Vec3::new(0.0, radius * 0.42 * bell_scale, 0.0);
        builder.add_cone(base, tip, radius * 0.24 * bell_scale, 8);
        builder.add_ellipsoid(tip, Vec3::splat(radius * 0.06 * bell_scale), 0);
    }
    let foot_spread = rng.range(0.45, 0.72);
    for side in [-1.0f32, 1.0] {
        let x = side * radius * foot_spread;
        let foot_z = rng.range(0.02, 0.07);
        builder.add_tube(
            &[
                Vec3::new(x, center_y - radius * 0.82, 0.0),
                Vec3::new(x * 1.15, 0.03, foot_z),
            ],
            &[0.04, rng.range(0.04, 0.06)],
            6,
        );
        builder.add_ellipsoid(
            Vec3::new(x * 1.15, 0.025, foot_z),
            Vec3::new(0.07, 0.025, 0.085),
            0,
        );
    }
}

pub(super) fn bucket(builder: &mut Builder, rng: &mut Rng) {
    let bottom_r = rng.range(0.20, 0.24);
    let top_r = bottom_r * rng.range(1.28, 1.42);
    let height = rng.range(0.36, 0.44);
    builder.add_tube(
        &[
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, height * 0.82, 0.0),
            Vec3::new(0.0, height * 0.94, 0.0),
            Vec3::new(0.0, height, 0.0),
        ],
        &[bottom_r * 0.94, top_r * 0.97, top_r, top_r * 0.95],
        10,
    );
    builder.add_tube(
        &[
            Vec3::new(0.0, height * 0.93, 0.0),
            Vec3::new(0.0, height * 0.99, 0.0),
        ],
        &[top_r * 1.04, top_r * 1.04],
        10,
    );
    let tilt = rng.range(-0.5, 0.5);
    let handle_r = top_r * 1.02;
    let handle_top = height * 0.96;
    let turn = Quat::from_rotation_y(tilt);
    let hinge = Vec3::new(0.0, handle_top, 0.0);
    let mut points = Vec::new();
    for index in 0..7 {
        let t = index as f32 / 6.0;
        let angle = PI * t;
        let local = Vec3::new(
            -handle_r * angle.cos(),
            handle_top + handle_r * angle.sin() * 0.85,
            0.0,
        ) - hinge;
        points.push(hinge + turn * local);
    }
    builder.add_tube(&points, &[0.022, 0.02, 0.02, 0.02, 0.02, 0.02, 0.022], 5);
}

pub(super) fn backpack(builder: &mut Builder, rng: &mut Rng) {
    let half_w = rng.range(0.16, 0.28);
    let half_h = rng.range(0.22, 0.40);
    let half_d = rng.range(0.10, 0.18);
    let center_y = half_h + 0.06;
    builder.add_block(
        Vec3::new(0.0, center_y, 0.0),
        Vec3::new(half_w, half_h, half_d),
    );
    builder.add_ellipsoid(
        Vec3::new(0.0, center_y + half_h - 0.02, 0.0),
        Vec3::new(half_w * 1.02, half_h * rng.range(0.24, 0.38), half_d * 1.04),
        0,
    );
    builder.add_block(
        Vec3::new(0.0, center_y - half_h * 0.32, half_d + 0.035),
        Vec3::new(half_w * rng.range(0.58, 0.76), half_h * 0.34, 0.045),
    );
    builder.add_box(
        Vec3::new(0.0, center_y - half_h * 0.02, half_d + 0.06),
        Vec3::new(half_w * 0.70, half_h * 0.09, 0.025),
        Quat::from_rotation_x(rng.range(0.05, 0.20)),
    );
    for side in [-1.0f32, 1.0] {
        if rng.unit() < 0.60 {
            builder.add_ellipsoid(
                Vec3::new(
                    side * (half_w + 0.025),
                    center_y - half_h * rng.range(0.18, 0.42),
                    0.0,
                ),
                Vec3::new(
                    rng.range(0.035, 0.06),
                    half_h * rng.range(0.22, 0.34),
                    half_d * rng.range(0.52, 0.75),
                ),
                0,
            );
        }
        let x = side * half_w * rng.range(0.40, 0.56);
        let strap_r = rng.range(0.024, 0.038);
        builder.add_tube(
            &[
                Vec3::new(x, center_y + half_h * 0.72, -half_d + 0.01),
                Vec3::new(x, center_y + half_h * 0.20, -half_d - 0.10),
                Vec3::new(x, center_y - half_h * 0.66, -half_d - 0.10),
                Vec3::new(x, center_y - half_h * 0.82, -half_d + 0.01),
            ],
            &[strap_r, strap_r * 1.15, strap_r * 1.15, strap_r],
            5,
        );
    }
    builder.add_tube(
        &[
            Vec3::new(-half_w * 0.24, center_y + half_h + 0.01, -0.02),
            Vec3::new(0.0, center_y + half_h + rng.range(0.08, 0.18), -0.02),
            Vec3::new(half_w * 0.24, center_y + half_h + 0.01, -0.02),
        ],
        &[0.026, 0.028, 0.026],
        6,
    );
}

pub(super) fn umbrella(builder: &mut Builder, rng: &mut Rng) {
    let total_h = rng.range(0.94, 1.06);
    let canopy_r = rng.range(0.46, 0.56);
    let canopy_drop = rng.range(0.22, 0.30);
    let canopy_y = total_h - 0.30;
    builder.add_tube(
        &[
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, canopy_y, 0.0),
            Vec3::new(0.0, total_h, 0.0),
        ],
        &[0.02, 0.022, 0.022],
        6,
    );
    builder.add_tube(
        &[
            Vec3::new(0.0, canopy_y + canopy_drop * 0.62, 0.0),
            Vec3::new(0.0, canopy_y + canopy_drop * 0.30, 0.0),
            Vec3::new(0.0, canopy_y, 0.0),
        ],
        &[canopy_r * 0.22, canopy_r * 0.72, canopy_r],
        10,
    );
    for index in 0..5 {
        let angle = index as f32 * TAU / 5.0 + rng.range(-0.12, 0.12);
        builder.add_ellipsoid(
            Vec3::new(
                angle.cos() * canopy_r,
                canopy_y - 0.015,
                angle.sin() * canopy_r,
            ),
            Vec3::new(0.032, 0.045, 0.032),
            0,
        );
    }
    let hook_r = rng.range(0.06, 0.09);
    let hook_side = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
    let mut points = Vec::new();
    for index in 0..5 {
        let t = index as f32 / 4.0;
        let angle = PI * t;
        points.push(Vec3::new(
            hook_side * hook_r * (1.0 - angle.cos()),
            total_h + hook_r * 0.9 * angle.sin(),
            0.0,
        ));
    }
    builder.add_tube(&points, &[0.024, 0.022, 0.022, 0.022, 0.024], 6);
}
