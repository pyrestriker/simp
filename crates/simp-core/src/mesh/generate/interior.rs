//! Building interior and furniture generators.

use std::f32::consts::TAU;

use glam::{Quat, Vec3};

use super::{Builder, Rng};

pub(super) fn door(builder: &mut Builder, rng: &mut Rng) {
    let half_w = rng.range(0.20, 0.38);
    let height = rng.range(0.72, 1.02);
    let frame = rng.range(0.045, 0.085);
    let depth = rng.range(0.06, 0.11);
    for side in [-1.0f32, 1.0] {
        builder.add_block(
            Vec3::new(side * (half_w + frame * 0.5), height * 0.5, 0.0),
            Vec3::new(frame * 0.5, height * 0.5, depth),
        );
    }
    builder.add_block(
        Vec3::new(0.0, height + frame * 0.5, 0.0),
        Vec3::new(half_w + frame, frame * 0.5, depth),
    );
    builder.add_block(
        Vec3::new(0.0, 0.025, 0.0),
        Vec3::new(half_w, 0.025, depth * 1.15),
    );
    builder.add_block(
        Vec3::new(0.0, height * 0.5 + 0.02, 0.0),
        Vec3::new(half_w, height * 0.5 - 0.03, 0.028),
    );
    let panels = 3 + (rng.unit() * 3.0) as usize;
    for index in 0..panels {
        let py =
            height * (0.12 + 0.76 * (index as f32 + 0.5) / panels as f32) + rng.range(-0.01, 0.01);
        builder.add_block(
            Vec3::new(0.0, py, 0.035),
            Vec3::new(
                half_w * rng.range(0.60, 0.82),
                height * 0.34 / panels as f32,
                0.014,
            ),
        );
    }
    let side = if rng.unit() < 0.5 { -1.0f32 } else { 1.0 };
    let knob_x = side * half_w * 0.72;
    let knob_y = height * rng.range(0.40, 0.56);
    builder.add_block(
        Vec3::new(knob_x, knob_y, 0.045),
        Vec3::new(0.045, 0.075, 0.012),
    );
    builder.add_ellipsoid(
        Vec3::new(knob_x, knob_y, 0.085),
        Vec3::new(0.038, 0.038, 0.035),
        0,
    );
}

pub(super) fn window(builder: &mut Builder, rng: &mut Rng) {
    let half_w = rng.range(0.28, 0.50);
    let half_h = rng.range(0.30, 0.52);
    let frame = rng.range(0.040, 0.075);
    let depth = rng.range(0.06, 0.11);
    let center_y = half_h + frame + 0.07;
    for side in [-1.0f32, 1.0] {
        builder.add_block(
            Vec3::new(side * (half_w + frame * 0.5), center_y, 0.0),
            Vec3::new(frame * 0.5, half_h + frame, depth),
        );
        builder.add_block(
            Vec3::new(0.0, center_y + side * (half_h + frame * 0.5), 0.0),
            Vec3::new(half_w + frame, frame * 0.5, depth),
        );
    }
    builder.add_block(
        Vec3::new(0.0, center_y - half_h - frame - 0.03, 0.02),
        Vec3::new(
            half_w + frame * rng.range(1.5, 2.2),
            rng.range(0.03, 0.06),
            depth * 0.9,
        ),
    );
    builder.add_block(
        Vec3::new(0.0, center_y, 0.0),
        Vec3::new(half_w, half_h, 0.016),
    );
    // Round latch knob in the middle of the frame.
    builder.add_ellipsoid(
        Vec3::new(0.0, center_y, 0.06),
        Vec3::splat(rng.range(0.025, 0.045)),
        0,
    );
    let columns = 1 + (rng.unit() * 3.0) as usize;
    let rows = 1 + (rng.unit() * 3.0) as usize;
    let bar_w = rng.range(0.016, 0.030);
    for index in 1..=columns {
        let x = (-half_w) + 2.0 * half_w * index as f32 / (columns + 1) as f32;
        builder.add_block(
            Vec3::new(x, center_y, 0.025),
            Vec3::new(bar_w, half_h, 0.025),
        );
    }
    for index in 1..=rows {
        let y = center_y - half_h + 2.0 * half_h * index as f32 / (rows + 1) as f32;
        builder.add_block(Vec3::new(0.0, y, 0.03), Vec3::new(half_w, bar_w, 0.025));
    }
}

pub(super) fn stairs(builder: &mut Builder, rng: &mut Rng) {
    let steps = if rng.unit() < 0.5 { 5 } else { 6 };
    let half_w = rng.range(0.32, 0.38);
    let rise = rng.range(0.12, 0.15);
    let run = rng.range(0.18, 0.22);
    let total_run = run * steps as f32;
    for index in 0..steps {
        let top = rise * (index as f32 + 1.0);
        let z_min = -total_run * 0.5 + run * index as f32;
        let z_max = total_run * 0.5;
        builder.add_block(
            Vec3::new(0.0, top * 0.5, (z_min + z_max) * 0.5),
            Vec3::new(half_w, top * 0.5, (z_max - z_min) * 0.5),
        );
    }
    let rail_x = half_w - 0.045;
    let mut post_tops = Vec::new();
    for index in [0, steps / 2, steps - 1] {
        let top = rise * (index as f32 + 1.0);
        let z = -total_run * 0.5 + run * (index as f32 + 0.25);
        let post_h = 0.38;
        builder.add_tube(
            &[
                Vec3::new(rail_x, top, z),
                Vec3::new(rail_x, top + post_h, z),
            ],
            &[0.022, 0.02],
            5,
        );
        post_tops.push(Vec3::new(rail_x, top + post_h, z));
    }
    builder.add_tube(&post_tops, &[0.026, 0.026, 0.026], 5);
}

pub(super) fn fireplace(builder: &mut Builder, rng: &mut Rng) {
    let half_w = rng.range(0.36, 0.54);
    let half_d = rng.range(0.18, 0.27);
    let breast_h = rng.range(0.86, 1.16);
    let hearth_h = rng.range(0.04, 0.08);
    builder.add_block(
        Vec3::new(0.0, hearth_h * 0.5, 0.0),
        Vec3::new(
            half_w * rng.range(1.06, 1.24),
            hearth_h * 0.5,
            half_d * 1.35,
        ),
    );
    let breast_w = rng.range(0.64, 0.82);
    builder.add_block(
        Vec3::new(0.0, breast_h * 0.5, -half_d * 0.35),
        Vec3::new(half_w * breast_w, breast_h * 0.5, half_d * 0.75),
    );
    let opening_w = half_w * rng.range(0.34, 0.58);
    let opening_h = rng.range(0.30, 0.50);
    for side in [-1.0f32, 1.0] {
        let pillar_w = (half_w * breast_w - opening_w) * 0.5;
        let pillar_x = side * (opening_w + pillar_w);
        builder.add_block(
            Vec3::new(pillar_x, opening_h * 0.5 + hearth_h, half_d * 0.42),
            Vec3::new(pillar_w, opening_h * 0.5, half_d * 0.42),
        );
    }
    let mantel_y = hearth_h + opening_h + rng.range(0.03, 0.08);
    let mantel_w = half_w * rng.range(0.78, 1.02);
    let mantel_thick = rng.range(0.03, 0.055);
    let mantel_center_z = half_d * rng.range(0.28, 0.46);
    let mantel_half_d = half_d * rng.range(0.50, 0.68);
    builder.add_block(
        Vec3::new(0.0, mantel_y, mantel_center_z),
        Vec3::new(mantel_w, mantel_thick, mantel_half_d),
    );
    builder.add_block(
        Vec3::new(0.0, hearth_h + opening_h * 0.45, -half_d * 0.2),
        Vec3::new(opening_w, opening_h * 0.45, half_d * 0.28),
    );
    for index in 0..3 {
        let y = hearth_h + 0.07 + index as f32 * 0.075;
        let tilt = if index % 2 == 0 { 0.35 } else { -0.3 } + rng.range(-0.25, 0.25);
        builder.add_box(
            Vec3::new(rng.range(-0.10, 0.10), y, half_d * 0.35),
            Vec3::new(opening_w * rng.range(0.66, 0.88), 0.038, 0.04),
            Quat::from_rotation_z(tilt),
        );
    }
    for index in 0..3 {
        let x = (index as f32 - 1.0) * opening_w * 0.42 + rng.range(-0.04, 0.04);
        let h = rng.range(0.08, 0.22);
        builder.add_cone(
            Vec3::new(x, hearth_h + 0.22, half_d * 0.36),
            Vec3::new(
                x + rng.range(-0.04, 0.04),
                hearth_h + 0.22 + h,
                half_d * 0.36,
            ),
            rng.range(0.04, 0.07),
            5,
        );
    }
    let decor = 2 + (rng.unit() * 3.0) as usize;
    for index in 0..decor {
        let x = -mantel_w * 0.78
            + (index as f32 + 0.5) * (mantel_w * 1.56 / decor as f32)
            + rng.range(-0.04, 0.04);
        let base = Vec3::new(
            x,
            mantel_y + mantel_thick,
            mantel_center_z + rng.range(-0.03, 0.03),
        );
        if index % 2 == 0 {
            let h = rng.range(0.08, 0.18);
            builder.add_tube(
                &[
                    base,
                    Vec3::new(base.x + rng.range(-0.015, 0.015), base.y + h, base.z),
                ],
                &[rng.range(0.02, 0.032), rng.range(0.014, 0.022)],
                5,
            );
        } else {
            let r = rng.range(0.045, 0.075);
            builder.add_ellipsoid(
                base + Vec3::new(0.0, r * 0.85, 0.0),
                Vec3::new(r, r * rng.range(0.8, 1.35), r),
                0,
            );
        }
    }
}

pub(super) fn kitchen_counter(builder: &mut Builder, rng: &mut Rng) {
    let half_w = rng.range(0.42, 0.72);
    let half_d = rng.range(0.20, 0.34);
    let counter_h = rng.range(0.72, 0.92);
    let top_thick = rng.range(0.04, 0.08);
    builder.add_block(
        Vec3::new(0.0, (counter_h - top_thick) * 0.5, 0.0),
        Vec3::new(half_w, (counter_h - top_thick) * 0.5, half_d),
    );
    builder.add_block(
        Vec3::new(0.0, counter_h - top_thick * 0.5, 0.0),
        Vec3::new(half_w * 1.04, top_thick * 0.5, half_d * 1.08),
    );
    let doors = 2 + (rng.unit() * 4.0) as usize;
    let front_z = half_d + 0.02;
    let door_w = half_w * 2.0 / doors as f32;
    for index in 0..doors {
        let x = -half_w + door_w * (index as f32 + 0.5);
        builder.add_block(
            Vec3::new(x, counter_h - top_thick - 0.075, front_z),
            Vec3::new(door_w * 0.42, 0.055, 0.02),
        );
        builder.add_block(
            Vec3::new(x, counter_h - top_thick - 0.075, front_z + 0.035),
            Vec3::new(door_w * 0.2, 0.015, 0.02),
        );
        builder.add_block(
            Vec3::new(x, (counter_h - top_thick - 0.16) * 0.5, front_z),
            Vec3::new(door_w * 0.42, (counter_h - top_thick - 0.18) * 0.5, 0.02),
        );
        builder.add_block(
            Vec3::new(x + door_w * 0.28, counter_h * 0.45, front_z + 0.035),
            Vec3::new(0.015, 0.07, 0.02),
        );
    }
    let sink_x = half_w * rng.range(0.25, 0.5) * if rng.unit() < 0.5 { -1.0 } else { 1.0 };
    builder.add_block(
        Vec3::new(sink_x, counter_h + 0.008, 0.0),
        Vec3::new(half_w * 0.24, 0.012, half_d * 0.55),
    );
    builder.add_block(
        Vec3::new(sink_x, counter_h + 0.022, 0.0),
        Vec3::new(half_w * 0.17, 0.012, half_d * 0.40),
    );
    let faucet = Vec3::new(sink_x, counter_h + 0.02, -half_d * rng.range(0.35, 0.55));
    let faucet_r = rng.range(0.020, 0.036);
    let faucet_h = rng.range(0.12, 0.22);
    let faucet_reach = rng.range(0.07, 0.16);
    builder.add_tube(
        &[
            faucet,
            faucet + Vec3::new(0.0, faucet_h, 0.0),
            faucet + Vec3::new(0.0, faucet_h + 0.05 * faucet_h, faucet_reach * 0.625),
            faucet + Vec3::new(0.0, faucet_h, faucet_reach),
        ],
        &[faucet_r, faucet_r * 0.86, faucet_r * 0.78, faucet_r * 0.64],
        6,
    );
    let pot_x = (-sink_x * rng.range(1.05, 1.55)).clamp(-half_w * 0.86, half_w * 0.86);
    let pot_r = rng.range(0.04, 0.09);
    let pot_h = rng.range(0.06, 0.13);
    builder.add_tube(
        &[
            Vec3::new(pot_x, counter_h, -0.02),
            Vec3::new(pot_x, counter_h + pot_h, -0.02),
        ],
        &[pot_r * 0.8, pot_r],
        8,
    );
    let leaves = 4 + (rng.unit() * 4.0) as usize;
    for index in 0..leaves {
        let angle = index as f32 * TAU / leaves as f32;
        let dir = Vec3::new(angle.cos() * 0.6, 1.0, angle.sin() * 0.6).normalize();
        let base = Vec3::new(pot_x, counter_h + pot_h, -0.02);
        let leaf_len = rng.range(0.05, 0.10);
        builder.add_diamond(
            base + dir * leaf_len,
            dir,
            Vec3::new(-angle.sin(), 0.0, angle.cos()),
            leaf_len,
            leaf_len * rng.range(0.42, 0.58),
            0.008,
        );
    }
}

pub(super) fn bed(builder: &mut Builder, rng: &mut Rng) {
    let half_w = rng.range(0.34, 0.54);
    let half_l = rng.range(0.50, 0.74);
    let frame_h = rng.range(0.20, 0.34);
    let head_h = rng.range(0.54, 0.86);
    builder.add_block(
        Vec3::new(0.0, frame_h * 0.5, 0.0),
        Vec3::new(half_w, frame_h * 0.5, half_l),
    );
    builder.add_block(
        Vec3::new(0.0, head_h * 0.5, -half_l - 0.03),
        Vec3::new(half_w, head_h * 0.5, 0.045),
    );
    builder.add_block(
        Vec3::new(0.0, frame_h * 0.8, half_l + 0.03),
        Vec3::new(half_w, frame_h * 0.8, 0.045),
    );
    let mattress_h = rng.range(0.11, 0.17);
    let mattress_top = frame_h + mattress_h;
    builder.add_block(
        Vec3::new(0.0, frame_h + mattress_h * 0.5, 0.0),
        Vec3::new(half_w * 0.94, mattress_h * 0.5, half_l * 0.96),
    );
    let blanket_start = -half_l * rng.range(0.05, 0.28);
    let blanket_end = half_l * 0.96;
    builder.add_block(
        Vec3::new(
            0.0,
            mattress_top + 0.025,
            (blanket_start + blanket_end) * 0.5,
        ),
        Vec3::new(half_w * 0.98, 0.03, (blanket_end - blanket_start) * 0.5),
    );
    builder.add_tube(
        &[
            Vec3::new(-half_w * 0.93, mattress_top + 0.03, blanket_start),
            Vec3::new(half_w * 0.93, mattress_top + 0.03, blanket_start),
        ],
        &[0.038, 0.038],
        6,
    );
    builder.add_ellipsoid(
        Vec3::new(
            rng.range(-0.06, 0.06),
            mattress_top + 0.07,
            -half_l * rng.range(0.58, 0.76),
        ),
        Vec3::new(
            half_w * rng.range(0.46, 0.70),
            0.07,
            half_l * rng.range(0.16, 0.25),
        ),
        0,
    );
    builder.add_box(
        Vec3::new(
            rng.range(-half_w * 0.25, half_w * 0.25),
            mattress_top + 0.075,
            half_l * rng.range(0.15, 0.35),
        ),
        Vec3::new(0.11, 0.025, 0.08),
        Quat::from_rotation_y(rng.range(-0.7, 0.7)),
    );
}

pub(super) fn sofa(builder: &mut Builder, rng: &mut Rng) {
    let half_w = rng.range(0.50, 0.82);
    let half_d = rng.range(0.24, 0.38);
    let seat_h = rng.range(0.30, 0.46);
    let back_h = rng.range(0.56, 0.84);
    builder.add_block(
        Vec3::new(0.0, (seat_h - 0.08) * 0.5 + 0.06, 0.0),
        Vec3::new(half_w, (seat_h - 0.06) * 0.5, half_d),
    );
    let foot = rng.range(0.042, 0.070);
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            builder.add_ellipsoid(
                Vec3::new(sx * half_w * 0.86, foot * 0.75, sz * half_d * 0.82),
                Vec3::new(foot, foot * 0.82, foot),
                0,
            );
        }
    }
    let back_thick = half_d * rng.range(0.16, 0.26);
    builder.add_block(
        Vec3::new(0.0, back_h * 0.5 + 0.10, -half_d * rng.range(0.72, 0.86)),
        Vec3::new(half_w, back_h * 0.5 - 0.02, back_thick),
    );
    let arm_w = half_w * rng.range(0.07, 0.13);
    let arm_h = seat_h * 0.5 + rng.range(0.08, 0.16);
    for side in [-1.0f32, 1.0] {
        builder.add_block(
            Vec3::new(side * (half_w - arm_w), arm_h, 0.0),
            Vec3::new(arm_w, arm_h, half_d),
        );
    }
    let cushions = 2 + (rng.unit() * 3.0) as usize;
    let inner = half_w * 0.78;
    let cushion_w = inner / cushions as f32;
    let cushion_lift = rng.range(0.045, 0.075);
    let back_tilt = rng.range(0.04, 0.20);
    for index in 0..cushions {
        let x = -inner + cushion_w * (index as f32 + 0.5);
        builder.add_box(
            Vec3::new(x, seat_h + cushion_lift, 0.06),
            Vec3::new(cushion_w - 0.012, cushion_lift + 0.02, half_d * 0.70),
            Quat::IDENTITY,
        );
        builder.add_box(
            Vec3::new(x, seat_h + rng.range(0.20, 0.30), -half_d * 0.50),
            Vec3::new(cushion_w - 0.012, rng.range(0.14, 0.20), 0.075),
            Quat::from_rotation_x(-back_tilt),
        );
    }
    let side = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
    let pillow = rng.range(0.09, 0.145);
    builder.add_box(
        Vec3::new(
            side * half_w * rng.range(0.45, 0.68),
            seat_h + rng.range(0.15, 0.25),
            -half_d * rng.range(0.16, 0.34),
        ),
        Vec3::new(pillow, pillow, 0.05),
        Quat::from_rotation_y(side * rng.range(0.25, 0.65)),
    );
}

pub(super) fn carpet(builder: &mut Builder, rng: &mut Rng) {
    let half_w = rng.range(0.55, 0.66);
    let half_d = rng.range(0.38, 0.46);
    let thick = rng.range(0.025, 0.04);
    builder.add_block(
        Vec3::new(0.0, thick * 0.5, 0.0),
        Vec3::new(half_w, thick * 0.5, half_d),
    );
    // Short fringe along both short ends.
    let strands = 6 + (rng.unit() * 3.0) as usize;
    for side in [-1.0f32, 1.0] {
        for index in 0..strands {
            let t = index as f32 / (strands - 1) as f32;
            let z = -half_d * 0.86 + 2.0 * half_d * 0.86 * t;
            let length = rng.range(0.045, 0.075);
            let base = Vec3::new(side * half_w, thick * 0.55, z);
            let tip = base
                + Vec3::new(
                    side * length,
                    rng.range(-0.012, 0.008),
                    rng.range(-0.015, 0.015),
                );
            let middle = base.lerp(tip, 0.5)
                + Vec3::new(0.0, rng.range(-0.015, 0.01), rng.range(-0.02, 0.02));
            builder.add_tube(&[base, middle, tip], &[0.012, 0.010, 0.006], 4);
        }
    }
}

pub(super) fn wall_lamp(builder: &mut Builder, rng: &mut Rng) {
    let plate_h = rng.range(0.42, 0.52);
    builder.add_block(
        Vec3::new(0.0, plate_h * 0.5, -0.10),
        Vec3::new(0.10, plate_h * 0.5, 0.025),
    );
    builder.add_block(
        Vec3::new(0.0, plate_h, -0.10),
        Vec3::new(0.12, 0.025, 0.035),
    );
    builder.add_block(Vec3::new(0.0, 0.025, -0.10), Vec3::new(0.12, 0.025, 0.035));
    let arm_base = Vec3::new(0.0, plate_h * 0.62, -0.08);
    let reach = rng.range(0.22, 0.30);
    let arm_tip = Vec3::new(0.0, arm_base.y + rng.range(0.10, 0.16), -0.08 + reach);
    builder.add_tube(
        &[
            arm_base,
            Vec3::new(0.0, arm_base.y + 0.10, -0.08 + reach * 0.35),
            arm_tip,
        ],
        &[0.026, 0.022, 0.02],
        6,
    );
    let shade_r = rng.range(0.10, 0.14);
    builder.add_tube(
        &[
            Vec3::new(0.0, arm_tip.y - 0.16, arm_tip.z),
            Vec3::new(0.0, arm_tip.y - 0.01, arm_tip.z),
        ],
        &[shade_r, shade_r * 0.48],
        8,
    );
    builder.add_ellipsoid(
        Vec3::new(0.0, arm_tip.y - 0.18, arm_tip.z),
        Vec3::splat(shade_r * 0.35),
        0,
    );
}
