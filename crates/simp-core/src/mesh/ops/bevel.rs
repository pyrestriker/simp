//! Bevel selected edges: replace each one with a chamfer strip.
//!
//! The op is a generalized Catmull-Clark cut: every face corner gets its own
//! copy, a copy pulls back from the selected edges that touch it, copies that
//! stay together are merged, and the gaps become strips and corner caps. One
//! rule covers every case, so the result has no T-junction.
//!
//! A corner with one cut edge slides along the face's other edge instead of
//! pulling sideways, so its point still lies on a line the face across that edge
//! owns. That face takes the point and cuts its own corner, which keeps a
//! triangle mesh free of folded slivers. New faces are then oriented by a walk
//! out from the rebuilt originals, because a crease patch has no normal of its
//! own to trust.

use std::collections::{BTreeSet, HashMap, HashSet};

use glam::Vec3;

use super::OpError;
use crate::mesh::{EdgeId, FaceId, Mesh, Polys, Selection};

/// Positions closer than this are treated as one point.
const EPS: f32 = 1e-6;

/// Default bevel profile: a circular arc at a right angle.
pub const BEVEL_PROFILE_DEFAULT: f32 = 0.5;
/// Smallest accepted bevel profile.
pub const BEVEL_PROFILE_MIN: f32 = 0.0;
/// Largest accepted bevel profile.
pub const BEVEL_PROFILE_MAX: f32 = 1.0;

/// One interior edge, with the faces on its two sides.
struct EdgeSides {
    a: u32,
    b: u32,
    f1: u32,
    f2: u32,
}

/// Bevel the selected edges by `width` metres, with `segments` rows across the
/// strip (1-4) and a `profile` from 0 to 1.
///
/// A profile of 0.25 is a flat chamfer, 0.5 is a circular arc at a right
/// angle, lower values are concave and higher values are convex. Returns the
/// new bevel faces, terminators and corner caps.
pub fn bevel(
    mesh: &mut Mesh,
    edges: &BTreeSet<EdgeId>,
    width: f32,
    segments: u32,
    profile: f32,
) -> Result<Selection, OpError> {
    if !width.is_finite() || width <= 0.0 || edges.is_empty() {
        return Err(OpError::EmptySelection);
    }
    if !profile.is_finite() || !(BEVEL_PROFILE_MIN..=BEVEL_PROFILE_MAX).contains(&profile) {
        return Err(OpError::Unsupported(
            "the bevel profile must be between 0 and 1",
        ));
    }
    let rows = segments.clamp(1, 4) as usize;
    let base = mesh.to_polys();

    let normals: Vec<Vec3> = base.faces.iter().map(|f| base.normal(f)).collect();
    let centroids: Vec<Vec3> = base.faces.iter().map(|f| base.centroid(f)).collect();

    // Which edges to cut, and every interior edge with its two sides.
    let mut selected: HashSet<(u32, u32)> = HashSet::new();
    let mut interior: Vec<EdgeSides> = Vec::new();
    for index in 0..mesh.edge_count() {
        let edge = EdgeId::new(index as u32);
        let (a, b) = mesh.edge_verts(edge);
        // A boundary edge has no second face, so it cannot be beveled.
        let (f1, Some(f2)) = mesh.edge_faces(edge) else {
            continue;
        };
        if edges.contains(&edge) {
            selected.insert((a.raw().min(b.raw()), a.raw().max(b.raw())));
        }
        interior.push(EdgeSides {
            a: a.raw(),
            b: b.raw(),
            f1: f1.index() as u32,
            f2: f2.index() as u32,
        });
    }
    if selected.is_empty() {
        return Err(OpError::EmptySelection);
    }

    // One corner copy per (face, corner), moved inwards off the selected edges
    // that touch it.
    let mut copy_of: HashMap<(u32, u32), usize> = HashMap::new();
    let mut copy_pos: Vec<Vec3> = Vec::new();
    // `true` when a selected edge pulled this corner off its original point.
    let mut primary: Vec<bool> = Vec::new();
    for (fi, face) in base.faces.iter().enumerate() {
        let n = normals[fi];
        let centroid = centroids[fi];
        let len = face.len();
        let mut offsets: Vec<Vec3> = Vec::with_capacity(len);
        for i in 0..len {
            offsets.push(corner_offset(
                &base.positions,
                &selected,
                face,
                i,
                n,
                centroid,
                width,
            ));
        }
        // A face that would slide onto a line keeps its corners.
        let moved: Vec<Vec3> = (0..len)
            .map(|i| base.positions[face[i] as usize] + offsets[i])
            .collect();
        if is_sliver(&moved) {
            offsets.fill(Vec3::ZERO);
        }
        for (i, offset) in offsets.into_iter().enumerate() {
            let v = face[i];
            copy_of.insert((fi as u32, v), copy_pos.len());
            copy_pos.push(base.positions[v as usize] + offset);
            primary.push(offset.length() > EPS);
        }
    }

    // Across an unselected edge the two faces must agree on the corner, or a
    // sliver folds between their planes. The face that stayed put takes the moved
    // point, which cuts its corner.
    for edge in &interior {
        let key = (edge.a.min(edge.b), edge.a.max(edge.b));
        if selected.contains(&key) {
            continue;
        }
        let pa = base.positions[edge.a as usize];
        let dir = (base.positions[edge.b as usize] - pa).normalize_or_zero();
        if dir.length_squared() < 0.5 {
            continue;
        }
        let on_line = |p: Vec3| {
            let d = p - pa;
            (d - dir * d.dot(dir)).length() <= EPS && {
                // Keep it between the two ends, so a copy far away is not pulled in.
                let t = d.dot(dir);
                t >= -EPS && t <= (base.positions[edge.b as usize] - pa).length() + EPS
            }
        };
        for v in [edge.a, edge.b] {
            let ia = copy_of[&(edge.f1, v)];
            let ib = copy_of[&(edge.f2, v)];
            let orig = base.positions[v as usize];
            let a_off = (copy_pos[ia] - orig).length() > EPS;
            let b_off = (copy_pos[ib] - orig).length() > EPS;
            // A corner pulled back by a selected edge cuts the corner of the face
            // that did not move at all. A corner that only took a neighbour's
            // point never passes it on, so the cut does not spread round the fan.
            if primary[ia] && !primary[ib] && !b_off {
                copy_pos[ib] = copy_pos[ia];
                continue;
            }
            if primary[ib] && !primary[ia] && !a_off {
                copy_pos[ia] = copy_pos[ib];
                continue;
            }
            // Two corners that both moved share a point only on this edge, so
            // neither face is dragged off its own plane.
            if !(a_off && b_off)
                || (copy_pos[ia] - copy_pos[ib]).length() <= EPS
                || !(on_line(copy_pos[ia]) && on_line(copy_pos[ib]))
            {
                continue;
            }
            let da = (copy_pos[ia] - orig).length();
            let db = (copy_pos[ib] - orig).length();
            let target = if da > db + EPS {
                copy_pos[ia]
            } else if db > da + EPS {
                copy_pos[ib]
            } else if edge.f1 < edge.f2 {
                copy_pos[ia]
            } else {
                copy_pos[ib]
            };
            copy_pos[ia] = target;
            copy_pos[ib] = target;
        }
    }

    // Copies that ended up in the same place are the same point.
    let mut uf = UnionFind::new(copy_pos.len());
    for edge in &interior {
        let key = (edge.a.min(edge.b), edge.a.max(edge.b));
        if selected.contains(&key) {
            continue;
        }
        for v in [edge.a, edge.b] {
            let ca = copy_of[&(edge.f1, v)];
            let cb = copy_of[&(edge.f2, v)];
            if (copy_pos[ca] - copy_pos[cb]).length() <= EPS {
                uf.union(ca, cb);
            }
        }
    }
    let mut rep_of: HashMap<(u32, u32), usize> = HashMap::new();
    for (&(face, vert), &copy) in &copy_of {
        rep_of.insert((face, vert), uf.find(copy));
    }
    let reps: Vec<Vec3> = (0..copy_pos.len()).map(|i| copy_pos[uf.find(i)]).collect();

    let mut out = Polys::default();
    out.copy_shade_angle(&base);
    let mut rep_vert: HashMap<usize, u32> = HashMap::new();

    // The faces themselves, rebuilt from their corner representatives.
    for (fi, face) in base.faces.iter().enumerate() {
        let mut poly: Vec<u32> = Vec::new();
        for &v in face {
            let rep = rep_of[&(fi as u32, v)];
            let id = vert_for(&mut out, &mut rep_vert, &reps, rep);
            if poly.last() != Some(&id) {
                poly.push(id);
            }
        }
        if poly.len() > 1 && poly.first() == poly.last() {
            poly.pop();
        }
        if poly.len() >= 3 {
            out.faces.push(poly);
        }
    }

    let rebuilt = out.faces.len();
    let mut added: Vec<usize> = Vec::new();
    let mut points: HashMap<(usize, usize, usize), u32> = HashMap::new();
    let mut chain = Chain {
        points: &mut points,
        reps: &reps,
        rep_vert: &mut rep_vert,
        profile,
    };

    // A strip along every edge whose two sides no longer agree, one quad row per
    // segment. When one end has a single point the strip closes as a triangle.
    for edge in &interior {
        let ra = (rep_of[&(edge.f1, edge.a)], rep_of[&(edge.f2, edge.a)]);
        let rb = (rep_of[&(edge.f1, edge.b)], rep_of[&(edge.f2, edge.b)]);
        if ra.0 == ra.1 && rb.0 == rb.1 {
            continue;
        }
        let reference = normals[edge.f1 as usize] + normals[edge.f2 as usize];
        let corner_a = base.positions[edge.a as usize];
        let corner_b = base.positions[edge.b as usize];
        for t in 0..rows {
            let ring = vec![
                chain.point(&mut out, ra, t, rows, corner_a),
                chain.point(&mut out, ra, t + 1, rows, corner_a),
                chain.point(&mut out, rb, t + 1, rows, corner_b),
                chain.point(&mut out, rb, t, rows, corner_b),
            ];
            if let Some(index) = push_face(&mut out, ring, reference) {
                added.push(index);
            }
        }
    }

    // A cap wherever the bevel ends and three or more corner points remain.
    for v in 0..mesh.vert_count() as u32 {
        let vert = crate::mesh::VertId::new(v);
        if mesh
            .vert_edges(vert)
            .iter()
            .any(|e| mesh.is_boundary_edge(*e))
        {
            continue;
        }
        let faces = mesh.vert_faces_ordered(vert);
        let fan: Vec<u32> = faces.iter().map(|f| f.index() as u32).collect();
        let distinct: HashSet<usize> = fan.iter().map(|f| rep_of[&(*f, v)]).collect();
        if distinct.len() < 2 {
            continue;
        }
        let mut ring: Vec<u32> = Vec::new();
        let corner = base.positions[v as usize];
        for i in 0..fan.len() {
            let pair = (rep_of[&(fan[i], v)], rep_of[&(fan[(i + 1) % fan.len()], v)]);
            for k in 0..rows {
                let id = chain.point(&mut out, pair, k, rows, corner);
                if ring.last() != Some(&id) {
                    ring.push(id);
                }
            }
        }
        if ring.len() > 1 && ring.first() == ring.last() {
            ring.pop();
        }
        let reference: Vec3 = fan.iter().map(|f| normals[*f as usize]).sum();
        if ring.len() <= 3 {
            if let Some(index) = push_face(&mut out, ring, reference) {
                added.push(index);
            }
            continue;
        }
        let unique: HashSet<u32> = ring.iter().copied().collect();
        if unique.len() != ring.len() {
            if let Some(index) = push_face(&mut out, ring, reference) {
                added.push(index);
            }
            continue;
        }
        // A multi-row cap boundary curves out of one plane. Fill it with a
        // fan of planar triangles around its centre.
        let centre: Vec3 = ring
            .iter()
            .map(|id| out.positions[*id as usize])
            .sum::<Vec3>()
            / ring.len() as f32;
        let centre_id = out.add_vert(centre);
        for i in 0..ring.len() {
            let a = ring[i];
            let b = ring[(i + 1) % ring.len()];
            if let Some(index) = push_face(&mut out, vec![centre_id, a, b], reference) {
                added.push(index);
            }
        }
    }

    // A terminator patch at a corner cannot be oriented by its own normal: it
    // sits in the crease. Walk out from the rebuilt originals instead, so every
    // new face winds against the face it shares an edge with.
    orient_faces(&mut out.faces, rebuilt);
    out.compact();
    let built = out.to_mesh()?;
    // Where a neighbouring face does not move, a triangle corner has no edge to
    // slide along, so the gap becomes a folded sliver. Refuse a result whose
    // windings disagree or that holds a sliver, rather than handing it back.
    let folded = !crate::mesh::validate::check(&built).is_ok()
        || (0..built.face_count()).any(|f| is_sliver(&built.face_positions(FaceId::new(f as u32))));
    if folded {
        return Err(OpError::Unsupported(
            "the bevel would fold the surface; select the edges that meet at the corner too",
        ));
    }
    *mesh = built;

    Ok(Selection::faces(
        added.into_iter().map(|i| FaceId::new(i as u32)),
    ))
}

fn vert_for(out: &mut Polys, rep_vert: &mut HashMap<usize, u32>, reps: &[Vec3], rep: usize) -> u32 {
    if let Some(id) = rep_vert.get(&rep) {
        return *id;
    }
    let id = out.add_vert(reps[rep]);
    rep_vert.insert(rep, id);
    id
}

/// Shared state for the points across bevel strips and corner caps.
struct Chain<'a> {
    points: &'a mut HashMap<(usize, usize, usize), u32>,
    reps: &'a [Vec3],
    rep_vert: &'a mut HashMap<usize, u32>,
    profile: f32,
}

impl Chain<'_> {
    /// A point `step` rows across the corner strip between two corner points.
    /// The direction is keyed by the point ids, so a strip and a cap name the
    /// same point for the same step even when they walk the pair the other way
    /// round.
    fn point(
        &mut self,
        out: &mut Polys,
        pair: (usize, usize),
        step: usize,
        rows: usize,
        corner: Vec3,
    ) -> u32 {
        let (lo, hi) = if pair.0 <= pair.1 {
            (pair.0, pair.1)
        } else {
            (pair.1, pair.0)
        };
        let canon = if pair.0 <= pair.1 { step } else { rows - step };
        if canon == 0 || lo == hi {
            return vert_for(out, self.rep_vert, self.reps, lo);
        }
        if canon >= rows {
            return vert_for(out, self.rep_vert, self.reps, hi);
        }
        let key = (lo, hi, canon);
        if let Some(id) = self.points.get(&key) {
            return *id;
        }
        let pos = chain_position(
            self.reps[lo],
            self.reps[hi],
            corner,
            canon as f32 / rows as f32,
            self.profile,
        );
        let id = out.add_vert(pos);
        self.points.insert(key, id);
        id
    }
}

/// Point at `t` along a rational quadratic Bezier from `a` to `b` with the
/// old sharp `corner` as its control point.
///
/// Profile 0.25 sets the weight to zero, which makes a straight chord. Profile
/// 0.5 uses the circular-arc weight (a true arc at a right angle), lower values
/// bow inward and higher values bow outward. The curve always stays inside the
/// triangle `a`, `b`, `corner`, so it cannot cross the old sharp corner.
fn chain_position(a: Vec3, b: Vec3, corner: Vec3, t: f32, profile: f32) -> Vec3 {
    let ua = a - corner;
    let ub = b - corner;
    let lengths = ua.length() * ub.length();
    let cos = if lengths > 1e-12 {
        (ua.dot(ub) / lengths).clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let round = ((1.0 - cos) * 0.5).max(0.0).sqrt();
    let weight = if profile <= 0.25 {
        round * (profile - 0.25) / 0.25 * 0.4
    } else if profile <= 0.5 {
        round * (profile - 0.25) / 0.25
    } else {
        round * (1.0 + (profile - 0.5) / 0.5)
    };
    if weight.abs() <= 1e-6 {
        return a.lerp(b, t);
    }
    let u = 1.0 - t;
    let numerator = a * (u * u) + corner * (2.0 * weight * u * t) + b * (t * t);
    let denominator = u * u + 2.0 * weight * u * t + t * t;
    numerator / denominator
}

/// Make every face wind against its neighbours.
///
/// The first `given` faces keep their winding. Every later face is flipped when
/// it would run along a shared edge in the same direction, which is the test the
/// twin links need. A crease patch has no reliable normal of its own, so this
/// walk is the only safe way to orient it.
fn orient_faces(faces: &mut [Vec<u32>], given: usize) {
    let mut uses: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    for (fi, face) in faces.iter().enumerate() {
        for i in 0..face.len() {
            let key = Polys::edge_key(face[i], face[(i + 1) % face.len()]);
            uses.entry(key).or_default().push(fi);
        }
    }

    let mut seen = vec![false; faces.len()];
    let mut stack: Vec<usize> = Vec::new();
    let mut next = given.min(faces.len());
    for (fi, flag) in seen.iter_mut().enumerate().take(given) {
        *flag = true;
        stack.push(fi);
    }
    loop {
        while let Some(fi) = stack.pop() {
            let face = faces[fi].clone();
            for i in 0..face.len() {
                let (a, b) = (face[i], face[(i + 1) % face.len()]);
                let Some(users) = uses.get(&Polys::edge_key(a, b)) else {
                    continue;
                };
                for &other in users {
                    if other == fi || seen[other] {
                        continue;
                    }
                    if runs_forward(&faces[other], a, b) {
                        faces[other].reverse();
                    }
                    seen[other] = true;
                    stack.push(other);
                }
            }
        }
        // A separate island starts a new walk and keeps its own winding.
        match (next..faces.len()).find(|f| !seen[*f]) {
            Some(f) => {
                seen[f] = true;
                stack.push(f);
                next = f + 1;
            }
            None => break,
        }
    }
}

/// True when the loop goes from `a` straight to `b`.
fn runs_forward(face: &[u32], a: u32, b: u32) -> bool {
    (0..face.len()).any(|i| face[i] == a && face[(i + 1) % face.len()] == b)
}

/// Add a face, dropping repeated corners and zero-area results, and pointing its
/// normal along `reference`.
fn push_face(out: &mut Polys, corners: Vec<u32>, reference: Vec3) -> Option<usize> {
    let mut poly: Vec<u32> = Vec::new();
    for id in corners {
        if poly.last() != Some(&id) {
            poly.push(id);
        }
    }
    if poly.len() > 1 && poly.first() == poly.last() {
        poly.pop();
    }
    if poly.len() < 3 {
        return None;
    }
    let mut seen = HashSet::new();
    if !poly.iter().all(|v| seen.insert(*v)) {
        return None;
    }
    let pts: Vec<Vec3> = poly.iter().map(|v| out.positions[*v as usize]).collect();
    let normal = crate::mesh::newell_normal(&pts);
    if normal.length() < 0.5 {
        return None;
    }
    if normal.dot(reference) < 0.0 {
        poly.reverse();
    }
    out.faces.push(poly);
    Some(out.faces.len() - 1)
}

/// True when a polygon has no real area: a point, a line or a hairline sliver.
///
/// Twice the area must stand clear of the polygon's own span, because the Newell
/// sum of a face that folded onto a line leaves rounding noise, not zero.
fn is_sliver(points: &[Vec3]) -> bool {
    let raw = crate::mesh::newell_vector(points);
    let span = points
        .iter()
        .map(|p| (*p - points[0]).length())
        .fold(0.0, f32::max);
    raw.length() <= 1e-5 * span * span
}

/// How far one corner of a face pulls back for the bevel.
///
/// Two cut edges pull the corner back along both perpendiculars. One cut edge
/// slides the corner along the face's other edge instead, so the point stays on
/// a line the face across that edge also owns.
fn corner_offset(
    positions: &[Vec3],
    selected: &HashSet<(u32, u32)>,
    face: &[u32],
    i: usize,
    normal: Vec3,
    centroid: Vec3,
    width: f32,
) -> Vec3 {
    let len = face.len();
    let v = face[i];
    let prev = face[(i + len - 1) % len];
    let next = face[(i + 1) % len];
    let cut_in = selected.contains(&Polys::edge_key(prev, v));
    let cut_out = selected.contains(&Polys::edge_key(v, next));
    if cut_in && cut_out {
        // Both edges are cut, so the corner pulls back off both at once.
        let mut sum = Vec3::ZERO;
        for (from, to) in [(prev, v), (v, next)] {
            if let Some(perp) = perp_in_face(
                positions[from as usize],
                positions[to as usize],
                normal,
                centroid,
            ) {
                sum += perp * width;
            }
        }
        return sum;
    }
    if !(cut_in || cut_out) {
        return Vec3::ZERO;
    }
    let other = if cut_in { next } else { prev };
    let dir = positions[other as usize] - positions[v as usize];
    let span = dir.length();
    if span > EPS {
        dir / span * width.min(span * 0.9)
    } else {
        Vec3::ZERO
    }
}

/// Unit direction inside a face, perpendicular to the edge `from`-`to`.
fn perp_in_face(from: Vec3, to: Vec3, normal: Vec3, centroid: Vec3) -> Option<Vec3> {
    let dir = (to - from).normalize_or_zero();
    if dir.length_squared() < 0.5 {
        return None;
    }
    let mut perp = dir.cross(normal);
    if perp.length_squared() < 1e-12 {
        return None;
    }
    perp = perp.normalize();
    if perp.dot(centroid - from) < 0.0 {
        perp = -perp;
    }
    Some(perp)
}

struct UnionFind {
    parent: Vec<usize>,
}

impl UnionFind {
    fn new(count: usize) -> Self {
        Self {
            parent: (0..count).collect(),
        }
    }

    fn find(&mut self, mut x: usize) -> usize {
        while self.parent[x] != x {
            self.parent[x] = self.parent[self.parent[x]];
            x = self.parent[x];
        }
        x
    }

    fn union(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra != rb {
            self.parent[rb] = ra;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::tests::unit_cube;

    fn assert_closed_and_outward(mesh: &Mesh) {
        assert!(
            mesh.boundary_edges().is_empty(),
            "{} boundary edges after bevel",
            mesh.boundary_edges().len()
        );
        for f in 0..mesh.face_count() {
            let face = FaceId::new(f as u32);
            let n = mesh.face_normal(face);
            assert!(n.length() > 0.9, "face {f} is degenerate");
            assert!(
                n.dot(mesh.face_centroid(face)) > 0.0,
                "face {f} points inwards"
            );
        }
        let euler =
            mesh.vert_count() as isize - mesh.edge_count() as isize + mesh.face_count() as isize;
        assert_eq!(euler, 2, "a closed bevel is still a sphere");
    }

    fn select(mesh: &Mesh, pairs: &[(u32, u32)]) -> BTreeSet<EdgeId> {
        let mut set = BTreeSet::new();
        for index in 0..mesh.edge_count() {
            let edge = EdgeId::new(index as u32);
            let (a, b) = mesh.edge_verts(edge);
            if pairs.contains(&(a.raw(), b.raw())) || pairs.contains(&(b.raw(), a.raw())) {
                set.insert(edge);
            }
        }
        set
    }

    #[test]
    fn bevel_keeps_the_soft_normal_angle() {
        let mut mesh = unit_cube();
        mesh.set_shade_angle_deg(175.0).expect("angle");
        let edges = select(&mesh, &[(0, 1)]);
        bevel(&mut mesh, &edges, 0.1, 1, 0.5).unwrap();
        assert_eq!(mesh.shade_angle_deg(), 175.0);
    }

    #[test]
    fn one_edge_bevel_gives_a_chamfer_and_two_terminators() {
        // The 0-1 edge joins the +Z and -Y faces. Those two pull back, the side
        // faces take the pulled corners, and each end closes with one triangle:
        // 6 + 1 + 2 = 9 faces. The two corners on the cut edge are gone.
        let mut mesh = unit_cube();
        let edges = select(&mesh, &[(0, 1)]);
        bevel(&mut mesh, &edges, 0.1, 1, 0.5).unwrap();
        assert_eq!(mesh.face_count(), 9);
        assert_eq!(mesh.vert_count(), 10);
        assert_eq!(mesh.edge_count(), 17);
        assert_closed_and_outward(&mesh);

        // One face at 45 degrees between +Z and -Y.
        let chamfer = Vec3::new(0.0, -1.0, 1.0).normalize();
        assert!(
            (0..mesh.face_count())
                .any(|f| mesh.face_normal(FaceId::new(f as u32)).dot(chamfer) > 0.99),
            "no chamfer face at 45 degrees"
        );
        let (min, max) = mesh.bounds().unwrap();
        assert!((min.y + 0.5).abs() < 1e-6 && (max.z - 0.5).abs() < 1e-6);
    }

    #[test]
    fn all_twelve_edges_give_inset_faces_strips_and_corners() {
        let mut mesh = unit_cube();
        let all: BTreeSet<EdgeId> = (0..mesh.edge_count())
            .map(|e| EdgeId::new(e as u32))
            .collect();
        bevel(&mut mesh, &all, 0.1, 1, 0.5).unwrap();
        // 6 inset quads + 12 strips + 8 corner triangles.
        assert_eq!(mesh.face_count(), 26);
        assert_eq!(mesh.vert_count(), 24);
        assert_closed_and_outward(&mesh);
        for f in 0..mesh.face_count() {
            let degrees = mesh.face_degree(FaceId::new(f as u32));
            assert!(degrees == 3 || degrees == 4, "got a {degrees}-gon");
        }
    }

    #[test]
    fn segments_add_rows_and_keep_the_surface_closed() {
        let mut mesh = unit_cube();
        let edges = select(&mesh, &[(0, 1)]);
        bevel(&mut mesh, &edges, 0.1, 3, 0.5).unwrap();
        // 6 faces + 3 strip rows + 2 terminators of 3 rows.
        assert_eq!(mesh.face_count(), 15);
        assert_eq!(mesh.vert_count(), 14);
        assert_closed_and_outward(&mesh);
    }

    #[test]
    fn an_empty_or_zero_width_bevel_changes_nothing() {
        let mut mesh = unit_cube();
        let before = mesh.clone();
        assert_eq!(
            bevel(&mut mesh, &BTreeSet::new(), 0.1, 1, 0.5),
            Err(OpError::EmptySelection)
        );
        assert_eq!(mesh, before);

        let edges = select(&mesh, &[(0, 1)]);
        assert_eq!(
            bevel(&mut mesh, &edges, 0.0, 1, 0.5),
            Err(OpError::EmptySelection)
        );
        assert_eq!(
            bevel(&mut mesh, &edges, -0.2, 1, 0.5),
            Err(OpError::EmptySelection)
        );
        assert_eq!(mesh, before);
    }

    #[test]
    fn the_new_faces_are_selected() {
        let mut mesh = unit_cube();
        let edges = select(&mesh, &[(0, 1)]);
        let selection = bevel(&mut mesh, &edges, 0.1, 1, 0.5).unwrap();
        assert_eq!(selection.mode, crate::mesh::Mode::Face);
        assert_eq!(selection.faces.len(), 3, "one strip, two terminators");
        assert!(
            selection
                .faces
                .iter()
                .all(|f| f.index() < mesh.face_count())
        );
    }

    #[test]
    fn a_partial_bevel_of_a_triangle_mesh_cuts_the_neighbour_corner() {
        // A triangle corner has no edge to slide along, so the face that did not
        // move takes the new point and its corner is cut.
        let mut mesh = crate::mesh::primitives::cone(0.5, 1.0, 6);
        let before = mesh.face_count();
        bevel(&mut mesh, &BTreeSet::from([EdgeId::new(0)]), 0.05, 1, 0.5).unwrap();

        let report = crate::mesh::validate::check(&mesh);
        assert!(report.is_ok(), "{}", report.summary());
        assert!(
            mesh.boundary_edges().is_empty(),
            "the cone came apart: {} boundary edges",
            mesh.boundary_edges().len()
        );
        assert!(mesh.face_count() > before, "no chamfer was added");
        let (_, max) = mesh.bounds().unwrap();
        assert!((max.y - 1.0).abs() < 1e-5, "the apex moved");
        assert_star_shaped(&mesh, Vec3::new(0.0, 0.5, 0.0));
    }

    #[test]
    fn a_partial_bevel_of_an_icosphere_is_valid() {
        let mut mesh = crate::mesh::primitives::icosphere(0.5, 0);
        let edges: BTreeSet<EdgeId> = (0..mesh.edge_count())
            .map(|e| EdgeId::new(e as u32))
            .enumerate()
            .filter(|(i, _)| i % 3 == 0)
            .map(|(_, e)| e)
            .collect();
        bevel(&mut mesh, &edges, 0.05, 1, 0.5).unwrap();
        let report = crate::mesh::validate::check(&mesh);
        assert!(report.is_ok(), "{}", report.summary());
        assert!(mesh.boundary_edges().is_empty(), "the sphere came apart");
        assert_star_shaped(&mesh, Vec3::ZERO);
    }

    /// Every face of a convex body must still point away from its centre, which
    /// a folded patch at a cut corner would not.
    #[track_caller]
    fn assert_star_shaped(mesh: &Mesh, centre: Vec3) {
        for f in 0..mesh.face_count() {
            let face = FaceId::new(f as u32);
            let out = mesh.face_centroid(face) - centre;
            assert!(
                mesh.face_normal(face).dot(out) > -1e-4,
                "face {f} folds inwards: n={:?} c={:?}",
                mesh.face_normal(face).to_array(),
                mesh.face_centroid(face).to_array()
            );
        }
    }

    #[test]
    fn a_selected_boundary_edge_is_refused() {
        // A single quad has no interior edge, so there is nothing to cut.
        let mut quad = Mesh::from_polygons(
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 1.0),
                Vec3::new(0.0, 0.0, 1.0),
            ],
            vec![vec![0, 1, 2, 3]],
        )
        .unwrap();
        let all: BTreeSet<EdgeId> = (0..quad.edge_count())
            .map(|e| EdgeId::new(e as u32))
            .collect();
        assert_eq!(
            bevel(&mut quad, &all, 0.1, 1, 0.5),
            Err(OpError::EmptySelection)
        );
        assert_eq!(quad.face_count(), 1);
    }

    #[test]
    fn profile_25_is_flat_half_is_a_circle_arc_and_ends_stay_put() {
        let a = Vec3::new(1.0, 0.0, 0.0);
        let b = Vec3::new(0.0, 1.0, 0.0);
        let corner = Vec3::ZERO;
        let flat = chain_position(a, b, corner, 0.5, 0.25);
        assert!((flat - Vec3::new(0.5, 0.5, 0.0)).length() < 1e-5);

        let round = chain_position(a, b, corner, 0.5, 0.5);
        let expected = Vec3::new(0.292_893_2, 0.292_893_2, 0.0);
        assert!((round - expected).length() < 1e-4, "round point {round:?}");
        let centre = Vec3::new(1.0, 1.0, 0.0);
        for step in 1..3 {
            let t = step as f32 / 3.0;
            let point = chain_position(a, b, corner, t, 0.5);
            assert!(
                ((point - centre).length() - 1.0).abs() < 1e-4,
                "point {point:?} at t={t} is not on the quarter circle"
            );
        }

        let concave = chain_position(a, b, corner, 0.5, 0.0);
        assert!(concave.x > flat.x + 0.1, "profile 0 must bow inward");
        let convex = chain_position(a, b, corner, 0.5, 1.0);
        assert!(
            convex.x < round.x - 0.02 && convex.x > 0.0,
            "profile 1 must bow outward without reaching the corner"
        );

        for profile in [0.0, 0.25, 0.5, 0.75, 1.0] {
            assert!((chain_position(a, b, corner, 0.0, profile) - a).length() < 1e-6);
            assert!((chain_position(a, b, corner, 1.0, profile) - b).length() < 1e-6);
        }
    }

    #[test]
    fn the_profile_changes_the_new_rows_and_keeps_the_mesh_valid() {
        let build = |profile: f32| {
            let mut mesh = unit_cube();
            let edges = select(&mesh, &[(0, 1)]);
            bevel(&mut mesh, &edges, 0.1, 3, profile)
                .unwrap_or_else(|err| panic!("profile {profile}: {err}"));
            assert_closed_and_outward(&mesh);
            let report = crate::check::check(&mesh, &crate::Hair::default());
            assert!(
                report.ok,
                "profile {profile}: {}",
                report.problems.join("; ")
            );
            mesh
        };
        let flat = build(0.25);
        let round = build(0.5);
        let convex = build(1.0);
        assert_ne!(flat, round, "profile 0.5 must differ from the flat chamfer");
        assert_ne!(round, convex, "profile 1 must differ from the round arc");
    }

    #[test]
    fn all_profiles_and_segment_counts_keep_an_all_edge_bevel_check_clean() {
        for profile in [0.0, 0.25, 0.5, 0.75, 1.0] {
            for segments in 1..=4 {
                let mut mesh = unit_cube();
                let all: BTreeSet<EdgeId> = (0..mesh.edge_count())
                    .map(|e| EdgeId::new(e as u32))
                    .collect();
                bevel(&mut mesh, &all, 0.1, segments, profile)
                    .unwrap_or_else(|err| panic!("profile {profile} segments {segments}: {err}"));
                assert_closed_and_outward(&mesh);
                let report = crate::check::check(&mesh, &crate::Hair::default());
                assert!(
                    report.ok,
                    "profile {profile} segments {segments}: {}",
                    report.problems.join("; ")
                );
            }
        }
    }

    #[test]
    fn a_profile_outside_zero_to_one_is_refused() {
        let mut mesh = unit_cube();
        let before = mesh.clone();
        let edges = select(&mesh, &[(0, 1)]);
        for profile in [-0.01, 1.01, f32::NAN] {
            assert!(matches!(
                bevel(&mut mesh, &edges, 0.1, 2, profile),
                Err(OpError::Unsupported(_))
            ));
            assert_eq!(mesh, before);
        }
    }
}
