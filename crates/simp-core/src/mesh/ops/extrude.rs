//! Extrude a face region along its normal.

use std::collections::{BTreeSet, HashMap};

use glam::Vec3;

use super::OpError;
use crate::mesh::{FaceId, Mesh, Polys, Selection};

/// Pull the selected faces out by `distance` metres along the region normal,
/// with a side wall on every boundary edge. Returns the new top faces.
///
/// The selected faces keep their indices, so their [`FaceId`]s stay valid. A
/// negative distance pushes the region into the mesh. Zero distance leaves
/// zero-area side faces on the region border, so callers should use a non-zero
/// distance.
pub fn extrude(
    mesh: &mut Mesh,
    faces: &BTreeSet<FaceId>,
    distance: f32,
) -> Result<Selection, OpError> {
    if faces.is_empty() {
        return Err(OpError::EmptySelection);
    }
    if mesh.is_empty() {
        return Err(OpError::Unsupported("the mesh has no faces"));
    }
    if !distance.is_finite() {
        return Err(OpError::Unsupported("the distance is not a number"));
    }

    let mut polys = mesh.to_polys();
    let selected = face_indices(&polys, faces);
    if selected.is_empty() {
        return Err(OpError::EmptySelection);
    }
    let offset = region_normal(&polys, &selected)? * distance;
    let offsets: HashMap<u32, Vec3> = selected
        .iter()
        .flat_map(|fi| polys.faces[*fi].iter().copied())
        .map(|v| (v, offset))
        .collect();

    pull_region(&mut polys, &selected, &offsets)?;
    *mesh = polys.to_mesh()?;
    Ok(top_faces(&selected))
}

/// Move a region of faces by one offset per vertex, with a wall on its border.
///
/// The faces keep their indices. An edge inside the region gets no wall, so a
/// bent region stays closed. Returns the moved face indices.
pub(super) fn pull_region(
    polys: &mut Polys,
    selected: &BTreeSet<usize>,
    offset: &HashMap<u32, Vec3>,
) -> Result<(), OpError> {
    // One duplicate per vertex of the region, moved by its own offset.
    let region: BTreeSet<u32> = selected
        .iter()
        .flat_map(|fi| polys.faces[*fi].iter().copied())
        .collect();
    let mut moved: HashMap<u32, u32> = HashMap::new();
    for v in region {
        let at = polys.positions[v as usize] + offset.get(&v).copied().unwrap_or(Vec3::ZERO);
        let new = polys.add_vert(at);
        moved.insert(v, new);
    }

    // A wall only goes on the border of the region: edges used by one face.
    let mut uses: HashMap<(u32, u32), usize> = HashMap::new();
    for &fi in selected {
        let face = &polys.faces[fi];
        for i in 0..face.len() {
            *uses
                .entry(Polys::edge_key(face[i], face[(i + 1) % face.len()]))
                .or_default() += 1;
        }
    }

    let mut walls: Vec<Vec<u32>> = Vec::new();
    for &fi in selected {
        let face = polys.faces[fi].clone();
        for i in 0..face.len() {
            let (a, b) = (face[i], face[(i + 1) % face.len()]);
            if uses[&Polys::edge_key(a, b)] != 1 {
                continue;
            }
            // A wall whose edge runs the same way as the pull is a line, not a
            // face, so the region has no room to move.
            let pull = offset.get(&a).copied().unwrap_or(Vec3::ZERO);
            let edge = polys.positions[b as usize] - polys.positions[a as usize];
            let span = edge.length() * pull.length();
            if span > 0.0 && edge.cross(pull).length() <= span * 1e-4 {
                return Err(OpError::Unsupported(
                    "the pull runs along an edge of the region; select faces that pull away from it",
                ));
            }
            // a -> b is the face edge, so the wall a, b, b', a' faces outward.
            walls.push(vec![a, b, moved[&b], moved[&a]]);
        }
    }

    // The selected faces now sit on the duplicates.
    for &fi in selected {
        let face = polys.faces[fi].clone();
        polys.faces[fi] = face.iter().map(|v| moved[v]).collect();
    }
    polys.faces.extend(walls);
    Ok(())
}

/// The face indices of `faces` that the polygon list has.
fn face_indices(polys: &Polys, faces: &BTreeSet<FaceId>) -> BTreeSet<usize> {
    faces
        .iter()
        .map(|f| f.index())
        .filter(|i| *i < polys.faces.len())
        .collect()
}

/// The selection that names `selected`.
fn top_faces(selected: &BTreeSet<usize>) -> Selection {
    Selection::faces(selected.iter().map(|i| FaceId::new(*i as u32)))
}

/// Area-weighted region normal: a big face counts more than a small one.
fn region_normal(polys: &Polys, selected: &BTreeSet<usize>) -> Result<Vec3, OpError> {
    let mut normal = Vec3::ZERO;
    for &fi in selected {
        let points = polys.points_of(&polys.faces[fi]);
        normal += polys.normal(&polys.faces[fi]) * polygon_area(&points);
    }
    // Faces that face opposite ways cancel out. Falling back to an axis would
    // slide the walls along their own edges and leave needles behind.
    if normal.length_squared() <= 1e-12 {
        return Err(OpError::Unsupported(
            "the selected faces face opposite ways; extrude one side at a time",
        ));
    }
    Ok(normal.normalize())
}

/// Area of a planar polygon.
fn polygon_area(points: &[Vec3]) -> f32 {
    let mut acc = Vec3::ZERO;
    for i in 0..points.len() {
        acc += points[i].cross(points[(i + 1) % points.len()]);
    }
    acc.length() * 0.5
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{EdgeId, tests::unit_cube};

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
    fn extruding_one_face_keeps_the_cube_closed() {
        let mut mesh = unit_cube();
        let before = mesh.face_normal(FaceId::new(0));
        let selection = extrude(&mut mesh, &face_set(&[0]), 0.5).unwrap();

        assert_eq!(mesh.vert_count(), 12);
        assert_eq!(mesh.face_count(), 10, "6 faces, 4 of them new walls");
        assert_eq!(mesh.edge_count(), 20);
        assert_closed(&mesh);

        // The moved face is the only one selected, and it sits 0.5 m further out.
        assert_eq!(selection.faces.len(), 1);
        let top = *selection.faces.iter().next().unwrap();
        assert!((mesh.face_normal(top) - before).length() < 1e-5);
        assert!((mesh.face_centroid(top).z - 1.0).abs() < 1e-5);
        assert_eq!(
            mesh.triangle_count(),
            10 * 2,
            "ten quads draw as 20 triangles"
        );
    }

    #[test]
    fn a_two_face_region_has_no_wall_on_the_shared_edge() {
        let mut mesh = unit_cube();
        // Face 0 (+Z) and face 3 (+X) share the edge between verts 1 and 2.
        extrude(&mut mesh, &face_set(&[0, 3]), 0.2).unwrap();

        assert_eq!(mesh.vert_count(), 14, "6 region corners, 2 already shared");
        assert_eq!(mesh.face_count(), 12, "6 shells plus 6 border walls");
        assert_eq!(mesh.edge_count(), 24);
        assert_closed(&mesh);
    }

    #[test]
    fn zero_and_negative_distance_stay_valid() {
        let mut flat = unit_cube();
        extrude(&mut flat, &face_set(&[0]), 0.0).unwrap();
        assert_eq!(flat.face_count(), 10);
        assert_closed(&flat);

        let mut inn = unit_cube();
        extrude(&mut inn, &face_set(&[0]), -0.2).unwrap();
        assert_closed(&inn);
        let top = FaceId::new(0);
        assert!((inn.face_centroid(top).z - 0.3).abs() < 1e-5);
    }

    #[test]
    fn opposing_faces_are_refused() {
        // The +Y and the -Y face of a cube cancel out, so there is no direction
        // to pull them along.
        let mut mesh = unit_cube();
        let before = mesh.clone();
        assert!(matches!(
            extrude(&mut mesh, &face_set(&[4, 5]), 0.3),
            Err(OpError::Unsupported(_))
        ));
        assert_eq!(mesh, before, "a refused extrude changes nothing");
    }

    #[test]
    fn an_empty_selection_is_an_error() {
        let mut mesh = unit_cube();
        assert_eq!(
            extrude(&mut mesh, &BTreeSet::new(), 0.5),
            Err(OpError::EmptySelection)
        );
    }

    #[test]
    fn an_empty_mesh_is_an_error() {
        let mut mesh = Mesh::default();
        assert!(matches!(
            extrude(&mut mesh, &face_set(&[0]), 0.5),
            Err(OpError::Unsupported(_))
        ));
    }
}
