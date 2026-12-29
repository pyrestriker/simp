//! Document check: topology, geometry, hair and rig checks behind `simp check`.
//!
//! Mesh checks cover topology, loose vertices, planarity, face winding,
//! inside-out closed shells, finite values and triangle areas. Hair checks
//! cover guide settings, finite values, ribbon construction and triangle areas.
//! Rig checks cover the bone tree and skin weights: unweighted vertices, bad
//! weight sums, out-of-range bones and bad influence lists. Open meshes and
//! n-gons are valid and only reported as counts.

use glam::Vec3;
use serde::Serialize;

use crate::hair::Hair;
use crate::io::RigFile;
use crate::mesh::{EdgeId, FaceId, Mesh, VertId, validate};
use crate::paint::{Channel, Paint};
use crate::rig::{Rig, Skeleton, check_raw_influences};
use crate::tri::TriMesh;

/// Triangle area at or below this value counts as zero (square metres).
pub const MIN_TRIANGLE_AREA: f32 = 1e-12;
/// Planarity limit relative to the widest pair of face corners.
pub const PLANAR_RELATIVE_TOLERANCE: f32 = 0.02;
/// Smallest planarity limit in metres, for very small faces.
pub const PLANAR_MIN_TOLERANCE: f32 = 1e-5;

/// Result of checking one mesh and its hair layer.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CheckReport {
    pub ok: bool,
    pub verts: usize,
    pub edges: usize,
    pub faces: usize,
    /// Smallest mesh vertex position `[x, y, z]` in metres, or `None` when the
    /// mesh has no vertices. Hair is not counted.
    pub bounds_min: Option<[f32; 3]>,
    /// Largest mesh vertex position `[x, y, z]` in metres, or `None` when the
    /// mesh has no vertices. Hair is not counted.
    pub bounds_max: Option<[f32; 3]>,
    /// Mesh size `[x, y, z]` in metres (`bounds_max - bounds_min`), or `None`
    /// when the mesh has no vertices. Hair is not counted.
    pub dimensions: Option<[f32; 3]>,
    pub mesh_triangles: usize,
    pub boundary_edges: usize,
    pub non_manifold_edges: usize,
    pub flipped_edges: usize,
    pub ngons: usize,
    pub non_planar_faces: usize,
    pub inside_out_components: usize,
    pub zero_volume_components: usize,
    pub loose_verts: usize,
    pub zero_area_triangles: usize,
    pub guides: usize,
    pub ribbons: usize,
    pub hair_triangles: usize,
    pub total_triangles: usize,
    /// Paint texture side in pixels, or 0 when the document is unpainted.
    pub paint_resolution: u32,
    /// Paint mode name: `unset`, `pixel` or `vector`.
    pub paint_mode: String,
    /// Vector shape count (0 for Pixel or unpainted documents).
    pub paint_shapes: usize,
    /// Paint layers that hold at least one painted texel.
    pub paint_layers: usize,
    /// Faces covered by the paint UV layout.
    pub paint_uv_faces: usize,
    /// Paint or UV problems found.
    pub paint_uv_problems: usize,
    /// Bones in the saved rig, or 0 when the document has no rig.
    pub rig_bones: usize,
    /// Vertices with at least one positive skin weight.
    pub rig_weighted_vertices: usize,
    /// Vertices with no skin weight.
    pub rig_unweighted_vertices: usize,
    /// Vertices whose skin weights do not sum to 1 within tolerance.
    pub rig_bad_weight_sums: usize,
    /// All rig problems: bone tree, influence lists, unweighted vertices and
    /// bad weight sums.
    pub rig_problems: usize,
    pub problems: Vec<String>,
}

impl CheckReport {
    /// One line with every count, for `simp check` and status output.
    pub fn summary(&self) -> String {
        format!(
            "{} verts, {} edges, {} faces, {} mesh tris · {} guides, {} ribbons, {} hair tris, {} total tris · {} boundary, {} non-manifold, {} n-gons, {} flipped edges, {} non-planar, {} inside-out, {} zero-volume, {} loose verts, {} zero-area tris{}{}",
            self.verts,
            self.edges,
            self.faces,
            self.mesh_triangles,
            self.guides,
            self.ribbons,
            self.hair_triangles,
            self.total_triangles,
            self.boundary_edges,
            self.non_manifold_edges,
            self.ngons,
            self.flipped_edges,
            self.non_planar_faces,
            self.inside_out_components,
            self.zero_volume_components,
            self.loose_verts,
            self.zero_area_triangles,
            paint_summary(self),
            rig_summary(self)
        )
    }
}

fn paint_summary(report: &CheckReport) -> String {
    if report.paint_resolution == 0 {
        if report.paint_mode == "unset" {
            String::new()
        } else {
            format!(
                " · paint {} mode, {} shapes, {} paint problems",
                report.paint_mode, report.paint_shapes, report.paint_uv_problems
            )
        }
    } else {
        format!(
            " · paint {}px, {} mode, {} shapes, {} painted layers, {} UV faces, {} paint problems",
            report.paint_resolution,
            report.paint_mode,
            report.paint_shapes,
            report.paint_layers,
            report.paint_uv_faces,
            report.paint_uv_problems
        )
    }
}

fn rig_summary(report: &CheckReport) -> String {
    if report.rig_bones == 0
        && report.rig_weighted_vertices == 0
        && report.rig_unweighted_vertices == 0
        && report.rig_bad_weight_sums == 0
        && report.rig_problems == 0
    {
        String::new()
    } else {
        format!(
            " · rig {} bones, {} weighted verts, {} unweighted verts, {} bad weight sums, {} rig problems",
            report.rig_bones,
            report.rig_weighted_vertices,
            report.rig_unweighted_vertices,
            report.rig_bad_weight_sums,
            report.rig_problems
        )
    }
}

/// Check the mesh topology and geometry, then include the hair layer. Hair
/// ribbons may be open strips; they are not part of the mesh manifold counts.
pub fn check(mesh: &Mesh, hair: &Hair) -> CheckReport {
    check_with_paint(mesh, hair, None)
}

/// Check the mesh, hair and optional paint layer.
pub fn check_with_paint(mesh: &Mesh, hair: &Hair, paint: Option<&Paint>) -> CheckReport {
    check_with_paint_on(mesh, hair, paint, mesh)
}

/// Check a mesh, hair, paint and rig, validating paint UVs and rig weights
/// against `paint_mesh` (the editable cage).
pub fn check_with_rig_on(
    mesh: &Mesh,
    hair: &Hair,
    paint: Option<&Paint>,
    paint_mesh: &Mesh,
    rig: Option<&Rig>,
) -> CheckReport {
    let rig_check = rig
        .map(|rig| inspect_rig(rig, paint_mesh.vert_count()))
        .unwrap_or_default();
    check_with_rig_check(mesh, hair, paint, paint_mesh, rig_check)
}

/// Check a mesh, hair, optional paint and a rig.
pub fn check_with_rig(mesh: &Mesh, hair: &Hair, paint: Option<&Paint>, rig: &Rig) -> CheckReport {
    check_with_rig_on(mesh, hair, paint, mesh, Some(rig))
}

/// Check a mesh, hair, paint and the raw rig record from a saved `.simp` file.
/// Weight sums are checked before any normalization, so bad saved sums are
/// reported instead of being fixed silently.
pub fn check_with_rig_file_on(
    mesh: &Mesh,
    hair: &Hair,
    paint: Option<&Paint>,
    paint_mesh: &Mesh,
    rig: Option<&RigFile>,
) -> CheckReport {
    let rig_check = rig
        .map(|rig| inspect_rig_file(rig, paint_mesh.vert_count()))
        .unwrap_or_default();
    check_with_rig_check(mesh, hair, paint, paint_mesh, rig_check)
}

/// Check a mesh, hair and paint, validating paint UVs against `paint_mesh`.
/// When a tessellation preview is shown, the displayed mesh differs from the
/// cage that owns the paint UV layout.
pub fn check_with_paint_on(
    mesh: &Mesh,
    hair: &Hair,
    paint: Option<&Paint>,
    paint_mesh: &Mesh,
) -> CheckReport {
    check_with_rig_check(mesh, hair, paint, paint_mesh, RigCheck::default())
}

#[derive(Default)]
struct RigCheck {
    bones: usize,
    weighted_vertices: usize,
    unweighted_vertices: usize,
    bad_weight_sums: usize,
    problems: Vec<String>,
}

fn check_with_rig_check(
    mesh: &Mesh,
    hair: &Hair,
    paint: Option<&Paint>,
    paint_mesh: &Mesh,
    rig_check: RigCheck,
) -> CheckReport {
    let mesh_report = validate::check(mesh);
    let mut problems = mesh_report.problems.clone();
    if mesh.face_count() == 0 && hair.guide_count() == 0 {
        problems.push("the mesh and hair are empty".into());
    }

    let mut loose_verts = 0;
    for index in 0..mesh.vert_count() {
        if mesh
            .vert_faces_ordered(VertId::new(index as u32))
            .is_empty()
        {
            loose_verts += 1;
            problems.push(format!("vertex {index} is not used by any face"));
        }
    }
    for (index, point) in mesh.positions().enumerate() {
        if !point.is_finite() {
            problems.push(format!("mesh vertex {index} is not finite"));
        }
    }

    let mut non_planar_faces = 0;
    check_planarity(mesh, &mut problems, &mut non_planar_faces);
    let mut inside_out_components = 0;
    let mut zero_volume_components = 0;
    check_inside_out(
        mesh,
        &mut problems,
        &mut inside_out_components,
        &mut zero_volume_components,
    );

    let mesh_tris = match mesh.try_to_triangles() {
        Ok(tris) => tris,
        Err(problem) => {
            problems.push(problem);
            mesh.to_triangles()
        }
    };
    let (mesh_triangle_problems, mesh_zero_area) = triangle_problems("mesh triangle", &mesh_tris);
    problems.extend(mesh_triangle_problems);

    for (index, guide) in hair.guides().iter().enumerate() {
        if guide.points.is_empty() {
            problems.push(format!("hair guide {index} has no points"));
        }
        if !guide.root_normal.is_finite() {
            problems.push(format!("hair guide {index} root normal is not finite"));
        }
        for (point_index, point) in guide.points.iter().enumerate() {
            if !point.is_finite() {
                problems.push(format!(
                    "hair guide {index} point {point_index} is not finite"
                ));
                break;
            }
        }
    }

    let ribbons = hair
        .guides()
        .iter()
        .filter(|guide| guide.points.len() >= 2)
        .count();
    let built = hair.ribbons();
    let hair_triangles = built.triangle_count();
    if let Some(problem) = hair.ribbon_problem()
        && !problems.contains(&problem)
    {
        problems.push(problem);
    }
    let (hair_triangle_problems, hair_zero_area) =
        triangle_problems("hair ribbon triangle", &built);
    problems.extend(hair_triangle_problems);

    let mut paint_resolution = 0;
    let mut paint_mode = "unset".to_string();
    let mut paint_shapes = 0;
    let mut paint_layers = 0;
    let mut paint_uv_faces = 0;
    let mut paint_uv_problems = 0;
    if let Some(paint) = paint {
        paint_mode = paint.mode().name().to_string();
        paint_shapes = paint.vector_shape_count();
    }
    if let Some(paint) = paint.filter(|paint| paint.is_active()) {
        paint_resolution = paint.resolution();
        paint_uv_faces = paint.uv().faces.len();
        for channel in Channel::ALL {
            for layer in 0..crate::paint::LAYER_COUNT {
                if paint.painted_texels(channel, layer) > 0 {
                    paint_layers += 1;
                }
            }
        }
        if let Err(problem) = paint.validate(paint_mesh) {
            paint_uv_problems += 1;
            problems.push(format!("paint: {problem}"));
        }
    }
    let rig_problems = rig_check.problems.len();
    problems.extend(rig_check.problems);
    let total_triangles = mesh_report.triangles + hair_triangles;
    let (bounds_min, bounds_max, dimensions) = match mesh.bounds() {
        Some((min, max)) => (
            Some(min.to_array()),
            Some(max.to_array()),
            Some((max - min).to_array()),
        ),
        None => (None, None, None),
    };
    CheckReport {
        ok: problems.is_empty(),
        verts: mesh_report.verts,
        edges: mesh_report.edges,
        faces: mesh_report.faces,
        bounds_min,
        bounds_max,
        dimensions,
        mesh_triangles: mesh_report.triangles,
        boundary_edges: mesh_report.boundary_edges,
        non_manifold_edges: mesh_report.non_manifold_edges,
        flipped_edges: mesh_report.flipped_edges,
        ngons: mesh_report.ngons,
        non_planar_faces,
        inside_out_components,
        zero_volume_components,
        loose_verts,
        zero_area_triangles: mesh_zero_area + hair_zero_area,
        guides: hair.guide_count(),
        ribbons,
        hair_triangles,
        total_triangles,
        paint_resolution,
        paint_mode,
        paint_shapes,
        paint_layers,
        paint_uv_faces,
        paint_uv_problems,
        rig_bones: rig_check.bones,
        rig_weighted_vertices: rig_check.weighted_vertices,
        rig_unweighted_vertices: rig_check.unweighted_vertices,
        rig_bad_weight_sums: rig_check.bad_weight_sums,
        rig_problems,
        problems,
    }
}

fn inspect_vertex_lists(
    mut out: RigCheck,
    vertex_count: usize,
    list_len: impl Fn(usize) -> Option<usize>,
    influence: impl Fn(usize, usize) -> (usize, f32),
) -> RigCheck {
    for vertex in 0..vertex_count {
        let Some(len) = list_len(vertex) else {
            out.unweighted_vertices += 1;
            out.problems
                .push(format!("rig vertex {vertex} has no weights"));
            continue;
        };
        let report = check_raw_influences(vertex, len, |index| influence(vertex, index), out.bones);
        out.problems.extend(report.problems);
        if report.weighted {
            out.weighted_vertices += 1;
        } else {
            out.unweighted_vertices += 1;
        }
        if report.bad_sum {
            out.bad_weight_sums += 1;
        }
    }
    out
}

fn inspect_rig(rig: &Rig, vertex_count: usize) -> RigCheck {
    if rig.skeleton().is_empty() {
        return RigCheck::default();
    }
    let bones = rig.skeleton().bone_count();
    let mut out = RigCheck {
        bones,
        ..RigCheck::default()
    };
    if let Err(error) = rig.skeleton().validate() {
        out.problems.push(format!("rig skeleton: {error}"));
    }
    let weight_bones = rig.weights().bone_count();
    if weight_bones != bones {
        out.problems.push(format!(
            "rig weights use {weight_bones} bones but the skeleton has {bones}"
        ));
    }
    let weight_vertices = rig.weights().vertex_count();
    if weight_vertices != vertex_count {
        out.problems.push(format!(
            "rig weights cover {weight_vertices} vertices but the mesh has {vertex_count}"
        ));
    }
    inspect_vertex_lists(
        out,
        vertex_count,
        |vertex| (vertex < weight_vertices).then(|| rig.weights().weights(vertex).len()),
        |vertex, index| {
            let influence = rig.weights().weights(vertex)[index];
            (influence.bone, influence.weight)
        },
    )
}

fn inspect_rig_file(rig: &RigFile, vertex_count: usize) -> RigCheck {
    if rig.bones.is_empty() && rig.influences.is_empty() {
        return RigCheck::default();
    }
    let bones = rig.bones.len();
    let mut out = RigCheck {
        bones,
        ..RigCheck::default()
    };
    let mut skeleton = Skeleton::new();
    for (index, bone) in rig.bones.iter().enumerate() {
        if let Err(error) = skeleton.add_bone(
            &bone.name,
            bone.parent,
            Vec3::from_array(bone.head),
            Vec3::from_array(bone.tail),
        ) {
            out.problems.push(format!("rig bone {index}: {error}"));
            break;
        }
    }
    if out.problems.is_empty()
        && let Err(error) = skeleton.validate()
    {
        out.problems.push(format!("rig skeleton: {error}"));
    }
    if rig.influences.len() != vertex_count {
        out.problems.push(format!(
            "rig weights have {} vertex lists but the mesh has {vertex_count} vertices",
            rig.influences.len()
        ));
    }
    inspect_vertex_lists(
        out,
        vertex_count,
        |vertex| rig.influences.get(vertex).map(Vec::len),
        |vertex, index| {
            let influence = &rig.influences[vertex][index];
            (influence.bone, influence.weight)
        },
    )
}

/// Report faces whose corners leave their plane by more than the tolerance.
fn check_planarity(mesh: &Mesh, problems: &mut Vec<String>, non_planar: &mut usize) {
    for index in 0..mesh.face_count() {
        let face = FaceId::new(index as u32);
        if mesh.face_degree(face) <= 3 {
            continue;
        }
        let points = mesh.face_positions(face);
        if points.iter().any(|point| !point.is_finite()) {
            continue;
        }
        let normal = mesh.face_normal(face);
        if !normal.is_finite() || normal.length_squared() < 0.5 {
            continue;
        }
        let centre = mesh.face_centroid(face);
        let deviation = points
            .iter()
            .map(|point| (*point - centre).dot(normal).abs())
            .fold(0.0f32, f32::max);
        let mut diameter = 0.0f32;
        for i in 0..points.len() {
            for j in i + 1..points.len() {
                diameter = diameter.max(points[i].distance(points[j]));
            }
        }
        let limit = (PLANAR_RELATIVE_TOLERANCE * diameter).max(PLANAR_MIN_TOLERANCE);
        if deviation > limit {
            *non_planar += 1;
            problems.push(format!(
                "face {index} is not planar (deviation {deviation:.4} m, limit {limit:.4} m)"
            ));
        }
    }
}

/// Report closed mesh components whose signed volume is negative or zero.
fn check_inside_out(
    mesh: &Mesh,
    problems: &mut Vec<String>,
    inside_out: &mut usize,
    zero_volume: &mut usize,
) {
    let face_count = mesh.face_count();
    if face_count == 0 {
        return;
    }
    let mut parent: Vec<usize> = (0..face_count).collect();
    for edge in 0..mesh.edge_count() {
        let (first, second) = mesh.edge_faces(EdgeId::new(edge as u32));
        if let Some(second) = second {
            union(&mut parent, first.index(), second.index());
        }
    }
    let mut open = vec![false; face_count];
    for edge in 0..mesh.edge_count() {
        let (first, second) = mesh.edge_faces(EdgeId::new(edge as u32));
        if second.is_none() {
            let root = find(&mut parent, first.index());
            open[root] = true;
        }
    }

    let mut six_volume = vec![0.0f64; face_count];
    let mut min = vec![Vec3::splat(f32::INFINITY); face_count];
    let mut max = vec![Vec3::splat(f32::NEG_INFINITY); face_count];
    let mut finite = vec![true; face_count];
    for index in 0..face_count {
        let root = find(&mut parent, index);
        let points = mesh.face_positions(FaceId::new(index as u32));
        if points.iter().any(|point| !point.is_finite()) {
            finite[root] = false;
            continue;
        }
        for point in &points {
            min[root] = min[root].min(*point);
            max[root] = max[root].max(*point);
        }
        if points.len() >= 3 {
            for corner in 2..points.len() {
                six_volume[root] += triple(points[0], points[corner - 1], points[corner]);
            }
        }
    }

    let mut seen = vec![false; face_count];
    for index in 0..face_count {
        let root = find(&mut parent, index);
        if seen[root] {
            continue;
        }
        seen[root] = true;
        if open[root] || !finite[root] {
            continue;
        }
        let size = (max[root] - min[root]).length();
        if !size.is_finite() || size <= 0.0 {
            continue;
        }
        let volume = six_volume[root] / 6.0;
        let threshold = 1e-9 * (size as f64).powi(3);
        if volume.abs() <= threshold {
            *zero_volume += 1;
            problems.push(format!(
                "mesh component containing face {index} has zero volume (signed volume {volume:.6} m³)"
            ));
        } else if volume < -threshold {
            *inside_out += 1;
            problems.push(format!(
                "mesh component containing face {index} is inside out (signed volume {volume:.6} m³)"
            ));
        }
    }
}

fn find(parent: &mut [usize], mut face: usize) -> usize {
    while parent[face] != face {
        parent[face] = parent[parent[face]];
        face = parent[face];
    }
    face
}

fn union(parent: &mut [usize], first: usize, second: usize) {
    let first = find(parent, first);
    let second = find(parent, second);
    if first != second {
        parent[second] = first;
    }
}

fn triple(a: Vec3, b: Vec3, c: Vec3) -> f64 {
    let (a, b, c) = (
        (a.x as f64, a.y as f64, a.z as f64),
        (b.x as f64, b.y as f64, b.z as f64),
        (c.x as f64, c.y as f64, c.z as f64),
    );
    a.0 * (b.1 * c.2 - b.2 * c.1) + a.1 * (b.2 * c.0 - b.0 * c.2) + a.2 * (b.0 * c.1 - b.1 * c.0)
}

/// Triangle problems for one list and the number of zero/non-finite areas.
/// Shared by `check` and the pre-export bake.
pub(crate) fn triangle_problems(label: &str, tri: &TriMesh) -> (Vec<String>, usize) {
    let mut problems = Vec::new();
    let mut zero_area = 0;
    if tri.normals.len() != tri.positions.len() {
        problems.push(format!(
            "{label}s have {} positions but {} normals",
            tri.positions.len(),
            tri.normals.len()
        ));
    }
    if !tri.indices.len().is_multiple_of(3) {
        problems.push(format!(
            "{label} index count {} is not a whole number of triangles",
            tri.indices.len()
        ));
    }
    for (index, normal) in tri.normals.iter().enumerate() {
        if !Vec3::from_array(*normal).is_finite() {
            problems.push(format!("{label} vertex {index} normal is not finite"));
        }
    }
    for (index, [a, b, c]) in tri.indices.as_chunks::<3>().0.iter().enumerate() {
        let corner = |slot: u32| {
            tri.positions
                .get(slot as usize)
                .map(|point| Vec3::from_array(*point))
        };
        let (Some(a), Some(b), Some(c)) = (corner(*a), corner(*b), corner(*c)) else {
            problems.push(format!("{label} {index} points past its vertices"));
            continue;
        };
        if !a.is_finite() || !b.is_finite() || !c.is_finite() {
            problems.push(format!("{label} {index} has a non-finite position"));
            continue;
        }
        let area = (b - a).cross(c - a).length() * 0.5;
        if !area.is_finite() || area <= MIN_TRIANGLE_AREA {
            zero_area += 1;
            problems.push(format!(
                "{label} {index} has zero or non-finite area ({area})"
            ));
        }
    }
    (problems, zero_area)
}

/// First triangle problem for `label`, if any.
pub(crate) fn first_triangle_problem(label: &str, tri: &TriMesh) -> Option<String> {
    triangle_problems(label, tri).0.into_iter().next()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hair::{Guide, Hair, HairSettings};
    use crate::mesh::{FaceId, Polys, Selection, primitives};

    fn cube() -> Mesh {
        primitives::by_name("cube", 1.0).expect("cube")
    }

    fn grown_hair(mesh: &Mesh) -> Hair {
        let settings = HairSettings {
            count: 8,
            segments: 4,
            length: 0.25,
            width: 0.01,
            curl: 0.2,
            seed: 5,
            color: [60, 40, 30],
            roughness: 0.6,
            ..HairSettings::default()
        };
        let mut hair = Hair::new(settings);
        hair.grow(mesh, &Selection::faces([FaceId::new(0)]))
            .expect("grow");
        hair
    }

    #[test]
    fn check_reports_mesh_and_hair_counts() {
        let mesh = cube();
        let hair = grown_hair(&mesh);
        let report = check(&mesh, &hair);
        assert!(report.ok, "problems: {:?}", report.problems);
        assert_eq!(report.mesh_triangles, 12);
        assert_eq!(report.guides, 8);
        assert_eq!(report.ribbons, 8);
        assert_eq!(report.hair_triangles, 8 * 4 * 2);
        assert_eq!(report.total_triangles, 12 + 8 * 4 * 2);
        assert_eq!(report.non_planar_faces, 0);
        assert_eq!(report.flipped_edges, 0);
        assert_eq!(report.inside_out_components, 0);
        assert_eq!(report.zero_volume_components, 0);
        assert_eq!(report.loose_verts, 0);
        assert_eq!(report.zero_area_triangles, 0);
        assert!(report.problems.is_empty());
        let line = report.summary();
        assert!(line.contains("8 guides"), "{line}");
        assert!(line.contains("64 hair tris"), "{line}");
        assert!(line.contains("8 ribbons"), "{line}");
        assert!(line.contains("0 non-planar"), "{line}");
        assert!(line.contains("0 flipped edges"), "{line}");
    }

    #[test]
    fn check_reports_mesh_only_bounds_and_none_when_empty() {
        let mut mesh = cube();
        mesh.translate(Vec3::new(1.0, 2.0, 3.0));
        let hair = grown_hair(&mesh);
        let report = check(&mesh, &hair);
        assert!(report.ok, "problems: {:?}", report.problems);
        assert_eq!(report.bounds_min, Some([0.5, 1.5, 2.5]));
        assert_eq!(report.bounds_max, Some([1.5, 2.5, 3.5]));
        assert_eq!(report.dimensions, Some([1.0, 1.0, 1.0]));

        let empty = check(&Mesh::default(), &Hair::default());
        assert!(!empty.ok);
        assert_eq!(empty.bounds_min, None);
        assert_eq!(empty.bounds_max, None);
        assert_eq!(empty.dimensions, None);
    }

    #[test]
    fn every_built_in_primitive_passes_check() {
        for name in [
            "cube",
            "plane",
            "cylinder",
            "cone",
            "icosphere",
            "quadsphere",
        ] {
            let mesh = primitives::by_name(name, 1.0).expect("primitive");
            let report = check(&mesh, &Hair::default());
            assert!(report.ok, "{name} must pass check: {:?}", report.problems);
            assert_eq!(report.non_planar_faces, 0, "{name}");
            assert_eq!(report.flipped_edges, 0, "{name}");
            assert_eq!(report.inside_out_components, 0, "{name}");
            assert_eq!(report.zero_volume_components, 0, "{name}");
            assert_eq!(report.loose_verts, 0, "{name}");
            assert_eq!(report.zero_area_triangles, 0, "{name}");
        }
    }

    #[test]
    fn empty_hair_is_ok_and_adds_no_triangles() {
        let report = check(&cube(), &Hair::default());
        assert!(report.ok);
        assert_eq!(report.guides, 0);
        assert_eq!(report.hair_triangles, 0);
        assert_eq!(report.total_triangles, 12);
    }

    #[test]
    fn one_point_hair_guides_are_reported() {
        let mesh = cube();
        let mut hair = Hair::new(HairSettings::default());
        hair.guides_mut().push(Guide {
            points: vec![Vec3::Y],
            root_normal: Vec3::Y,
        });
        let report = check(&mesh, &hair);
        assert!(!report.ok);
        assert!(
            report
                .problems
                .iter()
                .any(|problem| problem.contains("hair guide 0 needs at least 2 points")),
            "problems: {:?}",
            report.problems
        );
    }

    #[test]
    fn non_finite_hair_points_are_reported() {
        let mesh = cube();
        let mut hair = grown_hair(&mesh);
        hair.guides_mut()[0].points[1].x = f32::NAN;
        let report = check(&mesh, &hair);
        assert!(!report.ok);
        assert!(
            report
                .problems
                .iter()
                .any(|problem| problem.contains("hair guide 0 point 1 is not finite")),
            "problems: {:?}",
            report.problems
        );
        assert!(
            report
                .problems
                .iter()
                .any(|problem| problem.contains("not finite")),
            "problems: {:?}",
            report.problems
        );
    }

    #[test]
    fn a_zero_area_hair_ribbon_triangle_is_reported() {
        let mesh = cube();
        let mut hair = Hair::new(HairSettings {
            segments: 3,
            ..HairSettings::default()
        });
        hair.guides_mut().push(Guide {
            points: vec![Vec3::ZERO, Vec3::Y, Vec3::Y, Vec3::Y * 2.0],
            root_normal: Vec3::Y,
        });
        let report = check(&mesh, &hair);
        assert!(!report.ok);
        assert_eq!(report.zero_area_triangles, 2);
        assert!(
            report
                .problems
                .iter()
                .any(|problem| problem.contains("hair ribbon triangle") && problem.contains("zero")),
            "problems: {:?}",
            report.problems
        );
    }

    #[test]
    fn non_finite_mesh_vertex_is_reported() {
        let mut mesh = cube();
        mesh.set_position(VertId::new(0), Vec3::new(f32::NAN, 0.0, 0.0));
        let report = check(&mesh, &Hair::default());
        assert!(!report.ok);
        assert!(
            report
                .problems
                .iter()
                .any(|problem| problem.contains("mesh vertex 0 is not finite")),
            "problems: {:?}",
            report.problems
        );
    }

    #[test]
    fn a_non_planar_face_is_reported() {
        let mesh = Mesh::from_polygons(
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 1.0),
                Vec3::new(0.0, 0.4, 1.0),
            ],
            vec![vec![0, 1, 2, 3]],
        )
        .unwrap();
        let report = check(&mesh, &Hair::default());
        assert!(!report.ok);
        assert_eq!(report.non_planar_faces, 1);
        assert!(
            report
                .problems
                .iter()
                .any(|problem| problem.contains("face 0 is not planar")),
            "problems: {:?}",
            report.problems
        );
    }

    #[test]
    fn a_reversed_face_reports_flipped_edges() {
        let mut polys = cube().to_polys();
        polys.faces[0].reverse();
        let mesh = polys.to_mesh().unwrap();
        let report = check(&mesh, &Hair::default());
        assert!(!report.ok);
        assert_eq!(report.flipped_edges, 4);
        assert_eq!(report.inside_out_components, 0);
        assert!(
            report
                .problems
                .iter()
                .any(|problem| problem.contains("flipped normals")),
            "problems: {:?}",
            report.problems
        );
    }

    #[test]
    fn an_inside_out_closed_mesh_is_reported() {
        let mut polys = cube().to_polys();
        for face in &mut polys.faces {
            face.reverse();
        }
        let mesh = polys.to_mesh().unwrap();
        let report = check(&mesh, &Hair::default());
        assert!(!report.ok);
        assert_eq!(report.flipped_edges, 0);
        assert_eq!(report.inside_out_components, 1);
        assert!(
            report
                .problems
                .iter()
                .any(|problem| problem.contains("inside out")),
            "problems: {:?}",
            report.problems
        );
    }

    #[test]
    fn an_empty_document_is_reported() {
        let report = check(&Mesh::default(), &Hair::default());
        assert!(!report.ok);
        assert!(
            report
                .problems
                .iter()
                .any(|problem| problem.contains("empty")),
            "problems: {:?}",
            report.problems
        );
    }

    #[test]
    fn a_zero_volume_closed_shell_is_reported() {
        let mesh = Mesh::from_polygons(
            vec![Vec3::ZERO, Vec3::X, Vec3::Y],
            vec![vec![0, 1, 2], vec![0, 2, 1]],
        )
        .unwrap();
        let report = check(&mesh, &Hair::default());
        assert!(!report.ok);
        assert_eq!(report.flipped_edges, 0);
        assert_eq!(report.inside_out_components, 0);
        assert_eq!(report.zero_volume_components, 1);
        assert_eq!(report.zero_area_triangles, 0);
        assert!(
            report
                .problems
                .iter()
                .any(|problem| problem.contains("zero volume")),
            "problems: {:?}",
            report.problems
        );
    }

    #[test]
    fn a_loose_vertex_is_reported() {
        let mut polys = cube().to_polys();
        polys.positions.push(Vec3::new(4.0, 5.0, 6.0));
        let mesh = Polys::new(polys.positions, polys.faces).to_mesh().unwrap();
        let report = check(&mesh, &Hair::default());
        assert!(!report.ok);
        assert_eq!(report.loose_verts, 1);
        assert!(
            report
                .problems
                .iter()
                .any(|problem| problem.contains("vertex 8 is not used by any face")),
            "problems: {:?}",
            report.problems
        );
    }

    #[test]
    fn check_with_paint_counts_layers_and_reports_bad_uvs() {
        let mesh = cube();
        let mut paint = Paint::unwrap(&mesh, 64).expect("unwrap");
        paint
            .stroke(
                &crate::PaintStrokeOptions {
                    channel: Channel::Base,
                    layer: 0,
                    color: [255, 0, 0],
                    value: 1.0,
                    radius: 0.1,
                    hardness: 0.5,
                    flow: 1.0,
                    opacity: 1.0,
                    erase: false,
                    invert: false,
                },
                &[crate::PaintDab {
                    uv: [
                        (0..64 * 64)
                            .find(|index| paint.coverage()[*index] != 0)
                            .map(|index| ((index % 64) as f32 + 0.5) / 64.0)
                            .unwrap(),
                        (0..64 * 64)
                            .find(|index| paint.coverage()[*index] != 0)
                            .map(|index| ((index / 64) as f32 + 0.5) / 64.0)
                            .unwrap(),
                    ],
                    pressure: 1.0,
                }],
            )
            .expect("stroke");
        let report = check_with_paint(&mesh, &Hair::default(), Some(&paint));
        assert!(report.ok, "problems: {:?}", report.problems);
        assert_eq!(report.paint_resolution, 64);
        assert_eq!(report.paint_layers, 1);
        assert_eq!(report.paint_uv_faces, mesh.face_count());
        assert_eq!(report.paint_uv_problems, 0);
        assert!(
            report.summary().contains("paint 64px"),
            "{}",
            report.summary()
        );

        let mut broken = paint.clone();
        broken.uv_mut_for_test().faces[0][0] = [f32::NAN, 0.0];
        let report = check_with_paint(&mesh, &Hair::default(), Some(&broken));
        assert!(!report.ok);
        assert_eq!(report.paint_uv_problems, 1);
        assert!(report.problems.iter().any(|p| p.contains("paint:")));
    }

    #[test]
    fn rig_checks_report_valid_rig_unweighted_vertices_and_bad_sums() {
        use crate::DocFile;
        use crate::rig::{Pose, Rig};

        let mesh = cube();
        let rig = Rig::auto_bone(&mesh).expect("auto bone");
        let pose = Pose::new(rig.skeleton().bone_count());
        let file = DocFile::from_parts(&mesh, &Selection::default(), &Hair::default())
            .with_rig(&rig, &pose);

        let report = check_with_rig(&mesh, &Hair::default(), None, &rig);
        assert!(report.ok, "valid rig problems: {:?}", report.problems);
        assert_eq!(report.rig_bones, 4);
        assert_eq!(report.rig_weighted_vertices, 8);
        assert_eq!(report.rig_unweighted_vertices, 0);
        assert_eq!(report.rig_bad_weight_sums, 0);
        assert_eq!(report.rig_problems, 0);
        assert!(
            report.summary().contains("rig 4 bones, 8 weighted verts, 0 unweighted verts, 0 bad weight sums, 0 rig problems"),
            "{}",
            report.summary()
        );

        let mut unweighted = file.rig.clone().expect("saved rig");
        unweighted.influences[0].clear();
        let report =
            check_with_rig_file_on(&mesh, &Hair::default(), None, &mesh, Some(&unweighted));
        assert!(!report.ok);
        assert_eq!(report.rig_bones, 4);
        assert_eq!(report.rig_weighted_vertices, 7);
        assert_eq!(report.rig_unweighted_vertices, 1);
        assert_eq!(report.rig_bad_weight_sums, 0);
        assert_eq!(report.rig_problems, 1);
        assert!(
            report
                .problems
                .iter()
                .any(|problem| problem == "rig vertex 0 has no weights"),
            "problems: {:?}",
            report.problems
        );
        assert!(
            report.summary().contains("1 unweighted verts"),
            "{}",
            report.summary()
        );

        let mut bad_sum = file.rig.clone().expect("saved rig");
        bad_sum.influences[0] = vec![crate::io::InfluenceFile {
            bone: 0,
            weight: 0.75,
        }];
        let report = check_with_rig_file_on(&mesh, &Hair::default(), None, &mesh, Some(&bad_sum));
        assert!(!report.ok);
        assert_eq!(report.rig_weighted_vertices, 8);
        assert_eq!(report.rig_unweighted_vertices, 0);
        assert_eq!(report.rig_bad_weight_sums, 1);
        assert_eq!(report.rig_problems, 1);
        assert!(
            report
                .problems
                .iter()
                .any(|problem| problem == "rig vertex 0 weights sum to 0.75, not 1"),
            "problems: {:?}",
            report.problems
        );
        assert!(
            report.summary().contains("1 bad weight sums"),
            "{}",
            report.summary()
        );

        // A negative weight is reported as a negative weight, not a bad sum,
        // because the finite weights still add up to 1.
        let mut negative = file.rig.clone().expect("saved rig");
        negative.influences[0] = vec![
            crate::io::InfluenceFile {
                bone: 0,
                weight: 1.5,
            },
            crate::io::InfluenceFile {
                bone: 1,
                weight: -0.5,
            },
        ];
        let report = check_with_rig_file_on(&mesh, &Hair::default(), None, &mesh, Some(&negative));
        assert!(!report.ok);
        assert_eq!(report.rig_weighted_vertices, 8);
        assert_eq!(report.rig_unweighted_vertices, 0);
        assert_eq!(report.rig_bad_weight_sums, 0);
        assert_eq!(report.rig_problems, 1);
        assert!(
            report
                .problems
                .iter()
                .any(|problem| problem == "rig vertex 0 has a negative weight -0.5"),
            "problems: {:?}",
            report.problems
        );
        assert!(
            !report
                .problems
                .iter()
                .any(|problem| problem.contains("sum to")),
            "negative weight must not report a bad sum: {:?}",
            report.problems
        );

        // Malformed lists report the limit, duplicate and out-of-range bones.
        let mut malformed = file.rig.clone().expect("saved rig");
        malformed.influences[0] = vec![
            crate::io::InfluenceFile {
                bone: 0,
                weight: 0.4,
            },
            crate::io::InfluenceFile {
                bone: 0,
                weight: 0.3,
            },
            crate::io::InfluenceFile {
                bone: 99,
                weight: 0.2,
            },
            crate::io::InfluenceFile {
                bone: 1,
                weight: 0.1,
            },
            crate::io::InfluenceFile {
                bone: 2,
                weight: 0.0,
            },
        ];
        let report = check_with_rig_file_on(&mesh, &Hair::default(), None, &mesh, Some(&malformed));
        assert!(!report.ok);
        assert_eq!(report.rig_weighted_vertices, 8);
        assert_eq!(report.rig_unweighted_vertices, 0);
        assert_eq!(report.rig_bad_weight_sums, 0);
        assert_eq!(report.rig_problems, 3);
        for expected in [
            "rig vertex 0 has 5 influences (limit 4)",
            "rig vertex 0 uses bone 0 more than once",
            "rig vertex 0 uses bone 99, which is out of range",
        ] {
            assert!(
                report.problems.iter().any(|problem| problem == expected),
                "missing {expected:?} in {:?}",
                report.problems
            );
        }

        // A duplicate bone name is reported from the saved skeleton.
        let mut bad_skeleton = file.rig.clone().expect("saved rig");
        bad_skeleton.bones[1].name = "hips".into();
        let report =
            check_with_rig_file_on(&mesh, &Hair::default(), None, &mesh, Some(&bad_skeleton));
        assert!(!report.ok);
        assert_eq!(report.rig_bones, 4);
        assert_eq!(report.rig_problems, 1);
        assert!(
            report
                .problems
                .iter()
                .any(|problem| problem.starts_with("rig bone 1:")),
            "problems: {:?}",
            report.problems
        );
    }

    #[test]
    fn zero_area_mesh_faces_are_counted() {
        let mesh = Mesh::from_polygons(
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(2.0, 0.0, 0.0),
                Vec3::new(3.0, 0.0, 0.0),
            ],
            vec![vec![0, 1, 2, 3]],
        )
        .unwrap();
        let report = check(&mesh, &Hair::default());
        assert!(!report.ok);
        assert_eq!(report.zero_area_triangles, 2);
        assert!(
            report
                .problems
                .iter()
                .any(|problem| problem.contains("not be triangulated")),
            "problems: {:?}",
            report.problems
        );
    }
}
