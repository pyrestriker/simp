//! Draw, split and cut: put a path of edges into the surface and split every
//! face it crosses.
//!
//! The work happens one face at a time, in one plane. A face becomes a small
//! graph: its own corners and edges, plus the parts of the path that lie on it.
//! Walking that graph gives the pieces the face is cut into, each with the
//! winding of the face it came from, so a push or pull follows the outward
//! normal.
//!
//! A loop that floats inside a face cannot become one piece, because a polygon
//! has no hole: the two would overlap or share no edge. Two short bridges from
//! the loop to the border make the pieces real faces instead.
//!
//! A closed loop can go all the way around the body and enclose no face at all.
//! That is a seam, not a drawn region. `separate` decides what happens next: the
//! sides stay joined at the seam, or each side gets its own copy of it and the
//! parts come apart. A seam that is closed with a cap on each side is a knife
//! cut, and that is [`slice`](super::slice).

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use glam::{Vec2, Vec3};

use super::OpError;
use crate::mesh::{FaceId, Mesh, Polys, Selection, centroid, newell_normal};

/// Which side of an open cut to keep.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Keep {
    /// Keep both sides, the usual cut.
    #[default]
    Both,
    /// Keep the side left of the path, seen from the side its plane normal
    /// points to.
    Left,
    /// Keep the side right of the path.
    Right,
}

impl Keep {
    /// Read a keep name from a command parameter.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "both" => Some(Self::Both),
            "left" => Some(Self::Left),
            "right" => Some(Self::Right),
            _ => None,
        }
    }
}

/// A point closer than this to a plane, an edge or a corner is on it.
const EPS: f32 = 1e-5;
/// The smallest area that still counts as a face, in square metres.
const AREA: f32 = 1e-9;

/// Insert a path into the mesh and split every face it crosses.
///
/// A `closed` path leaves the region it encloses selected; an open path leaves
/// the faces it cut selected. `weld` snaps path points onto mesh vertices that
/// sit within 1e-5 m of them. `keep` drops one side of an open path.
///
/// `separate` says what to do when the path goes all the way around the body and
/// splits it. False keeps the sides joined at the seam: the surface still holds
/// together. True gives each side its own copy of the seam, so the parts come
/// apart. Neither closes the seam; for two closed solids, use [`slice`](super::slice).
pub fn split(
    mesh: &mut Mesh,
    path: &[Vec3],
    closed: bool,
    keep: Keep,
    separate: bool,
    weld: bool,
) -> Result<Selection, OpError> {
    if mesh.is_empty() {
        return Err(OpError::Unsupported("there is no face to draw on"));
    }
    let needed = if closed { 3 } else { 2 };
    if path.len() < needed {
        return Err(OpError::Unsupported("the shape needs more points"));
    }
    if path.iter().any(|p| !p.is_finite()) {
        return Err(OpError::Unsupported("a point is not a number"));
    }

    let mut path = path.to_vec();
    if weld {
        for point in &mut path {
            if let Some(at) = mesh.positions().find(|p| p.distance(*point) <= EPS) {
                *point = at;
            }
        }
    }

    let mut segments: Vec<(Vec3, Vec3)> = path.windows(2).map(|w| (w[0], w[1])).collect();
    if closed {
        segments.push((path[path.len() - 1], path[0]));
    }
    segments.retain(|(a, b)| a.distance(*b) > EPS);
    if segments.is_empty() {
        return Err(OpError::Unsupported("the shape has no length"));
    }

    // A flat loop has a plane of its own, whatever face it lands on.
    let flat = loop_plane(&path);

    let mut polys = mesh.to_polys();
    let first_new = polys.positions.len() as u32;
    // Each face's plane, once, so the segment test is a dot product.
    let planes: Vec<(Vec3, Vec3)> = polys
        .faces
        .iter()
        .map(|face| {
            let points = polys.points_of(face);
            (newell_normal(&points), centroid(&points))
        })
        .collect();
    let mut per_face: HashMap<usize, Vec<(Vec3, Vec3)>> = HashMap::new();
    // The normal of the first face the path lies on, for the side test of a cut
    // that has no plane of its own.
    let mut host: Option<Vec3> = None;
    for &(a, b) in &segments {
        let mut used = false;
        for (fi, (normal, centre)) in planes.iter().enumerate() {
            if normal.length_squared() < 0.5 {
                continue;
            }
            if normal.dot(a - *centre).abs() > EPS || normal.dot(b - *centre).abs() > EPS {
                continue;
            }
            used = true;
            host.get_or_insert(*normal);
            per_face.entry(fi).or_default().push((a, b));
        }
        if !used {
            return Err(OpError::Unsupported(
                "the shape leaves the surface; finish it on a face",
            ));
        }
    }

    let faces = polys.faces.clone();
    let mut out: Vec<Vec<u32>> = Vec::with_capacity(faces.len());
    let mut made: BTreeSet<u32> = BTreeSet::new();
    let mut changed = 0;
    for (fi, face) in faces.iter().enumerate() {
        let pieces = per_face
            .get(&fi)
            .and_then(|segments| split_face(&mut polys, face, segments));
        match pieces {
            Some(pieces) => {
                changed += 1;
                for piece in pieces {
                    made.insert(out.len() as u32);
                    out.push(piece);
                }
            }
            None => out.push(face.clone()),
        }
    }
    if changed == 0 {
        return Err(OpError::Unsupported(
            "the shape does not divide a face; run it from one edge to another",
        ));
    }
    sew_new_corners(&polys, &mut out, first_new);
    polys.faces = out;

    if !closed && keep != Keep::Both {
        // The side of a point, measured across the path from its first segment.
        let normal = flat
            .map(|(normal, _)| normal)
            .unwrap_or(host.expect("a used segment names its face"));
        let across = normal.cross(path[1] - path[0]);
        let mut faces: Vec<Vec<u32>> = Vec::new();
        let mut kept: BTreeSet<u32> = BTreeSet::new();
        for (i, face) in polys.faces.iter().enumerate() {
            let cut = made.contains(&(i as u32));
            let side = across.dot(polys.centroid(face) - path[0]);
            let want = match keep {
                Keep::Left => side >= -EPS,
                Keep::Right => side <= EPS,
                Keep::Both => true,
            };
            if !cut || want {
                kept.insert(faces.len() as u32);
                faces.push(face.clone());
            }
        }
        if faces.is_empty() {
            return Err(OpError::Unsupported("that side leaves no face"));
        }
        polys.faces = faces;
        made = kept;
    }
    polys.compact();

    *mesh = polys.to_mesh().map_err(|_| {
        OpError::Unsupported("the shape crosses itself; draw a shape that does not overlap")
    })?;

    // A closed loop leaves its region selected: the pieces whose every corner
    // is a point of the loop. A bent loop across two faces picks one piece on
    // each face, and a seam around the body picks none.
    let selection = if closed {
        let on_loop = |p: Vec3| path.iter().any(|q| q.distance(p) <= EPS * 10.0);
        let inside: BTreeSet<FaceId> = (0..mesh.face_count())
            .map(|f| FaceId::new(f as u32))
            .filter(|f| {
                let corners = mesh.face_verts(*f);
                !corners.is_empty() && corners.iter().all(|v| on_loop(mesh.position(*v)))
            })
            .collect();
        Selection::faces(inside)
    } else {
        Selection::faces(made.iter().map(|i| FaceId::new(*i)))
    };
    // A seam comes apart only when the caller asks for it, so a draw never
    // moves a part of the body by surprise.
    if separate {
        separate_seam(mesh, &path)?;
    }
    Ok(selection)
}

/// Give each part of a seam its own copy of the seam corners, so the parts come
/// apart.
///
/// Groups are the faces that still touch through an edge that is not part of the
/// seam. A loop that only crosses one face leaves one group, so nothing moves.
fn separate_seam(mesh: &mut Mesh, path: &[Vec3]) -> Result<(), OpError> {
    let mut polys = mesh.to_polys();
    let seam: BTreeSet<u32> = polys
        .positions
        .iter()
        .enumerate()
        .filter(|(_, p)| path.iter().any(|q| q.distance(**p) <= EPS * 10.0))
        .map(|(i, _)| i as u32)
        .collect();
    if seam.len() < 2 {
        return Ok(());
    }

    // Faces that share an edge outside the seam are one part.
    let mut parent: Vec<usize> = (0..polys.faces.len()).collect();
    for ((a, b), faces) in polys.edge_faces() {
        if seam.contains(&a) && seam.contains(&b) {
            continue;
        }
        for pair in faces.windows(2) {
            let (x, y) = (root(&mut parent, pair[0]), root(&mut parent, pair[1]));
            parent[x] = y;
        }
    }
    let mut parts: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for face in 0..polys.faces.len() {
        let group = root(&mut parent, face);
        parts.entry(group).or_default().push(face);
    }
    if parts.len() < 2 {
        return Ok(());
    }

    // Every part after the first gets new corners along the seam.
    for faces in parts.values().skip(1) {
        let used: BTreeSet<u32> = faces
            .iter()
            .flat_map(|f| polys.faces[*f].iter().copied())
            .filter(|v| seam.contains(v))
            .collect();
        let mut copy: HashMap<u32, u32> = HashMap::new();
        for v in used {
            let at = polys.positions[v as usize];
            copy.insert(v, polys.add_vert(at));
        }
        for &f in faces {
            let face = polys.faces[f].clone();
            polys.faces[f] = face
                .iter()
                .map(|v| copy.get(v).copied().unwrap_or(*v))
                .collect();
        }
    }
    polys.compact();
    *mesh = polys.to_mesh()?;
    Ok(())
}

/// The group a face belongs to, with the path shortened on the way.
fn root(parent: &mut [usize], face: usize) -> usize {
    let mut at = face;
    while parent[at] != at {
        parent[at] = parent[parent[at]];
        at = parent[at];
    }
    at
}
/// Split one face by the path parts that lie on it, or `None` when the parts
/// leave the face whole.
fn split_face(polys: &mut Polys, face: &[u32], segments: &[(Vec3, Vec3)]) -> Option<Vec<Vec<u32>>> {
    let points = polys.points_of(face);
    let normal = newell_normal(&points);
    if normal.length_squared() < 0.5 || points.len() < 3 {
        return None;
    }
    let origin = centroid(&points);
    let (u, v) = plane_axes(normal);
    let to2 = |p: Vec3| {
        let d = p - origin;
        Vec2::new(d.dot(u), d.dot(v))
    };
    let to3 = |p: Vec2| origin + u * p.x + v * p.y;

    let poly: Vec<Vec2> = points.iter().map(|p| to2(*p)).collect();
    let mut graph = Graph::from_polygon(&poly);
    for (a, b) in segments {
        for (p, q) in clip_to_polygon(&poly, to2(*a), to2(*b)) {
            let (pi, qi) = (graph.node(p), graph.node(q));
            graph.add(pi, qi);
        }
    }
    if graph.edges.len() <= poly.len() {
        return None;
    }
    graph.bridge_floating_loops(&poly);

    let pieces: Vec<Vec<u32>> = graph
        .faces()
        .into_iter()
        .filter(|piece| piece.len() >= 3 && signed_area(&graph.points, piece) > AREA)
        .map(|piece| {
            piece
                .into_iter()
                .map(|n| vert_at(polys, to3(graph.points[n])))
                .collect()
        })
        .collect();
    (pieces.len() > 1).then_some(pieces)
}

/// Two unit vectors across a plane, with `u × v = normal`.
pub(super) fn plane_axes(normal: Vec3) -> (Vec3, Vec3) {
    let n = normal.normalize_or_zero();
    let u = if n.x.abs() < 0.9 { Vec3::X } else { Vec3::Y }
        .cross(n)
        .normalize_or_zero();
    (u, n.cross(u))
}

/// Put every new corner that landed on an existing edge into the face on the
/// other side of that edge, so the two keep one edge instead of a T-junction.
fn sew_new_corners(polys: &Polys, faces: &mut [Vec<u32>], first_new: u32) {
    let new: Vec<u32> = (first_new..polys.positions.len() as u32).collect();
    for face in faces.iter_mut() {
        let mut k = 0;
        while k < face.len() {
            let (a, b) = (face[k], face[(k + 1) % face.len()]);
            let (pa, pb) = (polys.positions[a as usize], polys.positions[b as usize]);
            let edge = pb - pa;
            let length = edge.length_squared();
            let mut on: Vec<(f32, u32)> = if length < 1e-12 {
                Vec::new()
            } else {
                new.iter()
                    .filter(|v| **v != a && **v != b)
                    .filter_map(|v| {
                        let at = polys.positions[*v as usize];
                        let t = (at - pa).dot(edge) / length;
                        (t > 1e-6 && t < 1.0 - 1e-6 && (pa + edge * t).distance(at) <= EPS)
                            .then_some((t, *v))
                    })
                    .collect()
            };
            on.sort_by(|x, y| x.0.total_cmp(&y.0));
            // Insert from the far corner back, so the order stays along the edge.
            for (_, v) in on.into_iter().rev() {
                face.insert(k + 1, v);
            }
            k += 1;
        }
    }
}

/// The plane of a loop, when all its points lie on one.
fn loop_plane(path: &[Vec3]) -> Option<(Vec3, Vec3)> {
    for i in 2..path.len() {
        let normal = (path[1] - path[0]).cross(path[i] - path[0]);
        if normal.length_squared() > 1e-12 {
            let normal = normal.normalize();
            let flat = path
                .iter()
                .all(|p| normal.dot(*p - path[0]).abs() <= EPS * 10.0);
            return flat.then_some((normal, path[0]));
        }
    }
    None
}

/// The vertex at `p`, or a new one.
fn vert_at(polys: &mut Polys, p: Vec3) -> u32 {
    match polys.positions.iter().position(|q| q.distance(p) <= EPS) {
        Some(i) => i as u32,
        None => polys.add_vert(p),
    }
}

/// The parts of `a`..`b` that lie inside the polygon.
fn clip_to_polygon(poly: &[Vec2], a: Vec2, b: Vec2) -> Vec<(Vec2, Vec2)> {
    let mut cuts = vec![0.0f32, 1.0];
    for (p, q) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        if let Some(t) = segment_hit(a, b, *p, *q) {
            cuts.push(t);
        }
    }
    cuts.sort_by(f32::total_cmp);
    cuts.dedup_by(|x, y| (*x - *y).abs() < 1e-6);

    let mut out = Vec::new();
    for both in cuts.windows(2) {
        let (t0, t1) = (both[0], both[1]);
        if t1 - t0 < 1e-6 {
            continue;
        }
        if inside_polygon(poly, a.lerp(b, (t0 + t1) * 0.5)) {
            out.push((a.lerp(b, t0), a.lerp(b, t1)));
        }
    }
    out
}

/// Where along `a`..`b` the two segments cross, when they do.
fn segment_hit(a: Vec2, b: Vec2, p: Vec2, q: Vec2) -> Option<f32> {
    let (r, s) = (b - a, q - p);
    let denom = r.perp_dot(s);
    if denom.abs() < 1e-12 {
        return None;
    }
    let t = (p - a).perp_dot(s) / denom;
    let along = (p - a).perp_dot(r) / denom;
    let on_both = (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&along);
    on_both.then_some(t)
}

/// Ray-casting test for a point inside a polygon.
fn inside_polygon(poly: &[Vec2], p: Vec2) -> bool {
    let mut inside = false;
    for (a, b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        if (a.y > p.y) != (b.y > p.y) {
            let x = a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
            if p.x < x {
                inside = !inside;
            }
        }
    }
    inside
}

/// Is `p` on the segment `a`..`b`?
fn on_segment(p: Vec2, a: Vec2, b: Vec2) -> bool {
    let ab = b - a;
    let length = ab.length_squared();
    if length < 1e-12 {
        return p.distance(a) <= EPS;
    }
    let t = (p - a).dot(ab) / length;
    (0.0..=1.0).contains(&t) && (a + ab * t).distance(p) <= EPS
}

/// The point of `a`..`b` closest to `p`.
fn closest_on_segment(p: Vec2, a: Vec2, b: Vec2) -> Vec2 {
    let ab = b - a;
    let length = ab.length_squared();
    if length < 1e-12 {
        return a;
    }
    a + ab * ((p - a).dot(ab) / length).clamp(0.0, 1.0)
}

/// The point of the polygon border closest to `p`.
fn closest_on_polygon(poly: &[Vec2], p: Vec2) -> Vec2 {
    let mut best = poly[0];
    let mut best_distance = f32::INFINITY;
    for (a, b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        let q = closest_on_segment(p, *a, *b);
        let d = q.distance(p);
        if d < best_distance {
            best_distance = d;
            best = q;
        }
    }
    best
}

/// Twice the signed area of a loop, positive when it runs counter-clockwise.
fn signed_area(points: &[Vec2], path: &[usize]) -> f32 {
    let mut sum = 0.0;
    for (i, node) in path.iter().enumerate() {
        let a = points[*node];
        let b = points[path[(i + 1) % path.len()]];
        sum += a.x * b.y - b.x * a.y;
    }
    sum * 0.5
}

/// A face in the plane, as a graph of points and edges.
struct Graph {
    points: Vec<Vec2>,
    /// Undirected edges, low node first.
    edges: BTreeSet<(usize, usize)>,
}

impl Graph {
    fn from_polygon(poly: &[Vec2]) -> Self {
        let edges = (0..poly.len())
            .map(|i| pair(i, (i + 1) % poly.len()))
            .collect();
        Self {
            points: poly.to_vec(),
            edges,
        }
    }

    /// The node at `p`, splitting the edge it sits on. A new node when none.
    fn node(&mut self, p: Vec2) -> usize {
        if let Some(i) = self.points.iter().position(|q| q.distance(p) <= EPS) {
            return i;
        }
        let i = self.points.len();
        self.points.push(p);
        let on = self
            .edges
            .iter()
            .copied()
            .find(|(a, b)| on_segment(p, self.points[*a], self.points[*b]));
        if let Some((a, b)) = on {
            self.edges.remove(&(a, b));
            self.edges.insert(pair(a, i));
            self.edges.insert(pair(b, i));
        }
        i
    }

    fn add(&mut self, a: usize, b: usize) {
        if a != b {
            self.edges.insert(pair(a, b));
        }
    }

    fn neighbours(&self, node: usize) -> Vec<usize> {
        self.edges
            .iter()
            .filter_map(|&(a, b)| {
                if a == node {
                    Some(b)
                } else {
                    (b == node).then_some(a)
                }
            })
            .collect()
    }

    /// Join every part of the graph that the border does not reach, so each
    /// piece has a face on both sides of its edges.
    fn bridge_floating_loops(&mut self, poly: &[Vec2]) {
        let mut seen = vec![false; self.points.len()];
        for start in 0..self.points.len() {
            if seen[start] {
                continue;
            }
            let mut part = vec![start];
            seen[start] = true;
            let mut queue = VecDeque::from([start]);
            while let Some(node) = queue.pop_front() {
                for next in self.neighbours(node) {
                    if !seen[next] {
                        seen[next] = true;
                        part.push(next);
                        queue.push_back(next);
                    }
                }
            }
            let free: Vec<usize> = part
                .iter()
                .copied()
                .filter(|n| {
                    closest_on_polygon(poly, self.points[*n]).distance(self.points[*n]) > EPS
                })
                .collect();
            if part.len() - free.len() >= 2 || free.len() < 2 {
                continue;
            }
            // Two bridges split the ring around the loop. Opposite loop corners
            // can share one closest foot (for example, near an edge), and two
            // bridges to one foot fold the ring back over itself. Take the pair
            // whose feet are farthest apart.
            let feet: Vec<(usize, Vec2)> = free
                .iter()
                .map(|&node| (node, closest_on_polygon(poly, self.points[node])))
                .collect();
            let mut picks = None;
            let mut apart = EPS * 10.0;
            for (i, &(node, foot)) in feet.iter().enumerate() {
                for &(other, other_foot) in &feet[i + 1..] {
                    let distance = foot.distance(other_foot);
                    if distance > apart {
                        apart = distance;
                        picks = Some((node, foot, other, other_foot));
                    }
                }
            }
            if let Some((first, first_foot, second, second_foot)) = picks {
                for (node, foot) in [(first, first_foot), (second, second_foot)] {
                    let foot = self.node(foot);
                    self.add(node, foot);
                }
                continue;
            }
            // Every nearest foot is the same corner or point. Keep the first
            // bridge and take the second one to the nearest polygon corner that
            // the bridge reaches without crossing the loop.
            let first = free[0];
            let first_foot = closest_on_polygon(poly, self.points[first]);
            let second = free[free.len() / 2];
            let other = poly
                .iter()
                .copied()
                .filter(|corner| corner.distance(first_foot) > EPS * 10.0)
                .filter(|corner| self.branch_is_clear(second, *corner))
                .min_by(|a, b| {
                    a.distance(self.points[second])
                        .total_cmp(&b.distance(self.points[second]))
                });
            let Some(other) = other else {
                continue;
            };
            for (node, foot) in [(first, first_foot), (second, other)] {
                let foot = self.node(foot);
                self.add(node, foot);
            }
        }
    }

    /// Does the straight branch `node` -> `foot` stay clear of every edge that
    /// does not touch `node`?
    fn branch_is_clear(&self, node: usize, foot: Vec2) -> bool {
        let from = self.points[node];
        self.edges.iter().all(|&(a, b)| {
            if a == node || b == node {
                return true;
            }
            let (p, q) = (self.points[a], self.points[b]);
            let side = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - a);
            let (d1, d2) = (side(from, foot, p), side(from, foot, q));
            let (d3, d4) = (side(p, q, from), side(p, q, foot));
            !(d1 * d2 < -EPS * EPS && d3 * d4 < -EPS * EPS)
        })
    }

    /// Every face of the graph, walked counter-clockwise, so interior pieces
    /// have positive area and the outside piece negative.
    fn faces(&self) -> Vec<Vec<usize>> {
        let mut ring: Vec<Vec<usize>> = vec![Vec::new(); self.points.len()];
        for &(a, b) in &self.edges {
            ring[a].push(b);
            ring[b].push(a);
        }
        for (node, list) in ring.iter_mut().enumerate() {
            let at = self.points[node];
            list.sort_by(|x, y| {
                let (p, q) = (self.points[*x] - at, self.points[*y] - at);
                p.y.atan2(p.x).total_cmp(&q.y.atan2(q.x))
            });
            list.dedup();
        }

        let mut seen: BTreeSet<(usize, usize)> = BTreeSet::new();
        let mut out = Vec::new();
        for &(a, b) in &self.edges {
            for (u, v) in [(a, b), (b, a)] {
                if seen.contains(&(u, v)) {
                    continue;
                }
                let mut path = vec![u];
                let (mut from, mut to) = (u, v);
                loop {
                    // Mark the closing edge too, or the walk starts again at it.
                    seen.insert((from, to));
                    if to == u {
                        break;
                    }
                    path.push(to);
                    let list = &ring[to];
                    let Some(back) = list.iter().position(|n| *n == from) else {
                        break;
                    };
                    // The neighbour just clockwise keeps the piece on the left.
                    let next = list[(back + list.len() - 1) % list.len()];
                    from = to;
                    to = next;
                    if path.len() > self.points.len() + self.edges.len() {
                        break;
                    }
                }
                if to == u && path.len() >= 3 {
                    out.push(path);
                }
            }
        }
        out
    }
}

/// An undirected edge key, low node first.
fn pair(a: usize, b: usize) -> (usize, usize) {
    (a.min(b), a.max(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{EdgeId, Mesh, primitives, validate};

    fn cube() -> Mesh {
        primitives::by_name("cube", 1.0).expect("cube")
    }

    fn closed(mesh: &Mesh) {
        assert!(
            mesh.boundary_edges().is_empty(),
            "{} boundary edges",
            mesh.boundary_edges().len()
        );
        for e in 0..mesh.edge_count() {
            let (_, back) = mesh.edge_faces(EdgeId::new(e as u32));
            assert!(back.is_some(), "edge {e} has one face");
        }
    }

    /// A square on the +Y face, from (x0, 0.5, z0) to (x1, 0.5, z1).
    fn rect(x0: f32, z0: f32, x1: f32, z1: f32) -> Vec<Vec3> {
        vec![
            Vec3::new(x0, 0.5, z0),
            Vec3::new(x1, 0.5, z0),
            Vec3::new(x1, 0.5, z1),
            Vec3::new(x0, 0.5, z1),
        ]
    }

    #[test]
    fn a_loop_inside_a_face_makes_a_region_and_its_ring() {
        let mut mesh = cube();
        let selection = split(
            &mut mesh,
            &rect(-0.15, -0.15, 0.15, 0.15),
            true,
            Keep::Both,
            false,
            true,
        )
        .expect("split");

        assert_eq!(mesh.face_count(), 8, "the top face becomes three");
        assert_eq!(selection.faces.len(), 1, "the region inside the loop");
        let face = *selection.faces.iter().next().unwrap();
        assert_eq!(mesh.face_degree(face), 4);
        assert!((mesh.face_centroid(face) - Vec3::new(0.0, 0.5, 0.0)).length() < 1e-5);
        assert_closed_and_valid(&mesh);
    }

    #[test]
    fn an_off_center_loop_inside_a_face_takes_two_distinct_bridges() {
        // Near one edge, two corners of the loop have the same closest foot.
        // The two bridges must not land on that foot together.
        let mut mesh = cube();
        let selection = split(
            &mut mesh,
            &rect(-0.25, -0.45, -0.15, -0.35),
            true,
            Keep::Both,
            false,
            true,
        )
        .expect("split");

        assert_eq!(mesh.face_count(), 8, "the top face becomes three");
        assert_eq!(selection.faces.len(), 1, "the region inside the loop");
        assert_closed_and_valid(&mesh);
    }

    #[test]
    fn a_loop_at_a_corner_still_takes_two_bridges() {
        // Here every loop corner is closest to the same polygon corner.
        let mut mesh = cube();
        let selection = split(
            &mut mesh,
            &rect(-0.48, -0.48, -0.44, -0.44),
            true,
            Keep::Both,
            false,
            true,
        )
        .expect("split");

        assert_eq!(mesh.face_count(), 8, "the top face becomes three");
        assert_eq!(selection.faces.len(), 1, "the region inside the loop");
        assert_closed_and_valid(&mesh);
    }

    #[test]
    fn a_loop_that_shares_a_corner_splits_the_face_in_two() {
        let mut mesh = cube();
        let selection = split(
            &mut mesh,
            &rect(-0.5, -0.5, 0.0, 0.0),
            true,
            Keep::Both,
            false,
            true,
        )
        .expect("split");
        assert_eq!(mesh.face_count(), 7, "one face becomes two");
        assert_eq!(mesh.vert_count(), 11, "three new corners on the face");
        assert_eq!(selection.faces.len(), 1, "the drawn quarter");
        assert_closed_and_valid(&mesh);
    }

    #[test]
    fn a_path_across_two_faces_splits_both() {
        let mut mesh = cube();
        // Across the +Y face, over its edge, and down the +X face.
        let path = vec![
            Vec3::new(-0.5, 0.5, 0.2),
            Vec3::new(0.5, 0.5, 0.2),
            Vec3::new(0.5, -0.5, 0.2),
        ];
        split(&mut mesh, &path, false, Keep::Both, false, true).expect("split");
        assert_eq!(mesh.face_count(), 8, "two faces become two each");
        assert_closed_and_valid(&mesh);
    }

    #[test]
    fn a_cut_through_a_face_makes_two_quads() {
        let mut mesh = cube();
        let path = vec![Vec3::new(-0.5, 0.5, -0.2), Vec3::new(0.5, 0.5, -0.2)];
        let selection = split(&mut mesh, &path, false, Keep::Both, false, true).expect("cut");
        assert_eq!(mesh.face_count(), 7);
        assert_eq!(selection.faces.len(), 2, "both halves are selected");
        assert_closed_and_valid(&mesh);
    }

    #[test]
    fn one_side_of_a_cut_can_be_dropped() {
        let mut mesh = cube();
        let path = vec![Vec3::new(-0.5, 0.5, -0.2), Vec3::new(0.5, 0.5, -0.2)];
        split(&mut mesh, &path, false, Keep::Left, false, true).expect("cut");
        assert_eq!(mesh.face_count(), 6, "one half is gone");
        assert!(
            !mesh.boundary_edges().is_empty(),
            "the dropped side leaves an opening"
        );
        assert!(validate::check(&mesh).is_ok());
    }

    #[test]
    fn a_shape_that_leaves_the_surface_is_refused() {
        let mut mesh = cube();
        let before = mesh.clone();
        let path = vec![Vec3::new(-0.5, 2.0, 0.0), Vec3::new(0.5, 2.0, 0.0)];
        let err =
            split(&mut mesh, &path, false, Keep::Both, false, true).expect_err("off the surface");
        assert!(err.to_string().contains("leaves the surface"), "{err}");
        assert_eq!(mesh, before, "a refused draw changes nothing");
    }

    #[test]
    fn a_short_shape_is_refused() {
        let mut mesh = cube();
        assert!(
            split(&mut mesh, &[Vec3::ZERO], false, Keep::Both, false, true).is_err(),
            "one point is not a path"
        );
        let same = vec![Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.0, 0.5, 0.0)];
        assert!(split(&mut mesh, &same, false, Keep::Both, false, true).is_err());
        assert!(split(&mut Mesh::default(), &same, false, Keep::Both, false, true).is_err());
    }

    #[test]
    fn a_keep_name_reads_back() {
        assert_eq!(Keep::from_name("both"), Some(Keep::Both));
        assert_eq!(Keep::from_name("left"), Some(Keep::Left));
        assert_eq!(Keep::from_name("right"), Some(Keep::Right));
        assert_eq!(Keep::from_name("middle"), None);
    }

    #[test]
    fn a_loop_around_the_body_separates_the_parts() {
        let mut mesh = cube();
        // A belt around the middle, one segment on each side face.
        let belt = vec![
            Vec3::new(0.5, 0.0, 0.5),
            Vec3::new(0.5, 0.0, -0.5),
            Vec3::new(-0.5, 0.0, -0.5),
            Vec3::new(-0.5, 0.0, 0.5),
        ];
        let selection = split(&mut mesh, &belt, true, Keep::Both, true, true).expect("slice");

        assert_eq!(mesh.face_count(), 10, "every side face is cut");
        assert_eq!(mesh.vert_count(), 16, "each half keeps its own seam");
        assert_eq!(mesh.boundary_edges().len(), 8, "two open halves");
        assert!(selection.is_empty(), "a seam encloses no face");
        let report = validate::check(&mesh);
        assert!(report.is_ok(), "{}", report.summary());

        // The two halves share no corner.
        let (low, high) = halves(&mesh);
        assert!(low.is_disjoint(&high), "the halves still share a corner");
        assert_eq!(low.len(), 8);
        assert_eq!(high.len(), 8);
    }

    #[test]
    fn a_belt_stays_joined_when_separation_is_not_asked_for() {
        let mut mesh = cube();
        let belt = vec![
            Vec3::new(0.5, 0.0, 0.5),
            Vec3::new(0.5, 0.0, -0.5),
            Vec3::new(-0.5, 0.0, -0.5),
            Vec3::new(-0.5, 0.0, 0.5),
        ];
        split(&mut mesh, &belt, true, Keep::Both, false, true).expect("cut");

        assert_eq!(mesh.face_count(), 10, "every side face is cut");
        assert_eq!(mesh.vert_count(), 12, "one seam, shared by both sides");
        assert_eq!(mesh.boundary_edges().len(), 0, "the sides stay joined");
        assert_closed_and_valid(&mesh);

        let (low, high) = halves(&mesh);
        assert!(!low.is_disjoint(&high), "both sides use the seam corners");
        assert_eq!(low.len(), 8);
        assert_eq!(high.len(), 8);
    }

    /// The corner ids above and below the belt.
    fn halves(mesh: &Mesh) -> (BTreeSet<u32>, BTreeSet<u32>) {
        let mut low = BTreeSet::new();
        let mut high = BTreeSet::new();
        for f in 0..mesh.face_count() {
            let face = FaceId::new(f as u32);
            let side = if mesh.face_centroid(face).y > 0.0 {
                &mut high
            } else {
                &mut low
            };
            side.extend(mesh.face_verts(face).iter().map(|v| v.raw()));
        }
        (low, high)
    }

    fn assert_closed_and_valid(mesh: &Mesh) {
        closed(mesh);
        let report = validate::check(mesh);
        assert!(report.is_ok(), "{}", report.summary());
    }
}
