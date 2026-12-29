//! Pre-export bake: turn the mesh polygons and hair guides into triangles.
//!
//! GLB, OBJ and card export use this one step, so they share ear-clipped mesh
//! triangles, soft normals split by angle and edge override, hair ribbon
//! triangles and rejection rules. Features that store procedural data (a
//! height map to normal map, subdivision or skin data) bake here before
//! writers read the result.

use crate::check;
use crate::hair::Hair;
use crate::mesh::Mesh;
use crate::paint::{Channel, Paint};
use crate::smooth::normals::corner_normals;
use crate::tri::TriMesh;

/// Final RGBA8 maps for a painted mesh, ready to encode as PNG.
#[derive(Clone, Debug, PartialEq)]
pub struct BakedPaint {
    pub resolution: u32,
    /// sRGB base colour.
    pub base: Vec<u8>,
    /// glTF metallic-roughness: R 255, G roughness, B metalness, A 255.
    pub metallic_roughness: Vec<u8>,
    /// Tangent-space normal map baked from the height channel (glTF/OpenGL
    /// +Y up).
    pub normal: Vec<u8>,
    /// Grayscale occlusion map (R=G=B=occlusion, A 255), present when the
    /// occlusion channel has painted texels.
    pub occlusion: Option<Vec<u8>>,
    /// sRGB emissive map, present when the emissive channel has painted texels.
    pub emissive: Option<Vec<u8>>,
}

impl BakedPaint {
    /// glTF occlusion-roughness-metalness map: R occlusion (255 when the
    /// occlusion map is absent), G roughness, B metalness, A 255.
    pub fn orm_rgba(&self) -> Vec<u8> {
        let mut out = self.metallic_roughness.clone();
        for (index, pixel) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let at = index * 4;
            pixel[0] = self
                .occlusion
                .as_ref()
                .map_or(255, |occlusion| occlusion[at]);
            pixel[3] = 255;
        }
        out
    }
}

/// Mesh and hair triangles ready for export or card baking.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BakedGeometry {
    pub mesh: TriMesh,
    pub hair: TriMesh,
    /// Final paint maps when the mesh has an active paint layer.
    pub paint: Option<BakedPaint>,
}

impl BakedGeometry {
    /// True when neither the mesh nor the hair has a triangle.
    pub fn is_empty(&self) -> bool {
        self.mesh.is_empty() && self.hair.is_empty()
    }

    /// Triangles in the mesh and hair together.
    pub fn triangle_count(&self) -> usize {
        self.mesh.triangle_count() + self.hair.triangle_count()
    }
}

/// Bake mesh faces with ear clipping and soft normals, plus hair ribbons.
///
/// Normals follow the mesh angle threshold and per-edge overrides, so a hard
/// mesh exports flat face normals and a smooth mesh exports shared corner
/// normals. Returns the first problem: malformed hair guides, non-finite or
/// zero-area mesh faces, or a zero-area/non-finite triangle. An empty scene
/// returns an empty bake; the caller chooses the refusal text.
pub fn bake(mesh: &Mesh, hair: &Hair) -> Result<BakedGeometry, String> {
    bake_with_paint(mesh, hair, None)
}

/// Bake mesh, hair and optional paint maps.
///
/// When `paint` is active it must match the mesh; its UVs are copied onto the
/// baked mesh corners and its composited maps are returned in `paint`.
pub fn bake_with_paint(
    mesh: &Mesh,
    hair: &Hair,
    paint: Option<&Paint>,
) -> Result<BakedGeometry, String> {
    bake_with_paint_at(mesh, hair, paint, None)
}

/// Bake mesh, hair and optional paint maps at an optional Vector bake side.
///
/// `bake_resolution` is accepted only for an active Vector paint state; it
/// selects the offline map side and leaves the preview resolution unchanged.
pub fn bake_with_paint_at(
    mesh: &Mesh,
    hair: &Hair,
    paint: Option<&Paint>,
    bake_resolution: Option<u32>,
) -> Result<BakedGeometry, String> {
    if let Some(problem) = hair.ribbon_problem() {
        return Err(problem);
    }
    if mesh.positions().any(|point| !point.is_finite()) {
        return Err("mesh positions are not finite".into());
    }
    let active_paint = paint.filter(|paint| paint.is_active());
    if let Some(paint) = active_paint {
        paint.validate(mesh)?;
    }
    if let Some(requested) = bake_resolution {
        let Some(paint) = active_paint else {
            return Err("bake resolution needs an active Vector paint state".into());
        };
        if !paint.is_vector() {
            return Err("bake resolution is only for Vector paint".into());
        }
        if !(crate::paint::MIN_RESOLUTION..=crate::paint::VECTOR_MAX_BAKE_RESOLUTION)
            .contains(&requested)
        {
            return Err(format!(
                "bake resolution must be between {} and {}",
                crate::paint::MIN_RESOLUTION,
                crate::paint::VECTOR_MAX_BAKE_RESOLUTION
            ));
        }
    }
    let mut tri = mesh.try_to_triangles()?;
    let normals = corner_normals(mesh);
    let mut base = 0;
    for face_normals in &normals {
        for (corner, normal) in face_normals.iter().enumerate() {
            tri.normals[base + corner] = normal.to_array();
        }
        base += face_normals.len();
    }
    if let Some(paint) = active_paint {
        tri.uvs = paint
            .uv()
            .faces
            .iter()
            .flat_map(|face| face.iter().copied())
            .collect();
    }
    let hair = hair.ribbons();
    if let Some(problem) = check::first_triangle_problem("mesh triangle", &tri) {
        return Err(problem);
    }
    if let Some(problem) = check::first_triangle_problem("hair ribbon triangle", &hair) {
        return Err(problem);
    }
    let paint = match active_paint {
        Some(paint) => {
            let resolution = if paint.is_vector() {
                bake_resolution.unwrap_or_else(|| paint.resolution())
            } else {
                paint.resolution()
            };
            let occlusion = if paint.channel_painted(Channel::Occlusion) {
                Some(paint.composite_checked(Channel::Occlusion, resolution)?)
            } else {
                None
            };
            let emissive = if paint.channel_painted(Channel::Emissive) {
                Some(paint.composite_checked(Channel::Emissive, resolution)?)
            } else {
                None
            };
            Some(BakedPaint {
                resolution,
                base: paint.composite_checked(Channel::Base, resolution)?,
                metallic_roughness: paint.metallic_roughness_checked(resolution)?,
                normal: paint.normal_checked(resolution)?,
                occlusion,
                emissive,
            })
        }
        None => None,
    };
    Ok(BakedGeometry {
        mesh: tri,
        hair,
        paint,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hair::{Guide, HairSettings};
    use crate::mesh::{FaceId, Selection, primitives};
    use glam::Vec3;

    #[test]
    fn bake_mesh_and_hair_triangles() {
        let mesh = primitives::cube(1.0);
        let mut hair = Hair::new(HairSettings {
            count: 4,
            segments: 3,
            ..HairSettings::default()
        });
        hair.grow(&mesh, &Selection::faces([FaceId::new(0)]))
            .expect("grow");
        let baked = bake(&mesh, &hair).expect("bake");
        assert_eq!(baked.mesh.triangle_count(), mesh.triangle_count());
        assert_eq!(baked.hair.triangle_count(), hair.triangle_count());
        assert_eq!(
            baked.triangle_count(),
            mesh.triangle_count() + hair.triangle_count()
        );
        assert!(baked.mesh.is_finite() && baked.hair.is_finite());
    }

    #[test]
    fn bake_writes_soft_normals_when_the_angle_allows() {
        let mut mesh = primitives::cube(1.0);
        let flat = bake(&mesh, &Hair::default()).expect("flat bake");
        let corner = Vec3::new(0.5, 0.5, 0.5);
        let index = flat
            .mesh
            .positions
            .iter()
            .position(|p| Vec3::from_array(*p).distance(corner) < 1e-5)
            .expect("a cube corner");
        let face = Vec3::from_array(flat.mesh.normals[index]);
        assert!(
            face.x.abs() > 0.99 || face.y.abs() > 0.99 || face.z.abs() > 0.99,
            "the default angle keeps the cube hard: {face:?}"
        );

        mesh.set_shade_angle_deg(180.0).expect("angle");
        let soft = bake(&mesh, &Hair::default()).expect("soft bake");
        let index = soft
            .mesh
            .positions
            .iter()
            .position(|p| Vec3::from_array(*p).distance(corner) < 1e-5)
            .expect("a cube corner");
        let smooth = Vec3::from_array(soft.mesh.normals[index]);
        let diagonal = Vec3::ONE.normalize();
        assert!(
            smooth.dot(diagonal) > 0.99,
            "the soft bake follows the cube diagonal: {smooth:?}"
        );
    }

    #[test]
    fn bake_rejects_zero_area_hair_ribbons() {
        let mesh = primitives::cube(1.0);
        let mut hair = Hair::new(HairSettings {
            segments: 3,
            ..HairSettings::default()
        });
        hair.guides_mut().push(Guide {
            points: vec![Vec3::ZERO, Vec3::Y, Vec3::Y, Vec3::Y * 2.0],
            root_normal: Vec3::Y,
        });
        let error = bake(&mesh, &hair).expect_err("zero-area ribbons");
        assert!(error.contains("hair ribbon triangle"), "{error}");
        assert!(error.contains("zero"), "{error}");
    }

    #[test]
    fn bake_returns_empty_for_an_empty_scene() {
        let baked = bake(&Mesh::default(), &Hair::default()).expect("empty bake");
        assert!(baked.is_empty());
        assert_eq!(baked.triangle_count(), 0);
    }

    #[test]
    fn bake_writes_optional_occlusion_and_emissive_maps() {
        let mesh = primitives::cube(1.0);
        let mut paint = Paint::unwrap(&mesh, 64).expect("unwrap");
        let baked = bake_with_paint(&mesh, &Hair::default(), Some(&paint)).expect("bake plain");
        let maps = baked.paint.expect("maps");
        assert!(maps.occlusion.is_none());
        assert!(maps.emissive.is_none());
        assert_eq!(maps.orm_rgba(), maps.metallic_roughness);

        for (channel, color, value) in [
            (Channel::Occlusion, [0, 0, 0], 0.25),
            (Channel::Emissive, [200, 80, 10], 1.0),
        ] {
            paint
                .fill(&crate::PaintFillOptions {
                    channel,
                    layer: 0,
                    color,
                    value,
                    erase: false,
                    invert: false,
                    uv: None,
                })
                .expect("fill channel");
        }
        let baked = bake_with_paint(&mesh, &Hair::default(), Some(&paint)).expect("bake maps");
        let maps = baked.paint.expect("maps");
        let occlusion = maps.occlusion.as_ref().expect("occlusion map");
        let emissive = maps.emissive.as_ref().expect("emissive map");
        assert_eq!(occlusion.len(), 64 * 64 * 4);
        assert_eq!(emissive.len(), 64 * 64 * 4);
        let covered = paint
            .coverage()
            .iter()
            .position(|value| *value != 0)
            .expect("covered texel");
        let at = covered * 4;
        assert_eq!(&occlusion[at..at + 4], &[64, 64, 64, 255]);
        assert_eq!(&emissive[at..at + 4], &[200, 80, 10, 255]);
        let orm = maps.orm_rgba();
        assert_eq!(orm[at], 64);
        assert_eq!(orm[at + 1], maps.metallic_roughness[at + 1]);
        assert_eq!(orm[at + 2], maps.metallic_roughness[at + 2]);
        assert_eq!(orm[at + 3], 255);
    }
}
