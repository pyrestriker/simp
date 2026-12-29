//! Loop cut: cut a ring of quads with one new edge loop.

use std::collections::{BTreeSet, HashMap, HashSet};

use super::OpError;
use crate::mesh::{EdgeId, Mesh, Mode, Polys, Selection};

/// One crossed quad: the entry edge in loop order and the opposite exit edge.
struct Step {
    face: usize,
    /// Index of the entry corner in the quad, so the entry edge is `i -> i+1`
    /// and the exit edge is `i+2 -> i+3`.
    i: usize,
    entry: (u32, u32),
    exit: (u32, u32),
}

/// Cut the quad ring that crosses `edge` at `position` (0..1 along the ring).
///
/// `position` is clamped to 0.05..=0.95, so no corner collapses. The ring stops
/// at any face that is not a quad, so a cap or a triangle ends the cut. Returns
/// the new edge loop.
pub fn loop_cut(mesh: &mut Mesh, edge: EdgeId, position: f32) -> Result<Selection, OpError> {
    if mesh.is_empty() || edge.index() >= mesh.edge_count() {
        return Err(OpError::EmptySelection);
    }
    if mesh.is_boundary_edge(edge) {
        return Err(OpError::Unsupported(
            "a loop cut needs a face on both sides of its edge",
        ));
    }

    let (front, back) = mesh.edge_faces(edge);
    let Some(back) = back else {
        return Err(OpError::Unsupported(
            "a loop cut needs a face on both sides of its edge",
        ));
    };
    let start_key = {
        let (a, b) = mesh.edge_verts(edge);
        Polys::edge_key(a.raw(), b.raw())
    };

    let mut polys = mesh.to_polys();
    let edge_faces = polys.edge_faces();

    // Walk the ring from both sides of the start edge, so an open ring still
    // cuts everything it can reach.
    let mut steps: Vec<Step> = Vec::new();
    let mut seen: HashSet<usize> = HashSet::new();
    for start_face in [front.index(), back.index()] {
        let mut cur_face = start_face;
        let mut cur_edge = start_key;
        loop {
            if !seen.insert(cur_face) {
                break;
            }
            let Some((i, exit)) = opposite_edge(&polys.faces[cur_face], cur_edge) else {
                break;
            };
            steps.push(Step {
                face: cur_face,
                i,
                entry: cur_edge,
                exit,
            });
            let Some(users) = edge_faces.get(&exit) else {
                break;
            };
            let Some(next_face) = users.iter().copied().find(|f| *f != cur_face) else {
                break;
            };
            cur_edge = exit;
            cur_face = next_face;
        }
    }
    if steps.is_empty() {
        return Err(OpError::Unsupported("the edge ring has no quad to cross"));
    }

    // One new vertex per ring edge. The entry of a quad is measured from its
    // first corner and the exit from its last, so consecutive quads agree and
    // the loop stays on one plane through the strip.
    let t = position.clamp(0.05, 0.95);
    let mut new_vert: HashMap<(u32, u32), u32> = HashMap::new();
    for step in &steps {
        let quad = polys.faces[step.face].clone();
        let corner = |k: usize| quad[(step.i + k) % 4];
        let entry_pos =
            polys.positions[corner(0) as usize].lerp(polys.positions[corner(1) as usize], t);
        let exit_pos =
            polys.positions[corner(3) as usize].lerp(polys.positions[corner(2) as usize], t);
        new_vert
            .entry(step.entry)
            .or_insert_with(|| polys.add_vert(entry_pos));
        new_vert
            .entry(step.exit)
            .or_insert_with(|| polys.add_vert(exit_pos));
    }

    // Split every crossed quad into two quads through the two new corners.
    let mut added: Vec<Vec<u32>> = Vec::new();
    for step in &steps {
        let quad = polys.faces[step.face].clone();
        let corner = |k: usize| quad[(step.i + k) % 4];
        let (Some(&n_entry), Some(&n_exit)) = (new_vert.get(&step.entry), new_vert.get(&step.exit))
        else {
            continue;
        };
        let [c0, c1, c2, c3] = [corner(0), corner(1), corner(2), corner(3)];
        if c0 == n_entry || c2 == n_exit {
            continue;
        }
        polys.faces[step.face] = vec![c0, n_entry, n_exit, c3];
        added.push(vec![n_entry, c1, c2, n_exit]);
    }
    if added.is_empty() {
        return Err(OpError::Unsupported("no quad could be cut"));
    }
    polys.faces.extend(added);

    // A face that borders a cut edge but was not crossed by the ring must take
    // the new corner, or the surface cracks along the seam: an n-gon cap, or a
    // face where the ring ends.
    for (&(a, b), &n) in &new_vert {
        for face in &mut polys.faces {
            if face.contains(&n) {
                continue;
            }
            let found = (0..face.len()).find(|&k| {
                let (x, y) = (face[k], face[(k + 1) % face.len()]);
                (x == a && y == b) || (x == b && y == a)
            });
            if let Some(k) = found {
                face.insert(k + 1, n);
            }
        }
    }

    *mesh = polys.to_mesh()?;

    // The new loop edges are the ones with a new vertex at both ends.
    let new_set: BTreeSet<u32> = new_vert.values().copied().collect();
    let mut edges = BTreeSet::new();
    for i in 0..mesh.edge_count() {
        let e = EdgeId::new(i as u32);
        let (a, b) = mesh.edge_verts(e);
        if new_set.contains(&a.raw()) && new_set.contains(&b.raw()) {
            edges.insert(e);
        }
    }
    Ok(Selection {
        mode: Mode::Edge,
        edges,
        ..Selection::default()
    })
}

/// Opposite edge of a quad, and the loop index of the edge it was given.
fn opposite_edge(face: &[u32], edge: (u32, u32)) -> Option<(usize, (u32, u32))> {
    if face.len() != 4 {
        return None;
    }
    let i = (0..4).find(|&i| Polys::edge_key(face[i], face[(i + 1) % 4]) == edge)?;
    Some((i, Polys::edge_key(face[(i + 2) % 4], face[(i + 3) % 4])))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::FaceId;
    use crate::mesh::tests::unit_cube;
    use glam::Vec3;

    /// An open `n` by `n` quad grid on the XZ plane.
    fn quad_grid(n: u32) -> Mesh {
        let side = n + 1;
        let mut positions = Vec::new();
        for j in 0..=n {
            for i in 0..=n {
                positions.push(Vec3::new(i as f32, 0.0, j as f32));
            }
        }
        let mut faces = Vec::new();
        for j in 0..n {
            for i in 0..n {
                let at = |i: u32, j: u32| j * side + i;
                faces.push(vec![at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)]);
            }
        }
        Mesh::from_polygons(positions, faces).expect("grid builds")
    }

    fn edge_between(mesh: &Mesh, a: u32, b: u32) -> EdgeId {
        let key = Polys::edge_key(a, b);
        (0..mesh.edge_count())
            .map(|e| EdgeId::new(e as u32))
            .find(|e| {
                let (p, q) = mesh.edge_verts(*e);
                Polys::edge_key(p.raw(), q.raw()) == key
            })
            .expect("edge exists")
    }

    #[test]
    fn cut_around_a_cube_makes_a_closed_ring() {
        let mut m = unit_cube();
        let sel = loop_cut(&mut m, EdgeId::new(0), 0.5).unwrap();

        assert_eq!(m.vert_count(), 12);
        assert_eq!(m.edge_count(), 20);
        assert_eq!(m.face_count(), 10);
        assert!(m.boundary_edges().is_empty(), "the cube stays closed");
        for f in 0..m.face_count() {
            assert_eq!(
                m.face_degree(FaceId::new(f as u32)),
                4,
                "all faces stay quads"
            );
        }
        assert_eq!(sel.edges.len(), 4, "one new edge per crossed quad");

        // The loop is closed: every corner touches exactly two loop edges.
        for e in &sel.edges {
            let (a, b) = m.edge_verts(*e);
            for v in [a, b] {
                let uses = sel
                    .edges
                    .iter()
                    .filter(|other| {
                        let (p, q) = m.edge_verts(**other);
                        p == v || q == v
                    })
                    .count();
                assert_eq!(uses, 2, "corner {v:?} of the loop is open");
            }
        }
    }

    #[test]
    fn the_cut_keeps_the_given_position_and_stays_planar() {
        for t in [0.2, 0.9] {
            let mut m = unit_cube();
            let sel = loop_cut(&mut m, EdgeId::new(0), t).unwrap();
            assert_eq!(sel.edges.len(), 4);
            assert!(m.boundary_edges().is_empty());

            let mut points = Vec::new();
            for e in &sel.edges {
                let (a, b) = m.edge_verts(*e);
                points.push(m.position(a));
                points.push(m.position(b));
            }
            points.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap());
            let centre = points.iter().copied().sum::<Vec3>() / points.len() as f32;
            let normal = (points[1] - points[0])
                .cross(points[2] - points[0])
                .normalize();
            assert!(normal.length() > 0.5, "the loop has an area");
            for p in &points {
                assert!(
                    (*p - centre).dot(normal).abs() < 1e-5,
                    "corner {p:?} is off the loop plane"
                );
            }
            // The loop is a square inside the cube, not on a face.
            for p in &points {
                assert!(p.x.abs() < 0.5 - 1e-3, "corner {p:?} sits on a face");
            }
        }
    }

    #[test]
    fn the_position_is_clamped_away_from_the_corners() {
        let mut m = unit_cube();
        let sel = loop_cut(&mut m, EdgeId::new(0), 0.0).unwrap();
        assert_eq!(sel.edges.len(), 4);
        let corners = [0.5f32, -0.5];
        for e in &sel.edges {
            let (a, b) = m.edge_verts(*e);
            for v in [a, b] {
                let p = m.position(v);
                assert!(
                    corners
                        .iter()
                        .all(|c| (p.x - *c).abs() > 1e-3 || p.y.abs() > 1e-3),
                    "corner {p:?} collapsed onto an edge end"
                );
            }
        }
    }

    #[test]
    fn an_open_ring_stops_at_the_boundary() {
        let mut m = quad_grid(2);
        let before = m.boundary_edges().len();
        let cut = edge_between(&m, 1, 4); // vertical interior edge of the grid
        let sel = loop_cut(&mut m, cut, 0.5).unwrap();

        assert_eq!(m.vert_count(), 12, "one new vertex per ring edge");
        assert_eq!(m.face_count(), 6, "two quads split, two added");
        assert_eq!(sel.edges.len(), 2, "an open loop has one edge per quad");
        assert_eq!(
            m.boundary_edges().len(),
            before + 2,
            "the two cut edges split"
        );
        assert!(!m.boundary_edges().is_empty(), "the grid stays open");
    }

    #[test]
    fn a_ring_that_ends_at_a_cap_stays_closed() {
        // The ring cannot cross the n-gon cap, so the cap must take the new
        // corner. Without that the cap comes away from the side and cracks.
        let mut m = crate::mesh::primitives::cylinder(0.5, 1.0, 6);
        let edge = (0..m.edge_count())
            .map(|i| EdgeId::new(i as u32))
            .find(|e| {
                let (a, b) = m.edge_faces(*e);
                m.face_degree(a) > 4 || b.is_some_and(|b| m.face_degree(b) > 4)
            })
            .expect("the cap has a rim edge");

        loop_cut(&mut m, edge, 0.5).unwrap();
        assert!(
            m.boundary_edges().is_empty(),
            "the cut cracked the cap off the side"
        );
        let report = crate::mesh::validate::check(&m);
        assert!(report.is_ok(), "{}", report.summary());
        let widest = (0..m.face_count())
            .map(|f| m.face_degree(FaceId::new(f as u32)))
            .max()
            .unwrap();
        assert_eq!(widest, 7, "the cap took one new corner");
    }

    #[test]
    fn a_boundary_edge_is_refused() {
        let mut m = quad_grid(2);
        let boundary = m.boundary_edges()[0];
        assert_eq!(
            loop_cut(&mut m, boundary, 0.5),
            Err(OpError::Unsupported(
                "a loop cut needs a face on both sides of its edge"
            ))
        );
    }

    #[test]
    fn an_empty_mesh_is_refused() {
        let mut m = Mesh::default();
        assert_eq!(
            loop_cut(&mut m, EdgeId::new(0), 0.5),
            Err(OpError::EmptySelection)
        );
    }

    #[test]
    fn a_triangle_ring_is_refused() {
        let mut m = Mesh::from_polygons(
            vec![
                Vec3::ZERO,
                Vec3::X,
                Vec3::Y,
                Vec3::Z,
                Vec3::new(0.0, 0.0, 1.0),
            ],
            vec![vec![0, 1, 2], vec![1, 0, 3]],
        )
        .unwrap();
        let e = edge_between(&m, 0, 1);
        assert_eq!(
            loop_cut(&mut m, e, 0.5),
            Err(OpError::Unsupported("the edge ring has no quad to cross"))
        );
    }
}
