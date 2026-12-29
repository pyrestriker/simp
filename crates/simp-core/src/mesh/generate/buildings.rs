//! Building generators.

use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec3};

use super::{Builder, Rng};

pub(super) fn house(builder: &mut Builder, rng: &mut Rng) {
    let half_w = rng.range(0.34, 0.56);
    let wall_h = rng.range(0.48, 0.78);
    let half_d = rng.range(0.26, 0.46);
    let roof_h = rng.range(0.24, 0.48);
    builder.add_block(
        Vec3::new(0.0, wall_h * 0.5, 0.0),
        Vec3::new(half_w, wall_h * 0.5, half_d),
    );
    builder.add_block(
        Vec3::new(0.0, 0.035, 0.0),
        Vec3::new(half_w * 1.04, 0.035, half_d * 1.04),
    );
    builder.add_gable(
        Vec3::new(0.0, wall_h, 0.0),
        half_w * rng.range(1.06, 1.20),
        half_d * rng.range(1.04, 1.18),
        roof_h,
    );
    let chimney_x = half_w * rng.range(-0.62, 0.62);
    let chimney_z = -half_d * rng.range(0.20, 0.52);
    let chimney_h = wall_h + roof_h * rng.range(0.55, 1.05);
    let base = wall_h * 0.35;
    let chimney_r = rng.range(0.055, 0.095);
    builder.add_block(
        Vec3::new(chimney_x, base + chimney_h * 0.5, chimney_z),
        Vec3::new(chimney_r, chimney_h * 0.5, chimney_r),
    );
    builder.add_block(
        Vec3::new(chimney_x, base + chimney_h + 0.03, chimney_z),
        Vec3::new(chimney_r * 1.3, 0.03, chimney_r * 1.3),
    );
    let door_w = rng.range(0.09, 0.16);
    let door_h = rng.range(0.18, 0.32);
    let door_x = rng.range(-0.24, 0.24) * half_w;
    builder.add_block(
        Vec3::new(door_x, door_h, half_d + 0.015),
        Vec3::new(door_w, door_h, 0.025),
    );
    builder.add_ellipsoid(
        Vec3::new(
            door_x + door_w * rng.range(0.50, 0.75),
            door_h,
            half_d + 0.05,
        ),
        Vec3::new(0.025, 0.025, 0.03),
        0,
    );
    for side in [-1.0f32, 1.0] {
        let wx = side * half_w * rng.range(0.46, 0.70);
        let wy = wall_h * rng.range(0.50, 0.74);
        let ww = rng.range(0.065, 0.11);
        let wh = rng.range(0.06, 0.10);
        builder.add_block(Vec3::new(wx, wy, half_d + 0.012), Vec3::new(ww, wh, 0.022));
        builder.add_block(
            Vec3::new(wx, wy, half_d + 0.028),
            Vec3::new(ww * 0.76, wh * 0.74, 0.015),
        );
        builder.add_block(
            Vec3::new(wx, wy - wh - 0.012, half_d + 0.03),
            Vec3::new(ww * 1.18, 0.02, 0.04),
        );
    }
    if rng.unit() < 0.65 {
        builder.add_block(
            Vec3::new(
                rng.range(-0.32, 0.32) * half_w,
                wall_h + roof_h * rng.range(0.22, 0.44),
                rng.range(-0.18, 0.18) * half_d,
            ),
            Vec3::new(
                rng.range(0.055, 0.10),
                rng.range(0.06, 0.12),
                rng.range(0.055, 0.10),
            ),
        );
    }
}

pub(super) fn cabin(builder: &mut Builder, rng: &mut Rng) {
    let half_w = rng.range(0.30, 0.50);
    let half_d = rng.range(0.24, 0.40);
    let layers = 4 + (rng.unit() * 4.0) as usize;
    let log_r = rng.range(0.050, 0.075);
    let layer_h = log_r * rng.range(1.55, 1.90);
    let wall_top = layers as f32 * layer_h + log_r;
    for layer in 0..layers {
        let y = log_r + layer as f32 * layer_h;
        for sz in [-1.0f32, 1.0] {
            let overhang = rng.range(0.03, 0.14);
            let radius = log_r * rng.range(0.88, 1.10);
            builder.add_tube(
                &[
                    Vec3::new(-half_w - overhang, y, sz * half_d),
                    Vec3::new(half_w + overhang, y, sz * half_d),
                ],
                &[radius, radius * 0.94],
                6,
            );
        }
    }
    for layer in 0..layers {
        let y = log_r + (layer as f32 + 0.5) * layer_h;
        for sx in [-1.0f32, 1.0] {
            let overhang = rng.range(0.03, 0.14);
            let radius = log_r * rng.range(0.88, 1.10);
            builder.add_tube(
                &[
                    Vec3::new(sx * half_w, y, -half_d - overhang),
                    Vec3::new(sx * half_w, y, half_d + overhang),
                ],
                &[radius, radius * 0.94],
                6,
            );
        }
    }
    let roof_h = rng.range(0.26, 0.46);
    builder.add_gable(
        Vec3::new(0.0, wall_top - 0.02, 0.0),
        half_w * rng.range(1.08, 1.24),
        half_d * rng.range(1.12, 1.28),
        roof_h,
    );
    let door_w = rng.range(0.08, 0.15);
    let door_h = wall_top * rng.range(0.28, 0.44);
    let door_x = rng.range(-0.22, 0.22) * half_w;
    builder.add_block(
        Vec3::new(door_x, door_h, half_d + 0.06),
        Vec3::new(door_w, door_h, 0.03),
    );
    let win_x = (-door_x * rng.range(0.8, 1.6)).clamp(-half_w * 0.72, half_w * 0.72);
    builder.add_block(
        Vec3::new(win_x, wall_top * 0.58, half_d + 0.065),
        Vec3::new(rng.range(0.055, 0.095), rng.range(0.055, 0.085), 0.025),
    );
    builder.add_block(
        Vec3::new(
            half_w * rng.range(0.30, 0.62),
            wall_top + roof_h * rng.range(0.45, 0.68),
            -half_d * 0.3,
        ),
        Vec3::new(0.07, roof_h * 0.75, 0.07),
    );
}

pub(super) fn shed(builder: &mut Builder, rng: &mut Rng) {
    let half_w = rng.range(0.30, 0.48);
    let half_d = rng.range(0.24, 0.40);
    let wall_h = rng.range(0.38, 0.68);
    let drop = rng.range(0.06, 0.24);
    builder.add_block(
        Vec3::new(0.0, wall_h * 0.5, 0.0),
        Vec3::new(half_w, wall_h * 0.5, half_d),
    );
    let roof_len = half_w * 2.0 + rng.range(0.10, 0.28);
    let angle = drop.atan2(roof_len);
    builder.add_box(
        Vec3::new(0.0, wall_h + 0.03, 0.0),
        Vec3::new(
            roof_len * rng.range(0.50, 0.58),
            0.035,
            half_d * rng.range(1.08, 1.22),
        ),
        Quat::from_rotation_z(-angle),
    );
    let door_w = rng.range(0.075, 0.14);
    let door_h = wall_h * rng.range(0.28, 0.45);
    let door_x = rng.range(-0.30, 0.30) * half_w;
    builder.add_block(
        Vec3::new(door_x, door_h, half_d + 0.025),
        Vec3::new(door_w, door_h, 0.025),
    );
    let win_x = (-door_x * rng.range(0.8, 1.6)).clamp(-half_w * 0.72, half_w * 0.72);
    builder.add_block(
        Vec3::new(win_x, wall_h * 0.58, half_d + 0.022),
        Vec3::new(rng.range(0.055, 0.09), rng.range(0.05, 0.08), 0.022),
    );
    builder.add_ellipsoid(
        Vec3::new(door_x + door_w * 0.8, door_h, half_d + 0.06),
        Vec3::splat(rng.range(0.024, 0.036)),
        0,
    );
    let lean = rng.range(0.20, 0.50);
    builder.add_box(
        Vec3::new(
            half_w + rng.range(0.03, 0.12),
            wall_h * rng.range(0.38, 0.58),
            half_d * rng.range(0.05, 0.45),
        ),
        Vec3::new(
            rng.range(0.02, 0.035),
            wall_h * rng.range(0.45, 0.68),
            rng.range(0.05, 0.10),
        ),
        Quat::from_rotation_z(lean),
    );
}

pub(super) fn tower(builder: &mut Builder, rng: &mut Rng) {
    let base_r = rng.range(0.26, 0.42);
    let height = rng.range(0.84, 1.24);
    let top_r = base_r * rng.range(0.72, 0.94);
    let sides = 6 + (rng.unit() * 5.0) as usize;
    builder.add_tube(
        &[
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, height * 0.4, 0.0),
            Vec3::new(0.0, height * 0.8, 0.0),
            Vec3::new(0.0, height, 0.0),
        ],
        &[base_r * 1.18, base_r, (base_r + top_r) * 0.5, top_r],
        sides,
    );
    let crown_h = rng.range(0.08, 0.18);
    builder.add_tube(
        &[
            Vec3::new(0.0, height, 0.0),
            Vec3::new(0.0, height + crown_h, 0.0),
        ],
        &[top_r * 1.02, top_r * 1.22],
        sides,
    );
    let merlons = 4 + (rng.unit() * 5.0) as usize;
    for index in 0..merlons {
        let angle = index as f32 * TAU / merlons as f32;
        let r = top_r * 1.08;
        let mh = rng.range(0.06, 0.12);
        builder.add_box(
            Vec3::new(
                angle.cos() * r,
                height + crown_h + mh * 0.5,
                angle.sin() * r,
            ),
            Vec3::new(0.065, mh * 0.5, 0.065),
            Quat::from_rotation_y(-angle),
        );
    }
    builder.add_cone(
        Vec3::new(0.0, height + crown_h, 0.0),
        Vec3::new(0.0, height + crown_h + rng.range(0.10, 0.26), 0.0),
        top_r * rng.range(0.72, 0.95),
        sides as u32,
    );
    let door_h = rng.range(0.12, 0.24);
    builder.add_block(
        Vec3::new(0.0, door_h, base_r * 1.02),
        Vec3::new(rng.range(0.06, 0.10), door_h, rng.range(0.04, 0.07)),
    );
    builder.add_ellipsoid(
        Vec3::new(0.0, door_h * 2.0, base_r * 1.02),
        Vec3::new(0.085, 0.07, 0.055),
        0,
    );
    for index in 0..2 {
        let y = height * (0.42 + index as f32 * 0.24);
        let angle = if index == 0 { 0.0 } else { PI * 0.5 };
        builder.add_box(
            Vec3::new(angle.sin() * base_r * 0.95, y, angle.cos() * base_r * 0.95),
            Vec3::new(0.035, 0.065, 0.045),
            Quat::from_rotation_y(angle),
        );
    }
}

pub(super) fn shop(builder: &mut Builder, rng: &mut Rng) {
    let half_w = rng.range(0.38, 0.66);
    let half_d = rng.range(0.24, 0.44);
    let wall_h = rng.range(0.50, 0.88);
    builder.add_block(
        Vec3::new(0.0, wall_h * 0.5, 0.0),
        Vec3::new(half_w, wall_h * 0.5, half_d),
    );
    builder.add_block(
        Vec3::new(0.0, wall_h + 0.025, 0.0),
        Vec3::new(half_w * 1.04, 0.035, half_d * 1.05),
    );
    builder.add_block(
        Vec3::new(0.0, wall_h + 0.10, half_d * 0.98),
        Vec3::new(half_w * 1.05, 0.055, 0.035),
    );
    let win_w = half_w * rng.range(0.32, 0.52);
    let win_h = wall_h * rng.range(0.24, 0.40);
    let win_x = -half_w * rng.range(0.26, 0.46);
    let win_y = wall_h * rng.range(0.50, 0.62);
    builder.add_block(
        Vec3::new(win_x, win_y, half_d + 0.02),
        Vec3::new(win_w, win_h, 0.025),
    );
    builder.add_block(
        Vec3::new(win_x, win_y, half_d + 0.045),
        Vec3::new(win_w * 0.8, win_h * 0.75, 0.015),
    );
    let door_w = rng.range(0.08, 0.16);
    let door_h = wall_h * rng.range(0.30, 0.42);
    let door_x = half_w * rng.range(0.38, 0.62);
    builder.add_block(
        Vec3::new(door_x, door_h, half_d + 0.02),
        Vec3::new(door_w, door_h, 0.028),
    );
    let slats = 3 + (rng.unit() * 6.0) as usize;
    let awning_y = wall_h * rng.range(0.76, 0.92);
    let awning_drop = rng.range(0.06, 0.20);
    let tilt = Quat::from_rotation_x(rng.range(0.35, 0.75));
    for index in 0..slats {
        let t = (index as f32 + 0.5) / slats as f32;
        let x = (-half_w * 0.92) + 2.0 * half_w * 0.92 * t;
        let depth = half_d * rng.range(0.40, 0.75);
        builder.add_box(
            Vec3::new(x, awning_y - awning_drop * 0.5, half_d + depth * 0.86),
            Vec3::new(half_w * 0.92 / slats as f32 * 0.9, 0.03, depth * 1.1),
            tilt,
        );
    }
    builder.add_block(
        Vec3::new(0.0, wall_h + rng.range(0.14, 0.26), half_d * 0.80),
        Vec3::new(
            half_w * rng.range(0.42, 0.68),
            rng.range(0.065, 0.11),
            0.035,
        ),
    );
    builder.add_ellipsoid(
        Vec3::new(door_x + door_w, door_h, half_d + 0.06),
        Vec3::splat(0.032),
        0,
    );
}

pub(super) fn barn(builder: &mut Builder, rng: &mut Rng) {
    let half_w = rng.range(0.38, 0.66);
    let half_d = rng.range(0.28, 0.50);
    let wall_h = rng.range(0.46, 0.82);
    let roof_h = rng.range(0.26, 0.54);
    builder.add_block(
        Vec3::new(0.0, wall_h * 0.5, 0.0),
        Vec3::new(half_w, wall_h * 0.5, half_d),
    );
    builder.add_gable(
        Vec3::new(0.0, wall_h, 0.0),
        half_w * 1.10,
        half_d * 1.12,
        roof_h,
    );
    let door_h = wall_h * rng.range(0.52, 0.78);
    let door_w = half_w * rng.range(0.40, 0.72);
    for side in [-1.0f32, 1.0] {
        builder.add_block(
            Vec3::new(side * door_w * 0.5, door_h, half_d + 0.02),
            Vec3::new(door_w * 0.48, door_h, 0.028),
        );
        builder.add_box(
            Vec3::new(side * door_w * 0.5, door_h, half_d + 0.055),
            Vec3::new(0.025, door_h * 1.05, 0.015),
            Quat::from_rotation_z(side * rng.range(0.45, 0.85)),
        );
    }
    builder.add_block(
        Vec3::new(0.0, wall_h + roof_h * 0.34, half_d * 1.06),
        Vec3::new(rng.range(0.06, 0.11), rng.range(0.06, 0.11), 0.03),
    );
    let cupola_y = wall_h + roof_h;
    builder.add_block(
        Vec3::new(0.0, cupola_y + 0.06, 0.0),
        Vec3::new(rng.range(0.075, 0.13), 0.07, rng.range(0.075, 0.13)),
    );
    builder.add_gable(
        Vec3::new(0.0, cupola_y + 0.13, 0.0),
        0.13,
        0.13,
        rng.range(0.06, 0.16),
    );
    let lean_w = rng.range(0.10, 0.36);
    builder.add_block(
        Vec3::new(-half_w - lean_w * 0.5, wall_h * rng.range(0.28, 0.44), 0.0),
        Vec3::new(lean_w * 0.5, wall_h * 0.36, half_d * 0.78),
    );
    builder.add_box(
        Vec3::new(-half_w - lean_w * 0.5, wall_h * rng.range(0.66, 0.82), 0.0),
        Vec3::new(lean_w * 0.62, 0.03, half_d * rng.range(0.78, 0.94)),
        Quat::from_rotation_z(rng.range(0.16, 0.50)),
    );
    // A round hay bale beside the barn.
    let bale_r = rng.range(0.10, 0.20);
    builder.add_ellipsoid(
        Vec3::new(
            half_w + rng.range(0.08, 0.26),
            bale_r,
            half_d * rng.range(-0.20, 0.55),
        ),
        Vec3::new(
            bale_r,
            bale_r * rng.range(0.85, 1.15),
            bale_r * rng.range(1.0, 1.35),
        ),
        0,
    );
}
