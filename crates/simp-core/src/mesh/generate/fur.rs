//! Fur coat placement and growth helpers for furry generators.

use glam::Vec3;

use crate::hair::{Hair, HairModel, HairSettings};
use crate::mesh::{FaceId, Mesh, Selection};

/// Where a generated fur layer grows.
#[derive(Clone, Copy)]
enum FurPlacement {
    /// The whole coat, except faces that look down at the ground.
    Coat,
    /// Only upward-facing faces, for rugs and pads.
    Top,
}

/// One generator's fur coat settings. Lengths and widths are fractions of the
/// generator `size` before they are clamped to the hair limits.
pub(super) struct FurStyle {
    placement: FurPlacement,
    count: usize,
    segments: usize,
    length: f32,
    width: f32,
    curl: f32,
    color: [u8; 3],
    roughness: f32,
    stiffness: f32,
}

impl FurStyle {
    #[cfg(test)]
    pub(super) fn guide_count(&self) -> usize {
        self.count
    }
}

/// Fur coat settings for generators that grow a Fur hair layer.
pub(super) fn fur_style(kind: &str) -> Option<FurStyle> {
    let (placement, count, segments, length, width, curl, color, roughness, stiffness) = match kind
    {
        "biped" => (
            FurPlacement::Coat,
            360,
            3,
            0.055,
            0.024,
            0.18,
            [0x7a, 0x60, 0x48],
            0.82,
            0.38,
        ),
        "biped_sasquatch" => (
            FurPlacement::Coat,
            460,
            4,
            0.100,
            0.030,
            0.34,
            [0x4a, 0x37, 0x29],
            0.86,
            0.30,
        ),
        "quadruped" => (
            FurPlacement::Coat,
            360,
            3,
            0.060,
            0.026,
            0.20,
            [0x8a, 0x6b, 0x4b],
            0.82,
            0.38,
        ),
        "dog" => (
            FurPlacement::Coat,
            380,
            3,
            0.065,
            0.027,
            0.20,
            [0x9a, 0x6a, 0x3e],
            0.82,
            0.38,
        ),
        "cat" => (
            FurPlacement::Coat,
            360,
            3,
            0.050,
            0.023,
            0.16,
            [0xb7, 0x87, 0x5a],
            0.78,
            0.44,
        ),
        "bear" => (
            FurPlacement::Coat,
            420,
            3,
            0.080,
            0.032,
            0.22,
            [0x5b, 0x3f, 0x2c],
            0.84,
            0.34,
        ),
        "fox" => (
            FurPlacement::Coat,
            380,
            3,
            0.065,
            0.027,
            0.20,
            [0xc5, 0x6d, 0x29],
            0.82,
            0.38,
        ),
        "koala" => (
            FurPlacement::Coat,
            380,
            3,
            0.065,
            0.028,
            0.20,
            [0x8b, 0x93, 0x9a],
            0.84,
            0.36,
        ),
        "capybara" => (
            FurPlacement::Coat,
            360,
            3,
            0.045,
            0.024,
            0.14,
            [0x86, 0x62, 0x42],
            0.84,
            0.46,
        ),
        "carpet" => (
            FurPlacement::Top,
            480,
            3,
            0.060,
            0.028,
            0.30,
            [0x8d, 0x3b, 0x36],
            0.88,
            0.32,
        ),
        _ => return None,
    };
    Some(FurStyle {
        placement,
        count,
        segments,
        length,
        width,
        curl,
        color,
        roughness,
        stiffness,
    })
}

fn face_area(mesh: &Mesh, face: FaceId) -> f32 {
    let verts = mesh.face_verts(face);
    if verts.len() < 3 {
        return 0.0;
    }
    let origin = mesh.position(verts[0]);
    let mut area = 0.0;
    for index in 1..verts.len() - 1 {
        let b = mesh.position(verts[index]);
        let c = mesh.position(verts[index + 1]);
        area += (b - origin).cross(c - origin).length() * 0.5;
    }
    area
}

/// Grow the fur coat on the selected faces with the Fur hair model. Faces
/// whose centre is inside a bare spot are skipped, and roots that still land
/// inside one are dropped so eyes and noses stay clear.
pub(super) fn fur_hair(
    mesh: &Mesh,
    style: &FurStyle,
    bare: &[(Vec3, f32)],
    seed: u32,
    size: f32,
) -> Result<Hair, String> {
    let min_area = 0.00065 * size * size;
    let mut faces = Vec::new();
    for index in 0..mesh.face_count() {
        let face = FaceId::new(index as u32);
        let normal = mesh.face_normal(face);
        if normal.length_squared() < 0.5 {
            continue;
        }
        let keep = match style.placement {
            FurPlacement::Coat => normal.y > -0.45,
            FurPlacement::Top => normal.y > 0.6,
        };
        if !keep || face_area(mesh, face) < min_area {
            continue;
        }
        let verts = mesh.face_verts(face);
        let center = verts
            .iter()
            .map(|&vert| mesh.position(vert))
            .fold(Vec3::ZERO, |sum, point| sum + point)
            / verts.len().max(1) as f32;
        if bare
            .iter()
            .any(|(spot, radius)| center.distance_squared(*spot) < *radius * *radius)
        {
            continue;
        }
        faces.push(face);
    }
    if faces.is_empty() {
        return Err("the generator found no faces for fur".into());
    }
    let settings = HairSettings {
        count: style.count,
        segments: style.segments,
        length: (style.length * size).clamp(0.01, 2.0),
        width: (style.width * size).clamp(0.002, 0.05),
        curl: style.curl,
        seed,
        color: style.color,
        roughness: style.roughness,
        model: HairModel::Fur,
        stiffness: style.stiffness,
    };
    let mut hair = Hair::new(settings);
    hair.grow(mesh, &Selection::faces(faces))
        .map_err(|error| format!("fur: {error}"))?;
    if !bare.is_empty() {
        hair.guides_mut().retain(|guide| {
            let root = guide.root();
            bare.iter()
                .all(|(spot, radius)| root.distance_squared(*spot) >= *radius * *radius)
        });
    }
    if hair.ribbon_problem().is_some() {
        return Err("the generator produced bad fur ribbons".into());
    }
    Ok(hair)
}
