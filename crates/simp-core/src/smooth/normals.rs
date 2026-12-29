//! Soft normals by angle, with per-edge overrides.
//!
//! Each face corner gets one normal. Faces around a vertex are split into
//! fans: an edge that is sharp for shading stops the fan, so faces on either
//! side of it get different normals. Within a fan the corner normal is the
//! area-weighted average of the incident face normals.

use glam::Vec3;

use crate::mesh::{EdgeId, FaceId, Mesh, newell_vector};

/// One normal per face corner, using the mesh's angle threshold and overrides.
pub fn corner_normals(mesh: &Mesh) -> Vec<Vec<Vec3>> {
    corner_normals_with_angle(mesh, mesh.shade_angle_deg())
}

/// One normal per face corner at a chosen angle threshold.
pub fn corner_normals_with_angle(mesh: &Mesh, angle_deg: f32) -> Vec<Vec<Vec3>> {
    let by_edge = corner_normals_by_half_edge(mesh, angle_deg);
    let mut normals: Vec<Vec<Vec3>> = Vec::with_capacity(mesh.face_count());
    for f in 0..mesh.face_count() {
        let start = mesh.face_he(FaceId::new(f as u32));
        let mut corners = Vec::new();
        let mut cur = start;
        for _ in 0..mesh.half_edge_count() {
            corners.push(by_edge[cur.index()]);
            cur = mesh.he_next(cur);
            if cur == start {
                break;
            }
        }
        normals.push(corners);
    }
    normals
}

/// One normal per half-edge (the corner at its origin) at the mesh's current
/// shade angle. This is the flat form [`corner_normals`] fills for display.
pub(crate) fn corner_normals_by_half_edge(mesh: &Mesh, angle_deg: f32) -> Vec<Vec3> {
    let face_count = mesh.face_count();
    let half_edges = mesh.half_edge_count();
    let mut face_normals: Vec<Vec3> = Vec::with_capacity(face_count);
    let mut face_areas: Vec<Vec3> = Vec::with_capacity(face_count);
    let mut points: Vec<Vec3> = Vec::new();
    for f in 0..face_count {
        let face = FaceId::new(f as u32);
        let start = mesh.face_he(face);
        points.clear();
        let mut cur = start;
        for _ in 0..half_edges {
            points.push(mesh.position(mesh.he_origin(cur)));
            cur = mesh.he_next(cur);
            if cur == start {
                break;
            }
        }
        let vector = newell_vector(&points);
        face_normals.push(vector.normalize_or_zero());
        face_areas.push(if vector.is_finite() {
            vector
        } else {
            Vec3::ZERO
        });
    }

    fn root(parent: &mut [u32], mut i: u32) -> u32 {
        while parent[i as usize] != i {
            parent[i as usize] = parent[parent[i as usize] as usize];
            i = parent[i as usize];
        }
        i
    }

    // Every face corner is one half-edge. A soft edge joins the corners of its
    // two faces at each endpoint, so one union pass over the edges builds all
    // vertex fans; normals are then summed per fan.
    let mut parent: Vec<u32> = (0..half_edges as u32).collect();
    for e in 0..mesh.edge_count() {
        let edge = EdgeId::new(e as u32);
        let h = mesh.edge_he(edge);
        let Some(twin) = mesh.he_twin(h) else {
            continue;
        };
        let sharp = match mesh.edge_override(edge) {
            Some(sharp) => sharp,
            None => {
                let a = face_normals[mesh.he_face(h).index()];
                let b = face_normals[mesh.he_face(twin).index()];
                if a.length_squared() < 0.5 || b.length_squared() < 0.5 {
                    true
                } else {
                    a.dot(b).clamp(-1.0, 1.0).acos().to_degrees() > angle_deg + 1e-4
                }
            }
        };
        if sharp {
            continue;
        }
        let next = mesh.he_next(h);
        let next_twin = mesh.he_next(twin);
        let ra = root(&mut parent, h.index() as u32);
        let rb = root(&mut parent, next_twin.index() as u32);
        if ra != rb {
            parent[rb as usize] = ra;
        }
        let ra = root(&mut parent, next.index() as u32);
        let rb = root(&mut parent, twin.index() as u32);
        if ra != rb {
            parent[rb as usize] = ra;
        }
    }

    let mut sums: Vec<Vec3> = vec![Vec3::ZERO; half_edges];
    for (f, &area) in face_areas.iter().enumerate() {
        let face = FaceId::new(f as u32);
        let start = mesh.face_he(face);
        let mut cur = start;
        for _ in 0..half_edges {
            let r = root(&mut parent, cur.index() as u32) as usize;
            sums[r] += area;
            cur = mesh.he_next(cur);
            if cur == start {
                break;
            }
        }
    }

    let mut normals: Vec<Vec3> = vec![Vec3::ZERO; half_edges];
    for (f, &face_normal) in face_normals.iter().enumerate() {
        let face = FaceId::new(f as u32);
        let start = mesh.face_he(face);
        let mut cur = start;
        for _ in 0..half_edges {
            let r = root(&mut parent, cur.index() as u32) as usize;
            let sum = sums[r];
            normals[cur.index()] = if sum.length_squared() > 1e-12 {
                sum.normalize()
            } else {
                face_normal
            };
            cur = mesh.he_next(cur);
            if cur == start {
                break;
            }
        }
    }
    normals
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{VertId, primitives};

    fn cube() -> Mesh {
        primitives::cube(1.0)
    }

    #[test]
    fn cube_at_default_angle_keeps_face_normals() {
        let mesh = cube();
        let normals = corner_normals(&mesh);
        for (f, corners) in normals.iter().enumerate() {
            let face_normal = mesh.face_normal(FaceId::new(f as u32));
            for normal in corners {
                assert!(
                    normal.dot(face_normal) > 0.999,
                    "cube render is hard by default: {normal:?} vs {face_normal:?}"
                );
            }
        }
    }

    #[test]
    fn raising_the_angle_merges_cube_normals_at_corners() {
        let mut mesh = cube();
        mesh.set_shade_angle_deg(180.0).expect("angle");
        let normals = corner_normals(&mesh);
        // A cube corner averages the three incident faces along the diagonal.
        let corner = Vec3::new(1.0, 1.0, 1.0).normalize();
        let mut found = false;
        for (f, corners) in normals.iter().enumerate() {
            for (corner_index, normal) in corners.iter().enumerate() {
                let v = mesh.face_verts(FaceId::new(f as u32))[corner_index];
                let p = mesh.position(v);
                if p.x > 0.0 && p.y > 0.0 && p.z > 0.0 {
                    found = true;
                    assert!(
                        normal.dot(corner) > 0.99,
                        "smooth cube normal follows the diagonal: {normal:?}"
                    );
                }
            }
        }
        assert!(found, "the cube has a +X+Y+Z corner");
    }

    #[test]
    fn a_soft_override_merges_a_hard_edge_and_back() {
        let mut mesh = cube();
        let edge = crate::EdgeId::new(0);
        let (f1, f2) = mesh.edge_faces(edge);
        let f2 = f2.expect("closed cube");
        let shared = mesh.edge_verts(edge).0;
        let normal_of = |mesh: &Mesh, face: FaceId| {
            let verts = mesh.face_verts(face);
            let corners = &corner_normals(mesh)[face.index()];
            let index = verts
                .iter()
                .position(|v| *v == shared)
                .expect("corner on the shared edge");
            corners[index]
        };

        let hard = normal_of(&mesh, f1);
        let other_hard = normal_of(&mesh, f2);
        assert!(hard.dot(other_hard) < 0.2, "cube edge starts hard");

        mesh.set_edge_override(edge, Some(false)).expect("soft");
        let soft = normal_of(&mesh, f1);
        let other_soft = normal_of(&mesh, f2);
        assert!(
            soft.dot(other_soft) > 0.9,
            "a soft override merges the edge"
        );
        assert!(
            soft.dot(hard) < 0.99,
            "the merged normal moves off the face normal"
        );

        mesh.set_edge_override(edge, Some(true)).expect("hard");
        let forced = normal_of(&mesh, f1);
        assert!(
            forced.dot(hard) > 0.999,
            "a hard override restores the face normal"
        );

        mesh.set_edge_override(edge, None).expect("auto");
        assert!(normal_of(&mesh, f1).dot(hard) > 0.999);
    }

    #[test]
    fn a_bent_two_face_strip_can_render_hard_or_soft() {
        let mut mesh = Mesh::from_polygons(
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(1.0, 1.0, 0.0),
                Vec3::new(0.0, 1.0, 0.0),
                Vec3::new(0.0, 1.0, 1.0),
                Vec3::new(1.0, 1.0, 1.0),
            ],
            vec![vec![0, 1, 2, 3], vec![3, 2, 5, 4]],
        )
        .expect("strip");
        let edge = mesh
            .edge_between(VertId::new(2), VertId::new(3))
            .expect("shared edge");
        let normals_at = |mesh: &Mesh, vertex: usize| {
            let tris = mesh.to_triangles();
            let target = mesh.position(VertId::new(vertex as u32)).to_array();
            tris.positions
                .iter()
                .zip(&tris.normals)
                .filter(|(p, _)| **p == target)
                .map(|(_, n)| Vec3::from_array(*n))
                .collect::<Vec<_>>()
        };
        let hard = normals_at(&mesh, 2);
        assert!(hard.len() >= 2);
        assert!(
            hard.iter().any(|n| hard.iter().any(|m| n.dot(*m) < 0.9)),
            "default 30 degrees splits the 90 degree edge: {hard:?}"
        );
        mesh.set_edge_override(edge, Some(false)).expect("soft");
        let soft = normals_at(&mesh, 2);
        assert!(soft.len() >= 2);
        assert!(
            soft.iter().all(|n| soft.iter().all(|m| n.dot(*m) > 0.99)),
            "the soft override writes the same blended normal on both faces: {soft:?}"
        );
        assert!(
            soft.iter().any(|n| hard.iter().all(|m| n.dot(*m) < 0.9)),
            "the soft override moves the normal off both face normals"
        );
    }
}
