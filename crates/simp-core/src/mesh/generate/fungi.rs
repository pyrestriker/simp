//! Mushroom generator.

use glam::Vec3;

use super::{Builder, Rng};

pub(super) fn mushroom(builder: &mut Builder, rng: &mut Rng) {
    for index in 0..3 {
        let angle = index as f32 * 2.4 + rng.range(-0.3, 0.3);
        let distance = if index == 0 {
            0.0
        } else {
            rng.range(0.16, 0.26)
        };
        let base = Vec3::new(angle.cos() * distance, 0.0, angle.sin() * distance);
        let height = if index == 0 {
            rng.range(0.38, 0.48)
        } else {
            rng.range(0.22, 0.34)
        };
        let stem_radius = if index == 0 { 0.055 } else { 0.035 };
        let cap_radius = if index == 0 {
            rng.range(0.18, 0.23)
        } else {
            rng.range(0.11, 0.16)
        };
        let lean = Vec3::new(rng.range(-0.04, 0.04), 0.0, rng.range(-0.04, 0.04));
        let top = base + Vec3::new(0.0, height, 0.0) + lean;
        let start = builder.position_count();
        builder.add_tube(
            &[
                base,
                base + Vec3::new(0.0, height * 0.5, 0.0) + lean * 0.5,
                top,
            ],
            &[stem_radius, stem_radius * 0.85, stem_radius * 0.7],
            5,
        );
        builder.add_ellipsoid(
            top + Vec3::new(0.0, cap_radius * 0.25, 0.0),
            Vec3::new(cap_radius, cap_radius * 0.55, cap_radius),
            0,
        );
        builder.settle_y_since(start, 0.0);
    }
}
