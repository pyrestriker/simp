//! M2b acceptance: draw a bent rectangle across two cube faces, then pull it.

use glam::Vec3;
use simp_core::mesh::{EdgeId, Mesh, primitives, validate};
use simp_core::ops::{Draw, Shape, draw, push_pull};

/// The corners of a bent rectangle across the top (+Y) and +X faces, in order.
fn bent_rectangle() -> Vec<Vec3> {
    vec![
        Vec3::new(0.2, 0.5, -0.15),
        Vec3::new(0.5, 0.5, -0.15),
        Vec3::new(0.5, 0.2, -0.15),
        Vec3::new(0.5, 0.2, 0.15),
        Vec3::new(0.5, 0.5, 0.15),
        Vec3::new(0.2, 0.5, 0.15),
    ]
}

fn closed(mesh: &Mesh) {
    assert!(
        mesh.boundary_edges().is_empty(),
        "{} boundary edges",
        mesh.boundary_edges().len()
    );
    for e in 0..mesh.edge_count() {
        let (_, back) = mesh.edge_faces(EdgeId::new(e as u32));
        assert!(back.is_some(), "edge {e} has one face only");
    }
}

#[test]
fn a_rectangle_across_two_faces_pulls_with_a_miter() {
    let mut mesh = primitives::by_name("cube", 1.0).expect("cube");
    let spec = Draw {
        shape: Shape::Polyline,
        normal: Vec3::Y,
        points: bent_rectangle(),
        segments: 8,
        close: true,
        separate: false,
    };
    let selection = draw(&mut mesh, &spec).expect("draw");
    assert_eq!(mesh.face_count(), 8, "each crossed face splits in two");
    assert_eq!(selection.faces.len(), 2, "the bent region is selected");
    closed(&mesh);
    assert!(validate::check(&mesh).is_ok());

    push_pull(&mut mesh, &selection.faces, 0.2, true, true).expect("pull");
    closed(&mesh);
    let report = validate::check(&mesh);
    assert!(report.is_ok(), "{}", report.summary());
    assert_eq!(mesh.face_count(), 14, "the two moved faces and six walls");
    for f in &selection.faces {
        let c = mesh.face_centroid(*f);
        let moved = (c - Vec3::new(0.45, 0.7, 0.0)).length() < 1e-4
            || (c - Vec3::new(0.7, 0.45, 0.0)).length() < 1e-4;
        assert!(moved, "a moved face is off its mitered plane: {c:?}");
    }

    // The two moved planes meet along the crease edge at (0.7, 0.7, +/-0.15).
    let lo = Vec3::new(0.7, 0.7, -0.15);
    let hi = Vec3::new(0.7, 0.7, 0.15);
    let crease = (0..mesh.edge_count())
        .map(|e| EdgeId::new(e as u32))
        .find(|e| {
            let (a, b) = mesh.edge_verts(*e);
            let (a, b) = (mesh.position(a), mesh.position(b));
            (a.distance(lo) < 1e-4 && b.distance(hi) < 1e-4)
                || (a.distance(hi) < 1e-4 && b.distance(lo) < 1e-4)
        })
        .expect("the moved crease edge is there");
    let (a, b) = mesh.edge_faces(crease);
    let a = mesh.face_normal(a);
    let b = mesh.face_normal(b.expect("two faces on the crease"));
    for axis in [Vec3::Y, Vec3::X] {
        assert!(
            (a - axis).length() < 1e-4 || (b - axis).length() < 1e-4,
            "the crease keeps its top and side faces: {a:?}, {b:?}"
        );
    }
}
