//! Selection of vertices, edges, faces and whole pieces.
//!
//! One selection holds all three sets; the mode says which set the tools act on.
//! Every method that takes `&mut self` keeps the mode. A piece is held as its
//! faces, so every op that works on faces works on a piece too.

use std::collections::BTreeSet;

use glam::Vec3;

use super::{EdgeId, FaceId, Mesh, VertId};

/// Which element type the tools work on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Vert,
    Edge,
    Face,
    /// A whole piece: every face of the island that holds the picked face.
    Object,
}

impl Mode {
    /// The name documents and commands use for the mode.
    pub fn name(self) -> &'static str {
        match self {
            Mode::Vert => "vert",
            Mode::Edge => "edge",
            Mode::Face => "face",
            Mode::Object => "object",
        }
    }

    /// Read a mode name. `vertex` is accepted as well as `vert`.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "vert" | "vertex" => Some(Mode::Vert),
            "edge" => Some(Mode::Edge),
            "face" => Some(Mode::Face),
            "object" | "piece" => Some(Mode::Object),
            _ => None,
        }
    }
}

/// What the user has picked.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Selection {
    pub mode: Mode,
    pub verts: BTreeSet<VertId>,
    pub edges: BTreeSet<EdgeId>,
    pub faces: BTreeSet<FaceId>,
}

impl Selection {
    /// A face selection.
    pub fn faces(faces: impl IntoIterator<Item = FaceId>) -> Self {
        Self {
            mode: Mode::Face,
            faces: faces.into_iter().collect(),
            ..Self::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.verts.is_empty() && self.edges.is_empty() && self.faces.is_empty()
    }

    /// Every vertex the selection touches, whatever the mode. Transforms and the
    /// gizmo move this set, so a face selection moves its corners and not the
    /// whole mesh.
    pub fn verts_of(&self, mesh: &Mesh) -> BTreeSet<VertId> {
        let mut out = self.verts.clone();
        for edge in &self.edges {
            let (a, b) = mesh.edge_verts(*edge);
            out.insert(a);
            out.insert(b);
        }
        for face in &self.faces {
            out.extend(mesh.face_verts(*face));
        }
        out
    }

    /// True when the selection touches every vertex of a non-empty mesh.
    pub fn covers_all_vertices(&self, mesh: &Mesh) -> bool {
        let count = mesh.vert_count();
        if count == 0 {
            return false;
        }
        let verts = self.verts_of(mesh);
        verts.len() == count && verts.iter().all(|v| v.index() < count)
    }

    /// The centre of the selected vertices, or `None` when nothing is selected.
    pub fn centre(&self, mesh: &Mesh) -> Option<Vec3> {
        let verts = self.verts_of(mesh);
        if verts.is_empty() {
            return None;
        }
        let sum: Vec3 = verts.iter().map(|v| mesh.position(*v)).sum();
        Some(sum / verts.len() as f32)
    }

    pub fn clear(&mut self) {
        self.verts.clear();
        self.edges.clear();
        self.faces.clear();
    }

    /// Select everything the mode covers.
    pub fn all(mesh: &Mesh, mode: Mode) -> Self {
        let mut out = Self {
            mode,
            ..Self::default()
        };
        match mode {
            Mode::Vert => {
                out.verts = (0..mesh.vert_count())
                    .map(|i| VertId::new(i as u32))
                    .collect()
            }
            Mode::Edge => {
                out.edges = (0..mesh.edge_count())
                    .map(|i| EdgeId::new(i as u32))
                    .collect()
            }
            Mode::Face | Mode::Object => {
                out.faces = (0..mesh.face_count())
                    .map(|i| FaceId::new(i as u32))
                    .collect()
            }
        }
        out
    }

    /// Swap the current mode's set for everything that is not in it.
    pub fn invert(&mut self, mesh: &Mesh) {
        let all = Self::all(mesh, self.mode);
        match self.mode {
            Mode::Vert => {
                self.verts = all.verts.difference(&self.verts).copied().collect();
                self.edges.clear();
                self.faces.clear();
            }
            Mode::Edge => {
                self.edges = all.edges.difference(&self.edges).copied().collect();
                self.verts.clear();
                self.faces.clear();
            }
            Mode::Face => {
                self.faces = all.faces.difference(&self.faces).copied().collect();
                self.verts.clear();
                self.edges.clear();
            }
            Mode::Object => {
                // A piece is in or out as a whole.
                let mut out = BTreeSet::new();
                let mut seen = BTreeSet::new();
                for f in 0..mesh.face_count() {
                    let face = FaceId::new(f as u32);
                    if seen.contains(&face) {
                        continue;
                    }
                    let island = Self::linked_faces(mesh, face);
                    seen.extend(island.iter().copied());
                    if !island.iter().any(|f| self.faces.contains(f)) {
                        out.extend(island);
                    }
                }
                self.faces = out;
                self.verts.clear();
                self.edges.clear();
            }
        }
    }

    /// Add the neighbours of every selected element.
    pub fn grow(&mut self, mesh: &Mesh) {
        match self.mode {
            Mode::Vert => {
                let mut out = self.verts.clone();
                for v in &self.verts {
                    out.extend(mesh.vert_neighbors(*v));
                }
                self.verts = out;
            }
            Mode::Edge => {
                let mut out = self.edges.clone();
                let mut ends = BTreeSet::new();
                for e in &self.edges {
                    let (a, b) = mesh.edge_verts(*e);
                    ends.insert(a);
                    ends.insert(b);
                }
                for v in ends {
                    out.extend(mesh.vert_edges(v));
                }
                self.edges = out;
            }
            Mode::Face => {
                let mut out = self.faces.clone();
                for f in &self.faces {
                    out.extend(face_neighbors(mesh, *f));
                }
                self.faces = out;
            }
            Mode::Object => {
                // The pieces that touch the selection join it whole.
                let touches: Vec<FaceId> = self
                    .faces
                    .iter()
                    .flat_map(|f| face_neighbors(mesh, *f))
                    .collect();
                let mut out = self.faces.clone();
                out.extend(Self::pieces_of(mesh, touches));
                self.faces = out;
            }
        }
    }

    /// Drop every element that touches something outside the selection.
    ///
    /// Touching the open border of the mesh counts as outside, so growing then
    /// shrinking pulls a ring away from the border.
    pub fn shrink(&mut self, mesh: &Mesh) {
        match self.mode {
            Mode::Vert => {
                let keep: Vec<VertId> = self
                    .verts
                    .iter()
                    .copied()
                    .filter(|v| {
                        mesh.vert_neighbors(*v)
                            .iter()
                            .all(|n| self.verts.contains(n))
                            && mesh
                                .vert_edges(*v)
                                .iter()
                                .all(|e| !mesh.is_boundary_edge(*e))
                    })
                    .collect();
                self.verts = keep.into_iter().collect();
            }
            Mode::Edge => {
                let keep: Vec<EdgeId> = self
                    .edges
                    .iter()
                    .copied()
                    .filter(|e| {
                        let (a, b) = mesh.edge_verts(*e);
                        [a, b]
                            .iter()
                            .all(|v| mesh.vert_edges(*v).iter().all(|x| self.edges.contains(x)))
                    })
                    .collect();
                self.edges = keep.into_iter().collect();
            }
            Mode::Face => {
                let keep: Vec<FaceId> = self
                    .faces
                    .iter()
                    .copied()
                    .filter(|f| {
                        face_neighbors(mesh, *f)
                            .iter()
                            .all(|n| self.faces.contains(n))
                            && !face_touches_border(mesh, *f)
                    })
                    .collect();
                self.faces = keep.into_iter().collect();
            }
            Mode::Object => {
                // A piece that is not selected whole is dropped.
                let mut keep = BTreeSet::new();
                let mut seen = BTreeSet::new();
                for f in &self.faces {
                    if seen.contains(f) {
                        continue;
                    }
                    let island = Self::linked_faces(mesh, *f);
                    seen.extend(island.iter().copied());
                    if island.iter().all(|f| self.faces.contains(f)) {
                        keep.extend(island);
                    }
                }
                self.faces = keep;
            }
        }
    }

    /// The connected island of faces that holds `face`, joined through edges.
    ///
    /// To take the whole piece of many faces at once, use [`Self::pieces_of`]:
    /// this call walks one island, so calling it for every face in a dense
    /// mesh does quadratic work.
    pub fn linked_faces(mesh: &Mesh, face: FaceId) -> BTreeSet<FaceId> {
        let mut out = BTreeSet::new();
        let mut stack = vec![face];
        while let Some(f) = stack.pop() {
            if !out.insert(f) {
                continue;
            }
            for g in face_neighbors(mesh, f) {
                if !out.contains(&g) {
                    stack.push(g);
                }
            }
        }
        out
    }

    /// Every face of each piece that holds one of `faces`, joined through
    /// edges. Faces outside the mesh are ignored.
    ///
    /// The mesh is walked once, so this stays linear when many faces touch
    /// many pieces (a box select or a big selection on a dense mesh).
    pub fn pieces_of(mesh: &Mesh, faces: impl IntoIterator<Item = FaceId>) -> BTreeSet<FaceId> {
        let hits: Vec<FaceId> = faces.into_iter().collect();
        if hits.is_empty() {
            return BTreeSet::new();
        }
        let parts = mesh.face_parts();
        let count = parts.iter().copied().max().map_or(0, |m| m as usize + 1);
        let mut touched = vec![false; count];
        for face in hits {
            if let Some(&part) = parts.get(face.index()) {
                touched[part as usize] = true;
            }
        }
        parts
            .iter()
            .enumerate()
            .filter(|(_, part)| touched[**part as usize])
            .map(|(index, _)| FaceId::new(index as u32))
            .collect()
    }

    /// Replace the face set with the islands of the faces already selected.
    pub fn select_link(&mut self, mesh: &Mesh) {
        self.faces = Self::pieces_of(mesh, std::mem::take(&mut self.faces));
    }

    /// Convert the current selection to another element type.
    ///
    /// Face to edge selects every edge of the selected faces; face to vertex
    /// selects every corner of them. Edge to face selects every face that
    /// touches a selected edge, and vertex to face selects every face that
    /// touches a selected vertex. Object mode works on its faces and expands
    /// whole pieces when it is the target. The mode always changes to `mode`.
    pub fn convert_mode(&mut self, mesh: &Mesh, mode: Mode) {
        if self.mode == mode {
            return;
        }
        let old = self.mode;
        let mut faces: BTreeSet<FaceId> = match old {
            Mode::Face | Mode::Object => self.faces.clone(),
            Mode::Edge => self
                .edges
                .iter()
                .flat_map(|edge| {
                    let (a, b) = mesh.edge_faces(*edge);
                    std::iter::once(a).chain(b)
                })
                .collect(),
            Mode::Vert => self
                .verts
                .iter()
                .flat_map(|vert| mesh.vert_faces_ordered(*vert))
                .collect(),
        };
        let verts: BTreeSet<VertId> = match old {
            Mode::Vert => self.verts.clone(),
            Mode::Edge => self
                .edges
                .iter()
                .flat_map(|edge| {
                    let (a, b) = mesh.edge_verts(*edge);
                    [a, b]
                })
                .collect(),
            Mode::Face | Mode::Object => self
                .faces
                .iter()
                .flat_map(|face| mesh.face_verts(*face))
                .collect(),
        };
        let edges: BTreeSet<EdgeId> = match old {
            Mode::Edge => self.edges.clone(),
            Mode::Vert => self
                .verts
                .iter()
                .flat_map(|vert| mesh.vert_edges(*vert))
                .collect(),
            Mode::Face | Mode::Object => {
                let mut out = BTreeSet::new();
                for face in &self.faces {
                    let corners = mesh.face_verts(*face);
                    for pair in corners.windows(2) {
                        if let Some(edge) = mesh.edge_between(pair[0], pair[1]) {
                            out.insert(edge);
                        }
                    }
                    if corners.len() > 2
                        && let Some(edge) =
                            mesh.edge_between(corners[corners.len() - 1], corners[0])
                    {
                        out.insert(edge);
                    }
                }
                out
            }
        };
        if mode == Mode::Object {
            faces = Self::pieces_of(mesh, faces);
        }
        self.clear();
        self.mode = mode;
        match mode {
            Mode::Vert => self.verts = verts,
            Mode::Edge => self.edges = edges,
            Mode::Face | Mode::Object => self.faces = faces,
        }
    }

    /// The edge loop through `edge`.
    ///
    /// At each end the walk takes the edge that shares no face with the current
    /// one, which is the straight continuation at a quad vertex. A corner with
    /// three edges has no such edge, so the walk follows the border of one face
    /// instead, which is the loop a person sees on a box.
    pub fn edge_loop(mesh: &Mesh, edge: EdgeId) -> BTreeSet<EdgeId> {
        let mut out = BTreeSet::new();
        out.insert(edge);
        let (f0, f1) = mesh.edge_faces(edge);
        let track = match f1 {
            Some(b) if b < f0 => b,
            _ => f0,
        };
        let (a, b) = mesh.edge_verts(edge);
        for start in [a, b] {
            let mut cur = edge;
            let mut v = start;
            while let Some(next) = loop_step(mesh, cur, v, track) {
                if !out.insert(next) {
                    break;
                }
                let (x, y) = mesh.edge_verts(next);
                v = if x == v { y } else { x };
                cur = next;
            }
        }
        out
    }

    /// The edge ring through `edge`: the edges a loop cut would cross.
    pub fn edge_ring(mesh: &Mesh, edge: EdgeId) -> BTreeSet<EdgeId> {
        let mut out = BTreeSet::new();
        out.insert(edge);
        let (f0, f1) = mesh.edge_faces(edge);
        for start in [Some(f0), f1] {
            let mut face = start;
            let mut cur = edge;
            while let Some(f) = face {
                let Some(opposite) = opposite_edge_in_quad(mesh, f, cur) else {
                    break;
                };
                if opposite == edge || !out.insert(opposite) {
                    break;
                }
                let (a, b) = mesh.edge_faces(opposite);
                face = if a == f { b } else { Some(a) };
                cur = opposite;
            }
        }
        out
    }
}

/// Faces that share an edge with `f`.
fn face_neighbors(mesh: &Mesh, f: FaceId) -> Vec<FaceId> {
    let start = mesh.face_he(f);
    let mut out = Vec::new();
    let mut cur = start;
    loop {
        if let Some(twin) = mesh.he_twin(cur) {
            let g = mesh.he_face(twin);
            if !out.contains(&g) {
                out.push(g);
            }
        }
        cur = mesh.he_next(cur);
        if cur == start {
            break;
        }
    }
    out
}

/// A face lies on the open border when one of its edges has no twin.
fn face_touches_border(mesh: &Mesh, f: FaceId) -> bool {
    let start = mesh.face_he(f);
    let mut cur = start;
    loop {
        if mesh.he_twin(cur).is_none() {
            return true;
        }
        cur = mesh.he_next(cur);
        if cur == start {
            return false;
        }
    }
}

/// Faces that use edge `e`.
fn edge_faces(mesh: &Mesh, e: EdgeId) -> Vec<FaceId> {
    let (a, b) = mesh.edge_faces(e);
    let mut out = vec![a];
    if let Some(b) = b {
        out.push(b);
    }
    out
}

/// The edge after `e` when the loop leaves vertex `v`.
///
/// `track` is the face to walk around when the vertex has only three edges.
fn loop_step(mesh: &Mesh, e: EdgeId, v: VertId, track: FaceId) -> Option<EdgeId> {
    let here = edge_faces(mesh, e);
    let mut straight: Option<EdgeId> = None;
    for other in mesh.vert_edges(v) {
        if other == e {
            continue;
        }
        let there = edge_faces(mesh, other);
        if there.iter().any(|f| here.contains(f)) {
            continue;
        }
        if straight.is_some() {
            // A non-manifold fan: the loop is not defined here.
            return None;
        }
        straight = Some(other);
    }
    if straight.is_some() {
        return straight;
    }
    // A box corner has three edges and no straight continuation, so follow the
    // border of the tracked face. Any other fan ends the loop here.
    if mesh.vert_edges(v).len() == 3 {
        face_edge_at(mesh, track, v, e)
    } else {
        None
    }
}

/// The other edge of face `f` that touches vertex `v`.
fn face_edge_at(mesh: &Mesh, f: FaceId, v: VertId, e: EdgeId) -> Option<EdgeId> {
    let start = mesh.face_he(f);
    let mut cur = start;
    loop {
        if mesh.he_edge(cur) == e {
            if mesh.he_origin(cur) == v {
                return Some(mesh.he_edge(mesh.he_next(cur)));
            }
            if mesh.he_dest(cur) == v {
                return Some(mesh.he_edge(mesh.he_prev(cur)));
            }
        }
        cur = mesh.he_next(cur);
        if cur == start {
            return None;
        }
    }
}

/// The edge across a quad from `e`.
fn opposite_edge_in_quad(mesh: &Mesh, f: FaceId, e: EdgeId) -> Option<EdgeId> {
    if mesh.face_degree(f) != 4 {
        return None;
    }
    let start = mesh.face_he(f);
    let mut cur = start;
    loop {
        if mesh.he_edge(cur) == e {
            let across = mesh.he_next(mesh.he_next(cur));
            return Some(mesh.he_edge(across));
        }
        cur = mesh.he_next(cur);
        if cur == start {
            return None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::VertId;
    use glam::Vec3;

    fn cube() -> Mesh {
        crate::mesh::tests::unit_cube()
    }

    /// A flat strip of three quads in a row, 1 m wide and 3 m long.
    fn strip() -> Mesh {
        let positions = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(0.0, 0.0, 2.0),
            Vec3::new(0.0, 0.0, 3.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 1.0),
            Vec3::new(1.0, 0.0, 2.0),
            Vec3::new(1.0, 0.0, 3.0),
        ];
        let faces = vec![vec![0, 1, 5, 4], vec![1, 2, 6, 5], vec![2, 3, 7, 6]];
        Mesh::from_polygons(positions, faces).unwrap()
    }

    /// A flat 3 x 3 grid of quads on the XZ plane, 3 m wide.
    fn grid3() -> Mesh {
        let mut positions = Vec::new();
        for z in 0..4 {
            for x in 0..4 {
                positions.push(Vec3::new(x as f32, 0.0, z as f32));
            }
        }
        let mut faces = Vec::new();
        for z in 0..3u32 {
            for x in 0..3u32 {
                let a = z * 4 + x;
                faces.push(vec![a, a + 1, a + 5, a + 4]);
            }
        }
        Mesh::from_polygons(positions, faces).unwrap()
    }

    #[test]
    fn mode_names_read_back() {
        for mode in [Mode::Vert, Mode::Edge, Mode::Face] {
            assert_eq!(Mode::from_name(mode.name()), Some(mode));
        }
        assert_eq!(Mode::from_name("vertex"), Some(Mode::Vert));
        assert_eq!(Mode::from_name("polygon"), None);
    }

    #[test]
    fn all_and_invert_round_trip() {
        let m = cube();
        for mode in [Mode::Vert, Mode::Edge, Mode::Face] {
            let all = Selection::all(&m, mode);
            assert_eq!(all.mode, mode);
            assert!(!all.is_empty());

            let mut inverted = all.clone();
            inverted.invert(&m);
            assert!(inverted.is_empty(), "{mode:?} invert of all is empty");

            inverted.invert(&m);
            assert_eq!(inverted, all, "{mode:?} invert twice is all again");
        }
    }

    #[test]
    fn clear_empties_every_set() {
        let m = cube();
        let mut s = Selection::all(&m, Mode::Face);
        s.verts.insert(VertId::new(0));
        s.clear();
        assert!(s.is_empty());
    }

    #[test]
    fn grow_from_one_face_adds_its_neighbours() {
        let m = cube();
        let mut s = Selection::faces([FaceId::new(0)]);
        s.grow(&m);
        assert_eq!(s.faces.len(), 5, "the face and its 4 neighbours");
        assert!(
            !s.faces.contains(&FaceId::new(1)),
            "the opposite face stays out"
        );
        assert_eq!(s.mode, Mode::Face);
    }

    #[test]
    fn grow_from_one_vert_adds_its_ring() {
        let m = cube();
        let mut s = Selection {
            mode: Mode::Vert,
            verts: [VertId::new(0)].into_iter().collect(),
            ..Selection::default()
        };
        s.grow(&m);
        assert_eq!(s.verts.len(), 4, "the corner and its 3 neighbours");
        let mut s = Selection {
            mode: Mode::Edge,
            edges: [EdgeId::new(0)].into_iter().collect(),
            ..Selection::default()
        };
        s.grow(&m);
        assert_eq!(
            s.edges.len(),
            5,
            "one edge plus the 2 + 2 edges at its ends, 1 shared"
        );
    }

    #[test]
    fn shrink_pulls_a_ring_off_the_border() {
        let m = grid3();
        let mut s = Selection::all(&m, Mode::Face);
        s.shrink(&m);
        // Only the centre quad of the 3 x 3 grid is away from the open border.
        assert_eq!(
            s.faces.iter().copied().collect::<Vec<_>>(),
            vec![FaceId::new(4)]
        );

        s.shrink(&m);
        assert!(s.is_empty(), "the centre still touches the border ring");
    }

    #[test]
    fn shrink_keeps_a_closed_shell_whole() {
        let m = cube();
        let mut s = Selection::all(&m, Mode::Face);
        s.shrink(&m);
        assert_eq!(
            s.faces.len(),
            6,
            "a closed mesh has no border to pull away from"
        );
        assert_eq!(s.mode, Mode::Face);
    }

    #[test]
    fn linked_faces_of_a_cube_face_is_the_whole_cube() {
        let m = cube();
        let island = Selection::linked_faces(&m, FaceId::new(0));
        assert_eq!(island.len(), 6);

        let mut s = Selection::faces([FaceId::new(0)]);
        s.select_link(&m);
        assert_eq!(s.faces, island);
        assert_eq!(s.mode, Mode::Face);
    }

    #[test]
    fn pieces_of_takes_each_touched_island_once() {
        // Two triangles that share no edge: two pieces of one face each.
        let positions = vec![
            Vec3::ZERO,
            Vec3::X,
            Vec3::Y,
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(3.0, 0.0, 0.0),
            Vec3::new(2.0, 1.0, 0.0),
        ];
        let m = Mesh::from_polygons(positions, vec![vec![0, 1, 2], vec![3, 4, 5]]).unwrap();
        assert_eq!(
            Selection::pieces_of(&m, [FaceId::new(1)]),
            BTreeSet::from([FaceId::new(1)])
        );
        assert_eq!(
            Selection::pieces_of(&m, [FaceId::new(0), FaceId::new(1), FaceId::new(99)]),
            BTreeSet::from([FaceId::new(0), FaceId::new(1)]),
            "both pieces, once, and an out-of-range face is ignored"
        );
        assert!(Selection::pieces_of(&m, []).is_empty());
        let c = cube();
        assert_eq!(Selection::pieces_of(&c, [FaceId::new(2)]).len(), 6);
    }

    #[test]
    fn edge_loop_on_a_cube_is_four_edges() {
        let m = cube();
        let loop_edges = Selection::edge_loop(&m, EdgeId::new(0));
        assert_eq!(loop_edges.len(), 4, "a cube loop follows one face border");
        // Every edge of the loop shares a vertex with the next one.
        let mut verts = BTreeSet::new();
        for e in &loop_edges {
            let (a, b) = m.edge_verts(*e);
            verts.insert(a);
            verts.insert(b);
        }
        assert_eq!(verts.len(), 4, "four vertices in the loop");
    }

    #[test]
    fn edge_ring_on_a_cube_is_four_edges() {
        let m = cube();
        let ring = Selection::edge_ring(&m, EdgeId::new(0));
        assert_eq!(ring.len(), 4);
        assert!(
            ring.contains(&EdgeId::new(0)),
            "the ring holds the start edge"
        );
    }

    #[test]
    fn edge_loop_on_a_grid_stays_straight() {
        let m = strip();
        // The edge between the two corners of the first quad along z.
        let (a, b) = (VertId::new(0), VertId::new(1));
        let edge = (0..m.edge_count())
            .map(|i| EdgeId::new(i as u32))
            .find(|e| {
                let (x, y) = m.edge_verts(*e);
                (x, y) == (a, b) || (x, y) == (b, a)
            })
            .expect("edge exists");
        let loop_edges = Selection::edge_loop(&m, edge);
        assert_eq!(
            loop_edges.len(),
            3,
            "one edge per quad, straight along the strip"
        );
    }
}

#[cfg(test)]
mod verts_tests {
    use super::*;
    use crate::mesh::primitives;

    #[test]
    fn a_face_selection_owns_its_corners() {
        let mesh = primitives::by_name("cube", 1.0).expect("cube");
        let face = FaceId::new(0);
        let selection = Selection::faces([face]);
        assert_eq!(selection.verts_of(&mesh).len(), 4);
        let centre = selection.centre(&mesh).expect("centre");
        assert!(centre.distance(mesh.face_centroid(face)) < 1e-5);
    }

    #[test]
    fn an_edge_selection_owns_both_ends() {
        let mesh = primitives::by_name("cube", 1.0).expect("cube");
        let edge = EdgeId::new(0);
        let selection = Selection {
            mode: Mode::Edge,
            edges: [edge].into_iter().collect(),
            ..Selection::default()
        };
        assert_eq!(selection.verts_of(&mesh).len(), 2);
        assert!(Selection::default().centre(&mesh).is_none());
    }
    #[test]
    fn covers_all_vertices_needs_every_mesh_vertex() {
        let mesh = primitives::by_name("cube", 1.0).expect("cube");
        assert!(!Selection::default().covers_all_vertices(&mesh));
        assert!(!Selection::faces([FaceId::new(0)]).covers_all_vertices(&mesh));
        assert!(Selection::all(&mesh, Mode::Face).covers_all_vertices(&mesh));
        assert!(Selection::all(&mesh, Mode::Vert).covers_all_vertices(&mesh));
        let mut missing = Selection::all(&mesh, Mode::Vert);
        missing.verts.remove(&VertId::new(0));
        assert!(
            !missing.covers_all_vertices(&mesh),
            "one missing vertex is not the whole mesh"
        );
        let empty = Mesh::default();
        assert!(!Selection::all(&empty, Mode::Vert).covers_all_vertices(&empty));
        let mut stale = Selection::all(&mesh, Mode::Vert);
        stale.verts.remove(&VertId::new(0));
        stale.verts.insert(VertId::new(mesh.vert_count() as u32));
        assert!(
            !stale.covers_all_vertices(&mesh),
            "a stale vertex id cannot replace a real one"
        );
    }

    #[test]
    fn an_object_selection_is_whole_pieces() {
        let mut mesh = primitives::by_name("cube", 1.0).expect("cube");
        crate::mesh::ops::slice(&mut mesh, Vec3::ZERO, Vec3::Y).expect("slice");
        assert_eq!(mesh.face_count(), 12, "two halves");

        let all = Selection::all(&mesh, Mode::Object);
        assert_eq!(all.mode, Mode::Object);
        assert_eq!(all.faces.len(), 12, "every face of both pieces");

        // One piece in, the other out.
        let mut one = Selection::faces([FaceId::new(0)]);
        one.mode = Mode::Object;
        one.invert(&mesh);
        assert_eq!(one.faces.len(), 6, "the other piece");
        assert!(!one.faces.contains(&FaceId::new(0)));

        // A piece that is not selected whole is dropped.
        let mut partial = Selection::faces([FaceId::new(0)]);
        partial.mode = Mode::Object;
        partial.shrink(&mesh);
        assert!(partial.is_empty(), "a partial piece is dropped");

        // The halves share no edge, so grow has no piece to take.
        let mut grown = Selection::faces([FaceId::new(0)]);
        grown.mode = Mode::Object;
        grown.grow(&mesh);
        assert_eq!(grown.faces.len(), 6, "the pieces do not touch");
    }

    #[test]
    fn convert_mode_moves_between_faces_edges_verts_and_pieces() {
        let mesh = primitives::by_name("cube", 1.0).expect("cube");
        let face = FaceId::new(0);
        let corners = mesh.face_verts(face);
        let edge = mesh
            .edge_between(corners[0], corners[1])
            .expect("a face edge");

        // Face to its 4 edges, then to its 4 corners, then back to every face
        // that touches those corners.
        let mut faces = Selection::faces([face]);
        faces.convert_mode(&mesh, Mode::Edge);
        assert_eq!(faces.mode, Mode::Edge);
        assert_eq!(faces.edges.len(), 4);
        assert!(faces.faces.is_empty());
        faces.convert_mode(&mesh, Mode::Vert);
        assert_eq!(faces.mode, Mode::Vert);
        assert_eq!(faces.verts.len(), 4);
        assert!(faces.edges.is_empty());
        faces.convert_mode(&mesh, Mode::Face);
        assert_eq!(faces.mode, Mode::Face);
        assert!(faces.faces.len() > 1);
        assert!(faces.faces.contains(&face));

        // One edge touches 2 faces; those 2 faces touch 2 end corners.
        let mut edges = Selection {
            mode: Mode::Edge,
            edges: [edge].into_iter().collect(),
            ..Selection::default()
        };
        edges.convert_mode(&mesh, Mode::Face);
        assert_eq!(edges.mode, Mode::Face);
        assert_eq!(edges.faces.len(), 2);
        assert!(edges.faces.contains(&face));
        edges.convert_mode(&mesh, Mode::Vert);
        assert_eq!(
            edges.verts.len(),
            6,
            "two square faces sharing an edge have 6 corners"
        );

        // Object target expands a partial face selection to its whole piece.
        let mut piece = Selection::faces([face]);
        piece.convert_mode(&mesh, Mode::Object);
        assert_eq!(piece.mode, Mode::Object);
        assert_eq!(piece.faces.len(), 6, "the whole cube");
        piece.convert_mode(&mesh, Mode::Vert);
        assert_eq!(piece.verts.len(), 8);

        // Same-mode conversion leaves the selection alone.
        let before = piece.clone();
        piece.convert_mode(&mesh, Mode::Vert);
        assert_eq!(piece, before);
    }
}
