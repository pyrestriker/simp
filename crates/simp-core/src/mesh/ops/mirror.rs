//! Mirror the mesh across an axis plane through the origin.

use std::collections::{BTreeSet, HashMap};

use glam::Vec3;

use super::{Axis, OpError};
use crate::mesh::{FaceId, Mesh, MeshError, Selection};

/// Positions this close to the plane count as on it.
const ON_PLANE: f32 = 1e-6;

/// Add the mirrored copy across the plane through the origin. With `weld`, the
/// vertices on the plane are shared instead of doubled.
///
/// The mirrored faces take the reverse winding, because a mirror flips
/// orientation. A face that lies in the plane is replaced by its mirror, so the
/// solid stays closed along the seam. Returns the mirrored faces.
pub fn mirror(mesh: &mut Mesh, axis: Axis, weld: bool) -> Result<Selection, OpError> {
    if mesh.is_empty() {
        return Err(OpError::EmptySelection);
    }
    let mut polys = mesh.to_polys();
    let source = polys.positions.clone();

    let on_plane = |p: Vec3| match axis {
        Axis::X => p.x.abs() <= ON_PLANE,
        Axis::Y => p.y.abs() <= ON_PLANE,
        Axis::Z => p.z.abs() <= ON_PLANE,
    };
    let flip = |p: Vec3| match axis {
        Axis::X => Vec3::new(-p.x, p.y, p.z),
        Axis::Y => Vec3::new(p.x, -p.y, p.z),
        Axis::Z => Vec3::new(p.x, p.y, -p.z),
    };

    // Original vertex -> the vertex its mirrored copy uses.
    let mut mirrored_vert: HashMap<u32, u32> = HashMap::new();
    for (i, p) in source.iter().enumerate() {
        let id = i as u32;
        let mapped = if weld && on_plane(*p) {
            id
        } else {
            polys.add_vert(flip(*p))
        };
        mirrored_vert.insert(id, mapped);
    }

    let originals = polys.faces.clone();
    let mut faces = Vec::with_capacity(originals.len() * 2);
    let mut added: BTreeSet<FaceId> = BTreeSet::new();
    for face in originals {
        // A face in the plane is the seam itself. In the welded result it
        // becomes an interior plane, so it goes away instead of doubling.
        if weld && face.iter().all(|v| on_plane(source[*v as usize])) {
            continue;
        }
        faces.push(face.clone());
        let mut mirrored: Vec<u32> = face.iter().map(|v| mirrored_vert[v]).collect();
        mirrored.reverse();
        if mirrored.len() >= 3 {
            added.insert(FaceId::new(faces.len() as u32));
            faces.push(mirrored);
        }
    }
    polys.faces = faces;
    // Welding on the plane can join two fans that only touch at one point.
    polys.split_pinched_vertices();
    polys.compact();

    *mesh = polys.to_mesh().map_err(|err| match err {
        MeshError::NonManifoldEdge(_, _) if weld => {
            OpError::Unsupported("the mesh crosses the mirror plane; cut it at the seam first")
        }
        other => OpError::Mesh(other),
    })?;
    Ok(Selection::faces(added))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::tests::unit_cube;
    use crate::mesh::validate;

    #[test]
    fn mirroring_a_cube_without_weld_doubles_it() {
        let mut mesh = unit_cube();
        // Move the cube off the plane so nothing sits on it.
        mesh.translate(Vec3::new(0.5, 0.0, 0.0));
        let selection = mirror(&mut mesh, Axis::X, false).unwrap();
        assert_eq!(mesh.face_count(), 12);
        assert_eq!(mesh.vert_count(), 16);
        assert_eq!(selection.faces.len(), 6);
        let (min, max) = mesh.bounds().unwrap();
        assert!((min.x + 1.0).abs() < 1e-5, "min x {min:?}");
        assert!((max.x - 1.0).abs() < 1e-5, "max x {max:?}");
        assert!(validate::check(&mesh).is_ok());

        // The mirrored copy keeps outward normals.
        for f in 6..12 {
            let face = FaceId::new(f);
            let n = mesh.face_normal(face);
            let c = mesh.face_centroid(face);
            assert!(n.dot(c) > 0.0, "mirrored face {f} points inwards");
        }
    }

    #[test]
    fn welding_on_the_plane_keeps_the_seam_shared() {
        // A cube shifted by half sits against the plane, so the seam welds and
        // the solid becomes a 2 m box with the seam faces replaced.
        let mut mesh = unit_cube();
        mesh.translate(Vec3::new(0.5, 0.0, 0.0));
        mirror(&mut mesh, Axis::X, true).unwrap();
        assert_eq!(mesh.face_count(), 10, "the in-plane cap is replaced");
        assert_eq!(
            mesh.vert_count(),
            12,
            "the four verts on the plane are shared"
        );
        assert!(
            mesh.boundary_edges().is_empty(),
            "a welded mirror is closed"
        );
        let (min, max) = mesh.bounds().unwrap();
        assert!((min.x + 1.0).abs() < 1e-5 && (max.x - 1.0).abs() < 1e-5);
        assert!(validate::check(&mesh).is_ok());
    }

    #[test]
    fn an_empty_mesh_is_refused() {
        let mut mesh = Mesh::default();
        assert_eq!(
            mirror(&mut mesh, Axis::Z, true),
            Err(OpError::EmptySelection)
        );
    }
}
