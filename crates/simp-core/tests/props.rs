//! Property tests for the six edit ops.
//!
//! Each case builds a random primitive, picks a random selection and runs the
//! op. A result that returns `Ok` must keep every half-edge invariant and pass
//! validation; a result that returns `Err` must leave the mesh unchanged.
//!
//! The generator is a small xorshift with explicit seeds, so a failure names the
//! seed that produced it and the case reruns alone. No extra dependency is
//! needed for a test this small.

use std::collections::BTreeSet;

use glam::Vec3;
use simp_core::{
    Axis, EdgeId, FaceId, Mesh, Mode, Selection, VertId, mesh::validate, ops, primitives,
};

/// Cases per property. Small meshes, so this stays fast.
const CASES: u64 = 400;

// A deterministic random number generator.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// An integer in `0..n`.
    fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next_u64() % n as u64) as usize
        }
    }

    /// A number in `0..1`.
    fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }

    fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }
}

/// A random primitive with a random size and resolution.
fn random_mesh(rng: &mut Rng) -> (&'static str, Mesh) {
    match rng.below(6) {
        0 => ("cube", primitives::cube(rng.range(0.2, 2.0))),
        1 => (
            "plane",
            primitives::plane(rng.range(0.2, 2.0), 1 + rng.below(3) as u32),
        ),
        2 => (
            "cylinder",
            primitives::cylinder(
                rng.range(0.1, 1.0),
                rng.range(0.2, 2.0),
                3 + rng.below(10) as u32,
            ),
        ),
        3 => (
            "cone",
            primitives::cone(
                rng.range(0.1, 1.0),
                rng.range(0.2, 2.0),
                3 + rng.below(10) as u32,
            ),
        ),
        4 => (
            "icosphere",
            primitives::icosphere(rng.range(0.2, 1.0), rng.below(2) as u32),
        ),
        _ => (
            "quadsphere",
            primitives::quad_sphere(rng.range(0.2, 1.0), 1 + rng.below(3) as u32),
        ),
    }
}

/// A random subset, usually non-empty.
fn subset<T: Ord>(rng: &mut Rng, items: impl IntoIterator<Item = T>, density: f32) -> BTreeSet<T> {
    items.into_iter().filter(|_| rng.chance(density)).collect()
}

fn face_set(rng: &mut Rng, mesh: &Mesh) -> BTreeSet<FaceId> {
    let density = rng.range(0.05, 0.9);
    let mut set = subset(
        rng,
        (0..mesh.face_count()).map(|i| FaceId::new(i as u32)),
        density,
    );
    if set.is_empty() && mesh.face_count() > 0 {
        set.insert(FaceId::new(rng.below(mesh.face_count()) as u32));
    }
    set
}

fn edge_set(rng: &mut Rng, mesh: &Mesh) -> BTreeSet<EdgeId> {
    let density = rng.range(0.05, 0.9);
    let mut set = subset(
        rng,
        (0..mesh.edge_count()).map(|i| EdgeId::new(i as u32)),
        density,
    );
    if set.is_empty() && mesh.edge_count() > 0 {
        set.insert(EdgeId::new(rng.below(mesh.edge_count()) as u32));
    }
    set
}

/// A random selection in a random mode.
fn random_selection(rng: &mut Rng, mesh: &Mesh) -> Selection {
    let mode = match rng.below(4) {
        0 => Mode::Vert,
        1 => Mode::Edge,
        2 => Mode::Face,
        _ => Mode::Object,
    };
    let mut out = Selection {
        mode,
        ..Selection::default()
    };
    match mode {
        Mode::Vert => {
            let count = mesh.vert_count();
            let density = rng.range(0.05, 0.9);
            out.verts = subset(rng, (0..count).map(|i| VertId::new(i as u32)), density);
            if out.verts.is_empty() && mesh.vert_count() > 0 {
                out.verts
                    .insert(VertId::new(rng.below(mesh.vert_count()) as u32));
            }
        }
        Mode::Edge => out.edges = edge_set(rng, mesh),
        Mode::Face | Mode::Object => out.faces = face_set(rng, mesh),
    }
    out
}

/// A length scale for the mesh, for picking sizes relative to the shape.
fn scale_of(mesh: &Mesh) -> f32 {
    match mesh.bounds() {
        Some((min, max)) => (max - min).length().max(1e-3),
        None => 1.0,
    }
}

/// Every invariant the rest of the app relies on.
#[track_caller]
fn assert_invariants(mesh: &Mesh, ctx: &str) {
    let report = validate::check(mesh);
    assert!(
        report.is_ok(),
        "{ctx}: validation failed: {:?}",
        report.problems
    );
    assert_eq!(report.verts, mesh.vert_count(), "{ctx}: vert count");
    assert_eq!(report.faces, mesh.face_count(), "{ctx}: face count");

    for p in mesh.positions() {
        assert!(p.is_finite(), "{ctx}: non-finite position {p:?}");
    }

    // Each edge points at its own half-edge, and twins are mutual and opposite.
    for e in 0..mesh.edge_count() {
        let edge = EdgeId::new(e as u32);
        let h = mesh.edge_he(edge);
        assert_eq!(
            mesh.he_edge(h),
            edge,
            "{ctx}: edge {e} stores a foreign half-edge"
        );
        if let Some(twin) = mesh.he_twin(h) {
            assert_eq!(
                mesh.he_twin(twin),
                Some(h),
                "{ctx}: twin of edge {e} is not mutual"
            );
            assert_eq!(
                mesh.he_origin(twin),
                mesh.he_dest(h),
                "{ctx}: twin of edge {e} does not run back"
            );
        }
    }

    // Faces close, have no repeated corner, and have a normal.
    let mut incident: Vec<BTreeSet<EdgeId>> = vec![BTreeSet::new(); mesh.vert_count()];
    for f in 0..mesh.face_count() {
        let face = FaceId::new(f as u32);
        let verts = mesh.face_verts(face);
        assert!(
            verts.len() >= 3,
            "{ctx}: face {f} has {} corners",
            verts.len()
        );
        let unique: BTreeSet<VertId> = verts.iter().copied().collect();
        assert_eq!(
            unique.len(),
            verts.len(),
            "{ctx}: face {f} repeats a corner"
        );
        for v in &verts {
            assert!(
                v.index() < mesh.vert_count(),
                "{ctx}: face {f} uses a lost corner"
            );
        }
        assert!(
            mesh.face_normal(face).length() > 0.5,
            "{ctx}: face {f} has no normal: {:?}",
            mesh.face_positions(face)
        );
        let start = mesh.face_he(face);
        let mut cur = start;
        let mut steps = 0;
        loop {
            let edge = mesh.he_edge(cur);
            incident[mesh.he_origin(cur).index()].insert(edge);
            incident[mesh.he_dest(cur).index()].insert(edge);
            cur = mesh.he_next(cur);
            steps += 1;
            assert!(
                steps <= mesh.half_edge_count(),
                "{ctx}: face {f} loop does not close"
            );
            if cur == start {
                break;
            }
        }
    }

    // The fan walk at a vertex finds exactly the edges the faces put there.
    for (v, edges) in incident.iter().enumerate() {
        let vert = VertId::new(v as u32);
        let walked: BTreeSet<EdgeId> = mesh.vert_edges(vert).into_iter().collect();
        assert_eq!(walked, *edges, "{ctx}: fan at vertex {v} misses an edge");
        assert_eq!(
            mesh.vert_hes_ordered(vert).len(),
            walked.len(),
            "{ctx}: fan at vertex {v} repeats an edge"
        );
    }

    // The draw path agrees with the counts and never panics.
    let tri = mesh.to_triangles();
    assert_eq!(
        tri.triangle_count(),
        mesh.triangle_count(),
        "{ctx}: triangle count"
    );
    assert_eq!(
        tri.positions.len(),
        tri.normals.len(),
        "{ctx}: normal count"
    );
}

#[test]
fn extrude_keeps_invariants() {
    for case in 0..CASES {
        let seed = 0xE000 + case;
        let mut rng = Rng::new(seed);
        let (name, mut mesh) = random_mesh(&mut rng);
        let faces = face_set(&mut rng, &mesh);
        let distance = scale_of(&mesh) * rng.range(-0.5, 0.5);
        let before = mesh.clone();
        let was_closed = mesh.boundary_edges().is_empty();

        match ops::extrude(&mut mesh, &faces, distance) {
            Ok(selection) => {
                let ctx = format!("extrude {name} seed {seed}");
                assert_invariants(&mesh, &ctx);
                assert_eq!(selection.mode, Mode::Face, "{ctx}: mode");
                assert_eq!(selection.faces.len(), faces.len(), "{ctx}: selection size");
                assert!(
                    selection
                        .faces
                        .iter()
                        .all(|f| f.index() < mesh.face_count()),
                    "{ctx}: selected face is gone"
                );
                assert_eq!(
                    mesh.boundary_edges().is_empty(),
                    was_closed,
                    "{ctx}: open or closed the mesh changed"
                );
                assert!(
                    mesh.face_count() >= before.face_count(),
                    "{ctx}: faces were lost"
                );
            }
            Err(err) => {
                assert_eq!(
                    mesh, before,
                    "extrude {name} seed {seed}: error {err} changed the mesh"
                );
            }
        }
    }
}

#[test]
fn inset_keeps_invariants() {
    for case in 0..CASES {
        let seed = 0x1E00 + case;
        let mut rng = Rng::new(seed);
        let (name, mut mesh) = random_mesh(&mut rng);
        let faces = face_set(&mut rng, &mesh);
        let thickness = scale_of(&mesh) * rng.range(0.0, 0.4);
        let before = mesh.clone();
        let was_closed = mesh.boundary_edges().is_empty();

        match ops::inset(&mut mesh, &faces, thickness) {
            Ok(selection) => {
                let ctx = format!("inset {name} seed {seed}");
                assert_invariants(&mesh, &ctx);
                assert_eq!(selection.faces.len(), faces.len(), "{ctx}: selection size");
                assert_eq!(
                    mesh.boundary_edges().is_empty(),
                    was_closed,
                    "{ctx}: open or closed the mesh changed"
                );
                if thickness > 0.0 {
                    assert!(
                        mesh.face_count() > before.face_count(),
                        "{ctx}: no ring was added"
                    );
                }
            }
            Err(err) => {
                assert_eq!(
                    mesh, before,
                    "inset {name} seed {seed}: error {err} changed the mesh"
                );
            }
        }
    }
}

#[test]
fn bevel_keeps_invariants() {
    for case in 0..CASES {
        let seed = 0xB000 + case;
        let mut rng = Rng::new(seed);
        let (name, mut mesh) = random_mesh(&mut rng);
        let edges = edge_set(&mut rng, &mesh);
        let width = scale_of(&mesh) * rng.range(0.01, 0.15);
        let segments = 1 + rng.below(4) as u32;
        let profile = rng.range(0.0, 1.0);
        let before = mesh.clone();
        let was_closed = mesh.boundary_edges().is_empty();
        // A bevel with any interior edge must run, not refuse.
        let cuttable = edges.iter().any(|e| !mesh.is_boundary_edge(*e));

        match ops::bevel(&mut mesh, &edges, width, segments, profile) {
            Ok(selection) => {
                let ctx = format!("bevel {name} seed {seed} segments {segments} profile {profile}");
                assert_invariants(&mesh, &ctx);
                assert_eq!(selection.mode, Mode::Face, "{ctx}: mode");
                assert!(
                    selection
                        .faces
                        .iter()
                        .all(|f| f.index() < mesh.face_count()),
                    "{ctx}: selected face is gone"
                );
                assert!(
                    !selection.faces.is_empty(),
                    "{ctx}: nothing new is selected"
                );
                assert_eq!(
                    mesh.boundary_edges().is_empty(),
                    was_closed,
                    "{ctx}: open or closed the mesh changed"
                );
            }
            Err(err) => {
                assert!(
                    !cuttable,
                    "bevel {name} seed {seed}: refused a selection with an interior edge: {err}"
                );
                assert_eq!(
                    mesh, before,
                    "bevel {name} seed {seed}: error {err} changed the mesh"
                );
            }
        }
    }
}

#[test]
fn loop_cut_keeps_invariants() {
    for case in 0..CASES {
        let seed = 0xC000 + case;
        let mut rng = Rng::new(seed);
        let (name, mut mesh) = random_mesh(&mut rng);
        if mesh.edge_count() == 0 {
            continue;
        }
        let edge = EdgeId::new(rng.below(mesh.edge_count()) as u32);
        let position = rng.range(0.0, 1.0);
        let before = mesh.clone();
        let was_closed = mesh.boundary_edges().is_empty();
        let was_boundary = mesh.is_boundary_edge(edge);

        match ops::loop_cut(&mut mesh, edge, position) {
            Ok(selection) => {
                let ctx = format!("loop cut {name} seed {seed} at {position}");
                assert!(!was_boundary, "{ctx}: a boundary edge was cut");
                assert_invariants(&mesh, &ctx);
                assert_eq!(selection.mode, Mode::Edge, "{ctx}: mode");
                assert!(!selection.edges.is_empty(), "{ctx}: no new loop edge");
                assert_eq!(
                    mesh.boundary_edges().is_empty(),
                    was_closed,
                    "{ctx}: open or closed the mesh changed"
                );
                assert!(
                    mesh.vert_count() > before.vert_count(),
                    "{ctx}: no vertex was added"
                );
            }
            Err(err) => {
                assert_eq!(
                    mesh, before,
                    "loop cut {name} seed {seed}: error {err} changed the mesh"
                );
            }
        }
    }
}

#[test]
fn delete_keeps_invariants() {
    for case in 0..CASES {
        let seed = 0xD000 + case;
        let mut rng = Rng::new(seed);
        let (name, mut mesh) = random_mesh(&mut rng);
        let selection = random_selection(&mut rng, &mesh);
        let before = mesh.clone();

        match ops::delete(&mut mesh, &selection) {
            Ok(out) => {
                let ctx = format!("delete {name} seed {seed}");
                assert_invariants(&mesh, &ctx);
                assert!(out.is_empty(), "{ctx}: delete leaves nothing selected");
                assert!(
                    mesh.face_count() < before.face_count(),
                    "{ctx}: no face was removed"
                );
            }
            Err(err) => {
                assert_eq!(
                    mesh, before,
                    "delete {name} seed {seed}: error {err} changed the mesh"
                );
            }
        }
    }
}

#[test]
fn merge_keeps_invariants() {
    for case in 0..CASES {
        let seed = 0xF000 + case;
        let mut rng = Rng::new(seed);
        let (name, mut mesh) = random_mesh(&mut rng);
        let distance = scale_of(&mesh) * rng.range(0.0005, 0.4);
        let before = mesh.clone();

        match ops::merge_by_distance(&mut mesh, distance) {
            Ok(out) => {
                let ctx = format!("merge {name} seed {seed} at {distance}");
                assert_invariants(&mesh, &ctx);
                assert!(out.is_empty(), "{ctx}: merge leaves nothing selected");
                if !mesh.is_empty() {
                    assert!(
                        mesh.vert_count() <= before.vert_count(),
                        "{ctx}: vertices were added"
                    );
                }
            }
            Err(err) => {
                assert_eq!(
                    mesh, before,
                    "merge {name} seed {seed}: error {err} changed the mesh"
                );
            }
        }
    }
}

#[test]
fn mirror_keeps_invariants() {
    for case in 0..CASES {
        let seed = 0xA000 + case;
        let mut rng = Rng::new(seed);
        let (name, mut mesh) = random_mesh(&mut rng);
        // Move the shape so it can sit on the plane, straddle it, or clear it.
        let offset = Vec3::new(
            rng.range(-1.0, 1.0),
            rng.range(-1.0, 1.0),
            rng.range(-1.0, 1.0),
        ) * scale_of(&mesh)
            * 0.5;
        mesh.translate(offset);
        let axis = match rng.below(3) {
            0 => Axis::X,
            1 => Axis::Y,
            _ => Axis::Z,
        };
        let weld = rng.chance(0.5);
        let before = mesh.clone();

        match ops::mirror(&mut mesh, axis, weld) {
            Ok(selection) => {
                let ctx = format!("mirror {name} seed {seed} {axis:?} weld {weld}");
                assert_invariants(&mesh, &ctx);
                assert_eq!(selection.mode, Mode::Face, "{ctx}: mode");
                assert!(
                    !selection.faces.is_empty(),
                    "{ctx}: no mirrored face is selected"
                );
                assert!(
                    mesh.face_count() >= before.face_count(),
                    "{ctx}: faces were lost"
                );
            }
            Err(err) => {
                assert_eq!(
                    mesh, before,
                    "mirror {name} seed {seed}: error {err} changed the mesh"
                );
            }
        }
    }
}

/// A short random chain, so the ops meet the topology the other ops leave.
#[test]
fn a_random_op_chain_keeps_invariants() {
    for case in 0..CASES {
        let seed = 0x6000 + case;
        let mut rng = Rng::new(seed);
        let (name, mut mesh) = random_mesh(&mut rng);
        let mut log = vec![name.to_string()];

        for step in 0..6 {
            if mesh.is_empty() || mesh.face_count() > 600 {
                break;
            }
            let scale = scale_of(&mesh);
            let result = match rng.below(7) {
                0 => {
                    log.push("extrude".into());
                    let faces = face_set(&mut rng, &mesh);
                    ops::extrude(&mut mesh, &faces, scale * rng.range(-0.3, 0.3))
                }
                1 => {
                    log.push("inset".into());
                    let faces = face_set(&mut rng, &mesh);
                    ops::inset(&mut mesh, &faces, scale * rng.range(0.0, 0.2))
                }
                2 => {
                    log.push("bevel".into());
                    let edges = edge_set(&mut rng, &mesh);
                    ops::bevel(
                        &mut mesh,
                        &edges,
                        scale * rng.range(0.01, 0.08),
                        1 + rng.below(2) as u32,
                        rng.range(0.0, 1.0),
                    )
                }
                3 => {
                    log.push("loop cut".into());
                    let edge = EdgeId::new(rng.below(mesh.edge_count()) as u32);
                    ops::loop_cut(&mut mesh, edge, rng.range(0.0, 1.0))
                }
                4 => {
                    log.push("delete".into());
                    let selection = random_selection(&mut rng, &mesh);
                    ops::delete(&mut mesh, &selection)
                }
                5 => {
                    log.push("merge".into());
                    ops::merge_by_distance(&mut mesh, scale * rng.range(0.0005, 0.05))
                }
                _ => {
                    let axis = match rng.below(3) {
                        0 => Axis::X,
                        1 => Axis::Y,
                        _ => Axis::Z,
                    };
                    let weld = rng.chance(0.5);
                    log.push(format!("mirror {axis:?} weld {weld}"));
                    ops::mirror(&mut mesh, axis, weld)
                }
            };
            let ctx = format!("seed {seed} step {step}: {}", log.join(" -> "));
            if let Err(err) = result {
                // A refusal is fine, but the mesh must still be intact.
                let report = validate::check(&mesh);
                assert!(
                    report.is_ok(),
                    "{ctx}: refused with {err}, but the mesh broke"
                );
                continue;
            }
            assert_invariants(&mesh, &ctx);
        }
    }
}
