//! Auto-mesh separate pieces into one connected shape.
//!
//! Each bridge cuts a small opening into a facing face on each side, then
//! joins the two openings with a tube. Pieces are attached one at a time to the
//! growing merged shape, always choosing the closest facing pair within the
//! bridge distance. The result is a closed, outward-facing surface when the
//! inputs are closed.

use std::collections::{BTreeMap, BTreeSet};

use glam::Vec3;

use super::OpError;
use crate::mesh::triangulate::triangulate_into;
use crate::mesh::{FaceId, Mesh, Mode, Polys, Selection, centroid, newell_normal};
use crate::smooth::taubin_selected_verts;

/// Default largest gap a bridge may span, in metres.
pub const AUTO_MESH_BRIDGE_DISTANCE_DEFAULT: f32 = 0.25;
/// Smallest bridge distance, in metres.
pub const AUTO_MESH_BRIDGE_DISTANCE_MIN: f32 = 0.001;
/// Largest bridge distance, in metres.
pub const AUTO_MESH_BRIDGE_DISTANCE_MAX: f32 = 10.0;
/// Default Taubin smoothing passes for the bridge joints.
pub const AUTO_MESH_SMOOTH_ITERATIONS_DEFAULT: u32 = 2;
/// Largest allowed Taubin smoothing passes for the bridge joints.
pub const AUTO_MESH_SMOOTH_ITERATIONS_MAX: u32 = 8;

/// Preferred polygon type for the merged shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AutoMeshPoly {
    /// Keep quads where they are planar and use triangles only where needed.
    #[default]
    Quads,
    /// Triangulate every face of the merged shape.
    Tris,
}

impl AutoMeshPoly {
    /// Read a poly preference from a command parameter.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "quads" | "quad" => Some(Self::Quads),
            "tris" | "tri" | "triangles" => Some(Self::Tris),
            _ => None,
        }
    }

    /// The name documents and commands use.
    pub fn name(self) -> &'static str {
        match self {
            Self::Quads => "quads",
            Self::Tris => "tris",
        }
    }
}

/// Options for [`auto_mesh`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoMeshOptions {
    /// Largest surface gap, in metres, that a bridge may span.
    pub bridge_distance: f32,
    /// Smooth the new bridge ring vertices with Taubin smoothing.
    pub smooth: bool,
    /// Taubin smoothing passes when `smooth` is true.
    pub smooth_iterations: u32,
    /// Preferred face type for the merged shape.
    pub poly: AutoMeshPoly,
}

impl Default for AutoMeshOptions {
    fn default() -> Self {
        Self {
            bridge_distance: AUTO_MESH_BRIDGE_DISTANCE_DEFAULT,
            smooth: true,
            smooth_iterations: AUTO_MESH_SMOOTH_ITERATIONS_DEFAULT,
            poly: AutoMeshPoly::Quads,
        }
    }
}

/// What one auto-mesh run did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AutoMeshReport {
    /// How many selected pieces were merged.
    pub pieces: usize,
    /// How many bridges were added to join them.
    pub bridges: usize,
}

/// Geometry information for one bridge face.
#[derive(Clone)]
struct FaceInfo {
    points: Vec<Vec3>,
    normal: Vec3,
    centroid: Vec3,
    thickness: f32,
}

impl FaceInfo {
    fn build(points: Vec<Vec3>) -> Option<Self> {
        if points.len() < 3 {
            return None;
        }
        let normal = newell_normal(&points);
        if normal.length_squared() < 0.5 {
            return None;
        }
        let centre = centroid(&points);
        let mut min_radius = f32::INFINITY;
        for &point in &points {
            min_radius = min_radius.min(point.distance(centre));
        }
        if !min_radius.is_finite() || min_radius <= 1e-4 {
            return None;
        }
        let thickness = min_radius * 0.25;
        Some(Self {
            points,
            normal,
            centroid: centre,
            thickness,
        })
    }
}

/// Merge the pieces touched by the selected faces into one connected shape.
///
/// Selection expands to whole pieces. Unselected pieces are left unchanged.
/// The returned selection holds every face of the merged shape in Object mode.
pub fn auto_mesh(
    mesh: &mut Mesh,
    selection: &Selection,
    options: AutoMeshOptions,
) -> Result<(Selection, AutoMeshReport), OpError> {
    if selection.faces.is_empty() {
        return Err(OpError::EmptySelection);
    }
    if !options.bridge_distance.is_finite() || options.bridge_distance <= 0.0 {
        return Err(OpError::Unsupported(
            "bridge distance must be greater than zero",
        ));
    }
    if options.smooth && options.smooth_iterations == 0 {
        return Err(OpError::Unsupported(
            "smoothing needs at least one iteration",
        ));
    }
    let selected_faces = Selection::pieces_of(mesh, selection.faces.iter().copied());
    if selected_faces.is_empty() {
        return Err(OpError::EmptySelection);
    }
    let initial_parts = mesh.face_parts();
    let piece_count = selected_faces
        .iter()
        .map(|face| initial_parts[face.index()])
        .collect::<BTreeSet<_>>()
        .len();
    if piece_count < 2 {
        return Err(OpError::Unsupported(
            "select at least two separate pieces to auto-mesh",
        ));
    }
    let initial_face_count = mesh.face_count();

    // Pick the piece with the most faces as the starting hub.
    let mut counts: BTreeMap<u32, usize> = BTreeMap::new();
    for face in &selected_faces {
        *counts.entry(initial_parts[face.index()]).or_default() += 1;
    }
    let base_part = counts
        .iter()
        .max_by_key(|(_, count)| **count)
        .map(|(part, _)| *part)
        .expect("selected faces have parts");
    let base_face = *selected_faces
        .iter()
        .find(|face| initial_parts[face.index()] == base_part)
        .expect("base part has faces");

    let mut polys = mesh.to_polys();
    let mut info: BTreeMap<usize, FaceInfo> = BTreeMap::new();
    for face in &selected_faces {
        let corners = &polys.faces[face.index()];
        let points = polys.points_of(corners);
        if let Some(built) = FaceInfo::build(points) {
            info.insert(face.index(), built);
        }
    }

    let mut used_faces: BTreeSet<FaceId> = BTreeSet::new();
    let mut new_verts: BTreeSet<u32> = BTreeSet::new();
    let mut bridges = 0usize;

    loop {
        let current_mesh = polys.to_mesh()?;
        let parts = current_mesh.face_parts();
        let base = parts[base_face.index()];
        let remaining: Vec<FaceId> = selected_faces
            .iter()
            .copied()
            .filter(|face| parts[face.index()] != base)
            .collect();
        if remaining.is_empty() {
            break;
        }
        let current: Vec<FaceId> = selected_faces
            .iter()
            .copied()
            .filter(|face| parts[face.index()] == base && !used_faces.contains(face))
            .collect();
        if current.is_empty() {
            return Err(OpError::Unsupported(
                "not enough free faces on the merged shape for another bridge",
            ));
        }

        let mut best: Option<(FaceId, FaceId, f32)> = None;
        let mut fallback: Option<(FaceId, FaceId, f32)> = None;
        let mut closest_gap = f32::INFINITY;
        let mut found_pair = false;
        for &fa in &current {
            let Some(a) = info.get(&fa.index()) else {
                continue;
            };
            for &fb in &remaining {
                if used_faces.contains(&fb) {
                    continue;
                }
                let Some(b) = info.get(&fb.index()) else {
                    continue;
                };
                let delta = b.centroid - a.centroid;
                // Touching faces can share a centroid; use the face normal as
                // the bridge direction there.
                let direction = if delta.length_squared() > 1e-12 {
                    delta.normalize()
                } else {
                    a.normal
                };
                let facing = a.normal.dot(direction) > 0.0 && b.normal.dot(-direction) > 0.0;
                let gap = face_gap(a, b);
                if facing {
                    found_pair = true;
                    closest_gap = closest_gap.min(gap);
                    if gap <= options.bridge_distance
                        && best.is_none_or(|(_, _, best_gap)| gap < best_gap)
                    {
                        best = Some((fa, fb, gap));
                    }
                } else if gap <= options.bridge_distance
                    && fallback.is_none_or(|(_, _, best_gap)| gap < best_gap)
                {
                    fallback = Some((fa, fb, gap));
                }
            }
        }
        let Some((fa, fb, gap)) = best.or(fallback) else {
            if !found_pair {
                return Err(OpError::Unsupported(
                    "could not find facing faces to bridge",
                ));
            }
            if closest_gap > options.bridge_distance {
                return Err(OpError::Unsupported(
                    "the selected objects are farther apart than the bridge distance",
                ));
            }
            return Err(OpError::Unsupported(
                "could not bridge the selected objects",
            ));
        };

        let (Some(a_info), Some(b_info)) = (info.get(&fa.index()), info.get(&fb.index())) else {
            return Err(OpError::Unsupported(
                "could not bridge the selected objects",
            ));
        };
        let thickness_a = a_info.thickness;
        let thickness_b = b_info.thickness;
        // Touching or slightly overlapping faces need the openings pushed a
        // little into their own solid so the bridge has positive length.
        let shift_a = if gap <= 1e-4 { thickness_a * 0.05 } else { 0.0 };
        let shift_b = if gap <= 1e-4 { thickness_b * 0.05 } else { 0.0 };
        let Some(loop_a) =
            cut_opening(&mut polys, fa.index(), thickness_a, shift_a, &mut new_verts)
        else {
            return Err(OpError::Unsupported("could not cut a bridge opening"));
        };
        let Some(loop_b) =
            cut_opening(&mut polys, fb.index(), thickness_b, shift_b, &mut new_verts)
        else {
            return Err(OpError::Unsupported("could not cut a bridge opening"));
        };
        connect_loops(&mut polys, &loop_a, &loop_b);
        used_faces.insert(fa);
        used_faces.insert(fb);
        bridges += 1;
    }

    let mut result = polys.to_mesh()?;
    if options.smooth && !new_verts.is_empty() {
        let active: BTreeSet<_> = new_verts
            .iter()
            .map(|v| crate::mesh::VertId::new(*v))
            .collect();
        taubin_selected_verts(&mut result, &active, options.smooth_iterations)?;
    }

    // Clean up polygon output and planar quads after smoothing.
    let mut final_polys = result.to_polys();
    let mut merged_old: BTreeSet<usize> = selected_faces.iter().map(|face| face.index()).collect();
    merged_old.extend(initial_face_count..result.face_count());
    let old_faces = std::mem::take(&mut final_polys.faces);
    let mut fresh_faces: Vec<Vec<u32>> = Vec::with_capacity(old_faces.len() + bridges * 2);
    let mut merged_new: BTreeSet<FaceId> = BTreeSet::new();
    for (index, face) in old_faces.into_iter().enumerate() {
        let is_merged = merged_old.contains(&index);
        let triangulate = is_merged
            && face.len() > 3
            && (options.poly == AutoMeshPoly::Tris
                || face.len() > 4
                || !face_is_planar(&final_polys.positions, &face));
        if triangulate {
            let tris = triangulate_merged_face(&final_polys.positions, &face);
            for tri in tris {
                let id = FaceId::new(fresh_faces.len() as u32);
                fresh_faces.push(tri.to_vec());
                if is_merged {
                    merged_new.insert(id);
                }
            }
        } else {
            let id = FaceId::new(fresh_faces.len() as u32);
            fresh_faces.push(face);
            if is_merged {
                merged_new.insert(id);
            }
        }
    }
    final_polys.faces = fresh_faces;
    let final_mesh = final_polys.to_mesh()?;
    if !crate::mesh::validate::check(&final_mesh).is_ok() {
        return Err(OpError::Unsupported(
            "auto-mesh could not build a valid shape",
        ));
    }
    *mesh = final_mesh;
    let selection = Selection {
        mode: Mode::Object,
        faces: merged_new,
        ..Selection::default()
    };
    Ok((
        selection,
        AutoMeshReport {
            pieces: piece_count,
            bridges,
        },
    ))
}

/// Cut an inset opening in one face, leaving a ring of quads around the hole.
/// Returns the new inner loop vertices in the face's winding order.
fn cut_opening(
    polys: &mut Polys,
    face_index: usize,
    thickness: f32,
    inward_shift: f32,
    new_verts: &mut BTreeSet<u32>,
) -> Option<Vec<u32>> {
    let face = polys.faces.get(face_index)?.clone();
    if face.len() < 3 {
        return None;
    }
    let points = polys.points_of(&face);
    let normal = newell_normal(&points);
    if normal.length_squared() < 0.5 {
        return None;
    }
    let centre = centroid(&points);
    let mut inner_pos = Vec::with_capacity(face.len());
    for &corner in &points {
        let to_centre = centre - corner;
        let len = to_centre.length();
        let step = if len > 1e-6 {
            (thickness / len).min(0.95)
        } else {
            0.0
        };
        inner_pos.push(corner + to_centre * step - normal * inward_shift);
    }
    if newell_normal(&inner_pos).length_squared() < 0.25 {
        return None;
    }
    let mut rings: Vec<Vec<u32>> = Vec::with_capacity(face.len());
    for i in 0..face.len() {
        let next = (i + 1) % face.len();
        let ring = [points[i], points[next], inner_pos[next], inner_pos[i]];
        if newell_normal(&ring).length_squared() < 0.25 {
            return None;
        }
        rings.push(vec![face[i], face[next], 0, 0]);
    }
    let inner: Vec<u32> = inner_pos
        .into_iter()
        .map(|position| polys.add_vert(position))
        .collect();
    for (i, ring) in rings.iter_mut().enumerate() {
        let next = (i + 1) % face.len();
        ring[2] = inner[next];
        ring[3] = inner[i];
    }
    polys.faces[face_index] = rings.remove(0);
    polys.faces.extend(rings);
    new_verts.extend(inner.iter().copied());
    Some(inner)
}

/// Join two circular opening loops with quads where the loops line up and
/// triangles where they do not.
fn connect_loops(polys: &mut Polys, loop_a: &[u32], loop_b: &[u32]) {
    let m = loop_a.len();
    let n = loop_b.len();
    if m < 3 || n < 3 {
        return;
    }
    // Walk B backwards so both openings are joined with matching outward
    // winding, and choose the rotation that best lines the loops up.
    let frac_a = loop_fractions(&polys.positions, loop_a);
    let mut c: Vec<u32> = Vec::with_capacity(n);
    let mut best_cost = f32::INFINITY;
    let mut best_frac_c = Vec::new();
    for offset in 0..n {
        let candidate: Vec<u32> = (0..n)
            .map(|step| loop_b[(offset + n - (step % n)) % n])
            .collect();
        let frac_candidate = loop_fractions(&polys.positions, &candidate);
        let mut cost = 0.0f32;
        for (index, &vert) in loop_a.iter().enumerate() {
            let on_c = point_on_loop(&polys.positions, &candidate, &frac_candidate, frac_a[index]);
            cost += polys.positions[vert as usize].distance_squared(on_c);
        }
        if cost < best_cost {
            best_cost = cost;
            c = candidate;
            best_frac_c = frac_candidate;
        }
    }
    let frac_c = best_frac_c;
    let mut i = 0usize;
    let mut j = 0usize;
    let mut guard = 0usize;
    while (i < m || j < n) && guard <= m + n + 2 {
        guard += 1;
        let next_a = if i < m { frac_a[i + 1] } else { f32::INFINITY };
        let next_c = if j < n { frac_c[j + 1] } else { f32::INFINITY };
        let a_cur = loop_a[i % m];
        let c_cur = c[j % n];
        if i < m && j < n && (next_a - next_c).abs() <= 1e-6 {
            polys
                .faces
                .push(vec![a_cur, loop_a[(i + 1) % m], c[(j + 1) % n], c_cur]);
            i += 1;
            j += 1;
        } else if next_a < next_c {
            polys.faces.push(vec![a_cur, loop_a[(i + 1) % m], c_cur]);
            i += 1;
        } else {
            polys.faces.push(vec![a_cur, c[(j + 1) % n], c_cur]);
            j += 1;
        }
    }
}

fn point_on_loop(positions: &[Vec3], ids: &[u32], fractions: &[f32], t: f32) -> Vec3 {
    let n = ids.len();
    let mut index = 0usize;
    while index + 1 < fractions.len() && fractions[index + 1] < t {
        index += 1;
    }
    let index = index.min(n.saturating_sub(1));
    if n == 0 {
        return Vec3::ZERO;
    }
    let start = fractions[index];
    let end = fractions[index + 1];
    let local = if end > start + 1e-9 {
        ((t - start) / (end - start)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let a = positions[ids[index] as usize];
    let b = positions[ids[(index + 1) % n] as usize];
    a.lerp(b, local)
}

fn triangulate_merged_face(positions: &[Vec3], face: &[u32]) -> Vec<[u32; 3]> {
    let mut tris = Vec::new();
    if triangulate_into(positions, face, &mut tris).is_ok() {
        return tris;
    }
    tris.clear();
    // A badly twisted polygon can defeat ear clipping; a fan of triangles
    // still leaves a valid manifold surface.
    for i in 1..face.len().saturating_sub(1) {
        tris.push([face[0], face[i], face[i + 1]]);
    }
    tris
}

fn loop_fractions(positions: &[Vec3], ids: &[u32]) -> Vec<f32> {
    let n = ids.len();
    let mut cumulative = Vec::with_capacity(n + 1);
    cumulative.push(0.0f32);
    let mut total = 0.0f32;
    for i in 0..n {
        let a = positions[ids[i] as usize];
        let b = positions[ids[(i + 1) % n] as usize];
        total += a.distance(b).max(1e-9);
        cumulative.push(total);
    }
    if total > 0.0 {
        for value in &mut cumulative {
            *value /= total;
        }
    }
    cumulative
}

/// Smallest distance between two planar polygons. Approximated by testing
/// each corner against the other face, which is exact when projections overlap
/// and close to exact otherwise.
fn face_gap(a: &FaceInfo, b: &FaceInfo) -> f32 {
    let mut gap = f32::INFINITY;
    for &point in &a.points {
        gap = gap.min(point_polygon_distance(point, &b.points, b.normal));
    }
    for &point in &b.points {
        gap = gap.min(point_polygon_distance(point, &a.points, a.normal));
    }
    gap.max(0.0)
}

fn point_polygon_distance(point: Vec3, polygon: &[Vec3], normal: Vec3) -> f32 {
    if polygon.len() < 3 {
        return point.distance(polygon.first().copied().unwrap_or(Vec3::ZERO));
    }
    let plane_distance = normal.dot(point - polygon[0]);
    let projected = point - normal * plane_distance;
    if point_in_polygon(projected, polygon, normal) {
        return plane_distance.abs();
    }
    let mut best = f32::INFINITY;
    for i in 0..polygon.len() {
        let a = polygon[i];
        let b = polygon[(i + 1) % polygon.len()];
        best = best.min(point_segment_distance(point, a, b));
    }
    best
}

fn point_in_polygon(point: Vec3, polygon: &[Vec3], normal: Vec3) -> bool {
    let u = if normal.x.abs() < 0.9 {
        Vec3::X
    } else {
        Vec3::Y
    }
    .cross(normal)
    .normalize_or_zero();
    if u.length_squared() < 0.5 {
        return false;
    }
    let v = normal.cross(u);
    let origin = polygon[0];
    let q = glam::Vec2::new((point - origin).dot(u), (point - origin).dot(v));
    let flat: Vec<glam::Vec2> = polygon
        .iter()
        .map(|p| glam::Vec2::new((*p - origin).dot(u), (*p - origin).dot(v)))
        .collect();
    let mut inside = false;
    let count = flat.len();
    for i in 0..count {
        let a = flat[i];
        let b = flat[(i + 1) % count];
        if (a.y > q.y) != (b.y > q.y) {
            let x = a.x + (q.y - a.y) * (b.x - a.x) / (b.y - a.y);
            if q.x < x {
                inside = !inside;
            }
        }
    }
    inside
}

fn point_segment_distance(point: Vec3, a: Vec3, b: Vec3) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_squared();
    if len_sq <= 1e-12 {
        return point.distance(a);
    }
    let t = ((point - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    point.distance(a + ab * t)
}

fn face_is_planar(positions: &[Vec3], face: &[u32]) -> bool {
    if face.len() <= 3 {
        return true;
    }
    let points: Vec<Vec3> = face.iter().map(|v| positions[*v as usize]).collect();
    let normal = newell_normal(&points);
    if normal.length_squared() < 0.5 {
        return false;
    }
    let centre = centroid(&points);
    let deviation = points
        .iter()
        .map(|point| (*point - centre).dot(normal).abs())
        .fold(0.0f32, f32::max);
    let mut diameter = 0.0f32;
    for i in 0..points.len() {
        for j in (i + 1)..points.len() {
            diameter = diameter.max(points[i].distance(points[j]));
        }
    }
    let limit = (crate::check::PLANAR_RELATIVE_TOLERANCE * 0.75 * diameter)
        .max(crate::check::PLANAR_MIN_TOLERANCE);
    deviation <= limit
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Hair;
    use crate::check::check;
    use crate::mesh::primitives;
    use crate::mesh::validate;

    fn two_cubes() -> (Mesh, Selection) {
        let mut positions = Vec::new();
        let mut faces = Vec::new();
        for offset in [0.0f32, 1.1] {
            let cube = primitives::cube(1.0).to_polys();
            let base = positions.len() as u32;
            positions.extend(cube.positions.into_iter().map(|p| p + Vec3::X * offset));
            faces.extend(
                cube.faces
                    .into_iter()
                    .map(|face| face.into_iter().map(|v| v + base).collect()),
            );
        }
        let mesh = Mesh::from_polygons(positions, faces).unwrap();
        let selection = Selection {
            mode: Mode::Object,
            faces: (0..mesh.face_count())
                .map(|i| FaceId::new(i as u32))
                .collect(),
            ..Selection::default()
        };
        (mesh, selection)
    }

    fn combine(a: Mesh, b: Mesh, offset: Vec3) -> Mesh {
        let mut positions = a.to_polys().positions;
        let mut faces = a.to_polys().faces;
        let b = b.to_polys();
        let base = positions.len() as u32;
        positions.extend(b.positions.into_iter().map(|p| p + offset));
        faces.extend(
            b.faces
                .into_iter()
                .map(|face| face.into_iter().map(|v| v + base).collect()),
        );
        Mesh::from_polygons(positions, faces).unwrap()
    }

    fn two_cubes_with(offset: Vec3, rotate_b_y: f32) -> (Mesh, Selection) {
        let mut positions = Vec::new();
        let mut faces = Vec::new();
        for (index, translation) in [Vec3::ZERO, offset].into_iter().enumerate() {
            let cube = primitives::cube(1.0).to_polys();
            let base = positions.len() as u32;
            let rotation = if index == 1 && rotate_b_y != 0.0 {
                glam::Mat3::from_rotation_y(rotate_b_y.to_radians())
            } else {
                glam::Mat3::IDENTITY
            };
            positions.extend(
                cube.positions
                    .into_iter()
                    .map(|p| rotation * p + translation),
            );
            faces.extend(
                cube.faces
                    .into_iter()
                    .map(|face| face.into_iter().map(|v| v + base).collect()),
            );
        }
        let mesh = Mesh::from_polygons(positions, faces).unwrap();
        let selection = Selection::all(&mesh, Mode::Object);
        (mesh, selection)
    }

    fn valid_closed(mesh: &Mesh) -> bool {
        validate::check(mesh).is_ok()
            && mesh.boundary_edges().is_empty()
            && check(mesh, &Hair::new(*Hair::default().settings())).ok
    }

    fn closed(mesh: &Mesh) -> bool {
        valid_closed(mesh) && mesh.face_parts().iter().collect::<BTreeSet<_>>().len() == 1
    }

    #[test]
    fn two_cubes_merge_into_one_valid_shape() {
        let (mut mesh, selection) = two_cubes();
        let before = mesh.face_count();
        let (result, report) = auto_mesh(
            &mut mesh,
            &selection,
            AutoMeshOptions {
                smooth: false,
                ..AutoMeshOptions::default()
            },
        )
        .unwrap();
        assert_eq!(report.pieces, 2);
        assert_eq!(report.bridges, 1);
        assert!(mesh.face_count() > before);
        assert!(closed(&mesh));
        assert_eq!(result.mode, Mode::Object);
        assert_eq!(result.faces.len(), mesh.face_count());
        assert!(
            result.faces.iter().all(|face| mesh.face_degree(*face) == 4),
            "quads preference keeps the cube bridge in quads"
        );
    }

    #[test]
    fn smoothing_rounds_the_joint_without_breaking_the_mesh() {
        let (mut flat, selection) = two_cubes();
        let (_, _) = auto_mesh(
            &mut flat,
            &selection,
            AutoMeshOptions {
                smooth: false,
                ..AutoMeshOptions::default()
            },
        )
        .unwrap();
        let (mut smooth, selection) = two_cubes();
        let (_, _) = auto_mesh(
            &mut smooth,
            &selection,
            AutoMeshOptions {
                smooth: true,
                smooth_iterations: 3,
                ..AutoMeshOptions::default()
            },
        )
        .unwrap();
        assert!(closed(&flat));
        assert!(closed(&smooth));
        assert_eq!(flat.vert_count(), smooth.vert_count());
        let moved = (0..flat.vert_count()).any(|index| {
            flat.position(crate::mesh::VertId::new(index as u32))
                .distance(smooth.position(crate::mesh::VertId::new(index as u32)))
                > 1e-6
        });
        assert!(moved, "smoothing moves the new joint vertices");
    }

    #[test]
    fn three_pieces_merge_with_two_bridges() {
        let mut positions = Vec::new();
        let mut faces = Vec::new();
        for offset in [0.0f32, 1.1, 2.2] {
            let cube = primitives::cube(1.0).to_polys();
            let base = positions.len() as u32;
            positions.extend(cube.positions.into_iter().map(|p| p + Vec3::X * offset));
            faces.extend(
                cube.faces
                    .into_iter()
                    .map(|face| face.into_iter().map(|v| v + base).collect()),
            );
        }
        let mut mesh = Mesh::from_polygons(positions, faces).unwrap();
        let selection = Selection::all(&mesh, Mode::Object);
        let (_, report) = auto_mesh(&mut mesh, &selection, AutoMeshOptions::default()).unwrap();
        assert_eq!(report.pieces, 3);
        assert_eq!(report.bridges, 2);
        assert!(closed(&mesh));
    }

    #[test]
    fn tris_preference_triangulates_the_merged_shape() {
        let (mut mesh, selection) = two_cubes();
        let (result, _) = auto_mesh(
            &mut mesh,
            &selection,
            AutoMeshOptions {
                smooth: false,
                poly: AutoMeshPoly::Tris,
                ..AutoMeshOptions::default()
            },
        )
        .unwrap();
        assert!(closed(&mesh));
        assert!(result.faces.iter().all(|face| mesh.face_degree(*face) == 3));
    }

    #[test]
    fn bridge_distance_limits_the_gap() {
        let (mut mesh, selection) = two_cubes();
        let original = mesh.clone();
        let error = auto_mesh(
            &mut mesh,
            &selection,
            AutoMeshOptions {
                bridge_distance: 0.05,
                ..AutoMeshOptions::default()
            },
        )
        .unwrap_err();
        assert!(error.to_string().contains("bridge distance"));
        assert_eq!(mesh, original);
    }

    #[test]
    fn one_piece_is_not_merged() {
        let mut mesh = primitives::cube(1.0);
        let selection = Selection::all(&mesh, Mode::Object);
        let error = auto_mesh(&mut mesh, &selection, AutoMeshOptions::default()).unwrap_err();
        assert!(error.to_string().contains("two separate pieces"));
    }

    #[test]
    fn unselected_pieces_stay_separate() {
        let mut positions = Vec::new();
        let mut faces = Vec::new();
        for offset in [0.0f32, 1.1, 2.2] {
            let cube = primitives::cube(1.0).to_polys();
            let base = positions.len() as u32;
            positions.extend(cube.positions.into_iter().map(|p| p + Vec3::X * offset));
            faces.extend(
                cube.faces
                    .into_iter()
                    .map(|face| face.into_iter().map(|v| v + base).collect()),
            );
        }
        let mut mesh = Mesh::from_polygons(positions, faces).unwrap();
        let parts = mesh.face_parts();
        let selected: BTreeSet<FaceId> = (0..mesh.face_count())
            .filter(|i| parts[*i] < 2)
            .map(|i| FaceId::new(i as u32))
            .collect();
        let selection = Selection {
            mode: Mode::Object,
            faces: selected,
            ..Selection::default()
        };
        let (result, report) =
            auto_mesh(&mut mesh, &selection, AutoMeshOptions::default()).unwrap();
        assert_eq!(report.pieces, 2);
        assert_eq!(mesh.face_parts().iter().collect::<BTreeSet<_>>().len(), 2);
        assert!(valid_closed(&mesh));
        let parts = mesh.face_parts();
        assert!(
            result
                .faces
                .iter()
                .all(|face| parts[face.index()] == parts[result.faces.first().unwrap().index()])
        );
    }

    #[test]
    fn shifted_and_rotated_pieces_merge_cleanly() {
        let (mut shifted, selection) = two_cubes_with(Vec3::new(1.1, 0.0, 0.4), 0.0);
        let (result, report) = auto_mesh(
            &mut shifted,
            &selection,
            AutoMeshOptions {
                smooth: false,
                ..AutoMeshOptions::default()
            },
        )
        .unwrap();
        assert_eq!(report.bridges, 1);
        assert!(closed(&shifted));
        assert!(
            result
                .faces
                .iter()
                .all(|face| shifted.face_degree(*face) == 4),
            "a shifted cube bridge stays in untwisted quads"
        );

        let (mut smooth, selection) = two_cubes_with(Vec3::new(1.1, 0.0, 0.4), 0.0);
        auto_mesh(&mut smooth, &selection, AutoMeshOptions::default()).unwrap();
        assert!(closed(&smooth));

        let (mut rotated, selection) = two_cubes_with(Vec3::new(1.4, 0.0, 0.1), 30.0);
        let (result, _) = auto_mesh(&mut rotated, &selection, AutoMeshOptions::default()).unwrap();
        assert!(closed(&rotated));
        assert!(
            result
                .faces
                .iter()
                .all(|face| rotated.face_degree(*face) <= 4)
        );
    }

    #[test]
    fn touching_cubes_merge() {
        let (mut mesh, selection) = two_cubes_with(Vec3::new(1.0, 0.0, 0.0), 0.0);
        let (_, report) = auto_mesh(&mut mesh, &selection, AutoMeshOptions::default()).unwrap();
        assert_eq!(report.bridges, 1);
        assert!(closed(&mesh));
    }

    #[test]
    fn cylinder_and_cube_emit_no_ngons() {
        let mut mesh = combine(
            primitives::cube(1.0),
            primitives::cylinder(0.5, 1.0, 16),
            Vec3::new(1.2, 0.0, 0.0),
        );
        let selection = Selection::all(&mesh, Mode::Object);
        let (result, _) = auto_mesh(&mut mesh, &selection, AutoMeshOptions::default()).unwrap();
        assert!(closed(&mesh));
        assert!(result.faces.iter().all(|face| mesh.face_degree(*face) <= 4));
    }
}
