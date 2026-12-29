//! Hand tool generators.

use glam::{Quat, Vec3};

use super::{Builder, Rng};

pub(super) fn hammer(builder: &mut Builder, rng: &mut Rng) {
    let height = rng.range(0.66, 0.98);
    let head_w = rng.range(0.16, 0.34);
    let head_h = rng.range(0.11, 0.24);
    let head_d = rng.range(0.12, 0.22);
    let grip_r = rng.range(0.036, 0.055);
    let bend = Vec3::new(rng.range(-0.04, 0.04), 0.0, rng.range(-0.04, 0.04));
    builder.add_tube(
        &[
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(bend.x * 0.4, height * 0.5, bend.z * 0.4),
            Vec3::new(bend.x, height, bend.z),
        ],
        &[grip_r, grip_r * 0.86, grip_r * 1.08],
        6,
    );
    let center = Vec3::new(bend.x, height + head_h * 0.32, bend.z);
    let turn = Quat::from_rotation_y(rng.range(-0.35, 0.35));
    builder.add_box(
        center,
        Vec3::new(head_w * 0.5, head_h * 0.5, head_d * 0.5),
        turn,
    );
    builder.add_diamond(
        center + turn * Vec3::new(head_w * 0.52, 0.0, 0.0),
        turn * Vec3::X,
        turn * Vec3::Y,
        head_w * 0.27,
        head_h * 0.34,
        head_d * 0.30,
    );
    builder.add_tube(
        &[
            Vec3::new(0.0, 0.06, 0.0),
            Vec3::new(0.0, rng.range(0.16, 0.26), 0.0),
        ],
        &[grip_r * 1.3, grip_r * 1.24],
        6,
    );
}

pub(super) fn wrench(builder: &mut Builder, rng: &mut Rng) {
    let length = rng.range(0.72, 1.02);
    let jaw = rng.range(0.14, 0.28);
    let grip = rng.range(0.045, 0.085);
    let head_y = length * 0.76;
    builder.add_box(
        Vec3::new(0.0, head_y * 0.5, 0.0),
        Vec3::new(grip, head_y * 0.5, 0.022),
        Quat::IDENTITY,
    );
    builder.add_ellipsoid(
        Vec3::new(0.0, 0.05, 0.0),
        Vec3::new(grip * 1.15, 0.055, 0.035),
        0,
    );
    let ring = Vec3::new(0.0, head_y + jaw * 0.28, 0.0);
    let ring_half = rng.range(0.035, 0.06);
    builder.add_tube(
        &[
            ring + Vec3::new(0.0, 0.0, -ring_half),
            ring + Vec3::new(0.0, 0.0, ring_half),
        ],
        &[jaw * 0.5, jaw * 0.5],
        8,
    );
    let opening = rng.range(0.06, 0.17);
    let jaw_tilt = rng.range(-0.15, 0.15);
    for side in [-1.0f32, 1.0] {
        let lean = rng.range(0.0, 0.22) + jaw_tilt;
        builder.add_box(
            Vec3::new(
                side * (jaw * 0.30 + opening * 0.46),
                ring.y + jaw * 0.62,
                0.0,
            ),
            Vec3::new(0.042, jaw * rng.range(0.52, 0.72), 0.03),
            Quat::from_rotation_z(side * lean),
        );
    }
}

pub(super) fn screwdriver(builder: &mut Builder, rng: &mut Rng) {
    let handle_h = rng.range(0.22, 0.44);
    let shaft_h = rng.range(0.30, 0.60);
    let handle_r = rng.range(0.05, 0.09);
    let bulge = rng.range(0.92, 1.18);
    let lean = Vec3::new(rng.range(-0.045, 0.045), 0.0, rng.range(-0.045, 0.045));
    builder.add_tube(
        &[
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, handle_h * 0.35, 0.0),
            Vec3::new(0.0, handle_h * 0.75, 0.0),
            Vec3::new(0.0, handle_h, 0.0),
        ],
        &[
            handle_r * 0.78,
            handle_r * bulge,
            handle_r * 0.92,
            handle_r * 0.55,
        ],
        8,
    );
    let shaft_top = handle_h + shaft_h;
    let shaft_r = rng.range(0.016, 0.026);
    builder.add_tube(
        &[
            Vec3::new(0.0, handle_h - 0.02, 0.0),
            Vec3::new(lean.x, shaft_top, lean.z),
        ],
        &[shaft_r, shaft_r * 0.84],
        6,
    );
    let turn = Quat::from_rotation_y(rng.range(0.0, 1.4));
    let tip = rng.range(0.04, 0.08);
    builder.add_diamond(
        Vec3::new(lean.x, shaft_top + tip * 0.75, lean.z),
        Vec3::Y,
        turn * Vec3::X,
        tip * 0.55,
        tip * 0.45,
        0.012,
    );
}

pub(super) fn saw(builder: &mut Builder, rng: &mut Rng) {
    let blade_h = rng.range(0.46, 0.80);
    let blade_w = rng.range(0.15, 0.32);
    let handle_h = rng.range(0.16, 0.28);
    let handle_w = rng.range(0.30, 0.52) * blade_w;
    builder.add_box(
        Vec3::new(0.0, handle_h * 0.5, -blade_w * 0.18),
        Vec3::new(0.035, handle_h * 0.5, handle_w),
        Quat::IDENTITY,
    );
    builder.add_ellipsoid(
        Vec3::new(0.0, handle_h * 0.72, -blade_w * 0.40),
        Vec3::new(
            0.045,
            0.07 * handle_h / 0.22,
            0.07 * handle_w / (blade_w * 0.42),
        ),
        0,
    );
    let blade_bottom = handle_h * 0.72;
    let blade_lean = rng.range(-0.14, 0.14);
    let blade_axis = Vec3::new(blade_lean.sin(), blade_lean.cos(), 0.0);
    builder.add_diamond(
        Vec3::new(
            blade_lean * blade_h * 0.3,
            blade_bottom + blade_h * 0.5,
            blade_w * 0.08,
        ),
        blade_axis,
        Vec3::Z,
        blade_h * 0.52,
        blade_w * 0.52,
        0.016,
    );
    // Teeth along the front edge of the blade.
    let teeth = 5 + (rng.unit() * 4.0) as usize;
    for index in 0..teeth {
        let t = (index as f32 + 0.5) / teeth as f32;
        let y = blade_bottom + blade_h * (0.15 + 0.75 * t);
        let size = rng.range(0.028, 0.05) * blade_w / 0.23;
        builder.add_diamond(
            Vec3::new(blade_lean * (y - blade_bottom), y, blade_w * 0.5 - 0.01),
            Vec3::Y,
            Vec3::Z,
            size * 1.6,
            size * 0.9,
            0.012,
        );
    }
}

pub(super) fn axe(builder: &mut Builder, rng: &mut Rng) {
    let height = rng.range(0.70, 1.04);
    let blade_half = rng.range(0.07, 0.16);
    let handle_r = rng.range(0.038, 0.055);
    let bend = Vec3::new(rng.range(-0.03, 0.03), 0.0, 0.0);
    builder.add_tube(
        &[
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(bend.x * 0.5, height * 0.4, 0.0),
            Vec3::new(bend.x, height * 0.75, 0.0),
            Vec3::new(0.0, height, 0.0),
        ],
        &[handle_r * 1.08, handle_r * 0.9, handle_r, handle_r * 1.12],
        6,
    );
    let head_y = height * rng.range(0.76, 0.88);
    let turn = Quat::from_rotation_y(rng.range(-0.35, 0.35));
    let head_len = rng.range(0.12, 0.26);
    builder.add_box(
        Vec3::new(bend.x * 0.8 - 0.04, head_y, 0.0),
        Vec3::new(0.055, blade_half * 0.55, 0.045),
        turn,
    );
    builder.add_diamond(
        Vec3::new(bend.x * 0.8 + 0.09 + head_len * 0.4, head_y, 0.0),
        turn * Vec3::X,
        turn * Vec3::Y,
        head_len,
        blade_half,
        0.032,
    );
}

pub(super) fn shovel(builder: &mut Builder, rng: &mut Rng) {
    let height = rng.range(0.82, 1.14);
    let blade_w = rng.range(0.12, 0.22);
    let blade_h = rng.range(0.20, 0.38);
    builder.add_ellipsoid(
        Vec3::new(0.0, blade_h * 0.5, 0.0),
        Vec3::new(blade_w, blade_h * 0.5, 0.035),
        0,
    );
    let shaft_bottom = blade_h * 0.78;
    let shaft_r = rng.range(0.024, 0.036);
    builder.add_tube(
        &[
            Vec3::new(0.0, shaft_bottom, 0.0),
            Vec3::new(rng.range(-0.02, 0.02), height * 0.6, 0.0),
            Vec3::new(0.0, height, 0.0),
        ],
        &[blade_w * 0.32, shaft_r, shaft_r * 0.92],
        6,
    );
    let grip_w = rng.range(0.08, 0.16);
    let grip_arch = rng.range(0.03, 0.09);
    builder.add_tube(
        &[
            Vec3::new(-grip_w, height - 0.02, 0.0),
            Vec3::new(0.0, height + grip_arch, 0.0),
            Vec3::new(grip_w, height - 0.02, 0.0),
        ],
        &[shaft_r * 0.88, shaft_r, shaft_r * 0.88],
        6,
    );
    for side in [-1.0f32, 1.0] {
        builder.add_box(
            Vec3::new(side * blade_w * 0.72, blade_h * 0.86, 0.0),
            Vec3::new(0.05 * blade_w / 0.17, 0.025, 0.045),
            Quat::from_rotation_z(side * rng.range(0.1, 0.25)),
        );
    }
}

pub(super) fn pickaxe(builder: &mut Builder, rng: &mut Rng) {
    let height = rng.range(0.70, 1.06);
    let reach = rng.range(0.26, 0.52);
    let reach_left = reach * rng.range(0.75, 1.25);
    let reach_right = reach * rng.range(0.75, 1.25);
    let droop = rng.range(0.05, 0.24);
    let handle_r = rng.range(0.036, 0.052);
    let bow = rng.range(-0.04, 0.04);
    builder.add_tube(
        &[
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(bow, height * 0.45, 0.0),
            Vec3::new(0.0, height, 0.0),
        ],
        &[handle_r, handle_r * 0.84, handle_r * 0.98],
        6,
    );
    let head_y = height * 0.82;
    let points = [
        Vec3::new(-reach_left, head_y - droop, 0.0),
        Vec3::new(-reach_left * 0.48, head_y - droop * 0.25, 0.0),
        Vec3::new(0.0, head_y + 0.06, 0.0),
        Vec3::new(reach_right * 0.48, head_y - droop * 0.25, 0.0),
        Vec3::new(reach_right, head_y - droop, 0.0),
    ];
    builder.add_tube(&points, &[0.015, 0.045, 0.06, 0.045, 0.015], 5);
    builder.add_block(
        Vec3::new(0.0, head_y + 0.02, 0.0),
        Vec3::new(0.065, 0.075, 0.055),
    );
}
