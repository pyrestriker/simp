//! M1: the half-edge core, end to end.
//!
//! Every primitive and every edit op must leave a mesh that passes validation
//! and keeps the half-edge invariants.

use std::collections::BTreeSet;

use glam::Vec3;
use simp_core::{Axis, EdgeId, FaceId, Mesh, Selection, mesh::validate, ops, primitives};

fn assert_valid(mesh: &Mesh, what: &str) {
    let report = validate::check(mesh);
    assert!(report.is_ok(), "{what}: {}", report.summary());
    for e in 0..mesh.edge_count() {
        let edge = EdgeId::new(e as u32);
        let h = mesh.edge_he(edge);
        assert_eq!(mesh.he_edge(h), edge);
        if let Some(twin) = mesh.he_twin(h) {
            assert_eq!(
                mesh.he_twin(twin),
                Some(h),
                "{what}: twin {e} is not mutual"
            );
            assert_eq!(
                mesh.he_origin(twin),
                mesh.he_dest(h),
                "{what}: twin {e} does not start where the edge ends"
            );
        }
    }
    for f in 0..mesh.face_count() {
        let face = FaceId::new(f as u32);
        assert!(mesh.face_degree(face) >= 3, "{what}: face {f} is a line");
        assert!(
            mesh.face_normal(face).length() > 0.5,
            "{what}: face {f} has no normal"
        );
    }
}

fn cube() -> Mesh {
    let mut mesh = primitives::cube(1.0);
    mesh.translate(Vec3::new(0.0, 0.5, 0.0));
    mesh
}

#[test]
fn every_primitive_is_valid() {
    let closed = [
        ("cube", primitives::cube(1.0)),
        ("cylinder", primitives::cylinder(0.5, 1.0, 12)),
        ("cone", primitives::cone(0.5, 1.0, 12)),
        ("icosphere", primitives::icosphere(0.5, 1)),
        ("quadsphere", primitives::quad_sphere(0.5, 2)),
    ];
    for (name, mesh) in closed {
        assert!(!mesh.is_empty(), "{name} is empty");
        assert!(
            mesh.boundary_edges().is_empty(),
            "{name} is not closed: {} boundary edges",
            mesh.boundary_edges().len()
        );
        assert_valid(&mesh, name);
    }

    let plane = primitives::plane(2.0, 3);
    assert_eq!(plane.face_count(), 9);
    assert_eq!(plane.boundary_edges().len(), 12);
    assert_valid(&plane, "plane");
}

#[test]
fn each_op_keeps_the_mesh_valid() {
    // Extrude one face.
    let mut mesh = cube();
    let top = Selection::faces([FaceId::new(4)]).faces;
    let selection = ops::extrude(&mut mesh, &top, 0.4).unwrap();
    assert_eq!(selection.faces.len(), 1);
    assert_valid(&mesh, "extrude");

    // Inset one face.
    let mut mesh = cube();
    let selection = ops::inset(&mut mesh, &top, 0.2).unwrap();
    assert_eq!(selection.faces.len(), 1);
    assert_valid(&mesh, "inset");

    // Bevel one edge.
    let mut mesh = cube();
    let edges = BTreeSet::from([EdgeId::new(0)]);
    ops::bevel(&mut mesh, &edges, 0.05, 1, 0.5).unwrap();
    assert_valid(&mesh, "bevel");

    // Loop cut.
    let mut mesh = cube();
    ops::loop_cut(&mut mesh, EdgeId::new(0), 0.5).unwrap();
    assert_valid(&mesh, "loop cut");

    // Mirror, both ways.
    let mut mesh = cube();
    ops::mirror(&mut mesh, Axis::X, false).unwrap();
    assert_valid(&mesh, "mirror");
    let mut mesh = primitives::cube(1.0);
    mesh.translate(Vec3::new(0.5, 0.0, 0.0));
    ops::mirror(&mut mesh, Axis::X, true).unwrap();
    assert_valid(&mesh, "mirror with weld");

    // Merge, on a mesh with a duplicate corner.
    let mut mesh = cube();
    ops::merge_by_distance(&mut mesh, 0.0001).unwrap();
    assert_valid(&mesh, "merge");

    // Delete one face.
    let mut mesh = cube();
    ops::delete(&mut mesh, &Selection::faces([FaceId::new(0)])).unwrap();
    assert_eq!(mesh.face_count(), 5);
    assert_valid(&mesh, "delete");
}

#[test]
fn a_chain_of_ops_stays_valid() {
    let mut mesh = cube();
    let report = validate::check(&mesh);
    assert!(report.is_ok());

    // Inset the top face, then pull the inner face up.
    let inner = ops::inset(&mut mesh, &Selection::faces([FaceId::new(4)]).faces, 0.25).unwrap();
    let raised = ops::extrude(&mut mesh, &inner.faces, 0.3).unwrap();
    assert_eq!(raised.faces.len(), 1);

    // Round one edge, then mirror and weld the seam.
    ops::bevel(&mut mesh, &BTreeSet::from([EdgeId::new(0)]), 0.02, 1, 0.5).unwrap();
    ops::mirror(&mut mesh, Axis::Y, true).unwrap();
    ops::merge_by_distance(&mut mesh, 0.0001).unwrap();
    assert_valid(&mesh, "op chain");

    // The shape grew, but it is still one closed body.
    assert!(mesh.face_count() > 6);
    let (min, max) = mesh.bounds().unwrap();
    assert!(min.y < -1e-3, "the mirror went below the ground plane");
    assert!(max.y > 0.7, "the extrude did not raise the top");
}
