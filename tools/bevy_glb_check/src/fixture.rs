//! Painted cube fixture shared by the builder and the texture checks.

use serde_json::{Value, json};
use simp_core::FaceId;
use std::collections::BTreeMap;
use std::path::Path;

pub const EXPECTED_SIZE: f32 = 1.0;
pub const EXPECTED_TEXTURE: u32 = 1024;
pub const SIZE_TOLERANCE: f32 = 1e-3;

pub const DEFAULT_ROUGHNESS: f32 = 0.70;
pub const FRONT_ROUGHNESS: f32 = 0.25;
pub const DEFAULT_METALNESS: f32 = 0.0;
pub const RIGHT_METALNESS: f32 = 0.85;

/// Face normal, sRGB base colour bytes and `#rrggbb` paint colour.
pub const FACE_COLORS: [([i32; 3], [u8; 3], &str); 6] = [
    ([0, 0, 1], [208, 40, 32], "#d02820"),
    ([0, 0, -1], [138, 48, 176], "#8a30b0"),
    ([-1, 0, 0], [224, 176, 32], "#e0b020"),
    ([1, 0, 0], [40, 160, 64], "#28a040"),
    ([0, 1, 0], [40, 72, 208], "#2848d0"),
    ([0, -1, 0], [208, 208, 208], "#d0d0d0"),
];

pub fn expected_roughness(normal: [i32; 3]) -> f32 {
    if normal == [0, 0, 1] {
        FRONT_ROUGHNESS
    } else {
        DEFAULT_ROUGHNESS
    }
}

pub fn expected_metalness(normal: [i32; 3]) -> f32 {
    if normal == [1, 0, 0] {
        RIGHT_METALNESS
    } else {
        DEFAULT_METALNESS
    }
}

/// glTF metallic-roughness bytes: R unused (255), G roughness, B metalness.
pub fn expected_mr_bytes(normal: [i32; 3]) -> [u8; 3] {
    [
        255,
        (expected_roughness(normal) * 255.0).round() as u8,
        (expected_metalness(normal) * 255.0).round() as u8,
    ]
}

/// Build the 1 m painted cube fixture with the command registry and export it
/// with `io.export`.
pub fn build_fixture(glb_path: &Path) -> Result<(), String> {
    let mut doc = simp_tools::Document::default();
    simp_tools::run_json(
        &mut doc,
        &json!({"id": "mesh.add_primitive", "primitive": "cube", "size": 1.0}),
    )?;
    simp_tools::run_json(
        &mut doc,
        &json!({"id": "paint.unwrap", "resolution": EXPECTED_TEXTURE}),
    )?;

    let uv = doc.paint.uv().clone();
    let mut by_normal: BTreeMap<[i32; 3], usize> = BTreeMap::new();
    for index in 0..doc.mesh.face_count() {
        let normal = doc.mesh.face_normal(FaceId::new(index as u32));
        by_normal.insert(
            [
                normal.x.round() as i32,
                normal.y.round() as i32,
                normal.z.round() as i32,
            ],
            index,
        );
    }
    let face = |normal: [i32; 3]| -> Result<usize, String> {
        by_normal
            .get(&normal)
            .copied()
            .ok_or_else(|| format!("cube has no face with normal {normal:?}"))
    };
    let front = face([0, 0, 1])?;
    let right = face([1, 0, 0])?;
    let uv_center = |index: usize| -> [f32; 2] {
        let points = &uv.faces[index];
        let count = points.len() as f32;
        [
            points.iter().map(|p| p[0]).sum::<f32>() / count,
            points.iter().map(|p| p[1]).sum::<f32>() / count,
        ]
    };

    // Map front-face local coordinates (rx right, ry up, 0..=1) to UVs.
    let front_pos = doc.mesh.face_positions(FaceId::new(front as u32));
    let front_uv = &uv.faces[front];
    let corner = |x: f32, y: f32| -> Result<[f32; 2], String> {
        for (position, uv) in front_pos.iter().zip(front_uv.iter()) {
            if (position.x - x).abs() < 1e-5 && (position.y - y).abs() < 1e-5 {
                return Ok(*uv);
            }
        }
        Err(format!("front face has no corner at ({x}, {y})"))
    };
    let c00 = corner(-0.5, -0.5)?;
    let c10 = corner(0.5, -0.5)?;
    let c01 = corner(-0.5, 0.5)?;
    let front_uv_at = |rx: f32, ry: f32| -> [f32; 2] {
        [
            c00[0] + rx * (c10[0] - c00[0]) + ry * (c01[0] - c00[0]),
            c00[1] + rx * (c10[1] - c00[1]) + ry * (c01[1] - c00[1]),
        ]
    };

    let mut commands = Vec::new();
    for (normal, _, color) in FACE_COLORS {
        let center = uv_center(face(normal)?);
        commands.push(json!({
            "id": "paint.fill", "channel": "base", "layer": 0,
            "color": color, "uv": center
        }));
    }
    commands.push(json!({
        "id": "paint.fill", "channel": "roughness", "layer": 0,
        "value": DEFAULT_ROUGHNESS
    }));
    commands.push(json!({
        "id": "paint.fill", "channel": "roughness", "layer": 0,
        "value": FRONT_ROUGHNESS, "uv": uv_center(front)
    }));
    commands.push(json!({
        "id": "paint.fill", "channel": "metalness", "layer": 0,
        "value": DEFAULT_METALNESS
    }));
    commands.push(json!({
        "id": "paint.fill", "channel": "metalness", "layer": 0,
        "value": RIGHT_METALNESS, "uv": uv_center(right)
    }));

    // Raised bar: rx 0.15..=0.85 at ry 0.70, radius 0.035.
    let bar: Vec<Value> = (0..=70)
        .map(|step| {
            let rx = 0.15 + 0.70 * step as f32 / 70.0;
            json!({"uv": front_uv_at(rx, 0.70), "pressure": 1.0})
        })
        .collect();
    commands.push(json!({
        "id": "paint.stroke", "channel": "height", "layer": 0,
        "value": 1.0, "radius": 0.035, "hardness": 0.5, "flow": 1.0,
        "opacity": 1.0, "invert": false, "dabs": bar
    }));
    // Sunken groove: rx 0.30, ry 0.15..=0.50, radius 0.03, invert true.
    let groove: Vec<Value> = (0..=50)
        .map(|step| {
            let ry = 0.15 + 0.35 * step as f32 / 50.0;
            json!({"uv": front_uv_at(0.30, ry), "pressure": 1.0})
        })
        .collect();
    commands.push(json!({
        "id": "paint.stroke", "channel": "height", "layer": 0,
        "value": 1.0, "radius": 0.03, "hardness": 0.5, "flow": 1.0,
        "opacity": 1.0, "invert": true, "dabs": groove
    }));
    // Raised dot: rx 0.72, ry 0.30, radius 0.045.
    commands.push(json!({
        "id": "paint.stroke", "channel": "height", "layer": 0,
        "value": 1.0, "radius": 0.045, "hardness": 0.5, "flow": 1.0,
        "opacity": 1.0, "invert": false,
        "dabs": [{"uv": front_uv_at(0.72, 0.30), "pressure": 1.0}]
    }));
    simp_tools::run_script(&mut doc, &Value::Array(commands))?;

    let report = simp_tools::check_document(&doc);
    if !report.ok {
        return Err(format!(
            "fixture check failed: {}",
            report.problems.join("; ")
        ));
    }
    if report.paint_resolution != EXPECTED_TEXTURE
        || report.paint_layers != 4
        || report.paint_uv_faces != 6
        || report.paint_uv_problems != 0
    {
        return Err(format!(
            "fixture paint check unexpected: {} px, {} layers, {} UV faces, {} problems",
            report.paint_resolution,
            report.paint_layers,
            report.paint_uv_faces,
            report.paint_uv_problems
        ));
    }

    simp_tools::run_json(
        &mut doc,
        &json!({
            "id": "io.export",
            "format": "glb",
            "path": glb_path.to_string_lossy()
        }),
    )?;
    Ok(())
}
