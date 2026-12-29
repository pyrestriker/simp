//! Slice a body with a plane, then cap both halves.
//!
//! A knife cut is not a drawn shape. The plane crosses the whole body, so every
//! face it meets is cut in two, and the cut edges form closed rings. Each ring
//! becomes a flat cap on each half, and each half keeps its own copy of the
//! ring, so the halves come apart as closed solids.
//!
//! A hollow body leaves a ring inside another ring. The outer ring and its
//! holes become one triangulated cap, so each half stays a closed solid.

use std::collections::{BTreeSet, HashMap};

use glam::{Vec2, Vec3};

use super::OpError;
use crate::mesh::{FaceId, Mesh, Polys, Selection, newell_normal};

/// How far off the plane a point may sit, as a share of the mesh size, and still
/// count as on it.
const ON_PLANE: f32 = 1e-6;

/// Cut the mesh with the plane through `point` with `normal`.
///
/// The result is two closed solids. The half on the side the normal points to is
/// selected.
///
/// # Errors
///
/// Returns an error when the mesh is empty, when `point` or `normal` is not a
/// usable plane, when the plane does not cross the mesh, and when the cut leaves
/// no clean opening (an open surface, for example).
pub fn slice(mesh: &mut Mesh, point: Vec3, normal: Vec3) -> Result<Selection, OpError> {
    if mesh.is_empty() {
        return Err(OpError::Unsupported("there is nothing to slice"));
    }
    let normal = normal.normalize_or_zero();
    if !point.is_finite() || !normal.is_finite() || normal.length_squared() < 0.5 {
        return Err(OpError::Unsupported("the slice plane is not a plane"));
    }
    let reach = mesh.positions().fold(0.0f32, |far, p| far.max(p.length()));
    let eps = reach.max(1.0) * ON_PLANE;

    let mut polys = mesh.to_polys();
    let mut side: Vec<f32> = polys
        .positions
        .iter()
        .map(|p| normal.dot(*p - point))
        .collect();

    let faces = polys.faces.clone();
    let mut out: Vec<Vec<u32>> = Vec::with_capacity(faces.len() + 4);
    let mut above: Vec<bool> = Vec::with_capacity(faces.len() + 4);
    let mut seam: BTreeSet<(u32, u32)> = BTreeSet::new();
    let mut cut = 0;
    for face in &faces {
        let up = face.iter().any(|v| side[*v as usize] > eps);
        let down = face.iter().any(|v| side[*v as usize] < -eps);
        if !up || !down {
            above.push(!down);
            out.push(face.clone());
            continue;
        }
        cut += 1;
        let mut top: Vec<u32> = Vec::new();
        let mut bottom: Vec<u32> = Vec::new();
        let mut crossings: Vec<u32> = Vec::new();
        for i in 0..face.len() {
            let a = face[i];
            let b = face[(i + 1) % face.len()];
            let (sa, sb) = (side[a as usize], side[b as usize]);
            if sa >= -eps {
                top.push(a);
            }
            if sa <= eps {
                bottom.push(a);
            }
            if (sa > eps && sb < -eps) || (sa < -eps && sb > eps) {
                let t = sa / (sa - sb);
                let at = polys.positions[a as usize].lerp(polys.positions[b as usize], t);
                let v = vert_near(&mut polys, at, eps);
                while side.len() < polys.positions.len() {
                    side.push(0.0);
                }
                crossings.push(v);
                top.push(v);
                bottom.push(v);
            }
        }
        for (list, is_above) in [(top, true), (bottom, false)] {
            let list = tidy(list);
            if list.len() >= 3 {
                out.push(list);
                above.push(is_above);
            }
        }
        for pair in crossings.as_chunks::<2>().0 {
            seam.insert(Polys::edge_key(pair[0], pair[1]));
        }
    }
    if cut == 0 {
        return Err(OpError::Unsupported("the plane does not cross the mesh"));
    }

    // One flat cap on each half, facing away from its own half. A ring with no
    // holes stays one face. A ring with holes is triangulated, so the holes are
    // left open and the cap joins the outer wall to each inner wall.
    let rings = rings(&seam)?;
    let origin = rings
        .first()
        .and_then(|ring| ring.first())
        .map_or(point, |v| polys.positions[*v as usize]);
    for region in cap_regions(&rings, &polys.positions, origin, normal)? {
        if region.holes.is_empty() {
            let points: Vec<Vec3> = region
                .outer
                .iter()
                .map(|v| polys.positions[*v as usize])
                .collect();
            let mut top_cap = region.outer.clone();
            let mut bottom_cap = region.outer;
            if newell_normal(&points).dot(normal) > 0.0 {
                top_cap.reverse();
            } else {
                bottom_cap.reverse();
            }
            out.push(top_cap);
            above.push(true);
            out.push(bottom_cap);
            above.push(false);
        } else {
            for [a, b, c] in region.triangles {
                // Triangles run counter-clockwise about `normal`, so they face
                // `normal` for the lower half; reverse them for the upper half.
                out.push(vec![a, c, b]);
                above.push(true);
                out.push(vec![a, b, c]);
                above.push(false);
            }
        }
    }

    // Each half keeps its own copy of the seam, so the halves come apart.
    let mut copy: HashMap<u32, u32> = HashMap::new();
    for (a, b) in &seam {
        for v in [*a, *b] {
            if copy.contains_key(&v) {
                continue;
            }
            let at = polys.positions[v as usize];
            let new = polys.add_vert(at);
            copy.insert(v, new);
        }
    }
    polys.faces = out;
    for (i, face) in polys.faces.iter_mut().enumerate() {
        if above[i] {
            continue;
        }
        for v in face.iter_mut() {
            if let Some(new) = copy.get(v) {
                *v = *new;
            }
        }
    }
    polys.compact();
    *mesh = polys.to_mesh()?;

    let selected: BTreeSet<FaceId> = above
        .iter()
        .enumerate()
        .filter(|(_, up)| **up)
        .map(|(i, _)| FaceId::new(i as u32))
        .collect();
    Ok(Selection::faces(selected))
}

/// The corner at `at`, new or one already there.
fn vert_near(polys: &mut Polys, at: Vec3, eps: f32) -> u32 {
    if let Some(i) = polys.positions.iter().position(|p| p.distance(at) <= eps) {
        return i as u32;
    }
    polys.add_vert(at)
}

/// Drop repeated corners, so a face never names one corner twice.
fn tidy(list: Vec<u32>) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::with_capacity(list.len());
    for v in list {
        if !out.contains(&v) {
            out.push(v);
        }
    }
    out
}

/// A material region of the cut plane: an outer ring, its holes and, when it
/// has holes, the triangles that fill it.
struct CapRegion {
    outer: Vec<u32>,
    holes: Vec<Vec<u32>>,
    triangles: Vec<[u32; 3]>,
}

/// Group the cut rings into material regions. A ring at even nesting depth is
/// the outer edge of material, and its immediate inner rings are its holes.
fn cap_regions(
    rings: &[Vec<u32>],
    positions: &[Vec3],
    origin: Vec3,
    normal: Vec3,
) -> Result<Vec<CapRegion>, OpError> {
    if rings.is_empty() {
        return Ok(Vec::new());
    }
    let helper = if normal.x.abs() < 0.9 {
        Vec3::X
    } else {
        Vec3::Y
    };
    let u = normal.cross(helper).normalize();
    let v = normal.cross(u);
    let project = |id: u32| {
        let p = positions[id as usize] - origin;
        Vec2::new(p.dot(u), p.dot(v))
    };
    let shapes: Vec<Vec<Vec2>> = rings
        .iter()
        .map(|ring| ring.iter().map(|id| project(*id)).collect())
        .collect();
    let areas: Vec<f32> = shapes.iter().map(|s| signed_area(s).abs()).collect();
    let mut parent: Vec<Option<usize>> = vec![None; rings.len()];
    for i in 0..rings.len() {
        let probe = shapes[i][0];
        let mut best: Option<(f32, usize)> = None;
        for j in 0..rings.len() {
            if i == j || shapes[j].len() < 3 {
                continue;
            }
            if point_in_polygon(probe, &shapes[j]) && best.is_none_or(|(area, _)| areas[j] < area) {
                best = Some((areas[j], j));
            }
        }
        parent[i] = best.map(|(_, j)| j);
    }
    let depth = |mut i: usize| {
        let mut depth = 0;
        while let Some(p) = parent[i] {
            depth += 1;
            i = p;
            if depth > rings.len() {
                break;
            }
        }
        depth
    };

    let mut regions = Vec::new();
    for (i, ring) in rings.iter().enumerate() {
        if depth(i) % 2 != 0 {
            continue;
        }
        let holes: Vec<Vec<u32>> = rings
            .iter()
            .enumerate()
            .filter(|(j, _)| parent[*j] == Some(i))
            .map(|(_, hole)| hole.clone())
            .collect();
        if holes.is_empty() {
            regions.push(CapRegion {
                outer: ring.clone(),
                holes,
                triangles: Vec::new(),
            });
            continue;
        }
        regions.push(triangulate_cap(ring, &holes, project)?);
    }
    Ok(regions)
}

/// Triangulate a ring with holes. The outer loop is turned counter-clockwise
/// and each hole clockwise about `normal`, then the holes are bridged into the
/// outer loop and the result is ear-clipped.
fn triangulate_cap(
    outer: &[u32],
    holes: &[Vec<u32>],
    project: impl Fn(u32) -> Vec2,
) -> Result<CapRegion, OpError> {
    let mut ids: Vec<u32> = Vec::new();
    let mut pts: Vec<Vec2> = Vec::new();
    let mut outer_ids = outer.to_vec();
    let mut outer_pts: Vec<Vec2> = outer_ids.iter().map(|id| project(*id)).collect();
    if signed_area(&outer_pts) < 0.0 {
        outer_ids.reverse();
        outer_pts.reverse();
    }
    ids.extend(outer_ids.iter().copied());
    pts.extend(outer_pts);
    let mut outer_loop: Vec<usize> = (0..outer_ids.len()).collect();

    let mut hole_ids: Vec<Vec<u32>> = Vec::with_capacity(holes.len());
    let mut remaining: Vec<Vec<usize>> = Vec::with_capacity(holes.len());
    for hole in holes {
        let start = ids.len();
        let mut loop_ids = hole.clone();
        let mut loop_points: Vec<Vec2> = loop_ids.iter().map(|id| project(*id)).collect();
        if signed_area(&loop_points) > 0.0 {
            loop_ids.reverse();
            loop_points.reverse();
        }
        ids.extend(loop_ids.iter().copied());
        pts.extend(loop_points);
        hole_ids.push(loop_ids);
        remaining.push((start..ids.len()).collect());
    }

    // Bridge each hole into the outer loop with a visible pair of corners.
    while !remaining.is_empty() {
        let hole = remaining.remove(0);
        let Some(h) = hole.iter().copied().max_by(|a, b| {
            pts[*a]
                .x
                .total_cmp(&pts[*b].x)
                .then(pts[*a].y.total_cmp(&pts[*b].y))
        }) else {
            continue;
        };
        let mut edges: Vec<(Vec2, Vec2)> = outer_loop
            .iter()
            .enumerate()
            .map(|(i, a)| (pts[*a], pts[outer_loop[(i + 1) % outer_loop.len()]]))
            .collect();
        for other in std::iter::once(&hole).chain(remaining.iter()) {
            for (i, a) in other.iter().enumerate() {
                edges.push((pts[*a], pts[other[(i + 1) % other.len()]]));
            }
        }
        let hole_poly: Vec<Vec2> = hole.iter().map(|i| pts[*i]).collect();
        let other_holes: Vec<Vec<Vec2>> = remaining
            .iter()
            .map(|other| other.iter().map(|i| pts[*i]).collect())
            .collect();
        let mut candidates: Vec<usize> = (0..outer_loop.len()).collect();
        candidates.sort_by(|a, b| {
            pts[outer_loop[*a]]
                .distance_squared(pts[h])
                .total_cmp(&pts[outer_loop[*b]].distance_squared(pts[h]))
        });
        let mut chosen = None;
        'search: for pos in candidates {
            let o = outer_loop[pos];
            let a = pts[h];
            let b = pts[o];
            if a.distance_squared(b) < 1e-12 {
                continue;
            }
            for &(p, q) in &edges {
                if near(p, a) || near(q, a) || near(p, b) || near(q, b) {
                    continue;
                }
                if segments_intersect(a, b, p, q) {
                    continue 'search;
                }
            }
            let outside_holes = (1..10).all(|step| {
                let t = step as f32 / 10.0;
                let sample = a.lerp(b, t);
                !point_in_polygon(sample, &hole_poly)
                    && other_holes
                        .iter()
                        .all(|poly| !point_in_polygon(sample, poly))
            });
            if !outside_holes {
                continue;
            }
            chosen = Some(pos);
            break;
        }
        let Some(pos) = chosen else {
            return Err(OpError::Unsupported(
                "the cut makes a cap that cannot be filled",
            ));
        };
        let start = hole.iter().position(|v| *v == h).unwrap_or(0);
        let mut rotated = Vec::with_capacity(hole.len());
        rotated.extend_from_slice(&hole[start..]);
        rotated.extend_from_slice(&hole[..start]);
        let mut merged = Vec::with_capacity(outer_loop.len() + rotated.len() + 2);
        merged.extend_from_slice(&outer_loop[..=pos]);
        merged.extend_from_slice(&rotated);
        merged.push(h);
        merged.push(outer_loop[pos]);
        merged.extend_from_slice(&outer_loop[pos + 1..]);
        outer_loop = merged;
    }

    let triangles = ear_clip(&outer_loop, &pts)?;
    let mapped: Vec<[u32; 3]> = triangles
        .into_iter()
        .map(|[a, b, c]| [ids[a], ids[b], ids[c]])
        .collect();
    Ok(CapRegion {
        outer: outer_ids,
        holes: hole_ids,
        triangles: mapped,
    })
}

fn near(a: Vec2, b: Vec2) -> bool {
    a.distance_squared(b) < 1e-10
}

fn signed_area(poly: &[Vec2]) -> f32 {
    let mut sum = 0.0f32;
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        sum += a.x * b.y - a.y * b.x;
    }
    sum * 0.5
}

fn cross2(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

/// True when `p` is inside `poly`, or on its boundary.
fn point_in_polygon(p: Vec2, poly: &[Vec2]) -> bool {
    let mut inside = false;
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        if cross2(a, b, p).abs() < 1e-7
            && p.x >= a.x.min(b.x) - 1e-7
            && p.x <= a.x.max(b.x) + 1e-7
            && p.y >= a.y.min(b.y) - 1e-7
            && p.y <= a.y.max(b.y) + 1e-7
        {
            return true;
        }
        if (a.y > p.y) != (b.y > p.y) {
            let x = a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
            if x > p.x {
                inside = !inside;
            }
        }
    }
    inside
}

fn segments_intersect(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let eps = 1e-7;
    let d1 = cross2(c, d, a);
    let d2 = cross2(c, d, b);
    let d3 = cross2(a, b, c);
    let d4 = cross2(a, b, d);
    if ((d1 > eps && d2 < -eps) || (d1 < -eps && d2 > eps))
        && ((d3 > eps && d4 < -eps) || (d3 < -eps && d4 > eps))
    {
        return true;
    }
    let on = |p: Vec2, q: Vec2, r: Vec2| {
        cross2(p, q, r).abs() <= eps
            && r.x >= p.x.min(q.x) - eps
            && r.x <= p.x.max(q.x) + eps
            && r.y >= p.y.min(q.y) - eps
            && r.y <= p.y.max(q.y) + eps
    };
    on(c, d, a) || on(c, d, b) || on(a, b, c) || on(a, b, d)
}

/// Clip ears from a counter-clockwise polygon. Repeated corners are the bridge
/// corners above; once they meet, one copy is dropped.
fn ear_clip(active: &[usize], pts: &[Vec2]) -> Result<Vec<[usize; 3]>, OpError> {
    let mut active = active.to_vec();
    drop_repeated(&mut active);
    let mut triangles = Vec::new();
    let eps = 1e-9;
    while active.len() > 3 {
        let n = active.len();
        let mut clipped = false;
        for strict_only in [false, true] {
            for i in 0..n {
                let prev = active[(i + n - 1) % n];
                let cur = active[i];
                let next = active[(i + 1) % n];
                let a = pts[prev];
                let b = pts[cur];
                let c = pts[next];
                if cross2(a, b, c) <= eps {
                    continue;
                }
                let mut blocked = false;
                for &other in &active {
                    if other == prev || other == cur || other == next {
                        continue;
                    }
                    let p = pts[other];
                    if near(p, a) || near(p, b) || near(p, c) {
                        continue;
                    }
                    let inside = if strict_only {
                        cross2(a, b, p) > eps && cross2(b, c, p) > eps && cross2(c, a, p) > eps
                    } else {
                        cross2(a, b, p) >= -eps
                            && cross2(b, c, p) >= -eps
                            && cross2(c, a, p) >= -eps
                    };
                    if inside {
                        blocked = true;
                        break;
                    }
                }
                if blocked {
                    continue;
                }
                triangles.push([prev, cur, next]);
                active.remove(i);
                drop_repeated(&mut active);
                clipped = true;
                break;
            }
            if clipped {
                break;
            }
        }
        if !clipped {
            return Err(OpError::Unsupported(
                "the cut makes a cap that cannot be filled",
            ));
        }
    }
    if active.len() == 3 {
        let [a, b, c] = [active[0], active[1], active[2]];
        if cross2(pts[a], pts[b], pts[c]) > eps {
            triangles.push([a, b, c]);
        }
    }
    Ok(triangles)
}

fn drop_repeated(active: &mut Vec<usize>) {
    loop {
        let mut changed = false;
        let mut i = 0;
        while i < active.len() && active.len() > 1 {
            let next = (i + 1) % active.len();
            if active[i] == active[next] {
                active.remove(next);
                changed = true;
                if next <= i {
                    break;
                }
            } else {
                i += 1;
            }
        }
        if !changed {
            break;
        }
    }
}

/// Join the cut edges into closed rings, in the order the edges were made.
fn rings(seam: &BTreeSet<(u32, u32)>) -> Result<Vec<Vec<u32>>, OpError> {
    let mut spokes: HashMap<u32, Vec<u32>> = HashMap::new();
    for (a, b) in seam {
        spokes.entry(*a).or_default().push(*b);
        spokes.entry(*b).or_default().push(*a);
    }
    if spokes.values().any(|list| list.len() != 2) {
        return Err(OpError::Unsupported(
            "the cut does not make a clean opening; check the mesh is closed",
        ));
    }
    let mut seen: BTreeSet<u32> = BTreeSet::new();
    let mut out = Vec::new();
    for start in spokes.keys().copied().collect::<Vec<_>>() {
        if seen.contains(&start) {
            continue;
        }
        let mut ring = vec![start];
        seen.insert(start);
        let mut previous = start;
        let mut at = spokes[&start][0];
        while at != start {
            if !seen.insert(at) {
                break;
            }
            ring.push(at);
            let list = &spokes[&at];
            let next = if list[0] == previous {
                list[1]
            } else {
                list[0]
            };
            previous = at;
            at = next;
        }
        if ring.len() >= 3 {
            out.push(ring);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{primitives, validate};

    fn cube() -> Mesh {
        primitives::by_name("cube", 1.0).expect("cube")
    }

    /// Assert the mesh is closed: every edge has two faces.
    fn closed(mesh: &Mesh) {
        assert!(
            mesh.boundary_edges().is_empty(),
            "{} boundary edges",
            mesh.boundary_edges().len()
        );
    }

    /// The faces, grouped into islands that share an edge.
    fn parts(mesh: &Mesh) -> Vec<BTreeSet<FaceId>> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for f in 0..mesh.face_count() {
            let face = FaceId::new(f as u32);
            if seen.contains(&face) {
                continue;
            }
            let island = Selection::linked_faces(mesh, face);
            seen.extend(island.iter().copied());
            out.push(island);
        }
        out
    }

    #[test]
    fn a_slice_through_the_middle_makes_two_closed_halves() {
        let mut mesh = cube();
        let selection = slice(&mut mesh, Vec3::ZERO, Vec3::Y).expect("slice");

        assert_eq!(mesh.face_count(), 12, "four sides cut, plus two caps");
        assert_eq!(mesh.vert_count(), 16, "each half keeps its own seam");
        closed(&mesh);
        let report = validate::check(&mesh);
        assert!(report.is_ok(), "{}", report.summary());

        let parts = parts(&mesh);
        assert_eq!(parts.len(), 2, "the halves come apart");
        for part in &parts {
            assert_eq!(part.len(), 6, "four sides, a top and a cap");
        }
        assert_eq!(selection.faces.len(), 6, "the upper half is selected");
        for face in &selection.faces {
            assert!(mesh.face_centroid(*face).y >= 0.0, "a face below the plane");
        }

        // Each half has a flat cap on the plane.
        let caps: Vec<FaceId> = (0..mesh.face_count())
            .map(|f| FaceId::new(f as u32))
            .filter(|f| {
                mesh.face_verts(*f)
                    .iter()
                    .all(|v| mesh.position(*v).y.abs() < 1e-6)
            })
            .collect();
        assert_eq!(caps.len(), 2, "one cap per half");
        for cap in caps {
            assert_eq!(mesh.face_degree(cap), 4, "the cut is a square");
            let normal = newell_normal(&mesh.face_positions(cap));
            assert!(
                normal.normalize().y.abs() > 0.99,
                "a cap does not lie flat: {normal:?}"
            );
        }
    }

    #[test]
    fn a_slice_cuts_a_corner_off() {
        let mut mesh = cube();
        let normal = Vec3::splat(1.0).normalize();
        slice(&mut mesh, Vec3::splat(0.4), normal).expect("slice");

        assert_eq!(mesh.face_count(), 11, "three faces cut, plus two caps");
        assert_eq!(mesh.vert_count(), 14, "three corners on the cut");
        closed(&mesh);
        let report = validate::check(&mesh);
        assert!(report.is_ok(), "{}", report.summary());

        let parts = parts(&mesh);
        assert_eq!(parts.len(), 2, "the corner comes off");
        let sizes: Vec<usize> = parts.iter().map(|p| p.len()).collect();
        assert_eq!(sizes, vec![4, 7], "a corner piece and the rest");
    }

    #[test]
    fn a_slice_of_a_cylinder_caps_both_parts() {
        let mut mesh = primitives::by_name("cylinder", 1.0).expect("cylinder");
        // The cylinder stands on y = 0, so cut it through the middle.
        slice(&mut mesh, Vec3::new(0.0, 0.5, 0.0), Vec3::Y).expect("slice");

        closed(&mesh);
        let report = validate::check(&mesh);
        assert!(report.is_ok(), "{}", report.summary());
        assert_eq!(parts(&mesh).len(), 2, "the halves come apart");
    }

    /// Add another closed shell to `polys`, with no weld.
    fn add_shell(polys: &mut Polys, shell: Mesh, scale: f32, offset: Vec3, inward: bool) {
        let base = polys.positions.len() as u32;
        let shell = shell.to_polys();
        for position in &shell.positions {
            polys.positions.push(*position * scale + offset);
        }
        for mut face in shell.faces {
            if inward {
                face.reverse();
            }
            for v in &mut face {
                *v += base;
            }
            polys.faces.push(face);
        }
    }

    /// Add an inward-facing inner shell to an outer shell, with no weld.
    fn hollow(outer: Mesh, inner: Mesh, scale: f32, offset: Vec3) -> Mesh {
        let mut polys = outer.to_polys();
        add_shell(&mut polys, inner, scale, offset, true);
        polys.to_mesh().expect("a hollow mesh")
    }

    fn compound(outer: Mesh, shells: &[(Mesh, f32, Vec3, bool)]) -> Mesh {
        let mut polys = outer.to_polys();
        for (shell, scale, offset, inward) in shells {
            add_shell(&mut polys, shell.clone(), *scale, *offset, *inward);
        }
        polys.to_mesh().expect("a compound mesh")
    }

    /// The total area of the cap faces on each side of the cut.
    fn cap_areas(mesh: &Mesh, axis: Vec3) -> (f32, f32) {
        let mut front = 0.0f32;
        let mut back = 0.0f32;
        for f in 0..mesh.face_count() {
            let face = FaceId::new(f as u32);
            let positions = mesh.face_positions(face);
            if !positions.iter().all(|p| axis.dot(*p).abs() < 1e-6) {
                continue;
            }
            let mut cross = Vec3::ZERO;
            for i in 0..positions.len() {
                cross += positions[i].cross(positions[(i + 1) % positions.len()]);
            }
            let area = cross.length() * 0.5;
            if newell_normal(&positions).dot(axis) > 0.0 {
                front += area;
            } else {
                back += area;
            }
        }
        (front, back)
    }

    #[test]
    fn a_slice_of_a_hollow_cube_caps_around_the_hole() {
        let mut mesh = hollow(cube(), cube(), 0.5, Vec3::ZERO);
        let selection = slice(&mut mesh, Vec3::ZERO, Vec3::Y).expect("slice");

        closed(&mesh);
        let report = validate::check(&mesh);
        assert!(report.is_ok(), "{}", report.summary());
        let parts = parts(&mesh);
        assert_eq!(
            parts.len(),
            2,
            "the halves stay whole, with the hollow inside"
        );
        assert_eq!(selection.faces.len(), 18, "the upper half is one solid");
        assert_eq!(parts[0].len(), 18);
        assert_eq!(parts[1].len(), 18);
        assert_eq!(mesh.vert_count(), 32, "each half keeps its own seam");

        let (front, back) = cap_areas(&mesh, Vec3::Y);
        assert!(
            (front - 0.75).abs() < 1e-5 && (back - 0.75).abs() < 1e-5,
            "the cap area is the outer square minus the inner square: {front} and {back}"
        );
        let flat: Vec<FaceId> = (0..mesh.face_count())
            .map(|f| FaceId::new(f as u32))
            .filter(|f| {
                mesh.face_verts(*f)
                    .iter()
                    .all(|v| mesh.position(*v).y.abs() < 1e-6)
            })
            .collect();
        assert!(
            flat.iter().all(|f| mesh.face_degree(*f) == 3),
            "a cap with a hole is triangulated"
        );
        assert_eq!(flat.len(), 16, "eight triangles on each half");
    }

    #[test]
    fn a_slice_of_a_hollow_cube_with_a_round_cavity_caps_both_loops() {
        let cylinder = primitives::by_name("cylinder", 1.0).expect("cylinder");
        let mut mesh = hollow(cube(), cylinder, 0.5, Vec3::new(0.0, -0.25, 0.0));
        slice(&mut mesh, Vec3::ZERO, Vec3::Y).expect("slice");

        closed(&mesh);
        let report = validate::check(&mesh);
        assert!(report.is_ok(), "{}", report.summary());
        assert_eq!(parts(&mesh).len(), 2, "the halves stay whole");
        let (front, back) = cap_areas(&mesh, Vec3::Y);
        assert!(
            front > 0.5 && front < 0.95,
            "there is a hole in the cap: {front}"
        );
        assert!(
            (front - back).abs() < 1e-5,
            "both halves have the same cut area"
        );
    }

    #[test]
    fn a_slice_of_a_hollow_cube_with_two_cavities_caps_both_holes() {
        let mut mesh = compound(
            cube(),
            &[
                (cube(), 0.25, Vec3::new(-0.25, 0.0, 0.0), true),
                (cube(), 0.25, Vec3::new(0.25, 0.0, 0.0), true),
            ],
        );
        slice(&mut mesh, Vec3::ZERO, Vec3::Y).expect("slice");

        closed(&mesh);
        let report = validate::check(&mesh);
        assert!(report.is_ok(), "{}", report.summary());
        assert_eq!(
            parts(&mesh).len(),
            2,
            "the two cavities stay inside two halves"
        );
        let (front, back) = cap_areas(&mesh, Vec3::Y);
        let expected = 1.0 - 2.0 * 0.25 * 0.25;
        assert!(
            (front - expected).abs() < 1e-5 && (back - expected).abs() < 1e-5,
            "both cavities are holes in the cap: {front} and {back}"
        );
    }

    #[test]
    fn a_slice_of_a_nested_island_caps_each_material_region() {
        let mut mesh = compound(
            cube(),
            &[
                (cube(), 0.6, Vec3::ZERO, true),
                (cube(), 0.25, Vec3::ZERO, false),
            ],
        );
        slice(&mut mesh, Vec3::ZERO, Vec3::Y).expect("slice");

        closed(&mesh);
        let report = validate::check(&mesh);
        assert!(report.is_ok(), "{}", report.summary());
        assert_eq!(
            parts(&mesh).len(),
            4,
            "two ring halves and two separate island halves"
        );
        let (front, back) = cap_areas(&mesh, Vec3::Y);
        let expected = (1.0 - 0.6 * 0.6) + 0.25 * 0.25;
        assert!(
            (front - expected).abs() < 1e-5 && (back - expected).abs() < 1e-5,
            "the ring and the island each get a cap: {front} and {back}"
        );
    }

    #[test]
    fn a_slice_of_a_hollow_cube_at_an_angle_stays_closed() {
        let mut mesh = hollow(cube(), cube(), 0.5, Vec3::ZERO);
        let normal = Vec3::new(1.0, 0.25, 0.4).normalize();
        slice(&mut mesh, Vec3::ZERO, normal).expect("slice");

        closed(&mesh);
        let report = validate::check(&mesh);
        assert!(report.is_ok(), "{}", report.summary());
        assert_eq!(parts(&mesh).len(), 2, "the angled cut halves stay whole");
        let (front, back) = cap_areas(&mesh, normal);
        assert!(
            front > 0.5 && (front - back).abs() < 1e-5,
            "the angled cap keeps its hole: {front} and {back}"
        );
    }

    #[test]
    fn a_slice_of_an_open_surface_is_refused() {
        let mut mesh = primitives::by_name("plane", 1.0).expect("plane");
        let before = mesh.clone();
        let err = slice(&mut mesh, Vec3::ZERO, Vec3::X).expect_err("an open quad has no solid");
        assert!(err.to_string().contains("clean opening"), "{err}");
        assert_eq!(mesh, before, "a refused slice changes nothing");
    }

    #[test]
    fn a_plane_that_misses_the_mesh_is_refused() {
        let mut mesh = cube();
        let before = mesh.clone();
        let err = slice(&mut mesh, Vec3::new(0.0, 2.0, 0.0), Vec3::Y).expect_err("above the cube");
        assert!(err.to_string().contains("does not cross"), "{err}");
        assert_eq!(mesh, before, "a refused slice changes nothing");
    }

    #[test]
    fn a_plane_is_checked() {
        let mut mesh = cube();
        assert!(
            slice(&mut mesh, Vec3::ZERO, Vec3::ZERO).is_err(),
            "a zero normal names no plane"
        );
        assert!(
            slice(&mut mesh, Vec3::new(f32::NAN, 0.0, 0.0), Vec3::Y).is_err(),
            "a point must be a number"
        );
        assert!(slice(&mut Mesh::default(), Vec3::ZERO, Vec3::Y).is_err());
    }
}
