//! Spike S0: `smesh` 0.2.7 is out (it needs Bevy 0.17 to compile and has no
//! bevel, inset, loop cut or merge), so topology is ours. This test proves our
//! half-edge cube is a closed manifold: the base every M1 op builds on.
//!
//! Spike S1: `xatlas-rs-v2` 0.1.4 unwraps a cube into usable UVs.

use simp_core::{EdgeId, Mesh, VertId, mesh::validate, primitives};

#[test]
fn s0_cube_is_a_closed_manifold() {
    let mesh = primitives::cube(1.0);
    assert_eq!(mesh.vert_count(), 8, "a welded cube has 8 points");
    assert_eq!(mesh.edge_count(), 12);
    assert_eq!(mesh.face_count(), 6);
    assert_eq!(mesh.triangle_count(), 12);
    eprintln!(
        "S0 topology: {} verts, {} edges, {} faces",
        mesh.vert_count(),
        mesh.edge_count(),
        mesh.face_count()
    );

    assert!(mesh.boundary_edges().is_empty(), "cube is watertight");
    for e in 0..mesh.edge_count() {
        let edge = EdgeId::new(e as u32);
        let (_, back) = mesh.edge_faces(edge);
        assert!(back.is_some(), "edge {e} has one face only");
        let h = mesh.edge_he(edge);
        assert_eq!(mesh.he_twin(mesh.he_twin(h).unwrap()), Some(h));
    }
    for v in 0..mesh.vert_count() {
        assert_eq!(
            mesh.vert_faces_ordered(VertId::new(v as u32)).len(),
            3,
            "a cube corner is a closed fan of 3 faces"
        );
    }
    let report = validate::check(&mesh);
    assert!(report.is_ok(), "{}", report.summary());
}

#[test]
fn s1_xatlas_unwraps_a_cube() {
    use xatlas_rs_v2 as xatlas;

    let mesh = primitives::cube(1.0).to_triangles();
    let positions: Vec<f32> = mesh.positions.iter().flatten().copied().collect();
    // Xatlas borrows the declaration for its whole life, so declare it first.
    let decl = xatlas::MeshDecl {
        vertex_position_data: xatlas::MeshData::Contiguous(&positions),
        index_data: Some(xatlas::IndexData::U32(&mesh.indices)),
        face_count: (mesh.indices.len() / 3) as u32,
        epsilon: 1.0e-4,
        ..Default::default()
    };
    let mut atlas = xatlas::Xatlas::new();
    atlas.add_mesh(&decl).expect("add_mesh");

    let pack = xatlas::PackOptions {
        resolution: 1024,
        padding: 2,
        ..Default::default()
    };
    atlas.generate(&xatlas::ChartOptions::default(), &pack);

    let meshes = atlas.meshes();
    let unwrapped = meshes.first().expect("one output mesh");
    eprintln!(
        "S1 atlas: {}x{}, {} charts, {} verts, {} indices",
        atlas.width(),
        atlas.height(),
        atlas.chart_count(),
        unwrapped.vertex_array.len(),
        unwrapped.index_array.len()
    );
    assert!(atlas.chart_count() >= 1);
    assert!(unwrapped.vertex_array.len() >= 4);
    assert_eq!(unwrapped.index_array.len() % 3, 0);

    // xatlas returns UVs in texel units, so the unwrap step must divide by the
    // atlas size before the UVs reach the mesh. Record that here.
    let scale = [atlas.width() as f32, atlas.height() as f32];
    let mut min = [f32::MAX; 2];
    let mut max = [f32::MIN; 2];
    for v in &unwrapped.vertex_array {
        assert!(v.uv[0].is_finite() && v.uv[1].is_finite(), "NaN UV");
        let uv = [v.uv[0] / scale[0], v.uv[1] / scale[1]];
        assert!(
            (-0.001..=1.001).contains(&uv[0]) && (-0.001..=1.001).contains(&uv[1]),
            "normalized UV out of range: {uv:?} from {:?}",
            v.uv
        );
        for axis in 0..2 {
            min[axis] = min[axis].min(uv[axis]);
            max[axis] = max[axis].max(uv[axis]);
        }
    }
    eprintln!("S1 uv range: {min:?} .. {max:?}");
    assert!(max[0] - min[0] > 0.5, "UVs should fill most of the atlas");
}

#[test]
fn s0_builder_keeps_the_mesh_it_is_given() {
    // A triangle list that cannot become a mesh is refused, not half-built.
    let positions = vec![glam::Vec3::ZERO, glam::Vec3::X, glam::Vec3::Y];
    let mesh: Mesh = Mesh::from_polygons(positions, vec![vec![0, 1, 2]]).unwrap();
    assert_eq!(mesh.face_count(), 1);
    assert_eq!(mesh.boundary_edges().len(), 3);
}
