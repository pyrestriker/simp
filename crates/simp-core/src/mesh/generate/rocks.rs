//! Rock, crystal and ore generators.

use std::f32::consts::TAU;

use glam::Vec3;

use super::{Builder, Rng};

pub(super) fn rock(builder: &mut Builder, rng: &mut Rng) {
    for index in 0..3 {
        let angle = index as f32 * 2.1 + rng.range(-0.4, 0.4);
        let distance = if index == 0 {
            0.0
        } else {
            rng.range(0.26, 0.38)
        };
        let scale = if index == 0 {
            1.0
        } else {
            rng.range(0.42, 0.68)
        };
        let radii = Vec3::new(
            rng.range(0.30, 0.38) * scale,
            rng.range(0.22, 0.32) * scale,
            rng.range(0.28, 0.36) * scale,
        );
        let center = Vec3::new(
            angle.cos() * distance,
            radii.y * 0.78,
            angle.sin() * distance,
        );
        builder.add_rock(center, radii, 0, rng.range(0.12, 0.24), rng);
    }
}

pub(super) fn boulder(builder: &mut Builder, rng: &mut Rng) {
    let roughness = rng.range(0.14, 0.24);
    let main = Vec3::new(
        rng.range(0.42, 0.52),
        rng.range(0.34, 0.44),
        rng.range(0.38, 0.48),
    );
    builder.add_rock(Vec3::new(0.0, main.y * 0.85, 0.0), main, 0, roughness, rng);
    for _ in 0..2 {
        let angle = rng.range(0.0, TAU);
        let r = rng.range(0.10, 0.17);
        let radii = Vec3::new(r, r * rng.range(0.7, 0.95), r * rng.range(0.8, 1.05));
        let dist = main.x + r * 0.35;
        builder.add_rock(
            Vec3::new(angle.cos() * dist, radii.y * 0.8, angle.sin() * dist),
            radii,
            0,
            roughness,
            rng,
        );
    }
}

pub(super) fn crystal_cluster(builder: &mut Builder, rng: &mut Rng) {
    builder.add_rock(
        Vec3::new(0.0, 0.10, 0.0),
        Vec3::new(
            rng.range(0.36, 0.44),
            rng.range(0.11, 0.15),
            rng.range(0.34, 0.42),
        ),
        0,
        0.16,
        rng,
    );
    let crystals = 6;
    for index in 0..crystals {
        let angle = index as f32 * TAU / crystals as f32 + rng.range(-0.3, 0.3);
        let distance = if index == 0 {
            0.0
        } else {
            rng.range(0.10, 0.24)
        };
        let base = Vec3::new(angle.cos() * distance, 0.10, angle.sin() * distance);
        let height = if index == 0 {
            rng.range(0.52, 0.68)
        } else {
            rng.range(0.26, 0.46)
        };
        let lean = if index == 0 {
            0.04
        } else {
            rng.range(0.10, 0.26)
        };
        let radius = if index == 0 {
            rng.range(0.085, 0.105)
        } else {
            rng.range(0.05, 0.08)
        };
        let tip = base + Vec3::new(angle.cos() * lean, height, angle.sin() * lean);
        builder.add_tube(
            &[base, base.lerp(tip, 0.08), base.lerp(tip, 0.82), tip],
            &[radius * 0.86, radius, radius, radius * 0.14],
            6,
        );
    }
}

pub(super) fn gem(builder: &mut Builder, rng: &mut Rng) {
    let girdle = rng.range(0.34, 0.42);
    let height = rng.range(0.62, 0.78);
    let table = rng.range(0.42, 0.56) * girdle;
    let girdle_y = height * rng.range(0.42, 0.5);
    let crown_y = girdle_y + (height - girdle_y) * 0.35;
    let tilt = rng.range(-0.10, 0.10);
    builder.add_tube(
        &[
            Vec3::new(0.0, 0.02, 0.0),
            Vec3::new(0.0, girdle_y, 0.0),
            Vec3::new(0.0, crown_y, 0.0),
            Vec3::new(tilt, height, 0.0),
        ],
        &[girdle * 0.05, girdle, girdle, table],
        8,
    );
    let small = rng.range(0.16, 0.22);
    let sx = rng.range(0.30, 0.40) * if rng.unit() < 0.5 { -1.0 } else { 1.0 };
    builder.add_tube(
        &[
            Vec3::new(sx, 0.01, 0.12),
            Vec3::new(sx, small * 0.8, 0.12),
            Vec3::new(sx, small * 1.3, 0.12),
        ],
        &[small * 0.06, small, small * 0.5],
        8,
    );
}

pub(super) fn geode(builder: &mut Builder, rng: &mut Rng) {
    let rim = rng.range(0.44, 0.52);
    let depth = rng.range(0.34, 0.42);
    builder.add_tube(
        &[
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, depth * 0.45, 0.0),
            Vec3::new(0.0, depth * 0.85, 0.0),
            Vec3::new(0.0, depth, 0.0),
        ],
        &[rim * 0.40, rim * 0.76, rim * 0.96, rim],
        10,
    );
    let crystals = 7;
    for index in 0..crystals {
        let angle = index as f32 * TAU / crystals as f32 + rng.range(-0.35, 0.35);
        let distance = if index == 0 {
            0.0
        } else {
            rng.range(0.08, 0.30)
        };
        let base = Vec3::new(angle.cos() * distance, depth * 0.72, angle.sin() * distance);
        let height = rng.range(0.22, 0.40);
        let lean = rng.range(0.02, 0.10);
        let radius = rng.range(0.038, 0.06);
        let tip = base + Vec3::new(angle.cos() * lean, height, angle.sin() * lean);
        builder.add_tube(
            &[base, base.lerp(tip, 0.2), base.lerp(tip, 0.84), tip],
            &[radius * 0.8, radius, radius, radius * 0.12],
            6,
        );
    }
}

pub(super) fn ore_cluster(builder: &mut Builder, rng: &mut Rng) {
    let radii = Vec3::new(
        rng.range(0.38, 0.46),
        rng.range(0.28, 0.36),
        rng.range(0.34, 0.42),
    );
    let center = Vec3::new(0.0, radii.y * 0.85, 0.0);
    builder.add_rock(center, radii, 0, 0.15, rng);
    let nuggets = 6;
    for index in 0..nuggets {
        let angle = index as f32 * TAU / nuggets as f32 + rng.range(-0.4, 0.4);
        let pitch = rng.range(0.15, 1.05);
        let dir = Vec3::new(
            angle.cos() * pitch.cos(),
            pitch.sin(),
            angle.sin() * pitch.cos(),
        );
        let surface = center + Vec3::new(dir.x * radii.x, dir.y * radii.y, dir.z * radii.z);
        let size = rng.range(0.055, 0.10);
        let outward = (surface - center).normalize_or_zero();
        let tangent = if outward.y.abs() > 0.9 {
            Vec3::X
        } else {
            Vec3::Y
        };
        builder.add_diamond(
            surface + outward * size * 0.25,
            outward,
            tangent,
            size,
            size * rng.range(0.7, 1.0),
            size * 0.75,
        );
    }
}
