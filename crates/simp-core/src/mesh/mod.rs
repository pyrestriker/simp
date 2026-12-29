//! Half-edge mesh.
//!
//! Each face is a polygon with a directed half-edge loop. Each undirected edge
//! owns one or two half-edges; a missing twin marks a boundary. Edit ops work on
//! the plain polygon form [`Polys`] and rebuild the links, so the invariants live
//! in one place: [`Polys::to_mesh`].

use std::collections::BTreeSet;

use glam::{Quat, Vec3};

use crate::tri::TriMesh;

pub mod generate;
pub mod ops;
mod poly;
pub mod primitives;
pub mod selection;
pub(crate) mod triangulate;
pub mod validate;

pub use ops::{Axis, OpError};
pub use poly::{MeshError, Polys};
pub use selection::{Mode, Selection};
pub use validate::Report;

/// Index of a vertex in [`Mesh`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VertId(u32);
/// Index of a directed half-edge in [`Mesh`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HeId(u32);
/// Index of an undirected edge in [`Mesh`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EdgeId(u32);
/// Index of a face in [`Mesh`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FaceId(u32);

macro_rules! id_access {
    ($($id:ty),*) => {$(
        impl $id {
            pub fn new(index: u32) -> Self { Self(index) }
            pub fn index(self) -> usize { self.0 as usize }
            pub fn raw(self) -> u32 { self.0 }
        }
    )*};
}
id_access!(VertId, HeId, EdgeId, FaceId);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Vert {
    pos: Vec3,
    /// One half-edge that starts at this vertex, preferred on a boundary.
    he: Option<HeId>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct He {
    origin: VertId,
    /// `None` when the edge has one face only.
    twin: Option<HeId>,
    next: HeId,
    edge: EdgeId,
    face: FaceId,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct EdgeRec {
    /// One half-edge of the edge, always the one with the lower index.
    he: HeId,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Face {
    he: HeId,
}

/// Default angle for soft normals: edges sharper than this are hard.
pub const DEFAULT_SHADE_ANGLE_DEG: f32 = 30.0;
/// Largest accepted soft-normal angle.
pub const MAX_SHADE_ANGLE_DEG: f32 = 180.0;

/// A polygon mesh with half-edge links. Units are metres, Y is up.
#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {
    verts: Vec<Vert>,
    hes: Vec<He>,
    edges: Vec<EdgeRec>,
    faces: Vec<Face>,
    /// Edges sharper than this angle get split normals.
    shade_angle_deg: f32,
    /// Edges forced hard, whatever the angle says.
    sharp_edges: BTreeSet<(u32, u32)>,
    /// Edges forced soft, whatever the angle says.
    smooth_edges: BTreeSet<(u32, u32)>,
}

impl Default for Mesh {
    fn default() -> Self {
        Self {
            verts: Vec::new(),
            hes: Vec::new(),
            edges: Vec::new(),
            faces: Vec::new(),
            shade_angle_deg: DEFAULT_SHADE_ANGLE_DEG,
            sharp_edges: BTreeSet::new(),
            smooth_edges: BTreeSet::new(),
        }
    }
}

impl Mesh {
    pub fn vert_count(&self) -> usize {
        self.verts.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    pub fn face_count(&self) -> usize {
        self.faces.len()
    }

    pub fn half_edge_count(&self) -> usize {
        self.hes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.faces.is_empty()
    }

    /// Triangles the face fan produces when drawn.
    pub fn triangle_count(&self) -> usize {
        (0..self.faces.len())
            .map(|f| self.face_degree(FaceId::new(f as u32)).saturating_sub(2))
            .sum()
    }

    pub fn position(&self, v: VertId) -> Vec3 {
        self.verts[v.index()].pos
    }

    pub fn set_position(&mut self, v: VertId, pos: Vec3) {
        self.verts[v.index()].pos = pos;
    }

    pub fn positions(&self) -> impl Iterator<Item = Vec3> + '_ {
        self.verts.iter().map(|v| v.pos)
    }

    /// Angle threshold for soft normals, in degrees. Default 30.
    pub fn shade_angle_deg(&self) -> f32 {
        self.shade_angle_deg
    }

    /// Set the soft-normal angle threshold, in degrees (0 to 180).
    pub fn set_shade_angle_deg(&mut self, angle_deg: f32) -> Result<(), OpError> {
        if !angle_deg.is_finite() || !(0.0..=MAX_SHADE_ANGLE_DEG).contains(&angle_deg) {
            return Err(OpError::Unsupported(
                "shade angle must be between 0 and 180 degrees",
            ));
        }
        self.shade_angle_deg = angle_deg;
        Ok(())
    }

    /// The edge with these two endpoints, if it exists.
    pub fn edge_between(&self, a: VertId, b: VertId) -> Option<EdgeId> {
        if a.index() >= self.verts.len() || b.index() >= self.verts.len() {
            return None;
        }
        self.vert_edges(a).into_iter().find(|edge| {
            let (x, y) = self.edge_verts(*edge);
            (x == a && y == b) || (x == b && y == a)
        })
    }

    fn edge_key(&self, e: EdgeId) -> (u32, u32) {
        let (a, b) = self.edge_verts(e);
        (a.raw().min(b.raw()), a.raw().max(b.raw()))
    }

    /// The explicit per-edge override: `Some(true)` hard, `Some(false)` soft,
    /// or `None` when the angle threshold decides.
    pub fn edge_override(&self, e: EdgeId) -> Option<bool> {
        if e.index() >= self.edges.len() {
            return None;
        }
        let key = self.edge_key(e);
        if self.sharp_edges.contains(&key) {
            Some(true)
        } else if self.smooth_edges.contains(&key) {
            Some(false)
        } else {
            None
        }
    }

    /// Force an edge hard or soft, or clear the override with `None`.
    pub fn set_edge_override(&mut self, e: EdgeId, sharp: Option<bool>) -> Result<(), OpError> {
        if e.index() >= self.edges.len() {
            return Err(OpError::Unsupported("edge index is out of range"));
        }
        let key = self.edge_key(e);
        match sharp {
            Some(true) => {
                self.sharp_edges.insert(key);
                self.smooth_edges.remove(&key);
            }
            Some(false) => {
                self.smooth_edges.insert(key);
                self.sharp_edges.remove(&key);
            }
            None => {
                self.sharp_edges.remove(&key);
                self.smooth_edges.remove(&key);
            }
        }
        Ok(())
    }

    /// True when this edge splits normals at the mesh's current angle.
    pub fn edge_is_sharp(&self, e: EdgeId) -> bool {
        self.edge_is_sharp_with_angle(e, self.shade_angle_deg)
    }

    /// True when this edge splits normals at `angle_deg`.
    pub fn edge_is_sharp_with_angle(&self, e: EdgeId, angle_deg: f32) -> bool {
        if let Some(sharp) = self.edge_override(e) {
            return sharp;
        }
        if self.is_boundary_edge(e) {
            return true;
        }
        let (left, right) = self.edge_faces(e);
        let Some(right) = right else {
            return true;
        };
        let a = self.face_normal(left);
        let b = self.face_normal(right);
        if a.length_squared() < 0.5 || b.length_squared() < 0.5 {
            return true;
        }
        let angle = a.dot(b).clamp(-1.0, 1.0).acos().to_degrees();
        angle > angle_deg + 1e-4
    }

    /// Edges whose normals are currently split by angle or override.
    pub fn sharp_edges(&self) -> Vec<EdgeId> {
        (0..self.edges.len())
            .map(|e| EdgeId::new(e as u32))
            .filter(|e| self.edge_is_sharp(*e))
            .collect()
    }

    /// True when an edge has an explicit override.
    pub fn has_edge_override(&self, e: EdgeId) -> bool {
        self.edge_override(e).is_some()
    }

    pub fn vert_he(&self, v: VertId) -> Option<HeId> {
        self.verts[v.index()].he
    }

    pub fn he_origin(&self, h: HeId) -> VertId {
        self.hes[h.index()].origin
    }

    /// Vertex the half-edge points to.
    pub fn he_dest(&self, h: HeId) -> VertId {
        self.hes[self.hes[h.index()].next.index()].origin
    }

    pub fn he_twin(&self, h: HeId) -> Option<HeId> {
        self.hes[h.index()].twin
    }

    pub fn he_next(&self, h: HeId) -> HeId {
        self.hes[h.index()].next
    }

    /// Previous half-edge in the same face loop.
    pub fn he_prev(&self, h: HeId) -> HeId {
        let mut cur = h;
        for _ in 0..self.hes.len() {
            let next = self.hes[cur.index()].next;
            if next == h {
                return cur;
            }
            cur = next;
        }
        h
    }

    pub fn he_face(&self, h: HeId) -> FaceId {
        self.hes[h.index()].face
    }

    pub fn he_edge(&self, h: HeId) -> EdgeId {
        self.hes[h.index()].edge
    }

    pub fn edge_he(&self, e: EdgeId) -> HeId {
        self.edges[e.index()].he
    }

    /// The two endpoints of an edge, in the direction of its stored half-edge.
    pub fn edge_verts(&self, e: EdgeId) -> (VertId, VertId) {
        let h = self.edge_he(e);
        (self.he_origin(h), self.he_dest(h))
    }

    pub fn is_boundary_edge(&self, e: EdgeId) -> bool {
        self.he_twin(self.edge_he(e)).is_none()
    }

    /// The face on the left of the stored half-edge, and the face on the right.
    pub fn edge_faces(&self, e: EdgeId) -> (FaceId, Option<FaceId>) {
        let h = self.edge_he(e);
        (self.he_face(h), self.he_twin(h).map(|t| self.he_face(t)))
    }

    pub fn face_he(&self, f: FaceId) -> HeId {
        self.faces[f.index()].he
    }

    /// Polygon corners, in winding order.
    pub fn face_verts(&self, f: FaceId) -> Vec<VertId> {
        let start = self.face_he(f);
        let mut out = Vec::new();
        let mut cur = start;
        for _ in 0..self.hes.len() {
            out.push(self.hes[cur.index()].origin);
            cur = self.hes[cur.index()].next;
            if cur == start {
                break;
            }
        }
        out
    }

    pub fn face_degree(&self, f: FaceId) -> usize {
        let start = self.face_he(f);
        let mut count = 0;
        let mut cur = start;
        for _ in 0..self.hes.len() {
            count += 1;
            cur = self.hes[cur.index()].next;
            if cur == start {
                break;
            }
        }
        count
    }

    pub fn face_positions(&self, f: FaceId) -> Vec<Vec3> {
        self.face_verts(f)
            .into_iter()
            .map(|v| self.position(v))
            .collect()
    }

    /// Newell normal, unit length, or zero for a degenerate face.
    pub fn face_normal(&self, f: FaceId) -> Vec3 {
        newell_normal(&self.face_positions(f))
    }

    pub fn face_centroid(&self, f: FaceId) -> Vec3 {
        centroid(&self.face_positions(f))
    }

    /// Half-edges around a vertex, in fan order, one per incident edge.
    ///
    /// The walk starts at a boundary half-edge when the fan is open, so a
    /// boundary vertex gives every face once. The last edge of an open fan has
    /// no outgoing half-edge, so the walk ends with the one that runs into `v`.
    pub fn vert_hes_ordered(&self, v: VertId) -> Vec<HeId> {
        let Some(first) = self.vert_he(v) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let limit = self.hes.len() + 1;

        // Look for a boundary half-edge; its fan is open, so walk back from it.
        let mut cur = first;
        let mut open = None;
        for _ in 0..limit {
            if self.hes[cur.index()].twin.is_none() {
                open = Some(cur);
                break;
            }
            let twin = self.hes[cur.index()].twin.expect("checked above");
            let next = self.hes[twin.index()].next;
            if next == first {
                break;
            }
            cur = next;
        }

        match open {
            Some(start) => {
                let mut cur = start;
                for _ in 0..limit {
                    out.push(cur);
                    let prev = self.he_prev(cur);
                    match self.hes[prev.index()].twin {
                        Some(twin) if twin != start => cur = twin,
                        _ => {
                            // The far edge of the fan only touches `v` at its end.
                            if self.hes[prev.index()].twin.is_none() {
                                out.push(prev);
                            }
                            break;
                        }
                    }
                }
            }
            None => {
                let mut cur = first;
                for _ in 0..limit {
                    out.push(cur);
                    let twin = self.hes[cur.index()].twin.expect("closed fan");
                    cur = self.hes[twin.index()].next;
                    if cur == first {
                        break;
                    }
                }
            }
        }
        out
    }

    /// Faces around a vertex, in fan order.
    pub fn vert_faces_ordered(&self, v: VertId) -> Vec<FaceId> {
        let mut out: Vec<FaceId> = self
            .vert_hes_ordered(v)
            .into_iter()
            .map(|h| self.he_face(h))
            .collect();
        // A one-face fan names its only face twice, once from each edge.
        out.dedup();
        out
    }

    /// Neighbor vertices, one entry per incident edge.
    pub fn vert_neighbors(&self, v: VertId) -> Vec<VertId> {
        let mut out: Vec<VertId> = self
            .vert_hes_ordered(v)
            .into_iter()
            .map(|h| {
                if self.he_origin(h) == v {
                    self.he_dest(h)
                } else {
                    self.he_origin(h)
                }
            })
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Edges around a vertex, one entry per incident edge.
    pub fn vert_edges(&self, v: VertId) -> Vec<EdgeId> {
        // Every half-edge in the fan names one edge, whether it leaves `v` or
        // arrives at it.
        let mut out: Vec<EdgeId> = self
            .vert_hes_ordered(v)
            .into_iter()
            .map(|h| self.he_edge(h))
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    pub fn boundary_edges(&self) -> Vec<EdgeId> {
        (0..self.edges.len())
            .map(|e| EdgeId::new(e as u32))
            .filter(|e| self.is_boundary_edge(*e))
            .collect()
    }

    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let mut iter = self.positions();
        let first = iter.next()?;
        let (mut min, mut max) = (first, first);
        for p in iter {
            min = min.min(p);
            max = max.max(p);
        }
        Some((min, max))
    }

    /// Connected mesh part index for every face, in face order. Parts are
    /// numbered from 0 by the lowest face index in each edge-connected island.
    pub fn face_parts(&self) -> Vec<u32> {
        let mut parts = vec![u32::MAX; self.face_count()];
        let mut next = 0u32;
        for index in 0..self.face_count() {
            if parts[index] != u32::MAX {
                continue;
            }
            let island = Selection::linked_faces(self, FaceId::new(index as u32));
            for face in island {
                if let Some(slot) = parts.get_mut(face.index()) {
                    *slot = next;
                }
            }
            next += 1;
        }
        parts
    }

    pub fn translate(&mut self, offset: Vec3) {
        for v in &mut self.verts {
            v.pos += offset;
        }
    }

    /// Change only the vertices in `verts`, through one point map.
    fn map_verts(
        &mut self,
        verts: &std::collections::BTreeSet<VertId>,
        map: impl Fn(Vec3) -> Vec3,
    ) {
        for vert in verts {
            let position = self.position(*vert);
            self.set_position(*vert, map(position));
        }
    }

    /// Scale a set of vertices about `pivot`, then move them by `translate`.
    pub fn transform_verts(
        &mut self,
        verts: &std::collections::BTreeSet<VertId>,
        pivot: Vec3,
        translate: Vec3,
        scale: f32,
    ) {
        self.map_verts(verts, |position| {
            pivot + (position - pivot) * scale + translate
        });
    }

    /// Scale a set of vertices about `pivot`, with one factor for each axis.
    pub fn scale_verts(
        &mut self,
        verts: &std::collections::BTreeSet<VertId>,
        pivot: Vec3,
        scale: Vec3,
    ) {
        self.map_verts(verts, |position| pivot + (position - pivot) * scale);
    }

    /// Rotate a set of vertices about `pivot` by `rotation`.
    pub fn rotate_verts(
        &mut self,
        verts: &std::collections::BTreeSet<VertId>,
        pivot: Vec3,
        rotation: Quat,
    ) {
        self.map_verts(verts, |position| pivot + rotation * (position - pivot));
    }

    /// Triangle list for display: one fan per face, with soft normals split by
    /// the mesh's angle threshold and per-edge overrides.
    ///
    /// Exporters and the card bake use [`Self::try_to_triangles`] and apply
    /// these soft normals to the result in `bake::bake`; `simp check` keeps the
    /// flat ear-clipped triangles so concave faces keep their shape.
    pub fn to_triangles(&self) -> TriMesh {
        self.to_triangles_visible(None)
    }

    /// Triangle list for display with hidden faces skipped. `visible_faces`
    /// holds one flag per face in face order; `None` draws every face. The
    /// remaining vertices stay in face order, so painted UVs can be filtered
    /// with the same flags.
    pub fn to_triangles_visible(&self, visible_faces: Option<&[bool]>) -> TriMesh {
        let mut tri = TriMesh::default();
        let normals =
            crate::smooth::normals::corner_normals_by_half_edge(self, self.shade_angle_deg);
        let corners = self.hes.len();
        let faces = self.faces.len();
        tri.positions.reserve(corners);
        tri.normals.reserve(corners);
        tri.indices.reserve(corners.saturating_sub(2 * faces) * 3);
        for f in 0..faces {
            if visible_faces.is_some_and(|visible| !visible.get(f).copied().unwrap_or(true)) {
                continue;
            }
            let start = self.faces[f].he;
            let mut cur = start;
            let base = tri.positions.len() as u32;
            let mut corner = 0usize;
            for _ in 0..corners {
                let he = &self.hes[cur.index()];
                tri.positions
                    .push(self.verts[he.origin.index()].pos.to_array());
                tri.normals.push(normals[cur.index()].to_array());
                if corner >= 2 {
                    let last = base + corner as u32;
                    tri.indices.extend_from_slice(&[base, last - 1, last]);
                }
                corner += 1;
                cur = he.next;
                if cur == start {
                    break;
                }
            }
        }
        tri
    }

    /// Bake every polygon face into triangles with ear clipping.
    ///
    /// The face winding matches [`Self::to_triangles`], but normals are flat
    /// face normals and concave corners are handled correctly. Returns an error
    /// that names the face when a face cannot be triangulated.
    pub fn try_to_triangles(&self) -> Result<TriMesh, String> {
        let mut tri = TriMesh::default();
        let mut local = Vec::new();
        for f in 0..self.faces.len() {
            let face = FaceId::new(f as u32);
            let verts = self.face_verts(face);
            let points: Vec<Vec3> = verts.iter().map(|v| self.position(*v)).collect();
            if points.iter().any(|point| !point.is_finite()) {
                return Err(format!("face {f} has a non-finite position"));
            }
            let normal = self.face_normal(face);
            if !normal.is_finite() || normal.length_squared() < 0.5 {
                return Err(format!(
                    "face {f} cannot be triangulated: a face has no area"
                ));
            }
            let corners: Vec<u32> = (0..points.len() as u32).collect();
            local.clear();
            triangulate::triangulate_into(&points, &corners, &mut local)
                .map_err(|error| format!("face {f} cannot be triangulated: {error}"))?;
            let normal = normal.to_array();
            let base = tri.positions.len() as u32;
            for point in &points {
                tri.positions.push(point.to_array());
                tri.normals.push(normal);
            }
            for triangle in &local {
                tri.indices.extend_from_slice(&[
                    base + triangle[0],
                    base + triangle[1],
                    base + triangle[2],
                ]);
            }
        }
        Ok(tri)
    }

    /// Ear-clipped triangles as mesh vertex ids, in face order.
    ///
    /// The winding matches [`Self::try_to_triangles`]; a face that cannot be
    /// triangulated returns an error that names it.
    pub fn triangle_vertex_ids(&self) -> Result<Vec<[VertId; 3]>, String> {
        let mut out = Vec::new();
        let mut local = Vec::new();
        for f in 0..self.faces.len() {
            let face = FaceId::new(f as u32);
            let verts = self.face_verts(face);
            let points: Vec<Vec3> = verts.iter().map(|v| self.position(*v)).collect();
            let corners: Vec<u32> = (0..points.len() as u32).collect();
            local.clear();
            triangulate::triangulate_into(&points, &corners, &mut local)
                .map_err(|error| format!("face {f} cannot be triangulated: {error}"))?;
            for tri in &local {
                out.push([
                    verts[tri[0] as usize],
                    verts[tri[1] as usize],
                    verts[tri[2] as usize],
                ]);
            }
        }
        Ok(out)
    }

    /// Build a mesh from positions and polygon faces.
    pub fn from_polygons(positions: Vec<Vec3>, faces: Vec<Vec<u32>>) -> Result<Mesh, MeshError> {
        Polys::new(positions, faces).to_mesh()
    }

    /// The polygon form, for an edit op to work on.
    pub fn to_polys(&self) -> Polys {
        Polys::from_mesh(self)
    }
}

/// Newell vector of a polygon: twice its area, pointing along its normal.
pub(crate) fn newell_vector(points: &[Vec3]) -> Vec3 {
    let mut n = Vec3::ZERO;
    for i in 0..points.len() {
        let a = points[i];
        let b = points[(i + 1) % points.len()];
        n.x += (a.y - b.y) * (a.z + b.z);
        n.y += (a.z - b.z) * (a.x + b.x);
        n.z += (a.x - b.x) * (a.y + b.y);
    }
    n
}

/// Newell normal of a polygon, unit length.
pub(crate) fn newell_normal(points: &[Vec3]) -> Vec3 {
    newell_vector(points).normalize_or_zero()
}

pub(crate) fn centroid(points: &[Vec3]) -> Vec3 {
    if points.is_empty() {
        return Vec3::ZERO;
    }
    points.iter().copied().sum::<Vec3>() / points.len() as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A unit cube as six quads, counter-clockwise seen from outside.
    pub(crate) fn unit_cube() -> Mesh {
        let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        let positions = vec![
            p(-0.5, -0.5, 0.5),
            p(0.5, -0.5, 0.5),
            p(0.5, 0.5, 0.5),
            p(-0.5, 0.5, 0.5),
            p(-0.5, -0.5, -0.5),
            p(0.5, -0.5, -0.5),
            p(0.5, 0.5, -0.5),
            p(-0.5, 0.5, -0.5),
        ];
        let faces = vec![
            vec![0, 1, 2, 3], // +Z
            vec![5, 4, 7, 6], // -Z
            vec![4, 0, 3, 7], // -X
            vec![1, 5, 6, 2], // +X
            vec![3, 2, 6, 7], // +Y
            vec![4, 5, 1, 0], // -Y
        ];
        Mesh::from_polygons(positions, faces).expect("cube builds")
    }

    #[test]
    fn cube_has_eight_verts_twelve_edges_six_faces() {
        let m = unit_cube();
        assert_eq!(m.vert_count(), 8);
        assert_eq!(m.edge_count(), 12);
        assert_eq!(m.face_count(), 6);
        assert_eq!(m.triangle_count(), 12);
        assert!(m.boundary_edges().is_empty(), "a cube is closed");
    }

    #[test]
    fn every_edge_has_two_faces_and_a_twin() {
        let m = unit_cube();
        for e in 0..m.edge_count() {
            let e = EdgeId::new(e as u32);
            let (_, back) = m.edge_faces(e);
            assert!(back.is_some(), "edge {e:?} is open");
            let h = m.edge_he(e);
            assert_eq!(m.he_twin(m.he_twin(h).unwrap()), Some(h));
        }
    }

    #[test]
    fn face_loops_close_in_four_steps() {
        let m = unit_cube();
        for f in 0..m.face_count() {
            let f = FaceId::new(f as u32);
            let start = m.face_he(f);
            let mut cur = start;
            for _ in 0..4 {
                cur = m.he_next(cur);
            }
            assert_eq!(cur, start);
            assert_eq!(m.face_verts(f).len(), 4);
        }
    }

    #[test]
    fn cube_faces_point_outwards() {
        let m = unit_cube();
        for f in 0..m.face_count() {
            let f = FaceId::new(f as u32);
            let n = m.face_normal(f);
            assert!((n.length() - 1.0).abs() < 1e-5, "normal {n:?}");
            assert!(n.dot(m.face_centroid(f)) > 0.4, "face {f:?} points inwards");
        }
    }

    #[test]
    fn vertex_fans_are_ordered_and_complete() {
        let m = unit_cube();
        for v in 0..m.vert_count() {
            let v = VertId::new(v as u32);
            let faces = m.vert_faces_ordered(v);
            assert_eq!(faces.len(), 3, "a cube corner touches 3 faces");
            let mut sorted = faces.clone();
            sorted.sort();
            sorted.dedup();
            assert_eq!(sorted.len(), 3);
            assert_eq!(m.vert_neighbors(v).len(), 3);
        }
    }

    #[test]
    fn a_transform_moves_only_the_vertices_it_is_given() {
        let mut m = unit_cube();
        let face = FaceId::new(0);
        let verts: std::collections::BTreeSet<VertId> = m.face_verts(face).into_iter().collect();
        let pivot = m.face_centroid(face);
        m.transform_verts(&verts, pivot, Vec3::Y * 0.5, 1.0);
        assert!((m.face_centroid(face) - (pivot + Vec3::Y * 0.5)).length() < 1e-5);
        assert_eq!(m.vert_count(), 8, "topology is untouched");
    }

    #[test]
    fn a_scale_can_use_a_different_factor_on_each_axis() {
        let mut m = unit_cube();
        let verts: std::collections::BTreeSet<VertId> =
            (0..m.vert_count()).map(|v| VertId::new(v as u32)).collect();
        m.scale_verts(&verts, Vec3::ZERO, Vec3::new(2.0, 0.5, 1.0));
        let (min, max) = m.bounds().unwrap();
        assert!((min.x + 1.0).abs() < 1e-5 && (max.x - 1.0).abs() < 1e-5);
        assert!((min.y + 0.25).abs() < 1e-5 && (max.y - 0.25).abs() < 1e-5);
        assert!((min.z + 0.5).abs() < 1e-5 && (max.z - 0.5).abs() < 1e-5);
    }

    #[test]
    fn a_rotation_turns_only_the_vertices_it_is_given() {
        let mut m = unit_cube();
        let top = FaceId::new(4);
        let verts: std::collections::BTreeSet<VertId> = m.face_verts(top).into_iter().collect();
        let pivot = m.face_centroid(top);
        m.rotate_verts(
            &verts,
            pivot,
            Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        );
        let moved = m.face_centroid(top);
        assert!((moved - pivot).length() < 1e-5, "the centre stays put");
        let corner = unit_cube()
            .face_verts(top)
            .into_iter()
            .map(|v| unit_cube().position(v))
            .find(|p| p.x > 0.0 && p.z > 0.0)
            .expect("a top front corner");
        let expected =
            pivot + Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) * (corner - pivot);
        let actual = m.face_verts(top).into_iter().map(|v| m.position(v));
        assert!(
            actual.into_iter().any(|p| p.distance(expected) < 1e-5),
            "a corner did not turn about the centre"
        );
        assert_eq!(m.vert_count(), 8, "topology is untouched");
    }

    #[test]
    fn triangles_match_the_fan() {
        let tri = unit_cube().to_triangles();
        assert_eq!(tri.triangle_count(), 12);
        assert_eq!(tri.positions.len(), 24);
        let (min, max) = tri.bounds().unwrap();
        assert!((min.x + 0.5).abs() < 1e-6 && (max.y - 0.5).abs() < 1e-6);
    }

    #[test]
    fn concave_face_is_ear_clipped_and_keeps_its_winding() {
        let positions = vec![
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(2.0, 1.0, 0.0),
            Vec3::new(1.0, 1.0, 0.0),
            Vec3::new(1.0, 2.0, 0.0),
            Vec3::new(0.0, 2.0, 0.0),
            Vec3::new(0.0, 0.0, 0.0),
        ];
        let mesh = Mesh::from_polygons(positions, vec![vec![0, 1, 2, 3, 4, 5]]).unwrap();
        let tri = mesh.try_to_triangles().expect("ear clipping");
        assert_eq!(tri.triangle_count(), 4);
        assert_eq!(tri.positions.len(), 6);
        let mut area = 0.0;
        for triangle in tri.indices.as_chunks::<3>().0 {
            let corner = |slot: u32| Vec3::from_array(tri.positions[slot as usize]);
            let cross = (corner(triangle[1]) - corner(triangle[0]))
                .cross(corner(triangle[2]) - corner(triangle[0]));
            assert!(cross.z > 0.0, "triangle flipped: {cross:?}");
            area += cross.length() * 0.5;
        }
        assert!((area - 3.0).abs() < 1e-5, "area {area}");
    }

    #[test]
    fn a_zero_area_face_is_refused_by_try_to_triangles() {
        let positions = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(3.0, 0.0, 0.0),
        ];
        let mesh = Mesh::from_polygons(positions, vec![vec![0, 1, 2, 3]]).unwrap();
        let error = mesh.try_to_triangles().expect_err("zero area face");
        assert!(error.contains("face 0"), "{error}");
        assert!(error.contains("cannot be triangulated"), "{error}");
        assert_eq!(mesh.to_triangles().triangle_count(), 2);

        let triangle = Mesh::from_polygons(
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(2.0, 0.0, 0.0),
            ],
            vec![vec![0, 1, 2]],
        )
        .unwrap();
        let error = triangle.try_to_triangles().expect_err("zero area triangle");
        assert!(error.contains("face 0"), "{error}");
        assert!(error.contains("no area"), "{error}");
    }

    #[test]
    fn a_quad_has_four_boundary_edges() {
        let m = Mesh::from_polygons(
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 1.0),
                Vec3::new(0.0, 0.0, 1.0),
            ],
            vec![vec![0, 1, 2, 3]],
        )
        .unwrap();
        assert_eq!(m.boundary_edges().len(), 4);
        for v in 0..4 {
            let faces = m.vert_faces_ordered(VertId::new(v));
            assert_eq!(faces.len(), 1, "an open fan still reports its face");
        }
    }

    #[test]
    fn a_single_face_corner_reports_both_edges() {
        let m = Mesh::from_polygons(
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 1.0),
                Vec3::new(0.0, 0.0, 1.0),
            ],
            vec![vec![0, 1, 2, 3]],
        )
        .unwrap();
        for v in 0..4 {
            let v = VertId::new(v);
            assert_eq!(m.vert_edges(v).len(), 2, "corner {v:?} has two edges");
            assert_eq!(
                m.vert_neighbors(v).len(),
                2,
                "corner {v:?} has two neighbours"
            );
            assert_eq!(m.vert_faces_ordered(v).len(), 1, "one face, named once");
            assert!(
                !m.vert_neighbors(v).contains(&v),
                "a corner is not its own neighbour"
            );
        }
    }

    #[test]
    fn three_faces_on_one_edge_is_rejected() {
        let positions = vec![
            Vec3::ZERO,
            Vec3::X,
            Vec3::Y,
            Vec3::Z,
            Vec3::new(0.0, -1.0, 0.0),
        ];
        let faces = vec![vec![0, 1, 2], vec![1, 0, 3], vec![0, 1, 4]];
        assert!(matches!(
            Mesh::from_polygons(positions, faces),
            Err(MeshError::NonManifoldEdge(_, _))
        ));
    }

    #[test]
    fn degenerate_face_is_rejected() {
        let positions = vec![Vec3::ZERO, Vec3::X, Vec3::Y];
        assert!(matches!(
            Mesh::from_polygons(positions, vec![vec![0, 1]]),
            Err(MeshError::DegenerateFace(0))
        ));
    }

    #[test]
    fn face_parts_and_visible_triangles_skip_hidden_islands() {
        let positions = vec![
            Vec3::ZERO,
            Vec3::X,
            Vec3::Y,
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(3.0, 0.0, 0.0),
            Vec3::new(2.0, 1.0, 0.0),
        ];
        let mesh = Mesh::from_polygons(positions, vec![vec![0, 1, 2], vec![3, 4, 5]]).unwrap();
        assert_eq!(mesh.face_parts(), vec![0, 1]);
        let all = mesh.to_triangles();
        assert_eq!(all.triangle_count(), 2);
        assert_eq!(all.positions.len(), 6);

        let first = mesh.to_triangles_visible(Some(&[true, false]));
        assert_eq!(first.triangle_count(), 1);
        assert_eq!(first.positions.len(), 3);
        let (min, max) = first.bounds().expect("visible bounds");
        assert!(
            max.x <= 1.0,
            "hidden island is outside bounds: {min:?} {max:?}"
        );

        let none = mesh.to_triangles_visible(Some(&[false, false]));
        assert!(none.is_empty());
        assert!(none.positions.is_empty());
    }
}
