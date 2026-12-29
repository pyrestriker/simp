//! Office furniture and equipment generators.

use std::f32::consts::TAU;

use glam::{Quat, Vec3};

use super::{Builder, Rng};

pub(super) fn desk(builder: &mut Builder, rng: &mut Rng) {
    let half_w = rng.range(0.52, 0.62);
    let half_d = rng.range(0.30, 0.36);
    let top_h = rng.range(0.70, 0.78);
    let thick = 0.045;
    builder.add_block(
        Vec3::new(0.0, top_h - thick * 0.5, 0.0),
        Vec3::new(half_w, thick * 0.5, half_d),
    );
    let leg = 0.04;
    let leg_h = top_h - thick;
    for sz in [-1.0f32, 1.0] {
        builder.add_block(
            Vec3::new(-half_w * 0.9, leg_h * 0.5, sz * half_d * 0.86),
            Vec3::new(leg, leg_h * 0.5, leg),
        );
    }
    let ped_w = half_w * 0.28;
    let ped_x = half_w * 0.62;
    builder.add_block(
        Vec3::new(ped_x, leg_h * 0.5, 0.0),
        Vec3::new(ped_w, leg_h * 0.5, half_d * 0.88),
    );
    for index in 0..2 {
        let drawer_y = leg_h * (0.30 + 0.42 * index as f32);
        builder.add_block(
            Vec3::new(ped_x, drawer_y, half_d * 0.88 + 0.02),
            Vec3::new(ped_w * 0.82, leg_h * 0.15, 0.02),
        );
        builder.add_block(
            Vec3::new(ped_x, drawer_y, half_d * 0.88 + 0.055),
            Vec3::new(ped_w * 0.26, 0.018, 0.02),
        );
    }
    let papers_x = rng.range(-half_w * 0.5, -half_w * 0.1);
    let papers_z = rng.range(-half_d * 0.2, half_d * 0.25);
    builder.add_box(
        Vec3::new(papers_x, top_h + 0.012, papers_z),
        Vec3::new(0.14, 0.012, 0.10),
        Quat::from_rotation_y(rng.range(-0.3, 0.3)),
    );
    let pen_angle = rng.range(-0.5, 0.5) + std::f32::consts::FRAC_PI_2;
    let pen_dir = Vec3::new(pen_angle.cos(), 0.0, pen_angle.sin());
    let pen_center = Vec3::new(papers_x, top_h + 0.04, papers_z);
    builder.add_tube(
        &[pen_center - pen_dir * 0.09, pen_center + pen_dir * 0.09],
        &[0.018, 0.018],
        5,
    );
}

pub(super) fn office_chair(builder: &mut Builder, rng: &mut Rng) {
    let seat_h = rng.range(0.34, 0.54);
    let seat_w = rng.range(0.20, 0.30);
    let seat_d = rng.range(0.19, 0.29);
    let back_tilt = rng.range(0.05, 0.32);
    builder.add_box(
        Vec3::new(0.0, seat_h, 0.0),
        Vec3::new(seat_w, 0.055, seat_d),
        Quat::IDENTITY,
    );
    let back_h = rng.range(0.22, 0.34);
    builder.add_box(
        Vec3::new(0.0, seat_h + back_h, -seat_d * rng.range(0.72, 1.02)),
        Vec3::new(seat_w * rng.range(0.86, 0.98), back_h, 0.05),
        Quat::from_rotation_x(-back_tilt),
    );
    builder.add_tube(
        &[
            Vec3::new(0.0, 0.12, 0.0),
            Vec3::new(0.0, seat_h - 0.03, 0.0),
        ],
        &[rng.range(0.032, 0.055), 0.05],
        6,
    );
    builder.add_block(Vec3::new(0.0, 0.10, 0.0), Vec3::new(0.09, 0.04, 0.09));
    let legs = 4 + (rng.unit() * 3.0) as usize;
    for index in 0..legs {
        let angle = index as f32 * TAU / legs as f32 + rng.range(-0.12, 0.12);
        let direction = Vec3::new(angle.cos(), 0.0, angle.sin());
        let end = direction * rng.range(0.22, 0.38);
        builder.add_box(
            Vec3::new(end.x * 0.5, 0.075, end.z * 0.5),
            Vec3::new(0.035, 0.03, end.length() * 0.5),
            Quat::from_rotation_y(-angle + std::f32::consts::FRAC_PI_2),
        );
        builder.add_ellipsoid(
            Vec3::new(end.x, 0.035, end.z),
            Vec3::new(0.045, 0.04, 0.045),
            0,
        );
    }
    if rng.unit() < 0.70 {
        let pad_x = seat_w + rng.range(0.03, 0.06);
        for side in [-1.0f32, 1.0] {
            let pad_y = seat_h + rng.range(0.12, 0.24);
            builder.add_block(
                Vec3::new(side * pad_x, pad_y, 0.0),
                Vec3::new(0.04, 0.025, seat_d * rng.range(0.55, 0.72)),
            );
            builder.add_block(
                Vec3::new(side * pad_x, (pad_y + seat_h) * 0.5, -seat_d * 0.32),
                Vec3::new(0.03, (pad_y - seat_h) * 0.5, 0.035),
            );
        }
    }
}

pub(super) fn filing_cabinet(builder: &mut Builder, rng: &mut Rng) {
    let half_w = rng.range(0.19, 0.32);
    let half_d = rng.range(0.22, 0.38);
    let height = rng.range(0.64, 1.04);
    let drawers = 2 + (rng.unit() * 3.0) as usize;
    builder.add_block(
        Vec3::new(0.0, height * 0.5, 0.0),
        Vec3::new(half_w, height * 0.5, half_d),
    );
    builder.add_block(
        Vec3::new(0.0, height + 0.02, 0.0),
        Vec3::new(half_w * 1.06, 0.025, half_d * 1.06),
    );
    let gap = 0.03;
    let drawer_h = (height - gap * (drawers as f32 + 1.0)) / drawers as f32;
    for index in 0..drawers {
        let y = gap + drawer_h * (index as f32 + 0.5) + gap * index as f32;
        builder.add_block(
            Vec3::new(0.0, y, half_d + 0.015),
            Vec3::new(half_w * 0.88, drawer_h * 0.46, 0.02),
        );
        builder.add_block(
            Vec3::new(0.0, y + drawer_h * 0.22, half_d + 0.042),
            Vec3::new(half_w * 0.3, drawer_h * 0.11, 0.012),
        );
        builder.add_tube(
            &[
                Vec3::new(-half_w * 0.30, y - drawer_h * 0.12, half_d + 0.06),
                Vec3::new(half_w * 0.30, y - drawer_h * 0.12, half_d + 0.06),
            ],
            &[0.022, 0.022],
            5,
        );
    }
    builder.add_box(
        Vec3::new(
            rng.range(-0.05, 0.05),
            height + 0.085,
            rng.range(-0.04, 0.04),
        ),
        Vec3::new(half_w * 0.6, 0.045, half_d * 0.55),
        Quat::from_rotation_y(rng.range(-0.25, 0.25)),
    );
}

pub(super) fn computer(builder: &mut Builder, rng: &mut Rng) {
    let screen_w = rng.range(0.22, 0.42);
    let screen_h = rng.range(0.15, 0.28);
    let screen_y = rng.range(0.42, 0.62);
    let stand_x = rng.range(-0.04, 0.04);
    builder.add_box(
        Vec3::new(0.0, screen_y, 0.0),
        Vec3::new(screen_w * 0.5, screen_h * 0.5, 0.03),
        Quat::from_rotation_x(-rng.range(0.02, 0.24)),
    );
    builder.add_block(
        Vec3::new(0.0, screen_y, -0.035),
        Vec3::new(screen_w * 0.56, screen_h * 0.58, 0.035),
    );
    builder.add_tube(
        &[
            Vec3::new(stand_x, 0.03, -0.03),
            Vec3::new(stand_x * 0.4, screen_y - screen_h * 0.35, -0.03),
        ],
        &[rng.range(0.028, 0.048), 0.045],
        6,
    );
    builder.add_ellipsoid(
        Vec3::new(stand_x, 0.025, -0.03),
        Vec3::new(screen_w * rng.range(0.38, 0.52), 0.025, 0.14),
        0,
    );
    let keyboard_z = rng.range(0.22, 0.34);
    let keyboard_w = rng.range(0.17, 0.30);
    builder.add_box(
        Vec3::new(0.0, 0.022, keyboard_z),
        Vec3::new(keyboard_w, 0.02, rng.range(0.07, 0.11)),
        Quat::from_rotation_x(rng.range(0.04, 0.16)),
    );
    let mouse_x = (keyboard_w + 0.08) * if rng.unit() < 0.5 { -1.0 } else { 1.0 };
    builder.add_ellipsoid(
        Vec3::new(mouse_x, 0.035, keyboard_z + rng.range(-0.02, 0.04)),
        Vec3::new(0.04, 0.028, 0.06),
        0,
    );
}

pub(super) fn printer(builder: &mut Builder, rng: &mut Rng) {
    let half_w = rng.range(0.24, 0.40);
    let half_d = rng.range(0.20, 0.32);
    let body_h = rng.range(0.22, 0.42);
    builder.add_block(
        Vec3::new(0.0, body_h * 0.5, 0.0),
        Vec3::new(half_w, body_h * 0.5, half_d),
    );
    builder.add_block(
        Vec3::new(0.0, body_h + 0.03, -0.02),
        Vec3::new(half_w * 0.94, 0.03, half_d * 0.86),
    );
    let feed_h = rng.range(0.08, 0.24);
    builder.add_box(
        Vec3::new(0.0, body_h + 0.05 + feed_h * 0.4, -half_d * 0.62),
        Vec3::new(half_w * rng.range(0.50, 0.74), feed_h * 0.6, 0.025),
        Quat::from_rotation_x(-rng.range(0.18, 0.42)),
    );
    let paper_w = half_w * rng.range(0.50, 0.84);
    let paper_x = rng.range(-0.08, 0.08) * half_w;
    builder.add_block(
        Vec3::new(paper_x, body_h * 0.42, half_d + 0.10),
        Vec3::new(paper_w, 0.02, 0.11),
    );
    builder.add_block(
        Vec3::new(paper_x, body_h * 0.42 + 0.03, half_d + 0.09),
        Vec3::new(paper_w * 0.78, 0.012, 0.08),
    );
    let panel_x = half_w * rng.range(0.32, 0.56);
    let panel_w = half_w * rng.range(0.28, 0.44);
    builder.add_block(
        Vec3::new(panel_x, body_h * 0.82, half_d + 0.015),
        Vec3::new(panel_w, 0.035, 0.018),
    );
    let buttons = 2 + (rng.unit() * 3.0) as usize;
    for index in 0..buttons {
        let t = index as f32 / (buttons - 1) as f32 - 0.5;
        builder.add_ellipsoid(
            Vec3::new(panel_x + t * panel_w * 1.5, body_h * 0.82, half_d + 0.045),
            Vec3::splat(0.018),
            0,
        );
    }
    builder.add_box(
        Vec3::new(half_w + 0.04, body_h * rng.range(0.28, 0.48), 0.0),
        Vec3::new(rng.range(0.022, 0.045), rng.range(0.05, 0.11), half_d * 0.6),
        Quat::from_rotation_z(rng.range(-0.25, 0.25)),
    );
}

pub(super) fn bookshelf(builder: &mut Builder, rng: &mut Rng) {
    let half_w = rng.range(0.36, 0.44);
    let height = rng.range(0.90, 1.02);
    let half_d = rng.range(0.14, 0.17);
    let board = 0.03;
    for side in [-1.0f32, 1.0] {
        builder.add_block(
            Vec3::new(side * (half_w - board), height * 0.5, 0.0),
            Vec3::new(board, height * 0.5, half_d),
        );
    }
    builder.add_block(
        Vec3::new(0.0, height - board, 0.0),
        Vec3::new(half_w, board, half_d),
    );
    builder.add_block(Vec3::new(0.0, board, 0.0), Vec3::new(half_w, board, half_d));
    builder.add_block(
        Vec3::new(0.0, height * 0.5, -half_d + 0.012),
        Vec3::new(half_w, height * 0.5, 0.012),
    );
    // A small round globe on top.
    builder.add_ellipsoid(
        Vec3::new(rng.range(-half_w * 0.4, half_w * 0.4), height + 0.075, 0.0),
        Vec3::splat(0.07),
        0,
    );
    let compartments = 3;
    let floor0 = board * 2.0;
    let usable = height - board * 4.0;
    let inner_w = half_w - board * 2.0 - 0.02;
    for level in 0..compartments {
        let floor_y = floor0 + usable * level as f32 / compartments as f32;
        let base_y = if level == 0 {
            floor_y
        } else {
            builder.add_block(
                Vec3::new(0.0, floor_y, 0.0),
                Vec3::new(half_w - board, board * 0.6, half_d),
            );
            floor_y + board * 0.6
        };
        let mut x = -inner_w;
        for index in 0..5 {
            let thickness = rng.range(0.055, 0.105);
            let book_h = rng.range(0.18, 0.28);
            let depth = rng.range(0.10, 0.14);
            let gap = rng.range(0.004, 0.012);
            if x + thickness * 2.0 > inner_w {
                break;
            }
            let lean = if index == 4 {
                rng.range(0.02, 0.14)
            } else {
                0.0
            };
            builder.add_box(
                Vec3::new(x + thickness, base_y + book_h * 0.5 - 0.012, 0.02),
                Vec3::new(thickness, book_h * 0.5, depth),
                Quat::from_rotation_z(lean),
            );
            x += thickness * 2.0 + gap;
        }
    }
}

pub(super) fn desk_lamp(builder: &mut Builder, rng: &mut Rng) {
    let base_r = rng.range(0.14, 0.18);
    builder.add_tube(
        &[
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 0.035, 0.0),
            Vec3::new(0.0, 0.055, 0.0),
        ],
        &[base_r, base_r * 0.92, base_r * 0.45],
        10,
    );
    let elbow = Vec3::new(
        rng.range(0.10, 0.22),
        rng.range(0.34, 0.44),
        rng.range(-0.04, 0.04),
    );
    let head = Vec3::new(
        rng.range(-0.10, 0.02),
        rng.range(0.46, 0.56),
        rng.range(0.04, 0.12),
    );
    builder.add_tube(
        &[Vec3::new(0.0, 0.05, 0.0), elbow, head],
        &[0.032, 0.028, 0.024],
        6,
    );
    builder.add_ellipsoid(elbow, Vec3::splat(0.038), 0);
    let shade_r = rng.range(0.12, 0.16);
    builder.add_tube(
        &[
            Vec3::new(head.x, head.y - 0.02, head.z),
            Vec3::new(head.x, head.y + 0.09, head.z),
        ],
        &[shade_r, shade_r * 0.42],
        10,
    );
    builder.add_ellipsoid(
        Vec3::new(head.x, head.y + 0.10, head.z),
        Vec3::splat(0.035),
        0,
    );
}
