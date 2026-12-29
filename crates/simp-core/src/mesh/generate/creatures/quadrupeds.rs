//! Quadruped and four-legged animal generators.

use glam::Vec3;

use super::super::{Builder, Rng};

pub(in crate::mesh::generate) fn quadruped(builder: &mut Builder, rng: &mut Rng) {
    let bulk = rng.range(0.84, 1.18);
    let body_len = rng.range(0.28, 0.42);
    let body_y = rng.range(0.48, 0.60) * bulk;
    let body_rx = rng.range(0.15, 0.21) * bulk;
    let body_ry = rng.range(0.14, 0.18) * bulk;
    builder.add_ellipsoid(
        Vec3::new(0.0, body_y, 0.0),
        Vec3::new(body_rx, body_ry, body_len),
        0,
    );
    let neck_rise = rng.range(0.10, 0.20) * bulk;
    let neck_top = Vec3::new(
        rng.range(-0.02, 0.02),
        body_y + body_ry + neck_rise,
        body_len * 0.72,
    );
    builder.add_tube(
        &[
            Vec3::new(0.0, body_y + body_ry * 0.35, body_len * 0.55),
            Vec3::new(0.0, body_y + body_ry + neck_rise * 0.45, body_len * 0.68),
            neck_top,
        ],
        &[0.075 * bulk, 0.06 * bulk, 0.05 * bulk],
        5,
    );
    let head_scale = rng.range(0.85, 1.20) * bulk;
    let head = neck_top + Vec3::new(0.0, 0.02 * head_scale, 0.06 * head_scale);
    builder.add_ellipsoid(head, Vec3::new(0.11, 0.10, 0.14) * head_scale, 0);
    let snout_len = rng.range(0.07, 0.11) * head_scale;
    let snout = head + Vec3::new(0.0, -0.04 * head_scale, 0.11 * head_scale + snout_len * 0.3);
    builder.add_ellipsoid(snout, Vec3::new(0.06, 0.05, snout_len) * head_scale, 0);
    let ear_len = rng.range(0.08, 0.18) * head_scale;
    let leg_r = rng.range(0.045, 0.065) * bulk;
    let stance_x = body_rx * rng.range(0.70, 0.88);
    for side in [-1.0, 1.0] {
        builder.add_cone(
            head + Vec3::new(side * 0.07, 0.06, -0.02) * head_scale,
            head + Vec3::new(
                side * (0.07 + rng.range(0.02, 0.06)) * head_scale,
                0.06 * head_scale + ear_len,
                -0.02 * head_scale + rng.range(-0.04, 0.01) * head_scale,
            ),
            0.035 * head_scale,
            5,
        );
        for front in [-1.0, 1.0] {
            let x = side * stance_x;
            let z = front * body_len * 0.62;
            let hip = Vec3::new(x, body_y - body_ry * 0.55, z);
            let foot_xz = [x, z + front * rng.range(-0.03, 0.03)];
            add_planted_animal_leg(
                builder,
                rng,
                hip,
                foot_xz,
                [leg_r, leg_r * 0.82, leg_r * 0.64],
                Vec3::new(0.055, 0.035, 0.08) * bulk,
                0.01,
            );
        }
    }
    let reach = builder.ellipsoid_extent();
    let tail_len = rng.range(0.18, 0.36);
    let tail_curl = rng.range(-0.18, 0.18);
    let tail_lift = rng.range(-0.06, 0.16);
    let tail_base = Vec3::new(0.0, body_y + 0.02, -body_len * reach * 0.92);
    let tail_end = tail_base + Vec3::new(tail_curl, tail_lift, -tail_len);
    let tail_mid = tail_base.lerp(tail_end, 0.5) + Vec3::new(0.0, rng.range(-0.05, 0.08), 0.0);
    builder.add_tube(
        &[tail_base, tail_mid, tail_end],
        &[0.04 * bulk, 0.03 * bulk, 0.015 * bulk],
        4,
    );
}

/// One leg from `hip` to a foot at `foot_xz`, lowered or raised so its actual
/// lowest point sits at `ground_y` whatever the leg thickness and paw size.
fn add_planted_animal_leg(
    builder: &mut Builder,
    rng: &mut Rng,
    hip: Vec3,
    foot_xz: [f32; 2],
    radii: [f32; 3],
    paw: Vec3,
    ground_y: f32,
) {
    let bend = rng.range(-0.025, 0.03);
    let [foot_x, foot_z] = foot_xz;
    let paw_drop = paw.y - radii[2] * 0.45;
    let foot_y = ground_y + radii[2].max(paw_drop);
    let foot = Vec3::new(foot_x, foot_y, foot_z);
    let knee = hip.lerp(foot, 0.5) + Vec3::new(0.0, 0.0, bend);
    let start = builder.position_count();
    builder.add_tube(&[hip, knee, foot], &radii, 5);
    builder.add_ellipsoid(foot + Vec3::new(0.0, radii[2] * 0.45, paw.z * 0.35), paw, 0);
    // Settle the real generated vertices, including the faceted paw mesh and
    // tilted foot ring, so every leg's lowest point lands on the same line.
    builder.settle_y_since(start, ground_y);
}

pub(in crate::mesh::generate) fn dog(builder: &mut Builder, rng: &mut Rng) {
    let bulk = rng.range(0.86, 1.18);
    let body_len = rng.range(0.25, 0.36) * bulk;
    let body_y = rng.range(0.46, 0.56) * bulk;
    let body_rx = rng.range(0.12, 0.18) * bulk;
    let body_ry = rng.range(0.11, 0.16) * bulk;
    builder.add_ellipsoid(
        Vec3::new(0.0, body_y, 0.0),
        Vec3::new(body_rx, body_ry, body_len),
        0,
    );
    let chest_z = body_len * 0.62;
    let neck_rise = rng.range(0.16, 0.28) * bulk;
    let neck_top = Vec3::new(
        rng.range(-0.015, 0.015),
        body_y + body_ry + neck_rise,
        chest_z + 0.04,
    );
    builder.add_tube(
        &[
            Vec3::new(0.0, body_y + body_ry * 0.25, chest_z - 0.04),
            Vec3::new(0.0, body_y + body_ry + neck_rise * 0.55, chest_z + 0.01),
            neck_top,
        ],
        &[0.08 * bulk, 0.07 * bulk, 0.058 * bulk],
        6,
    );
    let head_scale = rng.range(0.86, 1.18);
    let head = neck_top + Vec3::new(rng.range(-0.02, 0.02), 0.02 * head_scale, 0.06 * head_scale);
    builder.add_ellipsoid(head, Vec3::new(0.10, 0.095, 0.12) * head_scale, 0);
    let snout = head + Vec3::new(0.0, -0.035, 0.11) * head_scale;
    builder.add_ellipsoid(snout, Vec3::new(0.055, 0.05, 0.085) * head_scale, 0);
    let nose = snout + Vec3::new(0.0, 0.01, 0.075) * head_scale;
    builder.add_ellipsoid(nose, Vec3::splat(0.028 * head_scale), 0);
    builder.add_bare_spot(nose, 0.065 * head_scale);
    for side in [-1.0f32, 1.0] {
        // Floppy ears hang at the sides of the head.
        let droop = rng.range(0.07, 0.17) * head_scale;
        builder.add_diamond(
            head + Vec3::new(side * 0.105, -0.01, -0.03) * head_scale,
            Vec3::new(side * 0.35, -1.0, 0.05),
            Vec3::new(0.0, 0.0, 1.0),
            droop,
            0.055 * head_scale,
            0.018 * head_scale,
        );
        let eye = head + Vec3::new(side * 0.05, 0.035, 0.10) * head_scale;
        builder.add_ellipsoid(eye, Vec3::splat(0.021 * head_scale), 0);
        builder.add_bare_spot(eye, 0.055 * head_scale);
        for front in [-1.0f32, 1.0] {
            let x = side * body_rx * rng.range(0.66, 0.84);
            let z = front * body_len * 0.62;
            let hip = Vec3::new(x, body_y - body_ry * 0.42, z);
            let leg_r = rng.range(0.036, 0.062) * bulk;
            let foot_xz = [
                x + side * rng.range(0.0, 0.02),
                z + front * rng.range(-0.025, 0.025),
            ];
            add_planted_animal_leg(
                builder,
                rng,
                hip,
                foot_xz,
                [leg_r, leg_r * 0.82, leg_r * 0.64],
                Vec3::new(0.052, 0.032, 0.085) * bulk,
                0.04,
            );
        }
    }
    // Tail curves up and back.
    let reach = builder.ellipsoid_extent();
    let wag = rng.range(-0.20, 0.20) * bulk;
    let tail_len = rng.range(0.16, 0.32) * bulk;
    let tail_lift = rng.range(0.10, 0.26) * bulk;
    let tail_base = Vec3::new(0.0, body_y + body_ry * 0.35, -body_len * reach * 0.92);
    let tail_end = tail_base + Vec3::new(wag, tail_lift, -body_len * 0.18 - tail_len);
    let tail_mid =
        tail_base.lerp(tail_end, 0.5) + Vec3::new(wag * 0.3, rng.range(-0.02, 0.05), 0.0);
    builder.add_tube(
        &[tail_base, tail_mid, tail_end],
        &[0.04 * bulk, 0.03 * bulk, 0.015 * bulk],
        5,
    );
}

pub(in crate::mesh::generate) fn cat(builder: &mut Builder, rng: &mut Rng) {
    // Independent body length, width and height, with leg length setting the
    // clearance under the body.
    let body_len = rng.range(0.21, 0.36);
    let body_rx = rng.range(0.095, 0.155);
    let body_ry = rng.range(0.095, 0.15);
    let leg_len = rng.range(0.15, 0.30);
    let body_y = 0.045 + leg_len + body_ry * 0.45;
    builder.add_ellipsoid(
        Vec3::new(0.0, body_y, 0.0),
        Vec3::new(body_rx, body_ry, body_len),
        0,
    );
    // The head has its own size and three independent axes.
    let head_scale = rng.range(0.80, 1.28);
    let head_rx = 0.11 * head_scale * rng.range(0.82, 1.18);
    let head_ry = 0.10 * head_scale * rng.range(0.82, 1.18);
    let head_rz = 0.105 * head_scale * rng.range(0.82, 1.18);
    let head = Vec3::new(
        rng.range(-0.035, 0.035) * head_scale,
        body_y + body_ry * rng.range(0.55, 0.82) + head_ry * rng.range(0.58, 0.80),
        body_len * rng.range(0.78, 1.02) + head_rz * 0.12,
    );
    builder.add_ellipsoid(head, Vec3::new(head_rx, head_ry, head_rz), 0);
    let snout_rx = head_rx * rng.range(0.38, 0.55);
    let snout_ry = head_ry * rng.range(0.32, 0.46);
    let snout_rz = head_rz * rng.range(0.36, 0.55);
    let snout = head
        + Vec3::new(
            0.0,
            -head_ry * rng.range(0.28, 0.42),
            head_rz * 0.78 + snout_rz * 0.18,
        );
    builder.add_ellipsoid(snout, Vec3::new(snout_rx, snout_ry, snout_rz), 0);
    let nose = snout + Vec3::new(0.0, snout_ry * 0.30, snout_rz * 0.82);
    builder.add_ellipsoid(nose, Vec3::splat(0.018 * head_scale), 0);
    builder.add_bare_spot(nose, 0.05 * head_scale);
    let ear_base_r = head_rx * rng.range(0.32, 0.55);
    for side in [-1.0f32, 1.0] {
        let ear_h = head_ry * rng.range(0.75, 1.85);
        let ear_base = head + Vec3::new(side * head_rx * 0.58, head_ry * 0.62, -head_rz * 0.12);
        let ear_tip = head
            + Vec3::new(
                side * head_rx * rng.range(0.62, 0.92),
                head_ry * 0.62 + ear_h,
                -head_rz * rng.range(0.05, 0.22),
            );
        builder.add_cone(ear_base, ear_tip, ear_base_r, 5);
        let eye = head + Vec3::new(side * head_rx * 0.44, head_ry * 0.20, head_rz * 0.86);
        builder.add_ellipsoid(eye, Vec3::splat(0.021 * head_scale), 0);
        builder.add_bare_spot(eye, 0.055 * head_scale);
        // Each leg gets its own thickness, stance and paw.
        let leg_r_base = rng.range(0.032, 0.052);
        for front in [-1.0f32, 1.0] {
            let x = side * body_rx * rng.range(0.50, 0.70);
            let z = front * body_len * rng.range(0.40, 0.55);
            let hip = Vec3::new(x, body_y - body_ry * rng.range(0.25, 0.40), z);
            let leg_r = leg_r_base * rng.range(0.78, 1.22);
            let radii = [
                leg_r,
                leg_r * rng.range(0.76, 0.88),
                leg_r * rng.range(0.58, 0.70),
            ];
            let paw = Vec3::new(
                leg_r * rng.range(0.85, 1.15),
                rng.range(0.020, 0.036),
                leg_r * rng.range(1.20, 1.65),
            );
            let foot_xz = [
                x + side * rng.range(-0.01, 0.02),
                z + front * rng.range(-0.03, 0.03),
            ];
            add_planted_animal_leg(builder, rng, hip, foot_xz, radii, paw, 0.045);
        }
    }
    // Upright curling tail: height, thickness and back reach follow the seed.
    let reach = builder.ellipsoid_extent();
    let tail_h = rng.range(0.26, 0.62);
    let tail_back = rng.range(0.07, 0.20);
    let tail_r = rng.range(0.022, 0.042);
    let curl = rng.range(-1.2, 1.2);
    builder.add_tube(
        &[
            Vec3::new(0.0, body_y + body_ry * 0.15, -body_len * reach * 0.92),
            Vec3::new(
                curl * tail_h * 0.10,
                body_y + tail_h * 0.33,
                -body_len - tail_back,
            ),
            Vec3::new(
                curl * tail_h * 0.25,
                body_y + tail_h * 0.76,
                -body_len - tail_back * 0.92,
            ),
            Vec3::new(
                curl * tail_h * 0.40,
                body_y + tail_h,
                -body_len - tail_back * 0.08,
            ),
        ],
        &[tail_r, tail_r * 0.88, tail_r * 0.75, tail_r * 0.42],
        5,
    );
}

pub(in crate::mesh::generate) fn bear(builder: &mut Builder, rng: &mut Rng) {
    // Independent body length, width and height, with leg length setting the
    // clearance under the body and bulk driving limb thickness.
    let bulk = rng.range(0.84, 1.22);
    let body_len = rng.range(0.27, 0.46);
    let body_rx = rng.range(0.17, 0.30);
    let body_ry = rng.range(0.17, 0.29);
    let leg_len = rng.range(0.16, 0.34);
    let body_y = 0.06 + leg_len + body_ry * 0.45;
    builder.add_ellipsoid(
        Vec3::new(0.0, body_y, 0.0),
        Vec3::new(body_rx, body_ry, body_len),
        0,
    );
    // Shoulder hump: size and position vary with the seed.
    let hump_rx = body_rx * rng.range(0.72, 0.94);
    let hump_ry = body_ry * rng.range(0.48, 0.72);
    let hump_rz = body_len * rng.range(0.48, 0.68);
    builder.add_ellipsoid(
        Vec3::new(
            rng.range(-0.02, 0.02) * bulk,
            body_y + body_ry * rng.range(0.30, 0.58),
            body_len * rng.range(0.20, 0.42),
        ),
        Vec3::new(hump_rx, hump_ry, hump_rz),
        0,
    );
    // Head size and three axes vary separately from the body.
    let head_scale = rng.range(0.76, 1.30);
    let head_rx = 0.14 * head_scale * rng.range(0.84, 1.16);
    let head_ry = 0.13 * head_scale * rng.range(0.84, 1.16);
    let head_rz = 0.15 * head_scale * rng.range(0.84, 1.16);
    let head = Vec3::new(
        rng.range(-0.04, 0.04) * bulk,
        body_y + body_ry * rng.range(0.55, 0.82) + head_ry * rng.range(0.56, 0.78),
        body_len * rng.range(0.72, 0.96) + head_rz * 0.14,
    );
    builder.add_ellipsoid(head, Vec3::new(head_rx, head_ry, head_rz), 0);
    let snout_rx = head_rx * rng.range(0.42, 0.64);
    let snout_ry = head_ry * rng.range(0.36, 0.52);
    let snout_rz = head_rz * rng.range(0.40, 0.66);
    let snout = head
        + Vec3::new(
            0.0,
            -head_ry * rng.range(0.30, 0.46),
            head_rz * 0.78 + snout_rz * 0.20,
        );
    builder.add_ellipsoid(snout, Vec3::new(snout_rx, snout_ry, snout_rz), 0);
    let nose = snout
        + Vec3::new(
            0.0,
            snout_ry * rng.range(0.24, 0.40),
            snout_rz * rng.range(0.72, 0.92),
        );
    let nose_r = 0.032 * head_scale;
    builder.add_ellipsoid(nose, Vec3::splat(nose_r), 0);
    builder.add_bare_spot(nose, 0.07 * head_scale);
    let ear_r = 0.050 * head_scale * rng.range(0.75, 1.30);
    for side in [-1.0f32, 1.0] {
        builder.add_ellipsoid(
            head + Vec3::new(side * head_rx * 0.72, head_ry * 0.85, -head_rz * 0.12),
            Vec3::new(
                ear_r,
                ear_r * rng.range(0.90, 1.15),
                ear_r * rng.range(0.62, 0.92),
            ),
            0,
        );
        let eye = head + Vec3::new(side * head_rx * 0.43, head_ry * 0.27, head_rz * 0.86);
        builder.add_ellipsoid(eye, Vec3::splat(0.022 * head_scale), 0);
        builder.add_bare_spot(eye, 0.058 * head_scale);
        for front in [-1.0f32, 1.0] {
            let x = side * body_rx * rng.range(0.55, 0.75);
            let z = front * body_len * rng.range(0.35, 0.52);
            let hip = Vec3::new(x, body_y - body_ry * rng.range(0.25, 0.40), z);
            let leg_r = 0.082 * bulk * rng.range(0.62, 1.28);
            let radii = [
                leg_r,
                leg_r * rng.range(0.82, 0.92),
                leg_r * rng.range(0.66, 0.78),
            ];
            let paw = Vec3::new(
                leg_r * rng.range(0.82, 1.15),
                rng.range(0.032, 0.052) * bulk,
                leg_r * rng.range(1.05, 1.55),
            );
            let foot_xz = [
                x + side * rng.range(0.0, 0.04),
                z + front * rng.range(-0.035, 0.035),
            ];
            add_planted_animal_leg(builder, rng, hip, foot_xz, radii, paw, 0.06);
        }
    }
    // Small tail: anchored inside the rear of the body and sticking out.
    let reach = builder.ellipsoid_extent();
    let tail_r = rng.range(0.035, 0.075) * bulk;
    let tail_rz = tail_r * rng.range(0.85, 1.25);
    let tail_z = -body_len * reach + tail_rz * reach * rng.range(-0.20, 0.40);
    builder.add_ellipsoid(
        Vec3::new(0.0, body_y - body_ry * rng.range(0.0, 0.20), tail_z),
        Vec3::new(tail_r, tail_r * rng.range(0.85, 1.15), tail_rz),
        0,
    );
}

pub(in crate::mesh::generate) fn fox(builder: &mut Builder, rng: &mut Rng) {
    let bulk = rng.range(0.86, 1.18);
    let body_len = rng.range(0.21, 0.32) * bulk;
    let body_y = rng.range(0.40, 0.50) * bulk;
    let body_rx = rng.range(0.095, 0.14) * bulk;
    let body_ry = rng.range(0.09, 0.13) * bulk;
    builder.add_ellipsoid(
        Vec3::new(0.0, body_y, 0.0),
        Vec3::new(body_rx, body_ry, body_len),
        0,
    );
    let head_scale = rng.range(0.86, 1.18) * bulk;
    let head = Vec3::new(
        rng.range(-0.015, 0.015),
        body_y + body_ry * 0.85 + 0.12 * head_scale,
        body_len * 0.82 + 0.04,
    );
    builder.add_ellipsoid(head, Vec3::new(0.095, 0.085, 0.10) * head_scale, 0);
    // Long pointed snout.
    let snout_len = rng.range(0.14, 0.28) * head_scale;
    let snout_tip = head + Vec3::new(0.0, -0.03 * head_scale, 0.06 * head_scale + snout_len);
    builder.add_tube(
        &[
            head + Vec3::new(0.0, -0.025 * head_scale, 0.06 * head_scale),
            snout_tip,
        ],
        &[0.062 * head_scale, 0.018 * head_scale],
        6,
    );
    let nose = snout_tip + Vec3::new(0.0, 0.0, 0.01 * head_scale);
    builder.add_ellipsoid(nose, Vec3::splat(0.022 * head_scale), 0);
    builder.add_bare_spot(nose, 0.05 * head_scale);
    let ear_h = rng.range(0.10, 0.26) * head_scale;
    for side in [-1.0f32, 1.0] {
        let ear_base = head + Vec3::new(side * 0.055, 0.06, -0.01) * head_scale;
        builder.add_cone(
            ear_base,
            ear_base
                + Vec3::new(
                    side * rng.range(0.01, 0.04) * head_scale,
                    ear_h,
                    rng.range(-0.02, 0.01) * head_scale,
                ),
            0.048 * head_scale,
            5,
        );
        let eye = head + Vec3::new(side * 0.05, 0.02, 0.085) * head_scale;
        builder.add_ellipsoid(eye, Vec3::splat(0.018 * head_scale), 0);
        builder.add_bare_spot(eye, 0.05 * head_scale);
        for front in [-1.0f32, 1.0] {
            let x = side * body_rx * 0.62;
            let z = front * body_len * 0.60;
            let hip = Vec3::new(x, body_y - body_ry * 0.45, z);
            let leg_r = rng.range(0.032, 0.045) * bulk;
            let foot_xz = [
                x + side * rng.range(0.0, 0.015),
                z + front * rng.range(-0.03, 0.03),
            ];
            add_planted_animal_leg(
                builder,
                rng,
                hip,
                foot_xz,
                [leg_r, leg_r * 0.82, leg_r * 0.62],
                Vec3::new(0.038, 0.024, 0.06) * bulk,
                0.04,
            );
        }
    }
    // Big bushy tail sweeping behind.
    let reach = builder.ellipsoid_extent();
    let sweep = rng.range(-0.18, 0.18) * bulk;
    let tail_len = rng.range(0.24, 0.46) * bulk;
    let puff = rng.range(0.06, 0.12) * bulk;
    let drop = rng.range(0.02, 0.14) * bulk;
    builder.add_tube(
        &[
            Vec3::new(0.0, body_y + 0.02, -body_len * reach * 0.92),
            Vec3::new(sweep * 0.4, body_y + 0.04, -body_len - tail_len * 0.32),
            Vec3::new(sweep, body_y - drop * 0.3, -body_len - tail_len * 0.68),
            Vec3::new(sweep * 1.2, body_y - drop, -body_len - tail_len),
        ],
        &[0.045 * bulk, puff, puff * 0.82, 0.016 * bulk],
        6,
    );
}

pub(in crate::mesh::generate) fn koala(builder: &mut Builder, rng: &mut Rng) {
    let bulk = rng.range(0.78, 1.26);
    let body_rx = rng.range(0.17, 0.24) * bulk;
    let body_ry = rng.range(0.18, 0.25) * bulk;
    let body_rz = rng.range(0.18, 0.25) * bulk;
    let body_y = 0.40 * bulk + body_ry * 0.30;
    builder.add_ellipsoid(
        Vec3::new(0.0, body_y, 0.0),
        Vec3::new(body_rx, body_ry, body_rz),
        0,
    );
    let head_scale = rng.range(0.82, 1.22) * bulk;
    let head = Vec3::new(
        rng.range(-0.03, 0.03) * bulk,
        body_y + body_ry * rng.range(0.85, 1.05) + 0.10 * head_scale,
        body_rz * rng.range(0.45, 0.72),
    );
    builder.add_ellipsoid(head, Vec3::new(0.165, 0.155, 0.155) * head_scale, 0);
    // Big round fluffy ears.
    let ear_r = rng.range(0.060, 0.140) * head_scale;
    for side in [-1.0f32, 1.0] {
        builder.add_ellipsoid(
            head + Vec3::new(side * 0.17, 0.10, -0.03) * head_scale,
            Vec3::new(ear_r, ear_r * 1.05, rng.range(0.04, 0.065) * head_scale),
            0,
        );
        let eye_off = Vec3::new(side * 0.065, 0.02, 0.14) * head_scale;
        builder.add_ellipsoid(head + eye_off, Vec3::splat(0.02 * head_scale), 0);
        builder.add_bare_spot(head + eye_off, 0.055 * head_scale);
        // Arms hugging forward.
        let arm_reach = rng.range(0.08, 0.36) * bulk;
        builder.add_tube(
            &[
                Vec3::new(side * body_rx * 0.82, body_y + 0.04 * bulk, body_rz * 0.55),
                Vec3::new(
                    side * (body_rx * 0.86 + rng.range(-0.02, 0.02)),
                    body_y - 0.10 * bulk,
                    body_rz * 0.80,
                ),
                Vec3::new(
                    side * body_rx * 0.62,
                    body_y - 0.15 * bulk,
                    body_rz * 0.72 + arm_reach * 0.5,
                ),
            ],
            &[0.06 * bulk, 0.052 * bulk, 0.045 * bulk],
            5,
        );
        // Back feet planted on the ground.
        let foot_x = side * body_rx * 0.68;
        builder.add_ellipsoid(
            Vec3::new(foot_x, 0.06 * bulk, 0.03 * bulk),
            Vec3::new(0.075, 0.06, 0.13) * bulk,
            0,
        );
        builder.add_tube(
            &[
                Vec3::new(side * body_rx * 0.65, body_y - body_ry * 0.55, -0.06 * bulk),
                Vec3::new(foot_x, 0.12 * bulk, 0.0),
            ],
            &[0.075 * bulk, 0.06 * bulk],
            5,
        );
    }
    // Large oval nose.
    let nose_off = Vec3::new(0.0, -0.035, 0.155) * head_scale;
    builder.add_ellipsoid(
        head + nose_off,
        Vec3::new(0.05, 0.068, 0.045) * head_scale,
        0,
    );
    builder.add_bare_spot(head + nose_off, 0.095 * head_scale);
}

pub(in crate::mesh::generate) fn capybara(builder: &mut Builder, rng: &mut Rng) {
    let bulk = rng.range(0.84, 1.18);
    let body_len = rng.range(0.30, 0.44) * bulk;
    let body_y = rng.range(0.38, 0.48) * bulk;
    let body_rx = rng.range(0.18, 0.25) * bulk;
    let body_ry = rng.range(0.17, 0.24) * bulk;
    builder.add_ellipsoid(
        Vec3::new(0.0, body_y, 0.0),
        Vec3::new(body_rx, body_ry, body_len),
        0,
    );
    // Big blunt rectangular head.
    let head_scale = rng.range(0.86, 1.18) * bulk;
    let head = Vec3::new(
        rng.range(-0.015, 0.015) * bulk,
        body_y + body_ry * 0.82 + 0.06 * head_scale,
        body_len * 0.82 + 0.05 * head_scale,
    );
    builder.add_ellipsoid(head, Vec3::new(0.13, 0.14, 0.16) * head_scale, 0);
    let snout = head + Vec3::new(0.0, -0.06, 0.15) * head_scale;
    builder.add_ellipsoid(snout, Vec3::new(0.105, 0.10, 0.09) * head_scale, 0);
    let nose = head + Vec3::new(0.0, -0.02, 0.225) * head_scale;
    builder.add_ellipsoid(nose, Vec3::new(0.055, 0.045, 0.035) * head_scale, 0);
    builder.add_bare_spot(nose, 0.09 * head_scale);
    for side in [-1.0f32, 1.0] {
        builder.add_ellipsoid(
            head + Vec3::new(side * 0.09, 0.115, -0.05) * head_scale,
            Vec3::new(0.035, 0.032, 0.03) * head_scale,
            0,
        );
        let eye = head + Vec3::new(side * 0.085, 0.015, 0.125) * head_scale;
        builder.add_ellipsoid(eye, Vec3::splat(0.02 * head_scale), 0);
        builder.add_bare_spot(eye, 0.055 * head_scale);
        for front in [-1.0f32, 1.0] {
            let x = side * body_rx * rng.range(0.56, 0.72);
            let z = front * body_len * 0.56;
            let hip = Vec3::new(x, body_y - body_ry * 0.72, z);
            let foot_xz = [x, z + front * rng.range(-0.02, 0.03)];
            let leg_r = rng.range(0.046, 0.066) * bulk;
            add_planted_animal_leg(
                builder,
                rng,
                hip,
                foot_xz,
                [leg_r, leg_r * 0.86, leg_r * 0.76],
                Vec3::new(0.058, 0.032, 0.08) * bulk,
                0.04,
            );
        }
    }
    let reach = builder.ellipsoid_extent();
    let tail_rz = 0.04 * bulk;
    let tail_z = -body_len * reach + tail_rz * reach * 0.10;
    builder.add_ellipsoid(
        Vec3::new(0.0, body_y + 0.01, tail_z),
        Vec3::new(0.045 * bulk, 0.04 * bulk, tail_rz),
        0,
    );
}
