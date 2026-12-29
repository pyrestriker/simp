//! Taubin smoothing: a shrink-free pair of Laplacian steps on a fixed topology.
//!
//! Each step moves a vertex toward a face-area-weighted average of its
//! neighbours. The `lambda` step smooths; the `mu` step inflates slightly to
//! cancel the shrinkage of a plain Laplacian pass.

use std::collections::{BTreeSet, HashMap};

use glam::Vec3;

use crate::mesh::{Mesh, OpError, Selection, VertId, newell_vector};

/// Smoothing step, as planned in §8.
pub const LAMBDA: f32 = 0.5;
/// Inflation step, paired with [`LAMBDA`].
pub const MU: f32 = -0.53;

/// Smooth the selected vertices, or every vertex when the selection is empty.
pub fn taubin(mesh: &mut Mesh, selection: &Selection, iterations: u32) -> Result<(), OpError> {
    let active: BTreeSet<VertId> = if selection.is_empty() {
        (0..mesh.vert_count())
            .map(|i| VertId::new(i as u32))
            .collect()
    } else {
        selection
            .verts_of(mesh)
            .into_iter()
            .filter(|v| v.index() < mesh.vert_count())
            .collect()
    };
    taubin_selected_verts(mesh, &active, iterations)
}

/// Smooth an explicit set of vertices.
pub fn taubin_selected_verts(
    mesh: &mut Mesh,
    verts: &BTreeSet<VertId>,
    iterations: u32,
) -> Result<(), OpError> {
    let active: BTreeSet<usize> = verts
        .iter()
        .map(|v| v.index())
        .filter(|i| *i < mesh.vert_count())
        .collect();
    if active.is_empty() {
        if mesh.vert_count() == 0 {
            return Ok(());
        }
        return Err(OpError::EmptySelection);
    }
    for _ in 0..iterations {
        step(mesh, &active, LAMBDA);
        step(mesh, &active, MU);
    }
    Ok(())
}

fn step(mesh: &mut Mesh, active: &BTreeSet<usize>, factor: f32) {
    let mut updates: Vec<(VertId, Vec3)> = Vec::with_capacity(active.len());
    for &vi in active {
        let v = VertId::new(vi as u32);
        let mut weights: HashMap<usize, f32> = HashMap::new();
        let mut seen_faces = BTreeSet::new();
        for face in mesh.vert_faces_ordered(v) {
            if !seen_faces.insert(face.index()) {
                continue;
            }
            let verts = mesh.face_verts(face);
            let Some(index) = verts.iter().position(|candidate| *candidate == v) else {
                continue;
            };
            let points: Vec<Vec3> = verts.iter().map(|point| mesh.position(*point)).collect();
            let area = newell_vector(&points).length() * 0.5;
            if !area.is_finite() || area <= 0.0 {
                continue;
            }
            let previous = verts[(index + verts.len() - 1) % verts.len()];
            let next = verts[(index + 1) % verts.len()];
            for neighbour in [previous, next] {
                if neighbour != v {
                    *weights.entry(neighbour.index()).or_insert(0.0) += area;
                }
            }
        }
        let total: f32 = weights.values().sum();
        if total <= 0.0 || !total.is_finite() {
            continue;
        }
        let average: Vec3 = weights
            .iter()
            .map(|(neighbour, weight)| {
                mesh.position(VertId::new(*neighbour as u32)) * (*weight / total)
            })
            .sum();
        let position = mesh.position(v);
        let moved = position + (average - position) * factor;
        if moved.is_finite() {
            updates.push((v, moved));
        }
    }
    for (v, position) in updates {
        mesh.set_position(v, position);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{FaceId, Mode, primitives, validate};

    fn volume(mesh: &Mesh) -> f32 {
        let tris = mesh.try_to_triangles().expect("triangles");
        let mut six_volume = 0.0;
        for chunk in tris.indices.as_chunks::<3>().0 {
            let a = Vec3::from_array(tris.positions[chunk[0] as usize]);
            let b = Vec3::from_array(tris.positions[chunk[1] as usize]);
            let c = Vec3::from_array(tris.positions[chunk[2] as usize]);
            six_volume += a.dot(b.cross(c));
        }
        six_volume / 6.0
    }

    #[test]
    fn taubin_moves_cube_corners_and_avoids_laplacian_shrink() {
        let mut mesh = primitives::cube(1.0);
        let start = volume(&mesh);
        let before = mesh.bounds().expect("bounds");
        taubin(&mut mesh, &Selection::default(), 5).expect("smooth");
        assert!(
            validate::check(&mesh).is_ok(),
            "smoothing keeps a valid mesh"
        );
        let after = mesh.bounds().expect("bounds");
        assert!(after.0.distance(before.0) + after.1.distance(before.1) > 1e-4);
        let end = volume(&mesh);
        assert!(
            end > 0.0 && end < start,
            "smoothing rounds the cube: {start} -> {end}"
        );

        // A plain Laplacian pass with the same lambda shrinks far more.
        let mut plain = primitives::cube(1.0);
        let all: BTreeSet<usize> = (0..plain.vert_count()).collect();
        for _ in 0..5 {
            step(&mut plain, &all, LAMBDA);
        }
        let plain_end = volume(&plain);
        assert!(
            end > plain_end * 4.0 && end > start * 0.1,
            "Taubin keeps volume better than a plain Laplacian: {end} vs {plain_end}"
        );
    }

    #[test]
    fn a_vertex_selection_moves_only_that_vertex() {
        let mut mesh = primitives::cube(1.0);
        let moved = VertId::new(0);
        let before: Vec<Vec3> = mesh.positions().collect();
        let mut selection = Selection {
            mode: Mode::Vert,
            ..Selection::default()
        };
        selection.verts.insert(moved);
        // One iteration of lambda then mu can nearly cancel; use enough that
        // the selected corner moves well away from its neighbours.
        taubin(&mut mesh, &selection, 1).expect("smooth");
        for (i, old) in before.iter().enumerate() {
            let new = mesh.position(VertId::new(i as u32));
            if i == moved.index() {
                assert!(new.distance(*old) > 1e-5, "selected corner moves");
            } else {
                assert!(
                    new.distance(*old) < 1e-7,
                    "unselected vertex {i} stays fixed"
                );
            }
        }
    }

    #[test]
    fn a_flat_plane_stays_flat() {
        let mut mesh = primitives::plane(1.0, 2);
        taubin(&mut mesh, &Selection::default(), 3).expect("smooth");
        for point in mesh.positions() {
            assert!(point.y.abs() < 1e-6, "a flat mesh stays flat: {point:?}");
        }
    }

    #[test]
    fn face_selection_smooths_the_corners_of_the_selected_faces() {
        let mut mesh = primitives::cube(1.0);
        let before = mesh.positions().collect::<Vec<_>>();
        let selection = Selection::faces([FaceId::new(0)]);
        taubin(&mut mesh, &selection, 4).expect("smooth");
        let on_face = mesh.face_verts(FaceId::new(0));
        assert!(
            on_face
                .iter()
                .any(|v| mesh.position(*v).distance(before[v.index()]) > 1e-5),
            "a face selection moves its corners"
        );
    }
}
