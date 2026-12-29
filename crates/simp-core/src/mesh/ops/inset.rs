//! Inset selected faces: a smaller copy inside, joined by a ring of quads.

use std::collections::BTreeSet;

use super::OpError;
use crate::mesh::{FaceId, Mesh, Selection};

/// Move each selected face's corners in by `thickness` metres towards the face
/// centre, and fill the gap with one quad per edge. Returns the inner faces.
///
/// Each face is inset on its own. Two selected faces that touch keep their own
/// inner copy, so a corner between them stays separate.
pub fn inset(
    mesh: &mut Mesh,
    faces: &BTreeSet<FaceId>,
    thickness: f32,
) -> Result<Selection, OpError> {
    if faces.is_empty() {
        return Err(OpError::EmptySelection);
    }
    if mesh.is_empty() {
        return Err(OpError::Unsupported("the mesh has no faces"));
    }

    let mut polys = mesh.to_polys();
    let selected: Vec<usize> = faces
        .iter()
        .map(|f| f.index())
        .filter(|i| *i < polys.faces.len())
        .collect();
    if selected.is_empty() {
        return Err(OpError::EmptySelection);
    }

    let inner_faces = || Selection::faces(selected.iter().map(|i| FaceId::new(*i as u32)));

    if thickness <= 0.0 {
        return Ok(inner_faces());
    }

    let mut rings: Vec<Vec<u32>> = Vec::new();
    for &fi in &selected {
        let face = polys.faces[fi].clone();
        let centre = polys.centroid(&face);
        let mut inner_pos = Vec::with_capacity(face.len());
        for &v in &face {
            let corner = polys.positions[v as usize];
            let to_centre = centre - corner;
            let len = to_centre.length();
            // Never let a corner reach the centre and flip the face inside out.
            let step = if len > 1e-6 {
                (thickness / len).min(0.95)
            } else {
                0.0
            };
            inner_pos.push(corner + to_centre * step);
        }
        // A face narrower than the inset would leave a line, not a face. Leave
        // it as it is instead of adding a degenerate inner copy or ring.
        if crate::mesh::newell_normal(&inner_pos).length() < 0.5 {
            continue;
        }
        let mut collapses = false;
        for i in 0..face.len() {
            let next = (i + 1) % face.len();
            let ring = [
                polys.positions[face[i] as usize],
                polys.positions[face[next] as usize],
                inner_pos[next],
                inner_pos[i],
            ];
            if crate::mesh::newell_normal(&ring).length() < 0.5 {
                collapses = true;
                break;
            }
        }
        if collapses {
            continue;
        }
        let inner: Vec<u32> = inner_pos.into_iter().map(|p| polys.add_vert(p)).collect();
        for i in 0..face.len() {
            let next = (i + 1) % face.len();
            // Same winding as the face, so the ring points outwards too.
            rings.push(vec![face[i], face[next], inner[next], inner[i]]);
        }
        polys.faces[fi] = inner;
    }
    polys.faces.extend(rings);

    *mesh = polys.to_mesh()?;

    Ok(inner_faces())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{EdgeId, tests::unit_cube};
    use glam::Vec3;

    fn assert_closed(mesh: &Mesh) {
        assert!(
            mesh.boundary_edges().is_empty(),
            "mesh has {} boundary edges",
            mesh.boundary_edges().len()
        );
        for e in 0..mesh.edge_count() {
            let (_, back) = mesh.edge_faces(EdgeId::new(e as u32));
            assert!(back.is_some(), "edge {e} has one face only");
        }
    }

    fn face_set(indices: &[u32]) -> BTreeSet<FaceId> {
        indices.iter().map(|i| FaceId::new(*i)).collect()
    }

    #[test]
    fn insetting_one_face_adds_a_ring_of_four_quads() {
        let mut mesh = unit_cube();
        let old_corners: Vec<_> = mesh.face_positions(FaceId::new(0));
        let selection = inset(&mut mesh, &face_set(&[0]), 0.1).unwrap();

        assert_eq!(mesh.vert_count(), 12);
        assert_eq!(mesh.face_count(), 10, "6 faces, 4 of them the new ring");
        assert_eq!(mesh.edge_count(), 20);
        assert_closed(&mesh);

        assert_eq!(selection.faces.len(), 1);
        let inner = *selection.faces.iter().next().unwrap();
        assert_eq!(mesh.face_degree(inner), 4);
        assert!((mesh.face_normal(inner) - Vec3::Z).length() < 1e-5);

        let centre = mesh.face_centroid(inner);
        for (new, old) in mesh.face_positions(inner).iter().zip(old_corners.iter()) {
            assert!((*new - *old).length() > 0.09, "corner barely moved");
            assert!((*new - *old).length() < 0.11, "corner moved too far");
            assert!((*new - centre).length() < (*old - centre).length());
        }
    }

    #[test]
    fn zero_thickness_changes_nothing() {
        let mut mesh = unit_cube();
        let selection = inset(&mut mesh, &face_set(&[0, 1]), 0.0).unwrap();
        assert_eq!(mesh.vert_count(), 8);
        assert_eq!(mesh.face_count(), 6);
        assert_eq!(mesh.edge_count(), 12);
        assert_eq!(selection.faces.len(), 2);
        assert_closed(&mesh);
    }

    #[test]
    fn a_thick_inset_clamps_instead_of_flipping() {
        let mut mesh = unit_cube();
        inset(&mut mesh, &face_set(&[0]), 100.0).unwrap();
        assert_closed(&mesh);
        assert_eq!(mesh.face_normal(FaceId::new(0)).z, 1.0);
    }

    #[test]
    fn an_empty_selection_is_an_error() {
        let mut mesh = unit_cube();
        assert_eq!(
            inset(&mut mesh, &BTreeSet::new(), 0.1),
            Err(OpError::EmptySelection)
        );
    }

    #[test]
    fn an_empty_mesh_is_an_error() {
        let mut mesh = Mesh::default();
        assert!(matches!(
            inset(&mut mesh, &face_set(&[0]), 0.1),
            Err(OpError::Unsupported(_))
        ));
    }
}
