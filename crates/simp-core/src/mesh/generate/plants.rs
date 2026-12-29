//! Plant and fern generators.

use std::f32::consts::TAU;

use glam::Vec3;

use super::{Builder, Rng, trunk_point_at_height};

pub(super) fn plant(builder: &mut Builder, rng: &mut Rng) {
    let stem_h = rng.range(0.50, 0.82);
    let lean_x = rng.range(-0.07, 0.07);
    let lean_z = rng.range(-0.07, 0.07);
    let stem_r = rng.range(0.035, 0.058);
    let stem = [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(
            lean_x * 0.35 + rng.range(-0.015, 0.015),
            stem_h * 0.38,
            lean_z * 0.35 + rng.range(-0.015, 0.015),
        ),
        Vec3::new(lean_x * 0.70, stem_h * 0.72, lean_z * 0.70),
        Vec3::new(lean_x, stem_h, lean_z),
    ];
    builder.add_tube(
        &stem,
        &[stem_r, stem_r * 0.86, stem_r * 0.70, stem_r * 0.46],
        5,
    );
    let leaves = 4 + (rng.unit() * 4.0) as usize;
    let spread = rng.range(0.78, 1.25);
    let base_angle = rng.range(0.0, TAU);
    for index in 0..leaves {
        let t = (index as f32 + 0.5) / leaves as f32;
        let y = 0.12 * stem_h + 0.70 * stem_h * t;
        let base = trunk_point_at_height(&stem, y);
        let angle = base_angle + index as f32 * 2.4 + rng.range(-0.35, 0.35);
        let rise = rng.range(0.25, 0.85) + rng.range(-0.12, 0.16);
        let direction = Vec3::new(angle.cos() * 0.8, rise, angle.sin() * 0.8).normalize();
        let length = rng.range(0.20, 0.36) * spread * (1.0 - 0.28 * t);
        let width = rng.range(0.09, 0.17);
        let center = base + direction * (length * 0.5);
        let side = Vec3::new(-angle.sin(), 0.0, angle.cos());
        builder.add_diamond(center, direction, side, length * 0.5, width * 0.5, 0.012);
    }
    let top_direction = Vec3::new(rng.range(-0.22, 0.22), 1.0, rng.range(-0.22, 0.22)).normalize();
    let top_len = rng.range(0.08, 0.15) * spread;
    builder.add_diamond(
        Vec3::new(lean_x, stem_h, lean_z) + top_direction * top_len,
        top_direction,
        Vec3::X,
        top_len,
        top_len * rng.range(0.4, 0.62),
        0.012,
    );
}

pub(super) fn fern(builder: &mut Builder, rng: &mut Rng) {
    let fronds = 5;
    for index in 0..fronds {
        let angle = index as f32 * TAU / fronds as f32 + rng.range(-0.2, 0.2);
        let length = rng.range(0.45, 0.65);
        let lift = rng.range(0.25, 0.40);
        let direction = Vec3::new(angle.cos(), 0.0, angle.sin());
        let start = builder.position_count();
        let points = [
            Vec3::new(0.0, 0.02, 0.0),
            direction * (length * 0.25) + Vec3::Y * (lift * 0.55),
            direction * (length * 0.55) + Vec3::Y * lift,
            direction * (length * 0.85) + Vec3::Y * (lift * 0.75),
            direction * length + Vec3::Y * (lift * 0.35),
        ];
        builder.add_tube(&points, &[0.028, 0.024, 0.02, 0.015, 0.008], 4);
        for segment in 1..4 {
            let point = points[segment];
            let tangent = (points[segment + 1] - points[segment - 1]).normalize_or_zero();
            let side = tangent.cross(Vec3::Y).normalize_or_zero();
            if side.length_squared() < 0.5 {
                continue;
            }
            for sign in [-1.0, 1.0] {
                let leaf_direction = (side * sign + tangent * 0.35 + Vec3::Y * 0.1).normalize();
                let leaf_length = rng.range(0.10, 0.16) * (1.0 - 0.15 * segment as f32);
                let center = point + leaf_direction * (leaf_length * 0.5);
                builder.add_diamond(
                    center,
                    leaf_direction,
                    tangent,
                    leaf_length * 0.5,
                    leaf_length * 0.22,
                    0.008,
                );
            }
        }
        builder.settle_y_since(start, 0.0);
    }
}
