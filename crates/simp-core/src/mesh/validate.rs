//! Mesh validation: the checks `simp check` reports.
//!
//! Validation defends the invariant the editors rely on: face loops close, twins
//! agree, and no edge has more than two half-edges. A mesh with problems is still
//! returned; the caller decides whether to keep it.

use std::collections::BTreeSet;

use super::{FaceId, HeId, Mesh};

/// What validation found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub verts: usize,
    pub edges: usize,
    pub faces: usize,
    pub triangles: usize,
    /// Edges with one face. An open mesh is valid, so this is a count, not a
    /// problem.
    pub boundary_edges: usize,
    pub non_manifold_edges: usize,
    /// Shared edges whose two faces wind the same way (flipped normal conflict).
    pub flipped_edges: usize,
    /// Faces with more than four corners.
    pub ngons: usize,
    pub problems: Vec<String>,
    /// `true` when the mesh has no problem to report.
    pub ok: bool,
}

impl Report {
    pub fn is_ok(&self) -> bool {
        self.ok
    }

    /// One line for the status bar or `simp check`.
    pub fn summary(&self) -> String {
        format!(
            "{} verts, {} edges, {} faces, {} tris · {} boundary, {} non-manifold, {} flipped, {} n-gons",
            self.verts,
            self.edges,
            self.faces,
            self.triangles,
            self.boundary_edges,
            self.non_manifold_edges,
            self.flipped_edges,
            self.ngons
        )
    }
}

/// Run every check and report what it found.
pub fn check(mesh: &Mesh) -> Report {
    let mut report = Report {
        verts: mesh.vert_count(),
        edges: mesh.edge_count(),
        faces: mesh.face_count(),
        triangles: mesh.triangle_count(),
        boundary_edges: mesh.boundary_edges().len(),
        ..Report::default()
    };

    // Face loops must close.
    let limit = mesh.half_edge_count() + 1;
    for f in 0..mesh.face_count() {
        let face = FaceId::new(f as u32);
        let start = mesh.face_he(face);
        let mut cur = start;
        let mut steps = 0;
        let mut closed = false;
        for _ in 0..limit {
            steps += 1;
            cur = mesh.he_next(cur);
            if cur == start {
                closed = true;
                break;
            }
        }
        if !closed {
            report
                .problems
                .push(format!("face {f}: half-edge loop does not close"));
            continue;
        }
        if steps < 3 {
            report
                .problems
                .push(format!("face {f}: {steps} corners, needs at least 3"));
        }
        if steps > 4 {
            report.ngons += 1;
        }
    }

    // Twins must agree, and no edge may carry two half-edges the same way.
    let mut per_edge = vec![0usize; mesh.edge_count()];
    let mut same_direction = BTreeSet::new();
    for h in 0..mesh.half_edge_count() {
        let he = HeId::new(h as u32);
        let e = mesh.he_edge(he);
        per_edge[e.index()] += 1;
        if let Some(twin) = mesh.he_twin(he) {
            if mesh.he_twin(twin) != Some(he) {
                report.problems.push(format!(
                    "half-edge {h}: twin {} does not point back",
                    twin.raw()
                ));
            }
            if mesh.he_origin(he) == mesh.he_origin(twin) {
                same_direction.insert(e);
            }
        }
    }
    for (e, uses) in per_edge.iter().enumerate() {
        if *uses > 2 {
            report.non_manifold_edges += 1;
            report
                .problems
                .push(format!("edge {e}: used by {uses} half-edges"));
        }
    }
    report.flipped_edges = same_direction.len();
    for e in same_direction {
        let (a, b) = mesh.edge_verts(e);
        report.problems.push(format!(
            "edge {}: faces have flipped normals (twin runs the same way, {}-{})",
            e.raw(),
            a.raw(),
            b.raw()
        ));
    }

    report.ok = report.problems.is_empty();
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    fn cube() -> Mesh {
        crate::mesh::tests::unit_cube()
    }

    #[test]
    fn a_cube_is_ok() {
        let report = check(&cube());
        assert!(report.is_ok(), "problems: {:?}", report.problems);
        assert_eq!(report.verts, 8);
        assert_eq!(report.edges, 12);
        assert_eq!(report.faces, 6);
        assert_eq!(report.triangles, 12);
        assert_eq!(report.boundary_edges, 0);
        assert_eq!(report.non_manifold_edges, 0);
        assert_eq!(report.flipped_edges, 0);
        assert_eq!(report.ngons, 0);
    }

    #[test]
    fn an_open_cube_is_ok_and_counts_its_border() {
        let mut polys = cube().to_polys();
        polys.faces.pop();
        let open = polys.to_mesh().unwrap();
        let report = check(&open);
        assert!(
            report.is_ok(),
            "an open mesh is valid: {:?}",
            report.problems
        );
        assert_eq!(report.faces, 5);
        assert_eq!(report.boundary_edges, 4);
    }

    #[test]
    fn summary_carries_the_counts() {
        let report = check(&cube());
        let line = report.summary();
        assert!(line.contains("12 tris"), "{line}");
        assert!(line.contains("6 faces"), "{line}");
        assert!(line.contains("0 flipped"), "{line}");
    }

    #[test]
    fn a_repeated_face_is_reported() {
        // The builder links the two copies of each edge as twins that run the
        // same way, which validation must catch.
        let positions = vec![Vec3::ZERO, Vec3::X, Vec3::Y];
        let faces = vec![vec![0, 1, 2], vec![0, 1, 2]];
        let doubled = Mesh::from_polygons(positions, faces).expect("builder links the copies");
        let report = check(&doubled);
        assert!(!report.is_ok());
        assert!(
            report.problems.iter().any(|p| p.contains("same way")),
            "problems: {:?}",
            report.problems
        );
        assert_eq!(report.flipped_edges, 3, "all three edges conflict");
        assert!(
            report
                .problems
                .iter()
                .any(|p| p.contains("flipped normals")),
            "problems: {:?}",
            report.problems
        );
    }

    #[test]
    fn a_single_triangle_reports_three_boundary_edges() {
        let m =
            Mesh::from_polygons(vec![Vec3::ZERO, Vec3::X, Vec3::Y], vec![vec![0, 1, 2]]).unwrap();
        let report = check(&m);
        assert!(report.is_ok());
        assert_eq!(report.boundary_edges, 3);
        assert_eq!(report.triangles, 1);
    }
}
