//! Catmull-Clark subdivision on the whole mesh or on selected faces.
//!
//! Whole closed meshes use the standard Catmull-Clark rules. A boundary of the
//! mesh or of the selected face region pins its vertices and uses edge
//! midpoints, so an unselected neighbour keeps its shape and stays watertight:
//! the edge point is inserted into the neighbour polygon as one extra corner.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use glam::Vec3;

use crate::mesh::{Mesh, Mode, OpError, Selection, VertId};

/// Largest level the UI and commands accept.
pub const MAX_SUBDIV_LEVEL: u8 = 3;
/// Largest face count a subdivision pass may produce.
pub const MAX_SUBDIV_FACES: usize = 262_144;

/// Which faces a subdivision applies to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SubdivTarget {
    /// Every face in the mesh.
    #[default]
    Whole,
    /// The selected faces only.
    Selection,
}

impl SubdivTarget {
    pub fn name(self) -> &'static str {
        match self {
            Self::Whole => "whole",
            Self::Selection => "selection",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "whole" | "object" => Some(Self::Whole),
            "selection" | "selected" => Some(Self::Selection),
            _ => None,
        }
    }
}

/// The live preview setting stored on a document.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tessellation {
    pub level: u8,
    pub target: SubdivTarget,
}

impl Tessellation {
    pub fn new(level: u8, target: SubdivTarget) -> Result<Self, String> {
        let value = Self { level, target };
        value.validate()?;
        Ok(value)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.level > MAX_SUBDIV_LEVEL {
            return Err(format!(
                "tessellation level must be 0 to {MAX_SUBDIV_LEVEL}"
            ));
        }
        Ok(())
    }
}

/// Subdivide the mesh `levels` times.
pub fn subdivide(
    mesh: &Mesh,
    selection: &Selection,
    target: SubdivTarget,
    levels: u8,
) -> Result<Mesh, OpError> {
    let (mesh, _) = subdivide_with_selection(mesh, selection, target, levels)?;
    Ok(mesh)
}

/// Subdivide and return the new face selection: the child faces of the
/// subdivided region, or all faces for a whole-object pass.
pub fn subdivide_with_selection(
    mesh: &Mesh,
    selection: &Selection,
    target: SubdivTarget,
    levels: u8,
) -> Result<(Mesh, Selection), OpError> {
    if levels > MAX_SUBDIV_LEVEL {
        return Err(OpError::Unsupported("tessellation level must be 0 to 3"));
    }
    if levels == 0 {
        return Ok((mesh.clone(), selection.clone()));
    }
    let mut current = mesh.clone();
    let mut selected: BTreeSet<usize> = match target {
        SubdivTarget::Whole => (0..mesh.face_count()).collect(),
        SubdivTarget::Selection => {
            if mesh.is_empty() {
                return Err(OpError::Unsupported("the mesh is empty"));
            }
            let set: BTreeSet<usize> = selection
                .faces
                .iter()
                .map(|face| face.index())
                .filter(|index| *index < mesh.face_count())
                .collect();
            if set.is_empty() {
                return Err(OpError::EmptySelection);
            }
            set
        }
    };

    for _ in 0..levels {
        let next_face_count: usize = (0..current.face_count())
            .map(|fi| {
                if selected.contains(&fi) {
                    current.face_degree(crate::mesh::FaceId::new(fi as u32))
                } else {
                    1
                }
            })
            .sum();
        if next_face_count > MAX_SUBDIV_FACES {
            return Err(OpError::Unsupported(
                "tessellation would make too many faces",
            ));
        }
        let (next, next_selected) = subdivide_once(&current, &selected)?;
        current = next;
        selected = next_selected;
    }

    let faces = selected
        .into_iter()
        .map(|index| crate::mesh::FaceId::new(index as u32));
    Ok((
        current,
        Selection {
            mode: Mode::Face,
            faces: faces.collect(),
            ..Selection::default()
        },
    ))
}

fn subdivide_once(
    mesh: &Mesh,
    selected: &BTreeSet<usize>,
) -> Result<(Mesh, BTreeSet<usize>), OpError> {
    let face_count = mesh.face_count();
    let faces: Vec<Vec<VertId>> = (0..face_count)
        .map(|fi| mesh.face_verts(crate::mesh::FaceId::new(fi as u32)))
        .collect();

    // Every undirected edge that touches at least one face, and its faces.
    let mut edge_faces: BTreeMap<(u32, u32), Vec<usize>> = BTreeMap::new();
    for (fi, verts) in faces.iter().enumerate() {
        let degree = verts.len();
        for i in 0..degree {
            let a = verts[i].raw();
            let b = verts[(i + 1) % degree].raw();
            edge_faces.entry((a.min(b), a.max(b))).or_default().push(fi);
        }
    }

    let mut face_points: HashMap<usize, Vec3> = HashMap::new();
    for &fi in selected {
        if fi >= face_count {
            continue;
        }
        let verts = &faces[fi];
        let sum: Vec3 = verts.iter().map(|v| mesh.position(*v)).sum();
        face_points.insert(fi, sum / verts.len() as f32);
    }

    let mut positions: Vec<Vec3> = mesh.positions().collect();

    // Edge points for every edge that touches a selected face. Interior edges
    // between two selected faces use both face points; boundary edges use the
    // midpoint so unselected neighbours stay untorn.
    let mut edge_point_ids: HashMap<(u32, u32), u32> = HashMap::new();
    for (key, adjacent) in &edge_faces {
        let selected_adjacent: Vec<usize> = adjacent
            .iter()
            .copied()
            .filter(|fi| selected.contains(fi))
            .collect();
        if selected_adjacent.is_empty() {
            continue;
        }
        let a = mesh.position(VertId::new(key.0));
        let b = mesh.position(VertId::new(key.1));
        let point = if selected_adjacent.len() == 2 && adjacent.len() == 2 {
            let f1 = face_points[&selected_adjacent[0]];
            let f2 = face_points[&selected_adjacent[1]];
            (a + b + f1 + f2) * 0.25
        } else {
            (a + b) * 0.5
        };
        let id = positions.len() as u32;
        positions.push(point);
        edge_point_ids.insert(*key, id);
    }

    let mut face_point_ids: HashMap<usize, u32> = HashMap::new();
    for &fi in selected {
        if let Some(&point) = face_points.get(&fi) {
            let id = positions.len() as u32;
            positions.push(point);
            face_point_ids.insert(fi, id);
        }
    }

    // Standard Catmull-Clark vertex rule for vertices whose whole closed fan
    // is selected. Region-border and mesh-boundary vertices stay pinned.
    let mut incident_faces: Vec<Vec<usize>> = vec![Vec::new(); mesh.vert_count()];
    for (fi, verts) in faces.iter().enumerate() {
        for v in verts {
            incident_faces[v.index()].push(fi);
        }
    }
    for vi in 0..mesh.vert_count() {
        let v = VertId::new(vi as u32);
        let incident = &incident_faces[vi];
        if !incident.iter().any(|fi| selected.contains(fi)) {
            continue;
        }
        let edges = mesh.vert_edges(v);
        let closed = incident.iter().all(|fi| selected.contains(fi))
            && edges.iter().all(|edge| !mesh.is_boundary_edge(*edge));
        let n = edges.len();
        if !closed || n < 3 {
            continue;
        }
        let face_average: Vec3 = incident
            .iter()
            .filter_map(|fi| face_points.get(fi).copied())
            .sum::<Vec3>()
            / incident.len() as f32;
        let edge_average: Vec3 = edges
            .iter()
            .map(|edge| {
                let (a, b) = mesh.edge_verts(*edge);
                (mesh.position(a) + mesh.position(b)) * 0.5
            })
            .sum::<Vec3>()
            / n as f32;
        let p = mesh.position(v);
        let next = (face_average + 2.0 * edge_average + (n as f32 - 3.0) * p) / n as f32;
        if next.is_finite() {
            positions[vi] = next;
        }
    }

    let mut new_faces: Vec<Vec<u32>> = Vec::new();
    let mut new_selected: BTreeSet<usize> = BTreeSet::new();
    for fi in 0..face_count {
        let verts = &faces[fi];
        if selected.contains(&fi) {
            let fp = face_point_ids[&fi];
            let degree = verts.len();
            for i in 0..degree {
                let cur = verts[i].raw();
                let next = verts[(i + 1) % degree].raw();
                let prev = verts[(i + degree - 1) % degree].raw();
                let e_next = edge_point_ids[&(cur.min(next), cur.max(next))];
                let e_prev = edge_point_ids[&(prev.min(cur), prev.max(cur))];
                let face_index = new_faces.len();
                new_faces.push(vec![cur, e_next, fp, e_prev]);
                new_selected.insert(face_index);
            }
        } else {
            let degree = verts.len();
            let mut face = Vec::with_capacity(degree + 4);
            for i in 0..degree {
                let a = verts[i].raw();
                let b = verts[(i + 1) % degree].raw();
                face.push(a);
                if let Some(&point) = edge_point_ids.get(&(a.min(b), a.max(b))) {
                    face.push(point);
                }
            }
            new_faces.push(face);
        }
    }

    let mut polys = mesh.to_polys();
    polys.positions = positions;
    polys.faces = new_faces;
    let next = polys.to_mesh().map_err(OpError::from)?;
    Ok((next, new_selected))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{FaceId, primitives, validate};

    fn cube() -> Mesh {
        primitives::cube(1.0)
    }

    #[test]
    fn partial_selection_passes_the_document_check() {
        let mesh = cube();
        for level in [1, 2] {
            let selection = Selection::faces([FaceId::new(0)]);
            let out = subdivide(&mesh, &selection, SubdivTarget::Selection, level)
                .expect("subdivide selection");
            let report = crate::check::check(&out, &crate::hair::Hair::default());
            assert!(
                report.ok,
                "level {level} selection passes check: {:?}",
                report.problems
            );
            assert_eq!(report.zero_area_triangles, 0);
            assert!(crate::bake::bake(&out, &crate::hair::Hair::default()).is_ok());
        }
    }

    #[test]
    fn cube_level_two_has_96_quads() {
        let mesh = cube();
        let out =
            subdivide(&mesh, &Selection::default(), SubdivTarget::Whole, 2).expect("subdivide");
        assert_eq!(mesh.face_count(), 6);
        assert_eq!(out.face_count(), 96);
        assert_eq!(out.vert_count(), 98);
        for fi in 0..out.face_count() {
            assert_eq!(
                out.face_degree(FaceId::new(fi as u32)),
                4,
                "face {fi} is a quad"
            );
        }
        assert!(validate::check(&out).is_ok());
    }

    #[test]
    fn cube_level_one_has_24_quads_and_keeps_the_shading_angle() {
        let mut mesh = cube();
        mesh.set_shade_angle_deg(55.0).expect("angle");
        let out =
            subdivide(&mesh, &Selection::default(), SubdivTarget::Whole, 1).expect("subdivide");
        assert_eq!(out.face_count(), 24);
        assert_eq!(out.shade_angle_deg(), 55.0);
        assert_eq!(out.vert_count(), 26);
        assert_eq!(out.edge_count(), 48);
    }

    #[test]
    fn level_zero_is_a_no_op() {
        let mesh = cube();
        let out =
            subdivide(&mesh, &Selection::default(), SubdivTarget::Whole, 0).expect("subdivide");
        assert_eq!(out, mesh);
    }

    #[test]
    fn levels_above_three_are_refused() {
        let mesh = cube();
        let error = subdivide(&mesh, &Selection::default(), SubdivTarget::Whole, 4)
            .expect_err("level four is refused");
        assert!(error.to_string().contains("0 to 3"), "{error}");
    }

    #[test]
    fn selection_subdivides_only_selected_faces() {
        let mesh = cube();
        let selection = Selection::faces([FaceId::new(0)]);
        let (out, child_selection) =
            subdivide_with_selection(&mesh, &selection, SubdivTarget::Selection, 1)
                .expect("subdivide selection");
        // One selected quad becomes 4 quads; the 5 unselected faces stay.
        assert_eq!(out.face_count(), 9);
        assert_eq!(child_selection.faces.len(), 4);
        assert!(
            child_selection
                .faces
                .iter()
                .all(|f| f.index() < out.face_count())
        );
        let (min, max) = mesh.bounds().expect("bounds");
        let (new_min, new_max) = out.bounds().expect("bounds");
        assert!(new_min.x >= min.x - 1e-5 && new_max.x <= max.x + 1e-5);
        assert!(new_min.y >= min.y - 1e-5 && new_max.y <= max.y + 1e-5);
        assert!(new_min.z >= min.z - 1e-5 && new_max.z <= max.z + 1e-5);
        assert!(
            validate::check(&out).is_ok(),
            "partial subdivision stays valid"
        );
        // The untouched face keeps its four corners.
        let untouched = (0..out.face_count())
            .map(|i| FaceId::new(i as u32))
            .find(|f| out.face_degree(*f) == 4 && !child_selection.faces.contains(f));
        assert!(untouched.is_some());
    }

    #[test]
    fn selection_target_needs_selected_faces() {
        let mesh = cube();
        let error = subdivide(&mesh, &Selection::default(), SubdivTarget::Selection, 1)
            .expect_err("no selection");
        assert!(matches!(error, OpError::EmptySelection));
    }

    #[test]
    fn repeated_selection_subdivision_keeps_the_children_selected() {
        let mesh = cube();
        let selection = Selection::faces([FaceId::new(0)]);
        let (out, child_selection) =
            subdivide_with_selection(&mesh, &selection, SubdivTarget::Selection, 2)
                .expect("subdivide selection twice");
        // 4 children become 16; 5 unselected faces stay: 21 faces.
        assert_eq!(out.face_count(), 21);
        assert_eq!(child_selection.faces.len(), 16);
        assert!(validate::check(&out).is_ok());
    }

    #[test]
    fn whole_object_level_three_is_384_faces_for_a_cube() {
        let mesh = cube();
        let out =
            subdivide(&mesh, &Selection::default(), SubdivTarget::Whole, 3).expect("subdivide");
        assert_eq!(out.face_count(), 384);
        assert_eq!(out.triangle_count(), 768);
    }
}
