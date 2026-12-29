//! Polygon form of a mesh: the working shape for every edit op.
//!
//! An op reads [`Polys`] from the mesh, changes positions and faces as plain
//! lists, then calls [`Polys::to_mesh`]. That builder is the only place that
//! links twins, so half-edge invariants cannot drift between ops.

use std::collections::{BTreeSet, HashMap};

use glam::Vec3;

use super::{DEFAULT_SHADE_ANGLE_DEG, FaceId, Mesh, centroid, newell_normal};

/// Why a polygon list did not become a mesh.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MeshError {
    /// A face with fewer than three corners, or with a repeated corner.
    DegenerateFace(usize),
    /// More than two faces share an edge.
    NonManifoldEdge(u32, u32),
}

impl std::fmt::Display for MeshError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MeshError::DegenerateFace(i) => write!(f, "face {i} has fewer than 3 corners"),
            MeshError::NonManifoldEdge(a, b) => {
                write!(f, "edge {a}-{b} is shared by more than two faces")
            }
        }
    }
}

impl std::error::Error for MeshError {}

/// Positions and polygon faces, with no links. Face order is stable, so an op can
/// record face indices and read them back as [`FaceId`]s.
///
/// Soft-normal settings travel with the polygons so position-only edits keep
/// them. Topology edits may leave stale edge keys behind; [`Self::to_mesh`]
/// drops keys that no longer name an edge.
#[derive(Clone, Debug, PartialEq)]
pub struct Polys {
    pub positions: Vec<Vec3>,
    pub faces: Vec<Vec<u32>>,
    shade_angle_deg: f32,
    sharp_edges: BTreeSet<(u32, u32)>,
    smooth_edges: BTreeSet<(u32, u32)>,
}

impl Default for Polys {
    fn default() -> Self {
        Self::new(Vec::new(), Vec::new())
    }
}

/// Copy a set of vertex-pair keys through a remap, dropping missing pairs.
fn remap_keys(
    keys: &BTreeSet<(u32, u32)>,
    mut map: impl FnMut(u32) -> Option<u32>,
) -> BTreeSet<(u32, u32)> {
    keys.iter()
        .filter_map(|&(a, b)| {
            let a = map(a)?;
            let b = map(b)?;
            (a != b).then(|| (a.min(b), a.max(b)))
        })
        .collect()
}

impl Polys {
    pub fn new(positions: Vec<Vec3>, faces: Vec<Vec<u32>>) -> Self {
        Self {
            positions,
            faces,
            shade_angle_deg: DEFAULT_SHADE_ANGLE_DEG,
            sharp_edges: BTreeSet::new(),
            smooth_edges: BTreeSet::new(),
        }
    }

    pub(super) fn from_mesh(mesh: &Mesh) -> Self {
        let faces = (0..mesh.face_count())
            .map(|f| {
                mesh.face_verts(FaceId::new(f as u32))
                    .into_iter()
                    .map(|v| v.raw())
                    .collect()
            })
            .collect();
        Self {
            positions: mesh.positions().collect(),
            faces,
            shade_angle_deg: mesh.shade_angle_deg(),
            sharp_edges: mesh.sharp_edges.clone(),
            smooth_edges: mesh.smooth_edges.clone(),
        }
    }

    pub fn add_vert(&mut self, pos: Vec3) -> u32 {
        self.positions.push(pos);
        (self.positions.len() - 1) as u32
    }

    /// Keep the source mesh's soft-normal angle in an op that rebuilds the
    /// vertex list. Per-edge keys are not copied because old vertex pairs no
    /// longer name the same edges after a topology change.
    pub fn copy_shade_angle(&mut self, source: &Self) {
        self.shade_angle_deg = source.shade_angle_deg;
    }

    pub fn centroid(&self, face: &[u32]) -> Vec3 {
        centroid(&self.points_of(face))
    }

    pub fn normal(&self, face: &[u32]) -> Vec3 {
        newell_normal(&self.points_of(face))
    }

    pub fn points_of(&self, face: &[u32]) -> Vec<Vec3> {
        face.iter().map(|v| self.positions[*v as usize]).collect()
    }

    /// Undirected edge key of two corners, small index first.
    pub fn edge_key(a: u32, b: u32) -> (u32, u32) {
        (a.min(b), a.max(b))
    }

    /// Every undirected edge and the faces that use it.
    pub fn edge_faces(&self) -> HashMap<(u32, u32), Vec<usize>> {
        let mut map: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
        for (fi, face) in self.faces.iter().enumerate() {
            for i in 0..face.len() {
                let key = Self::edge_key(face[i], face[(i + 1) % face.len()]);
                map.entry(key).or_default().push(fi);
            }
        }
        map
    }

    /// Drop vertices no face uses and remap the faces.
    ///
    /// Returns the old index of each kept vertex, in order. Old indices that are
    /// gone are absent from the map.
    pub fn compact(&mut self) -> Vec<u32> {
        let mut used = BTreeSet::new();
        for face in &self.faces {
            for v in face {
                used.insert(*v);
            }
        }
        let kept: Vec<u32> = used.iter().copied().collect();
        let mut remap: HashMap<u32, u32> = HashMap::new();
        for (new, old) in kept.iter().enumerate() {
            remap.insert(*old, new as u32);
        }
        for face in &mut self.faces {
            for v in face.iter_mut() {
                *v = remap[v];
            }
        }
        self.positions = kept.iter().map(|i| self.positions[*i as usize]).collect();
        let map = |v: u32| remap.get(&v).copied();
        self.sharp_edges = remap_keys(&self.sharp_edges, map);
        self.smooth_edges = remap_keys(&self.smooth_edges, map);
        kept
    }

    /// Weld vertices closer than `distance` metres, first vertex wins.
    ///
    /// Returns `true` when at least one vertex moved onto another.
    pub fn weld_close(&mut self, distance: f32) -> bool {
        if distance <= 0.0 || !distance.is_finite() {
            return false;
        }
        let cell = distance;
        let cell_of = |p: Vec3| -> (i64, i64, i64) {
            (
                (p.x / cell).floor() as i64,
                (p.y / cell).floor() as i64,
                (p.z / cell).floor() as i64,
            )
        };

        let mut grid: HashMap<(i64, i64, i64), Vec<u32>> = HashMap::new();
        let mut remap: Vec<u32> = Vec::with_capacity(self.positions.len());
        for (i, p) in self.positions.iter().enumerate() {
            let (cx, cy, cz) = cell_of(*p);
            let mut found = None;
            'search: for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        let Some(bucket) = grid.get(&(cx + dx, cy + dy, cz + dz)) else {
                            continue;
                        };
                        for &other in bucket {
                            if self.positions[other as usize].distance(*p) <= distance {
                                found = Some(other);
                                break 'search;
                            }
                        }
                    }
                }
            }
            match found {
                Some(target) => remap.push(target),
                None => {
                    remap.push(i as u32);
                    grid.entry((cx, cy, cz)).or_default().push(i as u32);
                }
            }
        }
        if remap
            .iter()
            .enumerate()
            .all(|(old, new)| old as u32 == *new)
        {
            return false;
        }
        for face in &mut self.faces {
            for v in face.iter_mut() {
                *v = remap[*v as usize];
            }
        }
        let map = |v: u32| remap.get(v as usize).copied();
        self.sharp_edges = remap_keys(&self.sharp_edges, map);
        self.smooth_edges = remap_keys(&self.smooth_edges, map);
        true
    }

    /// Drop faces with fewer than three corners or with a repeated corner.
    pub fn drop_degenerate(&mut self) {
        self.faces.retain(|face| {
            face.len() >= 3 && {
                let mut seen = BTreeSet::new();
                face.iter().all(|v| seen.insert(*v))
            }
        });
    }

    /// Split every vertex whose faces form more than one fan.
    ///
    /// Deleting faces can leave two fans that meet only at one vertex, and every
    /// fan walk then sees one of them. The vertex becomes one vertex per fan.
    pub fn split_pinched_vertices(&mut self) {
        let mut faces_of: Vec<Vec<usize>> = vec![Vec::new(); self.positions.len()];
        for (fi, face) in self.faces.iter().enumerate() {
            for &v in face {
                faces_of[v as usize].push(fi);
            }
        }

        let mut split: Vec<(u32, Vec<usize>)> = Vec::new();
        for v in 0..faces_of.len() as u32 {
            let faces = &faces_of[v as usize];
            if faces.len() < 2 {
                continue;
            }
            // Group the faces that share an edge ending at `v`.
            let mut group: Vec<usize> = vec![usize::MAX; faces.len()];
            let mut groups: Vec<Vec<usize>> = Vec::new();
            for start in 0..faces.len() {
                if group[start] != usize::MAX {
                    continue;
                }
                let id = groups.len();
                groups.push(Vec::new());
                let mut stack = vec![start];
                group[start] = id;
                while let Some(slot) = stack.pop() {
                    let fi = faces[slot];
                    groups[id].push(fi);
                    let face = &self.faces[fi];
                    for k in 0..face.len() {
                        let (a, b) = (face[k], face[(k + 1) % face.len()]);
                        if a != v && b != v {
                            continue;
                        }
                        let key = Self::edge_key(a, b);
                        for (other, &fj) in faces.iter().enumerate() {
                            if group[other] != usize::MAX {
                                continue;
                            }
                            let of = &self.faces[fj];
                            if (0..of.len())
                                .any(|j| Self::edge_key(of[j], of[(j + 1) % of.len()]) == key)
                            {
                                group[other] = id;
                                stack.push(other);
                            }
                        }
                    }
                }
            }
            if groups.len() > 1 {
                split.extend(groups.into_iter().skip(1).map(|extra| (v, extra)));
            }
        }

        for (v, faces) in split {
            let pos = self.positions[v as usize];
            let new = self.add_vert(pos);
            for fi in faces {
                for corner in self.faces[fi].iter_mut() {
                    if *corner == v {
                        *corner = new;
                    }
                }
            }
            self.sharp_edges.retain(|(a, b)| *a != v && *b != v);
            self.smooth_edges.retain(|(a, b)| *a != v && *b != v);
        }
    }

    /// Build the linked mesh. Face order is kept, so face `i` is `FaceId(i)`.
    pub fn to_mesh(&self) -> Result<Mesh, MeshError> {
        let mut verts: Vec<super::Vert> = self
            .positions
            .iter()
            .map(|pos| super::Vert {
                pos: *pos,
                he: None,
            })
            .collect();
        let mut hes: Vec<super::He> = Vec::new();
        let mut faces: Vec<super::Face> = Vec::new();
        let mut edges: Vec<super::EdgeRec> = Vec::new();
        let mut first_he: HashMap<(u32, u32), super::HeId> = HashMap::new();

        for (fi, face) in self.faces.iter().enumerate() {
            if face.len() < 3 {
                return Err(MeshError::DegenerateFace(fi));
            }
            let mut seen = BTreeSet::new();
            if !face.iter().all(|v| seen.insert(*v)) {
                return Err(MeshError::DegenerateFace(fi));
            }

            let base = hes.len() as u32;
            let face_id = FaceId::new(fi as u32);
            faces.push(super::Face {
                he: super::HeId::new(base),
            });
            let n = face.len() as u32;
            for i in 0..n {
                let origin = super::VertId::new(face[i as usize]);
                let next = super::HeId::new(base + (i + 1) % n);
                // The edge id is filled in below, once the pair is known.
                hes.push(super::He {
                    origin,
                    twin: None,
                    next,
                    edge: super::EdgeId::new(0),
                    face: face_id,
                });
            }

            for i in 0..n {
                let hi = super::HeId::new(base + i);
                let a = face[i as usize];
                let b = face[((i + 1) % n) as usize];
                let key = Self::edge_key(a, b);
                match first_he.get(&key).copied() {
                    None => {
                        let e = super::EdgeId::new(edges.len() as u32);
                        edges.push(super::EdgeRec { he: hi });
                        first_he.insert(key, hi);
                        hes[hi.index()].edge = e;
                    }
                    Some(other) => {
                        if hes[other.index()].twin.is_some() {
                            return Err(MeshError::NonManifoldEdge(key.0, key.1));
                        }
                        let e = hes[other.index()].edge;
                        hes[hi.index()].edge = e;
                        hes[hi.index()].twin = Some(other);
                        hes[other.index()].twin = Some(hi);
                    }
                }
            }
        }

        // Each vertex points at one outgoing half-edge, a boundary one if it has any.
        for (i, he) in hes.iter().enumerate() {
            let v = he.origin.index();
            let is_boundary = he.twin.is_none();
            match verts[v].he {
                None => verts[v].he = Some(super::HeId::new(i as u32)),
                Some(cur) if is_boundary && hes[cur.index()].twin.is_some() => {
                    verts[v].he = Some(super::HeId::new(i as u32))
                }
                Some(_) => {}
            }
        }

        let keep = |set: &BTreeSet<(u32, u32)>| -> BTreeSet<(u32, u32)> {
            set.iter()
                .copied()
                .filter(|&(a, b)| first_he.contains_key(&Self::edge_key(a, b)))
                .collect()
        };
        let sharp_edges = keep(&self.sharp_edges);
        let smooth_edges = keep(&self.smooth_edges)
            .difference(&sharp_edges)
            .copied()
            .collect();
        Ok(Mesh {
            verts,
            hes,
            edges,
            faces,
            shade_angle_deg: self.shade_angle_deg,
            sharp_edges,
            smooth_edges,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_keeps_faces_in_order() {
        let cube = super::super::tests::unit_cube();
        let polys = Polys::from_mesh(&cube);
        assert_eq!(polys.faces.len(), 6);
        assert_eq!(polys.positions.len(), 8);
        let again = polys.to_mesh().unwrap();
        assert_eq!(again, cube);
    }

    #[test]
    fn compact_drops_unused_verts() {
        let mut p = Polys::new(
            vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::new(9.0, 9.0, 9.0)],
            vec![vec![0, 1, 2]],
        );
        let kept = p.compact();
        assert_eq!(kept, vec![0, 1, 2]);
        assert_eq!(p.positions.len(), 3);
        assert_eq!(p.faces, vec![vec![0, 1, 2]]);
    }

    #[test]
    fn repeated_corner_is_rejected() {
        let p = Polys::new(vec![Vec3::ZERO, Vec3::X, Vec3::Y], vec![vec![0, 1, 1]]);
        assert_eq!(p.to_mesh(), Err(MeshError::DegenerateFace(0)));
    }
}
