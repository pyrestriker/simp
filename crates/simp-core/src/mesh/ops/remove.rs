//! Delete elements, and merge vertices that sit close together.

use std::collections::BTreeSet;

use super::OpError;
use crate::mesh::{Mesh, Polys, Selection};

/// Delete faces that the selection touches, then drop vertices no face uses.
///
/// A face goes when it is selected, when it uses a selected vertex, or when one
/// of its edges is selected. Deleting every face leaves an empty mesh, which is
/// allowed. Returns an empty selection.
pub fn delete(mesh: &mut Mesh, selection: &Selection) -> Result<Selection, OpError> {
    if selection.is_empty() {
        return Err(OpError::EmptySelection);
    }

    let faces: BTreeSet<usize> = selection.faces.iter().map(|f| f.index()).collect();
    let verts: BTreeSet<u32> = selection.verts.iter().map(|v| v.raw()).collect();
    let edges: BTreeSet<(u32, u32)> = selection
        .edges
        .iter()
        .map(|e| {
            let (a, b) = mesh.edge_verts(*e);
            Polys::edge_key(a.raw(), b.raw())
        })
        .collect();

    let mut polys = mesh.to_polys();
    polys.faces = polys
        .faces
        .into_iter()
        .enumerate()
        .filter(|(i, face)| {
            if faces.contains(i) {
                return false;
            }
            if face.iter().any(|v| verts.contains(v)) {
                return false;
            }
            !face
                .iter()
                .enumerate()
                .any(|(k, v)| edges.contains(&Polys::edge_key(*v, face[(k + 1) % face.len()])))
        })
        .map(|(_, face)| face)
        .collect();
    // Two fans can meet at one corner that the removed faces used to join.
    polys.split_pinched_vertices();
    polys.compact();

    *mesh = polys.to_mesh()?;
    Ok(Selection::default())
}

/// Weld vertices closer than `distance` metres, then drop faces that collapse.
///
/// Positions are bucketed on a grid of `distance` cells, so a vertex only
/// compares against the 27 cells around it. On a well-spaced 30k-triangle mesh
/// that is close to linear; a dense cluster of vertices falls back towards a
/// quadratic scan of the cluster. `distance` must be positive.
pub fn merge_by_distance(mesh: &mut Mesh, distance: f32) -> Result<Selection, OpError> {
    if distance <= 0.0 || !distance.is_finite() {
        return Err(OpError::EmptySelection);
    }

    let mut polys = mesh.to_polys();
    if polys.weld_close(distance) {
        polys.drop_degenerate();
        // Welding can leave two fans that meet at one point.
        polys.split_pinched_vertices();
        polys.compact();
        let built = polys.to_mesh()?;
        // Two parts that meet face to face would fold onto each other.
        if !crate::mesh::validate::check(&built).is_ok() {
            return Err(OpError::Unsupported(
                "the weld would fold the surface; use a smaller distance",
            ));
        }
        *mesh = built;
    }
    Ok(Selection::default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{FaceId, Mode, VertId};
    use glam::Vec3;

    fn cube() -> Mesh {
        crate::mesh::tests::unit_cube()
    }

    #[test]
    fn delete_one_face_leaves_an_open_box() {
        let mut mesh = cube();
        let selection = Selection::faces([FaceId::new(0)]);
        delete(&mut mesh, &selection).unwrap();
        assert_eq!(mesh.face_count(), 5);
        assert_eq!(mesh.vert_count(), 8, "every corner is still used");
        assert_eq!(mesh.edge_count(), 12, "the edges stay, the face is gone");
        assert_eq!(mesh.boundary_edges().len(), 4);
    }

    #[test]
    fn delete_by_vertex_takes_its_three_faces() {
        let mut mesh = cube();
        let selection = Selection {
            mode: Mode::Vert,
            verts: [VertId::new(0)].into_iter().collect(),
            ..Selection::default()
        };
        delete(&mut mesh, &selection).unwrap();
        assert_eq!(mesh.face_count(), 3);
        assert_eq!(mesh.vert_count(), 7, "the selected corner is now unused");
    }

    #[test]
    fn delete_by_edge_takes_both_faces() {
        let mut mesh = cube();
        let selection = Selection {
            mode: Mode::Edge,
            edges: [crate::mesh::EdgeId::new(0)].into_iter().collect(),
            ..Selection::default()
        };
        delete(&mut mesh, &selection).unwrap();
        assert_eq!(mesh.face_count(), 4);
        assert_eq!(
            mesh.boundary_edges().len(),
            6,
            "the hole has two quads of rim"
        );
    }

    #[test]
    fn delete_splits_a_corner_left_with_two_fans() {
        // Remove two of the five faces around one corner of an icosphere, so the
        // rest touch only at that corner.
        let base = crate::mesh::primitives::icosphere(0.5, 0);
        let around = base.vert_faces_ordered(VertId::new(1));
        assert_eq!(around.len(), 5);
        let mut selection = Selection::default();
        selection.faces.extend([around[0], around[2]]);

        let mut mesh = base.clone();
        delete(&mut mesh, &selection).unwrap();
        assert!(crate::mesh::validate::check(&mesh).is_ok());

        // Every corner must see all of its edges through one fan.
        for v in 0..mesh.vert_count() {
            let vert = VertId::new(v as u32);
            let incident: BTreeSet<crate::mesh::EdgeId> = (0..mesh.edge_count())
                .map(|e| crate::mesh::EdgeId::new(e as u32))
                .filter(|e| {
                    let (a, b) = mesh.edge_verts(*e);
                    a == vert || b == vert
                })
                .collect();
            let walked: BTreeSet<crate::mesh::EdgeId> = mesh.vert_edges(vert).into_iter().collect();
            assert_eq!(walked, incident, "corner {v} still has two fans");
        }
    }

    #[test]
    fn delete_needs_a_selection() {
        let mut mesh = cube();
        assert_eq!(
            delete(&mut mesh, &Selection::default()),
            Err(OpError::EmptySelection)
        );
        assert_eq!(mesh.face_count(), 6, "a failed op changes nothing");
    }

    #[test]
    fn merge_keeps_a_clean_mesh_unchanged() {
        let mut mesh = cube();
        merge_by_distance(&mut mesh, 0.001).unwrap();
        assert_eq!(mesh.face_count(), 6);
        assert_eq!(mesh.vert_count(), 8);
        assert_eq!(mesh.edge_count(), 12);
    }

    #[test]
    fn merge_welds_duplicate_corners() {
        // Two quads that share an edge, but with their own copies of its verts.
        let p = Vec3::new;
        let mut mesh = Mesh::from_polygons(
            vec![
                p(0.0, 0.0, 0.0),
                p(1.0, 0.0, 0.0),
                p(1.0, 0.0, 1.0),
                p(0.0, 0.0, 1.0),
                p(1.0, 0.0, 0.0),
                p(2.0, 0.0, 0.0),
                p(2.0, 0.0, 1.0),
                p(1.0, 0.0, 1.0),
            ],
            vec![vec![0, 1, 2, 3], vec![4, 5, 6, 7]],
        )
        .unwrap();
        assert_eq!(mesh.vert_count(), 8);

        merge_by_distance(&mut mesh, 1e-4).unwrap();
        assert!(
            crate::mesh::validate::check(&mesh).is_ok(),
            "the weld folds"
        );
        assert_eq!(mesh.vert_count(), 6, "the shared pair welds into two");
        assert_eq!(mesh.face_count(), 2, "neither quad is lost");
        assert_eq!(mesh.edge_count(), 7, "6 rim edges and 1 shared edge");
        assert_eq!(mesh.boundary_edges().len(), 6);
    }

    #[test]
    fn merge_closes_a_split_corner() {
        // One corner of the cube is copied, so one face no longer shares it.
        let mut mesh = cube();
        let mut polys = mesh.to_polys();
        let pos = polys.positions[0];
        let split = polys.add_vert(pos);
        for v in polys.faces[0].iter_mut() {
            if *v == 0 {
                *v = split;
            }
        }
        mesh = polys.to_mesh().unwrap();
        assert_eq!(mesh.vert_count(), 9);
        assert_eq!(mesh.boundary_edges().len(), 4, "the corner is cut free");

        merge_by_distance(&mut mesh, 1e-4).unwrap();
        assert_eq!(mesh.vert_count(), 8, "the two corners weld back into one");
        assert_eq!(mesh.face_count(), 6);
        assert_eq!(mesh.edge_count(), 12);
        assert!(mesh.boundary_edges().is_empty(), "the cube is closed again");
    }

    #[test]
    fn a_big_distance_collapses_the_mesh() {
        let mut mesh = cube();
        merge_by_distance(&mut mesh, 10.0).unwrap();
        assert_eq!(mesh.face_count(), 0);
        assert_eq!(mesh.vert_count(), 0);
        assert!(mesh.is_empty());
    }

    #[test]
    fn a_distance_of_zero_is_refused() {
        let mut mesh = cube();
        assert_eq!(
            merge_by_distance(&mut mesh, 0.0),
            Err(OpError::EmptySelection)
        );
        assert_eq!(
            merge_by_distance(&mut mesh, f32::NAN),
            Err(OpError::EmptySelection)
        );
        assert_eq!(mesh.face_count(), 6);
    }
}
