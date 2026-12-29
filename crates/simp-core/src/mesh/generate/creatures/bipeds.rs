//! Biped generators: generic biped, human, woman, sasquatch and alien.

use std::f32::consts::PI;

use glam::Vec3;

use super::super::{Builder, Rng};

pub(in crate::mesh::generate) fn biped(builder: &mut Builder, rng: &mut Rng) {
    let bulk = rng.range(0.86, 1.18);
    let torso_ry = rng.range(0.18, 0.25) * bulk;
    let torso_rx = rng.range(0.13, 0.19) * bulk;
    let torso_rz = rng.range(0.10, 0.14) * bulk;
    let leg_len = rng.range(0.30, 0.42) * bulk;
    let torso_y = 0.05 + leg_len + torso_ry * 0.80;
    builder.add_ellipsoid(
        Vec3::new(0.0, torso_y, 0.0),
        Vec3::new(torso_rx, torso_ry, torso_rz),
        0,
    );
    let head_scale = rng.range(0.88, 1.16) * bulk;
    let neck_len = rng.range(0.04, 0.10) * bulk;
    let head = Vec3::new(
        rng.range(-0.015, 0.015) * bulk,
        torso_y + torso_ry + neck_len + 0.11 * head_scale,
        rng.range(0.0, 0.035),
    );
    builder.add_ellipsoid(head, Vec3::new(0.12, 0.13, 0.12) * head_scale, 0);
    builder.add_tube(
        &[
            Vec3::new(0.0, torso_y + torso_ry * 0.70, 0.0),
            head - Vec3::new(0.0, 0.10 * head_scale, 0.0),
        ],
        &[0.055 * bulk, 0.05 * bulk],
        5,
    );
    let arm_len = rng.range(0.24, 0.42) * bulk;
    let arm_swing = rng.range(-0.06, 0.10);
    let leg_swing = rng.range(-0.025, 0.025);
    for side in [-1.0, 1.0] {
        let shoulder = Vec3::new(side * torso_rx * 0.85, torso_y + torso_ry * 0.55, 0.0);
        let elbow = Vec3::new(
            side * (torso_rx + arm_len * 0.38 + rng.range(-0.02, 0.02)),
            torso_y + torso_ry * 0.55 - arm_len * 0.42,
            arm_swing + rng.range(-0.02, 0.02),
        );
        let hand = Vec3::new(
            side * (torso_rx + arm_len * 0.55 + rng.range(-0.03, 0.03)),
            torso_y + torso_ry * 0.55 - arm_len,
            arm_swing * 1.5 + rng.range(-0.03, 0.03),
        );
        builder.add_tube(
            &[shoulder, elbow, hand],
            &[0.045 * bulk, 0.038 * bulk, 0.028 * bulk],
            5,
        );
        let hip = Vec3::new(side * torso_rx * 0.58, torso_y - torso_ry * 0.72, 0.0);
        let knee = Vec3::new(
            side * (torso_rx * 0.62 + rng.range(-0.015, 0.015)),
            0.05 + leg_len * 0.48,
            leg_swing + 0.03,
        );
        let ankle = Vec3::new(side * torso_rx * 0.62, 0.05, 0.02 + leg_swing);
        builder.add_tube(
            &[hip, knee, ankle],
            &[0.055 * bulk, 0.045 * bulk, 0.035 * bulk],
            5,
        );
        builder.add_ellipsoid(
            Vec3::new(side * torso_rx * 0.62, 0.035, 0.06 + leg_swing),
            Vec3::new(0.055, 0.035, 0.09) * bulk,
            0,
        );
        let eye_off = Vec3::new(side * 0.05, 0.02, 0.10) * head_scale;
        builder.add_ellipsoid(head + eye_off, Vec3::splat(0.025 * head_scale), 0);
        builder.add_bare_spot(head + eye_off, 0.055 * head_scale);
    }
    let tail_len = rng.range(0.26, 0.48) * bulk;
    let tail_curl = rng.range(-0.22, 0.22);
    let tail_drop = rng.range(0.10, 0.26) * bulk;
    let tail_base = Vec3::new(0.0, torso_y - torso_ry * 0.25, -torso_rz * 0.75);
    builder.add_tube(
        &[
            tail_base,
            Vec3::new(
                tail_curl * 0.7,
                tail_base.y - tail_drop * 0.55,
                tail_base.z - tail_len * 0.55,
            ),
            Vec3::new(
                tail_curl * 1.8,
                tail_base.y - tail_drop,
                tail_base.z - tail_len,
            ),
        ],
        &[0.04 * bulk, 0.03 * bulk, 0.015 * bulk],
        4,
    );
}

pub(in crate::mesh::generate) fn biped_man(builder: &mut Builder, rng: &mut Rng) {
    let shoulder = rng.range(0.15, 0.24);
    let torso_ry = rng.range(0.20, 0.29);
    let torso_y = rng.range(0.52, 0.64);
    let torso_d = rng.range(0.10, 0.15);
    let head_scale = rng.range(0.88, 1.15);
    let head_y = torso_y + torso_ry + rng.range(0.08, 0.17);
    builder.add_ellipsoid(
        Vec3::new(0.0, torso_y, 0.0),
        Vec3::new(shoulder, torso_ry, torso_d),
        0,
    );
    builder.add_ellipsoid(
        Vec3::new(0.0, torso_y + torso_ry * 0.62, 0.0),
        Vec3::new(
            shoulder * rng.range(1.02, 1.14),
            torso_ry * 0.52,
            torso_d * 0.92,
        ),
        0,
    );
    builder.add_tube(
        &[
            Vec3::new(0.0, torso_y + torso_ry * 0.72, 0.0),
            Vec3::new(0.0, head_y - 0.07 * head_scale, 0.0),
        ],
        &[0.062 * head_scale, 0.055 * head_scale],
        6,
    );
    builder.add_ellipsoid(
        Vec3::new(0.0, head_y, 0.02),
        Vec3::new(0.11, 0.13, 0.115) * head_scale,
        0,
    );
    // Short hair cap.
    builder.add_ellipsoid(
        Vec3::new(0.0, head_y + 0.055 * head_scale, -0.005),
        Vec3::new(0.117, rng.range(0.085, 0.105), 0.12) * head_scale,
        0,
    );
    builder.add_ellipsoid(
        Vec3::new(0.0, head_y - 0.005 * head_scale, 0.135 * head_scale),
        Vec3::new(0.028, 0.04, 0.035) * head_scale,
        0,
    );
    for side in [-1.0f32, 1.0] {
        builder.add_ellipsoid(
            Vec3::new(
                side * 0.112 * head_scale,
                head_y - 0.01 * head_scale,
                0.015 * head_scale,
            ),
            Vec3::new(0.022, 0.038, 0.03) * head_scale,
            0,
        );
        builder.add_ellipsoid(
            Vec3::new(
                side * 0.042 * head_scale,
                head_y + 0.02 * head_scale,
                0.112 * head_scale,
            ),
            Vec3::splat(0.02 * head_scale),
            0,
        );
    }
    if rng.unit() < 0.55 {
        builder.add_ellipsoid(
            Vec3::new(0.0, head_y - 0.09 * head_scale, 0.055 * head_scale),
            Vec3::new(0.085, rng.range(0.055, 0.08), 0.075) * head_scale,
            0,
        );
    }
    let arm_len = rng.range(0.24, 0.42);
    let shoulder_y = torso_y + torso_ry * 0.68;
    for side in [-1.0f32, 1.0] {
        let arm_out = rng.range(0.0, 0.05);
        let shoulder_point = Vec3::new(side * shoulder * 0.94, shoulder_y, 0.0);
        let elbow = Vec3::new(
            side * (shoulder + arm_len * 0.28 + arm_out),
            shoulder_y - arm_len * 0.50,
            0.02 + rng.range(-0.03, 0.03),
        );
        let hand = Vec3::new(
            side * (shoulder + arm_len * 0.36 + arm_out),
            shoulder_y - arm_len,
            0.06 + rng.range(-0.04, 0.04),
        );
        builder.add_tube(&[shoulder_point, elbow, hand], &[0.052, 0.044, 0.034], 6);
        builder.add_ellipsoid(hand, Vec3::new(0.045, 0.055, 0.045), 0);
        let hip = Vec3::new(side * 0.085, torso_y - torso_ry * 0.72, 0.0);
        let knee = Vec3::new(side * rng.range(0.082, 0.108), rng.range(0.18, 0.24), 0.025);
        let ankle = Vec3::new(side * 0.095, 0.055, 0.01);
        builder.add_tube(&[hip, knee, ankle], &[0.062, 0.05, 0.038], 6);
        builder.add_ellipsoid(
            Vec3::new(side * 0.095, 0.04, 0.06),
            Vec3::new(0.058, 0.04, 0.10),
            0,
        );
    }
}

pub(in crate::mesh::generate) fn biped_woman(builder: &mut Builder, rng: &mut Rng) {
    let hs = rng.range(0.86, 1.14);
    let gs = rng.range(0.84, 1.22);
    let head_y = rng.range(0.88, 0.97) * hs;
    let head_scale = rng.range(0.90, 1.14);
    let hair_len = rng.range(0.18, 0.44) * hs;
    let hair_w = rng.range(0.82, 1.18) * head_scale;
    builder.add_ellipsoid(
        Vec3::new(0.0, 0.58 * hs, 0.0),
        Vec3::new(0.145 * gs, 0.21 * hs, 0.115 * gs),
        0,
    );
    builder.add_ellipsoid(
        Vec3::new(0.0, 0.42 * hs, 0.0),
        Vec3::new(0.165 * gs, 0.13 * hs, 0.12 * gs),
        0,
    );
    builder.add_ellipsoid(
        Vec3::new(0.0, 0.74 * hs, 0.0),
        Vec3::new(0.155 * gs, 0.10 * hs, 0.105 * gs),
        0,
    );
    builder.add_tube(
        &[
            Vec3::new(0.0, head_y - 0.17 * hs, 0.0),
            Vec3::new(0.0, head_y - 0.07 * hs, 0.0),
        ],
        &[0.05 * gs, 0.045 * gs],
        6,
    );
    builder.add_ellipsoid(
        Vec3::new(0.0, head_y, 0.02 * gs),
        Vec3::new(0.105, 0.125, 0.11) * head_scale,
        0,
    );
    // Long hair: a cap plus a fall down the back.
    builder.add_ellipsoid(
        Vec3::new(0.0, head_y + 0.04 * head_scale, -0.02 * head_scale),
        Vec3::new(0.115, 0.12, 0.12) * head_scale,
        0,
    );
    let hair_sway = rng.range(-0.06, 0.06) * hs;
    builder.add_tube(
        &[
            Vec3::new(0.0, head_y + 0.02 * head_scale, -0.10 * head_scale),
            Vec3::new(hair_sway, head_y - hair_len * 0.5, -0.135 * head_scale),
            Vec3::new(hair_sway * 1.4, head_y - hair_len, -0.11 * head_scale),
        ],
        &[0.105 * hair_w, 0.095 * hair_w, 0.055 * hair_w],
        7,
    );
    builder.add_ellipsoid(
        Vec3::new(0.0, head_y - 0.01 * head_scale, 0.125 * head_scale),
        Vec3::new(0.022, 0.032, 0.03) * head_scale,
        0,
    );
    for side in [-1.0f32, 1.0] {
        builder.add_ellipsoid(
            Vec3::new(
                side * 0.04 * head_scale,
                head_y + 0.015 * head_scale,
                0.107 * head_scale,
            ),
            Vec3::splat(0.019 * head_scale),
            0,
        );
    }
    // Flared skirt from the waist to above the knees.
    let hem_y = rng.range(0.17, 0.29) * hs;
    let mid_y = (hem_y + 0.12 * hs).max(0.34 * hs);
    let skirt_bottom = rng.range(0.18, 0.36) * gs;
    builder.add_tube(
        &[
            Vec3::new(0.0, hem_y, 0.0),
            Vec3::new(0.0, mid_y, 0.0),
            Vec3::new(0.0, 0.48 * hs, 0.0),
        ],
        &[skirt_bottom, 0.20 * gs, 0.145 * gs],
        9,
    );
    let arm_len = rng.range(0.24, 0.46) * hs;
    for side in [-1.0f32, 1.0] {
        let swing = rng.range(-0.06, 0.09) * gs;
        let shoulder_y = 0.76 * hs;
        let shoulder = Vec3::new(side * 0.14 * gs, shoulder_y, 0.0);
        let elbow = Vec3::new(
            side * (0.21 * gs + swing),
            shoulder_y - arm_len * 0.52,
            0.02 * gs + rng.range(-0.02, 0.02),
        );
        let hand = Vec3::new(
            side * (0.25 * gs + swing * 1.2),
            shoulder_y - arm_len,
            0.05 * gs + rng.range(-0.03, 0.03),
        );
        builder.add_tube(
            &[shoulder, elbow, hand],
            &[0.042 * gs, 0.036 * gs, 0.028 * gs],
            6,
        );
        builder.add_ellipsoid(hand, Vec3::new(0.038, 0.048, 0.038) * gs, 0);
        let hip = Vec3::new(side * 0.075 * gs, 0.32 * hs, 0.0);
        let knee = Vec3::new(side * rng.range(0.07, 0.095) * gs, 0.19 * hs, 0.02 * gs);
        let ankle = Vec3::new(side * 0.082 * gs, 0.055 * hs, 0.01 * gs);
        builder.add_tube(&[hip, knee, ankle], &[0.05 * gs, 0.042 * gs, 0.03 * gs], 6);
        builder.add_ellipsoid(
            Vec3::new(side * 0.082 * gs, 0.04 * hs, 0.055 * gs),
            Vec3::new(0.05, 0.038, 0.09) * gs,
            0,
        );
    }
}

pub(in crate::mesh::generate) fn biped_sasquatch(builder: &mut Builder, rng: &mut Rng) {
    let scale = rng.range(0.88, 1.12);
    let torso_y = 0.60 * scale;
    let head_y = 0.98 * scale;
    builder.add_ellipsoid(
        Vec3::new(0.0, torso_y, 0.0),
        Vec3::new(
            rng.range(0.21, 0.27),
            rng.range(0.24, 0.30),
            rng.range(0.15, 0.19),
        ),
        0,
    );
    let upper_center = Vec3::new(0.0, torso_y + 0.20, -0.03);
    let upper_radii = Vec3::new(0.27, 0.15, 0.19);
    builder.add_ellipsoid(upper_center, upper_radii, 0);
    // Head with heavy brow and muzzle.
    builder.add_ellipsoid(
        Vec3::new(0.0, head_y, 0.07),
        Vec3::new(0.125, 0.135, 0.13),
        0,
    );
    builder.add_ellipsoid(
        Vec3::new(0.0, head_y + 0.04, 0.17),
        Vec3::new(0.115, 0.045, 0.05),
        0,
    );
    builder.add_ellipsoid(
        Vec3::new(0.0, head_y - 0.045, 0.175),
        Vec3::new(0.085, 0.055, 0.06),
        0,
    );
    builder.add_bare_spot(Vec3::new(0.0, head_y - 0.045, 0.175), 0.075);
    for side in [-1.0f32, 1.0] {
        builder.add_ellipsoid(
            Vec3::new(side * 0.045, head_y + 0.01, 0.185),
            Vec3::splat(0.02),
            0,
        );
        builder.add_bare_spot(Vec3::new(side * 0.045, head_y + 0.01, 0.185), 0.055);
    }
    let arm_len = rng.range(0.0, 0.16);
    let shoulder_w = rng.range(0.19, 0.25);
    for side in [-1.0f32, 1.0] {
        let shoulder = Vec3::new(side * shoulder_w, torso_y + 0.20, 0.0);
        let elbow = Vec3::new(
            side * (shoulder_w + rng.range(0.07, 0.14)),
            torso_y - 0.08,
            0.04,
        );
        let hand = Vec3::new(
            side * (shoulder_w + rng.range(0.05, 0.16)),
            torso_y - 0.34 - arm_len,
            0.10 + rng.range(-0.03, 0.03),
        );
        builder.add_tube(&[shoulder, elbow, hand], &[0.078, 0.066, 0.052], 6);
        builder.add_ellipsoid(hand, Vec3::new(0.065, 0.07, 0.065), 0);
        let hip = Vec3::new(side * 0.105, torso_y - 0.20, 0.0);
        let knee = Vec3::new(side * (0.13 + rng.range(-0.02, 0.025)), 0.20, 0.04);
        let ankle = Vec3::new(side * rng.range(0.10, 0.16), 0.06, 0.02);
        builder.add_tube(&[hip, knee, ankle], &[0.078, 0.068, 0.055], 6);
        builder.add_ellipsoid(
            Vec3::new(side * 0.12, 0.05, 0.07),
            Vec3::new(0.085, 0.055, 0.15),
            0,
        );
    }
    // Shaggy fur tufts on the shoulders and back.
    let tufts = 5 + (rng.unit() * 4.0) as usize;
    for index in 0..tufts {
        let angle = index as f32 * 2.3 + rng.range(-0.3, 0.3);
        let back = index % 2 == 0;
        let base_dir = if back {
            Vec3::new(angle.sin(), rng.range(-0.2, 0.5), -0.8)
        } else {
            Vec3::new(
                if index % 4 == 1 { -1.0 } else { 1.0 },
                0.55,
                rng.range(-0.35, 0.35),
            )
        }
        .normalize();
        let base = upper_center + base_dir * upper_radii * rng.range(0.55, 0.78);
        let dir = Vec3::new(
            base.x.signum() * 0.5 + rng.range(-0.2, 0.2),
            0.7,
            if back { -0.6 } else { rng.range(-0.2, 0.2) },
        )
        .normalize();
        let length = rng.range(0.10, 0.17);
        builder.add_cone(base, base + dir * length, rng.range(0.045, 0.065), 5);
    }
    builder.add_cone(
        Vec3::new(0.0, head_y + 0.11, 0.03),
        Vec3::new(rng.range(-0.04, 0.04), head_y + 0.25, -0.02),
        0.055,
        5,
    );
}

pub(in crate::mesh::generate) fn biped_alien(builder: &mut Builder, rng: &mut Rng) {
    let scale = rng.range(0.74, 1.16);
    let torso_w = rng.range(0.09, 0.25);
    let torso_h = rng.range(0.18, 0.30);
    let torso_d = rng.range(0.09, 0.17);
    let torso_y = torso_h + 0.30 * scale;
    builder.add_ellipsoid(
        Vec3::new(0.0, torso_y, 0.0),
        Vec3::new(torso_w, torso_h, torso_d),
        0,
    );
    let neck_len = rng.range(0.0, 0.14);
    let head_y = torso_y + torso_h + neck_len + 0.08;
    if neck_len > 0.05 {
        builder.add_tube(
            &[
                Vec3::new(0.0, torso_y + torso_h * 0.85, 0.0),
                Vec3::new(0.0, head_y - 0.06, 0.0),
            ],
            &[0.055, 0.042],
            6,
        );
    }
    let head_rx = rng.range(0.07, 0.21);
    let head_ry = rng.range(0.09, 0.22);
    let head_rz = rng.range(0.08, 0.17);
    let head = Vec3::new(rng.range(-0.03, 0.03), head_y, rng.range(-0.01, 0.03));
    builder.add_ellipsoid(head, Vec3::new(head_rx, head_ry, head_rz), 0);
    let reach = builder.ellipsoid_extent();
    if rng.unit() < 0.45 {
        let crest_h = rng.range(0.10, 0.22);
        builder.add_diamond(
            head + Vec3::new(0.0, head_ry + crest_h * 0.4, -0.01),
            Vec3::Y,
            Vec3::X,
            crest_h * 0.6,
            head_rx * 0.34,
            head_rz * 0.28,
        );
    }
    // One to five eyes, some on stalks.
    let eyes = 1 + (rng.unit() * 5.0) as usize;
    let stalks = rng.unit() < 0.5;
    let eye_radius = rng.range(0.022, 0.048);
    let spread = rng.range(0.35, 0.72);
    for index in 0..eyes {
        let t = if eyes == 1 {
            0.0
        } else {
            index as f32 / (eyes - 1) as f32 * 2.0 - 1.0
        };
        let (place_x, place_y) = match eyes {
            1 => (0.0, 0.22),
            2 => (t * spread, 0.18),
            3 if index == 2 => (0.0, 0.72),
            4 if index >= 2 => (t * spread * 0.8, 0.62),
            _ => (t * spread, 0.15),
        };
        let depth = (1.0 - place_x * place_x * 0.45 - place_y * place_y * 0.25)
            .max(0.35)
            .sqrt();
        let surface =
            head + Vec3::new(place_x * head_rx, place_y * head_ry, head_rz * depth) * reach;
        let outward = (surface - head).normalize_or_zero();
        if stalks {
            let stalk_len = rng.range(0.05, 0.18);
            let tip = surface + outward * stalk_len;
            builder.add_tube(
                &[surface - outward * 0.02, tip],
                &[eye_radius * 0.45, eye_radius * 0.35],
                5,
            );
            builder.add_ellipsoid(tip, Vec3::splat(eye_radius), 0);
        } else {
            builder.add_ellipsoid(
                surface + outward * eye_radius * 0.25,
                Vec3::splat(eye_radius),
                0,
            );
        }
    }
    // Zero to three antennae with optional bulbs.
    let antennae = (rng.unit() * 4.0) as usize;
    for index in 0..antennae {
        let lean = (index as f32 - (antennae as f32 - 1.0) * 0.5) * 0.45 + rng.range(-0.15, 0.15);
        let base = head + Vec3::new(lean * head_rx * 0.6, head_ry * 0.82, rng.range(-0.03, 0.03));
        let length = rng.range(0.14, 0.34);
        let tip = base + Vec3::new(lean * length * 0.9, length, rng.range(-0.08, 0.08));
        let mid =
            base.lerp(tip, 0.5) + Vec3::new(rng.range(-0.04, 0.04), 0.0, rng.range(-0.04, 0.04));
        builder.add_tube(&[base, mid, tip], &[0.022, 0.016, 0.012], 5);
        if rng.unit() < 0.7 {
            builder.add_ellipsoid(tip, Vec3::splat(rng.range(0.028, 0.045)), 0);
        }
    }
    // Mouth: none, a small smile or a wide grin.
    if rng.unit() < 0.7 {
        let wide = head_rx * rng.range(0.35, 0.6);
        let mouth_y = head.y - head_ry * rng.range(0.35, 0.55);
        builder.add_tube(
            &[
                Vec3::new(head.x - wide, mouth_y + 0.015, head.z + head_rz * 0.8),
                Vec3::new(head.x, mouth_y - 0.02, head.z + head_rz * 1.02),
                Vec3::new(head.x + wide, mouth_y + 0.015, head.z + head_rz * 0.8),
            ],
            &[0.018, 0.022, 0.018],
            5,
        );
    }
    // Two to four arms, at different heights, with rng poses.
    let arms = 2 + (rng.unit() * 3.0) as usize;
    for index in 0..arms {
        let side = if index % 2 == 0 { -1.0 } else { 1.0 };
        let tier = index / 2;
        let y_off = -0.02 - tier as f32 * rng.range(0.10, 0.15);
        let reach = rng.range(0.10, 0.36);
        let raise = rng.range(-0.35, 0.22);
        let shoulder = Vec3::new(side * torso_w * 0.85, torso_y + y_off + 0.08, 0.0);
        let elbow = Vec3::new(
            side * (torso_w + reach * 0.55),
            shoulder.y + raise * 0.5,
            rng.range(-0.04, 0.06),
        );
        let hand = Vec3::new(
            side * (torso_w + reach),
            shoulder.y + raise + rng.range(-0.06, 0.04),
            rng.range(-0.04, 0.10),
        );
        let thin = rng.range(0.72, 1.05);
        builder.add_tube(
            &[shoulder, elbow, hand],
            &[0.05 * thin, 0.04 * thin, 0.03 * thin],
            5,
        );
        if rng.unit() < 0.35 {
            // Pincer hand.
            builder.add_diamond(
                hand,
                (hand - elbow).normalize_or_zero(),
                Vec3::Y,
                0.075,
                0.05,
                0.025,
            );
        } else {
            builder.add_ellipsoid(hand, Vec3::splat(0.045 * thin), 0);
            // Sometimes a couple of long fingers.
            if rng.unit() < 0.5 {
                for finger in [-1.0f32, 1.0] {
                    let base = hand + Vec3::new(side * finger * 0.015, 0.0, 0.0);
                    let dir = Vec3::new(side * finger * 0.2, -0.5, 0.8).normalize();
                    builder.add_tube(
                        &[base, base + dir * rng.range(0.05, 0.09)],
                        &[0.016, 0.009],
                        4,
                    );
                }
            }
        }
    }
    // One to three legs.
    let legs = 1 + (rng.unit() * 3.0) as usize;
    let floor = 0.055;
    let hip_y = torso_y - torso_h * 0.78;
    for index in 0..legs {
        let x = match legs {
            1 => 0.0,
            2 => {
                if index == 0 {
                    -torso_w * 0.5
                } else {
                    torso_w * 0.5
                }
            }
            _ => {
                if index == 0 {
                    -torso_w * 0.62
                } else if index == 1 {
                    torso_w * 0.62
                } else {
                    0.0
                }
            }
        };
        let z = if legs == 3 && index == 2 {
            -torso_d * 0.7
        } else {
            0.0
        };
        let foot_x = x * rng.range(1.0, 1.3);
        let knee = Vec3::new(
            x * 1.15 + rng.range(-0.02, 0.02),
            (hip_y + floor) * 0.5,
            z + 0.03,
        );
        let ankle = Vec3::new(foot_x, floor, z + rng.range(-0.02, 0.04));
        builder.add_tube(
            &[Vec3::new(x, hip_y, z), knee, ankle],
            &[0.06, 0.048, 0.036],
            5,
        );
        builder.add_ellipsoid(
            ankle + Vec3::new(0.0, -0.015, 0.045),
            Vec3::new(0.06, 0.04, 0.095),
            0,
        );
    }
    // Back spikes.
    let spikes = (rng.unit() * 6.0) as usize;
    for index in 0..spikes {
        let t = if spikes == 1 {
            0.5
        } else {
            index as f32 / (spikes - 1) as f32
        };
        let base = Vec3::new(
            0.0,
            torso_y + torso_h * (0.65 - 0.9 * t),
            -torso_d * (0.6 + 0.25 * (t * PI).sin()),
        );
        let dir = Vec3::new(rng.range(-0.2, 0.2), 0.4 - 0.5 * t, -0.85).normalize();
        let len = rng.range(0.06, 0.14);
        builder.add_cone(base, base + dir * len, rng.range(0.03, 0.05), 4);
    }
    // Optional tail.
    if rng.unit() < 0.55 {
        let curl = rng.range(-0.12, 0.12);
        let base = Vec3::new(0.0, torso_y - torso_h * 0.55, -torso_d * 0.85);
        let tip = base + Vec3::new(curl, rng.range(-0.02, 0.06), -rng.range(0.18, 0.34));
        let mid = base.lerp(tip, 0.5) + Vec3::new(curl * 0.4, rng.range(0.02, 0.10), 0.0);
        builder.add_tube(&[base, mid, tip], &[0.04, 0.03, 0.014], 5);
        builder.add_ellipsoid(tip, Vec3::splat(rng.range(0.025, 0.045)), 0);
    }
    // Optional antenna-halo orb floating over the head on a thin stalk.
    if rng.unit() < 0.3 {
        let orb = head
            + Vec3::new(
                rng.range(-0.12, 0.12),
                head_ry + rng.range(0.14, 0.22),
                rng.range(-0.05, 0.08),
            );
        let stalk_base = head
            + Vec3::new(
                (orb.x - head.x) * 0.25,
                head_ry * reach * 0.80,
                (orb.z - head.z) * 0.25,
            );
        builder.add_tube(&[stalk_base, orb], &[0.012, 0.008], 4);
        builder.add_ellipsoid(orb, Vec3::splat(rng.range(0.035, 0.055)), 0);
    }
}
