//! Push or pull a face region: along one normal, or along each face's own
//! normal with a miter at the creases.

use std::collections::{BTreeSet, HashMap};

use glam::{Mat3, Vec3};

use super::OpError;
use super::extrude::{extrude, pull_region};
use crate::mesh::{FaceId, Mesh, Selection};

/// A small push on the miter solve, so the direction along a flat region stays
/// at zero instead of blowing up.
const DAMPING: f32 = 1e-5;

/// Push or pull the selected faces by `distance` metres.
///
/// `along_normals` moves every face along its own normal, which keeps a bent
/// region on the same surface. `miter` puts a shared corner where the moved
/// planes meet, so the crease stays sharp; without it the corner follows the
/// average of its normals. A flat region, or `along_normals: false`, is a plain
/// [`extrude`]. Returns the moved faces.
pub fn push_pull(
    mesh: &mut Mesh,
    faces: &BTreeSet<FaceId>,
    distance: f32,
    along_normals: bool,
    miter: bool,
) -> Result<Selection, OpError> {
    if !distance.is_finite() {
        return Err(OpError::Unsupported("the distance is not a number"));
    }
    if faces.is_empty() {
        return Err(OpError::EmptySelection);
    }
    if !along_normals {
        return extrude(mesh, faces, distance);
    }
    if mesh.is_empty() {
        return Err(OpError::Unsupported("the mesh has no faces"));
    }

    let mut polys = mesh.to_polys();
    let selected: BTreeSet<usize> = faces
        .iter()
        .map(|f| f.index())
        .filter(|i| *i < polys.faces.len())
        .collect();
    if selected.is_empty() {
        return Err(OpError::EmptySelection);
    }

    // The normals that meet at each corner of the region.
    let mut at: HashMap<u32, Vec<Vec3>> = HashMap::new();
    for &fi in &selected {
        let face = &polys.faces[fi];
        let normal = polys.normal(face);
        if normal.length_squared() < 0.5 {
            return Err(OpError::Unsupported("a face has no normal to pull along"));
        }
        for &v in face {
            at.entry(v).or_default().push(normal);
        }
    }

    let mut offset: HashMap<u32, Vec3> = HashMap::new();
    for (v, normals) in at {
        let moved = if miter {
            mitered(&normals, distance)
        } else {
            average(&normals, distance)
        };
        offset.insert(
            v,
            moved.ok_or(OpError::Unsupported(
                "the selected faces face opposite ways; push them one side at a time",
            ))?,
        );
    }

    pull_region(&mut polys, &selected, &offset)?;
    *mesh = polys.to_mesh()?;
    Ok(Selection::faces(
        selected.iter().map(|i| FaceId::new(*i as u32)),
    ))
}

/// Where the moved planes of `normals` meet, in the least-squares sense.
fn mitered(normals: &[Vec3], distance: f32) -> Option<Vec3> {
    let mut matrix = Mat3::ZERO;
    let mut sum = Vec3::ZERO;
    for n in normals {
        matrix += Mat3::from_cols(*n * n.x, *n * n.y, *n * n.z);
        sum += *n;
    }
    if sum.length_squared() < 1e-12 {
        return None;
    }
    let moved = (matrix + Mat3::IDENTITY * DAMPING).inverse() * (sum * distance);
    moved.is_finite().then_some(moved)
}

/// The average normal of `normals`, at `distance`.
fn average(normals: &[Vec3], distance: f32) -> Option<Vec3> {
    let sum: Vec3 = normals.iter().sum();
    (sum.length_squared() > 1e-12).then(|| sum.normalize() * distance)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{EdgeId, Mesh, primitives, validate};

    fn cube() -> Mesh {
        primitives::by_name("cube", 1.0).expect("cube")
    }

    /// The face whose normal is closest to `wanted`.
    fn face_facing(mesh: &Mesh, wanted: Vec3) -> FaceId {
        (0..mesh.face_count())
            .map(|f| FaceId::new(f as u32))
            .max_by(|a, b| {
                mesh.face_normal(*a)
                    .dot(wanted)
                    .total_cmp(&mesh.face_normal(*b).dot(wanted))
            })
            .expect("a face")
    }

    fn closed(mesh: &Mesh) {
        assert!(mesh.boundary_edges().is_empty(), "the mesh opened");
        for e in 0..mesh.edge_count() {
            let (_, back) = mesh.edge_faces(EdgeId::new(e as u32));
            assert!(back.is_some(), "edge {e} has one face");
        }
    }

    #[test]
    fn one_face_pulls_like_an_extrude() {
        let mut mesh = cube();
        let top = face_facing(&mesh, Vec3::Y);
        let selection = push_pull(
            &mut mesh,
            &[top].into_iter().collect::<BTreeSet<_>>(),
            0.5,
            true,
            true,
        )
        .expect("push");
        assert_eq!(mesh.face_count(), 10);
        assert_eq!(selection.faces.len(), 1);
        assert!((mesh.face_centroid(top).y - 1.0).abs() < 1e-4);
        closed(&mesh);
        assert!(validate::check(&mesh).is_ok());
    }

    #[test]
    fn a_bent_region_miters_the_crease() {
        let mut mesh = cube();
        let faces: BTreeSet<FaceId> = [face_facing(&mesh, Vec3::Y), face_facing(&mesh, Vec3::X)]
            .into_iter()
            .collect();
        // The crease runs along Z at x = y = 0.5, so it moves out and up.
        push_pull(&mut mesh, &faces, 0.2, true, true).expect("push");

        closed(&mesh);
        assert!(validate::check(&mesh).is_ok());
        let crease: Vec<Vec3> = (0..mesh.vert_count())
            .map(|v| mesh.position(crate::mesh::VertId::new(v as u32)))
            .filter(|p| p.x > 0.6 && p.y > 0.6)
            .collect();
        assert_eq!(crease.len(), 2, "the crease moved, and only it");
        for p in crease {
            assert!(
                (p.x - 0.7).abs() < 1e-3 && (p.y - 0.7).abs() < 1e-3,
                "{p:?}"
            );
        }
    }

    #[test]
    fn without_a_miter_the_corner_follows_the_average() {
        let mut mesh = cube();
        let faces: BTreeSet<FaceId> = [face_facing(&mesh, Vec3::Y), face_facing(&mesh, Vec3::X)]
            .into_iter()
            .collect();
        push_pull(&mut mesh, &faces, 0.2, true, false).expect("push");
        closed(&mesh);
        let step = 0.2 * std::f32::consts::FRAC_1_SQRT_2;
        let crease: Vec<Vec3> = (0..mesh.vert_count())
            .map(|v| mesh.position(crate::mesh::VertId::new(v as u32)))
            .filter(|p| p.x > 0.5 + step * 0.5 && p.y > 0.5 + step * 0.5)
            .collect();
        assert_eq!(crease.len(), 2);
        for p in crease {
            assert!((p.x - 0.5 - step).abs() < 1e-4, "{p:?}");
            assert!((p.y - 0.5 - step).abs() < 1e-4, "{p:?}");
        }
    }

    #[test]
    fn a_flat_region_without_normals_is_an_extrude() {
        let mut mesh = cube();
        let top = face_facing(&mesh, Vec3::Y);
        push_pull(
            &mut mesh,
            &[top].into_iter().collect::<BTreeSet<_>>(),
            0.5,
            false,
            true,
        )
        .expect("push");
        assert_eq!(mesh.face_count(), 10);
        assert!((mesh.face_centroid(top).y - 1.0).abs() < 1e-4);
        closed(&mesh);
    }

    #[test]
    fn opposite_faces_along_one_normal_are_refused() {
        let mut mesh = cube();
        let before = mesh.clone();
        let faces: BTreeSet<FaceId> =
            [face_facing(&mesh, Vec3::Y), face_facing(&mesh, Vec3::NEG_Y)]
                .into_iter()
                .collect();
        assert!(push_pull(&mut mesh, &faces, 0.2, false, true).is_err());
        assert_eq!(mesh, before, "a refused push changes nothing");

        // Along their own normals the two faces simply grow apart.
        push_pull(&mut mesh, &faces, 0.2, true, true).expect("push");
        closed(&mesh);
        assert!(validate::check(&mesh).is_ok());
    }

    #[test]
    fn an_empty_selection_is_an_error() {
        let mut mesh = cube();
        assert_eq!(
            push_pull(&mut mesh, &BTreeSet::new(), 0.2, true, true),
            Err(OpError::EmptySelection)
        );
        assert!(
            push_pull(&mut mesh, &BTreeSet::new(), f32::NAN, true, true).is_err(),
            "a bad distance is refused before the selection"
        );
    }
}
