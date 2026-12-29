//! Cloth conversion, solver and collision tests.

use std::collections::BTreeSet;

use glam::{Vec2, Vec3};

use crate::mesh::{FaceId, Mesh, Polys, Selection, VertId, ops, primitives, validate};

use super::collision::{CACHE_REACH, CandidateCache, Collider};
use super::convert::{convert, islands};
use super::solver::{ClothOptions, DT, settle, settle_with_hook};
use super::{DEFAULT_RESOLUTION, DEFAULT_THICKNESS, prepare, solve};

/// The default 1 m cube with its bottom face and a circle on each of two
/// opposing sides removed, leaving an open shell.
fn cut_cube_shell() -> Mesh {
    let mut mesh = primitives::cube(1.0);
    let bottom = (0..mesh.face_count())
        .map(|i| FaceId::new(i as u32))
        .find(|f| mesh.face_normal(*f).dot(Vec3::NEG_Y) > 0.9)
        .expect("bottom face");
    ops::delete(&mut mesh, &Selection::faces([bottom])).expect("delete bottom");
    for (normal, centre) in [
        (Vec3::X, Vec3::new(0.5, 0.0, 0.0)),
        (Vec3::NEG_X, Vec3::new(-0.5, 0.0, 0.0)),
    ] {
        let draw = ops::Draw {
            shape: ops::Shape::Circle,
            normal,
            points: vec![centre, centre + Vec3::Y * 0.25],
            segments: 8,
            close: true,
            separate: false,
        };
        let region = ops::draw(&mut mesh, &draw).expect("draw circle");
        ops::delete(&mut mesh, &region).expect("delete circle");
    }
    mesh
}

/// The cut cube shell with a circular hole in its top face.
fn cut_cube_shell_with_top_hole(radius: f32) -> Mesh {
    let mut mesh = cut_cube_shell();
    let draw = ops::Draw {
        shape: ops::Shape::Circle,
        normal: Vec3::Y,
        points: vec![Vec3::new(0.0, 0.5, 0.0), Vec3::new(radius, 0.5, 0.0)],
        segments: 8,
        close: true,
        separate: false,
    };
    let region = ops::draw(&mut mesh, &draw).expect("draw top hole");
    ops::delete(&mut mesh, &region).expect("delete top hole");
    mesh
}

fn combine(a: &Mesh, b: &Mesh) -> Mesh {
    let mut polys = a.to_polys();
    let other = b.to_polys();
    let base = polys.positions.len() as u32;
    polys.positions.extend(other.positions);
    polys.faces.extend(
        other
            .faces
            .iter()
            .map(|f| f.iter().map(|v| v + base).collect()),
    );
    polys.to_mesh().expect("combined mesh")
}

/// A 0.3 m square sheet above a 0.08 m closed cube centred under it. Every
/// sheet vertex is over 0.1 m from the cube, so only edge or face contact
/// can hold the sheet up.
fn sheet_over_small_cube(height: f32) -> Mesh {
    let mut sheet = primitives::plane(0.3, 1);
    sheet.translate(Vec3::Y * height);
    combine(&sheet, &primitives::cube(0.08))
}

/// A 0.3 m square sheet above a wide 0.04 m thick closed plate.
fn sheet_over_thin_plate(height: f32) -> Mesh {
    let mut sheet = primitives::plane(0.3, 1);
    sheet.translate(Vec3::Y * height);
    combine(&sheet, &primitives::cylinder(0.25, 0.04, 16))
}

fn cloth_vertex_heights(mesh: &Mesh) -> (f32, f32) {
    let mut low = f32::INFINITY;
    let mut high = f32::NEG_INFINITY;
    for (faces, open) in islands(mesh) {
        if !open {
            continue;
        }
        for face in faces {
            for vert in mesh.face_verts(face) {
                let y = mesh.position(vert).y;
                low = low.min(y);
                high = high.max(y);
            }
        }
    }
    (low, high)
}

/// Outward triangles and normals of a closed mesh, as the solver builds them.
fn solid_tris(mesh: &Mesh) -> (Vec<[Vec3; 3]>, Vec<Vec3>) {
    let polys = mesh.to_polys();
    let mut tris = Vec::new();
    let mut normals = Vec::new();
    for face in &polys.faces {
        for i in 1..face.len() - 1 {
            let a = polys.positions[face[0] as usize];
            let b = polys.positions[face[i] as usize];
            let c = polys.positions[face[i + 1] as usize];
            let normal = (b - a).cross(c - a).normalize();
            tris.push([a, b, c]);
            normals.push(normal);
        }
    }
    (tris, normals)
}

#[test]
fn converting_a_shell_adds_cloth_triangles_and_keeps_objects() {
    let mut shell = cut_cube_shell();
    shell.translate(Vec3::Y * 1.1);
    assert!(!shell.boundary_edges().is_empty());
    let sphere = primitives::icosphere(0.35, 1);
    let mut mesh = combine(&shell, &sphere);
    let before_bounds = mesh.bounds().unwrap();
    let selected = convert(&mut mesh, &Selection::default(), DEFAULT_RESOLUTION).expect("convert");
    assert!(validate::check(&mesh).is_ok());
    let report = validate::check(&mesh);
    assert!(report.boundary_edges > 0, "the shell stays open");
    assert!(!selected.faces.is_empty());
    let after_bounds = mesh.bounds().unwrap();
    assert!((before_bounds.0 - after_bounds.0).length() < 1e-4);
    assert!((before_bounds.1 - after_bounds.1).length() < 1e-4);
    assert!(report.faces > 300, "the shell is refined");
}

#[test]
fn a_top_hole_shell_drapes_over_a_larger_sphere() {
    // The sphere is wider than the top hole, so it cannot pass through the
    // hole. The sheet sides should hang almost straight down from the
    // sphere's widest edge, instead of flaring out like a stiff box.
    let hole_radius = 0.2;
    let sphere_radius = 0.5;
    assert!(hole_radius < sphere_radius);
    let mut shell = cut_cube_shell_with_top_hole(hole_radius);
    shell.translate(Vec3::Y * 1.1);
    let start_y = shell.bounds().unwrap().1.y;
    let sphere = primitives::icosphere(sphere_radius, 2);
    let mut mesh = combine(&shell, &sphere);
    convert(&mut mesh, &Selection::default(), DEFAULT_RESOLUTION).expect("convert");
    let report = settle(&mut mesh, &ClothOptions::default()).expect("settle");
    assert!(validate::check(&mesh).is_ok());
    assert!(report.resting, "the cloth did not rest: {report:?}");
    assert!(
        report.contacts > 0,
        "nothing touches the sphere: {report:?}"
    );
    let mut cloth_positions = Vec::new();
    for (faces, open) in islands(&mesh) {
        if open {
            for face in faces {
                for vert in mesh.face_verts(face) {
                    cloth_positions.push(mesh.position(vert));
                }
            }
        }
    }
    let min_radius = cloth_positions
        .iter()
        .map(|p| p.length())
        .fold(f32::INFINITY, f32::min);
    let max_radius = cloth_positions
        .iter()
        .map(|p| p.length())
        .fold(0.0f32, f32::max);
    let (min, max) = mesh.bounds().unwrap();
    cloth_positions.sort_by(|a, b| a.y.total_cmp(&b.y));
    let lowest = cloth_positions[0];
    let lowest_radius = Vec2::new(lowest.x, lowest.z).length();
    let low_count = (cloth_positions.len() / 10).max(1);
    let low_radius = cloth_positions[..low_count]
        .iter()
        .map(|p| Vec2::new(p.x, p.z).length())
        .sum::<f32>()
        / low_count as f32;
    assert!(
        min_radius >= sphere_radius,
        "cloth poked into the larger sphere: {min_radius}"
    );
    assert!(
        max_radius <= sphere_radius * 2.0,
        "the cloth sides flare away from the sphere: {max_radius}"
    );
    assert!(
        max.y < start_y && (max.y - (sphere_radius + DEFAULT_THICKNESS)).abs() < 0.06,
        "the top rests on the larger sphere: {max:?}"
    );
    assert!(
        min.y < -0.5,
        "the shell drapes down around the larger sphere: {min:?}"
    );
    assert!(
        lowest_radius <= sphere_radius + 0.06,
        "the lowest vertex hangs away from the sphere edge: {lowest:?}"
    );
    assert!(
        low_radius <= sphere_radius + 0.05,
        "the lower cloth is not nearly vertical from the sphere edge: {low_radius}"
    );
}

#[test]
fn a_cut_cube_shell_falls_and_rests_on_a_sphere() {
    let mut shell = cut_cube_shell();
    shell.translate(Vec3::Y * 1.1);
    let start_y = shell.bounds().unwrap().1.y;
    let sphere = primitives::icosphere(0.35, 2);
    let sphere_faces = sphere.face_count();
    let mut mesh = combine(&shell, &sphere);
    convert(&mut mesh, &Selection::default(), DEFAULT_RESOLUTION).expect("convert");
    let objects_before: Vec<(VertId, Vec3)> = islands(&mesh)
        .into_iter()
        .filter(|(_, open)| !*open)
        .flat_map(|(faces, _)| faces)
        .flat_map(|f| mesh.face_verts(f))
        .map(|v| (v, mesh.position(v)))
        .collect();
    let vertices_before = mesh.vert_count();
    let report = settle(&mut mesh, &ClothOptions::default()).expect("settle");
    assert!(validate::check(&mesh).is_ok());
    assert_eq!(
        mesh.vert_count(),
        vertices_before,
        "settling keeps topology"
    );
    for (vert, before) in objects_before {
        assert_eq!(mesh.position(vert), before, "the sphere object stays fixed");
    }
    let cloth_islands: Vec<BTreeSet<FaceId>> = islands(&mesh)
        .into_iter()
        .filter(|(_, open)| *open)
        .map(|(faces, _)| faces)
        .collect();
    assert_eq!(cloth_islands.len(), 1, "one open cloth shell");
    let cloth_verts: BTreeSet<VertId> = cloth_islands[0]
        .iter()
        .flat_map(|f| mesh.face_verts(*f))
        .collect();
    let cloth_positions: Vec<Vec3> = cloth_verts.iter().map(|v| mesh.position(*v)).collect();
    let min_radius = cloth_positions
        .iter()
        .map(|p| p.length())
        .fold(f32::INFINITY, f32::min);
    let max_radius = cloth_positions
        .iter()
        .map(|p| p.length())
        .fold(0.0f32, f32::max);
    let (min, max) = mesh.bounds().unwrap();
    assert!(report.resting, "the cloth did not rest: {report:?}");
    assert!(
        report.contacts > 0,
        "nothing touches the sphere: {report:?}"
    );
    assert_eq!(report.object_faces, sphere_faces);
    assert_eq!(report.cloth_verts, cloth_verts.len());
    assert!(report.seconds < ClothOptions::default().seconds);
    assert!(
        min_radius >= 0.35,
        "cloth poked into the sphere: {min_radius}"
    );
    assert!(
        max_radius > 1.0,
        "the cloth sides hang away from the sphere: {max_radius}"
    );
    assert!(
        max.y < start_y && (max.y - (0.35 + DEFAULT_THICKNESS)).abs() < 0.05,
        "the top rests on the sphere: {max:?}"
    );
    assert!(
        min.y < -0.5,
        "the shell drapes down around the sphere: {min:?}"
    );
}

#[test]
fn a_reversed_solid_still_supports_cloth() {
    let mut polys = primitives::cube(1.0).to_polys();
    for face in &mut polys.faces {
        face.reverse();
    }
    let solid = polys.to_mesh().expect("reversed cube");
    let mut sheet = primitives::plane(0.6, 2);
    sheet.translate(Vec3::Y * 1.0);
    let mut mesh = combine(&sheet, &solid);
    let report = settle(&mut mesh, &ClothOptions::default()).expect("settle");
    assert!(validate::check(&mesh).is_ok());
    assert!(report.resting, "the sheet did not rest: {report:?}");
    assert!(report.contacts > 0, "{report:?}");
    let cloth_y: Vec<f32> = islands(&mesh)
        .into_iter()
        .filter(|(_, open)| *open)
        .flat_map(|(faces, _)| faces)
        .flat_map(|f| mesh.face_verts(f))
        .map(|v| mesh.position(v).y)
        .collect();
    let low = cloth_y.iter().copied().fold(f32::INFINITY, f32::min);
    let high = cloth_y.iter().copied().fold(0.0f32, f32::max);
    assert!(low > 0.5, "the sheet rests on the cube top: {low}");
    assert!(high < 0.6, "the sheet did not fall through: {high}");
}

#[test]
fn cloth_edges_catch_small_object_edges() {
    // The cloth edge passes 0.015 m below the middle of an object edge.
    // Every vertex of both triangles is more than 0.02 m from the other
    // triangle, so only the edge-to-edge test can find this contact.
    let cloth = [
        Vec3::new(-1.0, 0.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(2.0, 0.0, 0.1),
    ];
    let object = [
        Vec3::new(0.0, 0.015, -1.0),
        Vec3::new(0.0, 0.015, 1.0),
        Vec3::new(0.0, 1.0, 0.0),
    ];
    let normal = (object[1] - object[0])
        .cross(object[2] - object[0])
        .normalize();
    let collider = Collider::new(vec![object], vec![normal], 0.02);
    let mut corners = cloth;
    let applied = collider.push_triangle_out(&mut corners, 0.02, &[0]);
    assert!(applied[0].is_some() && applied[1].is_some());
    assert!(applied[2].is_none(), "the far corner does not move");
    assert!(corners[0].y < cloth[0].y - 1e-3);
    assert_eq!(corners[2], cloth[2]);
}

#[test]
fn a_large_solver_correction_refreshes_the_candidate_cache() {
    let object = [
        Vec3::new(0.0, -0.5, -0.5),
        Vec3::new(0.0, -0.5, 0.5),
        Vec3::new(0.0, 0.5, 0.0),
    ];
    let normal = (object[1] - object[0])
        .cross(object[2] - object[0])
        .normalize();
    let thickness = 0.02;
    let collider = Collider::new(vec![object], vec![normal], thickness);
    let tris = [[0usize, 1, 2]];
    let mut positions = [
        Vec3::new(-0.5, 0.0, -0.05),
        Vec3::new(-0.5, 0.0, 0.05),
        Vec3::new(-0.5, 0.05, 0.0),
    ];
    let mut cache = CandidateCache::default();
    cache.rebuild(&collider, &positions, &tris, thickness);
    assert!(
        cache.nearby(0).is_empty(),
        "the far triangle has no candidates"
    );

    // A small move inside the safe margin keeps the old cache.
    let mut nudged = positions;
    for p in &mut nudged {
        p.x += thickness * (CACHE_REACH - 1.0) * 0.5;
    }
    assert!(
        !cache.refresh_if_needed(&collider, &nudged, &tris, thickness),
        "a small move does not rebuild the cache"
    );

    // A large solver correction moves the triangle across the safe margin
    // and onto the object.
    positions = [
        Vec3::new(-0.01, 0.0, -0.05),
        Vec3::new(0.01, 0.0, 0.05),
        Vec3::new(0.0, 0.05, 0.0),
    ];
    assert!(
        cache.refresh_if_needed(&collider, &positions, &tris, thickness),
        "the large correction rebuilds the cache"
    );
    assert!(
        !cache.nearby(0).is_empty(),
        "the refreshed cache finds the object"
    );
    let mut corners = positions;
    let applied = collider.push_triangle_out(&mut corners, thickness, cache.nearby(0));
    assert!(
        applied.iter().any(Option::is_some),
        "the collision catches the triangle after the refresh"
    );
}

#[test]
fn the_cache_refreshes_when_only_the_last_vertex_moves_past_the_margin() {
    let object = [
        Vec3::new(0.0, -0.5, -0.5),
        Vec3::new(0.0, -0.5, 0.5),
        Vec3::new(0.0, 0.5, 0.0),
    ];
    let normal = (object[1] - object[0])
        .cross(object[2] - object[0])
        .normalize();
    let thickness = 0.02;
    let collider = Collider::new(vec![object], vec![normal], thickness);
    let tris = [[0usize, 1, 2]];
    let mut positions = [
        Vec3::new(-0.5, 0.0, -0.05),
        Vec3::new(-0.5, 0.0, 0.05),
        Vec3::new(-0.5, 0.05, 0.0),
    ];
    let mut cache = CandidateCache::default();
    cache.rebuild(&collider, &positions, &tris, thickness);
    let margin = thickness * (CACHE_REACH - 1.0);
    positions[2].x += margin * 2.0;
    assert!(
        cache.refresh_if_needed(&collider, &positions, &tris, thickness),
        "the moved last vertex rebuilds the cache"
    );
    assert!(
        !cache.refresh_if_needed(&collider, &positions, &tris, thickness),
        "the refreshed snapshot matches the current positions"
    );
}

#[test]
fn the_cache_refreshes_when_a_vertex_moves_inside_its_triangle_box() {
    let object = [
        Vec3::new(0.0, -0.5, -0.5),
        Vec3::new(0.0, -0.5, 0.5),
        Vec3::new(0.0, 0.5, 0.0),
    ];
    let normal = (object[1] - object[0])
        .cross(object[2] - object[0])
        .normalize();
    let thickness = 0.02;
    let collider = Collider::new(vec![object], vec![normal], thickness);
    let tris = [[0usize, 1, 2]];
    let mut positions = [
        Vec3::new(-1.0, 0.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(0.0, 0.0, 1.0),
    ];
    let mut cache = CandidateCache::default();
    cache.rebuild(&collider, &positions, &tris, thickness);
    let margin = thickness * (CACHE_REACH - 1.0);
    positions[2].x += margin * 2.0;
    assert!(
        cache.refresh_if_needed(&collider, &positions, &tris, thickness),
        "the vertex check rebuilds early inside an unchanged triangle box"
    );
}

#[test]
fn the_solver_refreshes_the_cache_after_a_forced_large_correction() {
    // A 1 m x 0.3 m strip starts left of a 0.2 m cube. The hook compresses
    // its X coordinates near x = -0.2, still out of reach of the cube.
    // Structural constraints then stretch it back to its rest length,
    // moving its face over the cube. Every strip vertex stays far from the
    // cube, so only the face pass can hold it up. A refresh before
    // constraints or no refresh leaves the cache empty and misses the cube.
    let strip = Polys::new(
        vec![
            Vec3::new(-1.3, 0.11, -0.15),
            Vec3::new(-1.3, 0.11, 0.15),
            Vec3::new(-0.3, 0.11, 0.15),
            Vec3::new(-0.3, 0.11, -0.15),
        ],
        vec![vec![0, 1, 2, 3]],
    )
    .to_mesh()
    .expect("strip");
    let mut mesh = combine(&strip, &primitives::cube(0.2));
    let options = ClothOptions {
        gravity: 0.0,
        iterations: 1,
        seconds: DT,
        ..ClothOptions::default()
    };
    let report = settle_with_hook(&mut mesh, &options, |positions| {
        for position in positions {
            let side = if position.x < -0.8 { -1.0 } else { 1.0 };
            position.x = -0.2 + side * 0.005;
        }
    })
    .expect("settle");
    assert!(validate::check(&mesh).is_ok());
    assert!(
        report.contacts > 0,
        "the constraint correction missed the cube: {report:?}"
    );
    let (low, high) = cloth_vertex_heights(&mesh);
    assert!(
        high >= 0.1 + DEFAULT_THICKNESS - 0.005,
        "the strip fell through the cube after the constraint correction: low {low}, high {high}"
    );
}

#[test]
fn a_cloth_triangle_inside_a_solid_is_pushed_out() {
    let (tris, normals) = solid_tris(&primitives::cube(0.2));
    let collider = Collider::new(tris, normals, 0.02);
    let mut point = Vec3::ZERO;
    collider
        .recover_deep(&mut point, 0.02)
        .expect("the buried point is recovered");
    assert!(
        point.x.abs().max(point.y.abs()).max(point.z.abs()) >= 0.1 - 1e-3,
        "the point stays inside: {point:?}"
    );

    let mut cloth = [
        Vec3::new(-0.02, 0.0, 0.0),
        Vec3::new(0.02, 0.0, 0.0),
        Vec3::new(0.0, 0.02, 0.0),
    ];
    let candidates: Vec<usize> = (0..collider.triangle_count()).collect();
    let applied = collider.push_triangle_out(&mut cloth, 0.02, &candidates);
    assert!(applied.iter().all(Option::is_some));
    for corner in cloth {
        assert!(
            corner.x.abs().max(corner.y.abs()).max(corner.z.abs()) >= 0.1 - 1e-3,
            "a cloth corner stays inside: {corner:?}"
        );
    }
}

#[test]
fn a_large_buried_triangle_recovers_to_its_nearest_face() {
    let (tris, normals) = solid_tris(&primitives::cube(0.2));
    let thickness = 0.02;
    let collider = Collider::new(tris, normals, thickness);
    // One corner overlaps the +X face box, so the overlapping face tests run
    // but fail the behind-the-plane test there. The centroid is nearer the +Y
    // face, which is outside that box, so recovery must search past the
    // overlapping candidates.
    let mut cloth = [
        Vec3::new(0.095, 0.05, 0.0),
        Vec3::new(-0.06, 0.055, -0.01),
        Vec3::new(-0.05, 0.045, 0.01),
    ];
    let candidates: Vec<usize> = (0..collider.triangle_count()).collect();
    let applied = collider.push_triangle_out(&mut cloth, thickness, &candidates);
    assert!(
        applied.iter().all(Option::is_some),
        "the buried triangle stays buried: {applied:?}"
    );
    for corner in cloth {
        assert!(
            corner.y > 0.1,
            "the triangle did not recover to the +Y face: {corner:?}"
        );
    }
}

#[test]
fn a_large_buried_triangle_recovers_in_a_two_object_scene() {
    // Two closed cubes make the collider non-convex, so recovery cannot use
    // the convex inside test. The nearest +Y face of the first cube lies
    // outside the overlapping candidate face box.
    let mut other = primitives::cube(0.2);
    other.translate(Vec3::new(0.6, 0.0, 0.0));
    let scene = combine(&primitives::cube(0.2), &other);
    let (tris, normals) = solid_tris(&scene);
    let thickness = 0.02;
    let collider = Collider::new(tris, normals, thickness);
    let mut cloth = [
        Vec3::new(0.095, 0.05, 0.0),
        Vec3::new(-0.06, 0.055, -0.01),
        Vec3::new(-0.05, 0.045, 0.01),
    ];
    let candidates: Vec<usize> = (0..collider.triangle_count()).collect();
    let applied = collider.push_triangle_out(&mut cloth, thickness, &candidates);
    assert!(
        applied.iter().all(Option::is_some),
        "the buried triangle stays buried: {applied:?}"
    );
    for corner in cloth {
        assert!(
            corner.y > 0.1,
            "the triangle did not recover to the +Y face: {corner:?}"
        );
    }
}

#[test]
fn a_cloth_shell_starting_inside_a_solid_is_pushed_out() {
    let mut sheet = primitives::plane(0.06, 1);
    sheet.translate(Vec3::Y * 0.0);
    let mut mesh = combine(&sheet, &primitives::cube(0.2));
    let options = ClothOptions {
        seconds: 1.0,
        ..ClothOptions::default()
    };
    let report = settle(&mut mesh, &options).expect("settle");
    assert!(validate::check(&mesh).is_ok());
    assert!(report.cloth_verts > 0);
    let mut cloth_verts = BTreeSet::new();
    for (faces, open) in islands(&mesh) {
        if open {
            for face in faces {
                cloth_verts.extend(mesh.face_verts(face));
            }
        }
    }
    for vert in cloth_verts {
        let p = mesh.position(vert);
        assert!(
            p.x.abs() >= 0.1 - 1e-3 || p.y.abs() >= 0.1 - 1e-3 || p.z.abs() >= 0.1 - 1e-3,
            "the cloth stays inside the solid: {p:?}"
        );
    }
}

#[test]
fn small_objects_under_face_interiors_hold_cloth() {
    let mut mesh = sheet_over_small_cube(0.45);
    let report = settle(&mut mesh, &ClothOptions::default()).expect("settle");
    assert!(validate::check(&mesh).is_ok());
    assert!(report.resting, "the cloth did not rest: {report:?}");
    assert!(report.contacts > 0, "nothing touches the cube: {report:?}");
    let (low, high) = cloth_vertex_heights(&mesh);
    assert!(low > 0.04, "the cloth fell through the small cube: {low}");
    assert!(high < 0.15, "the cloth slid off the small cube: {high}");
}

#[test]
fn a_fast_drop_does_not_tunnel_through_a_thin_object() {
    let mut mesh = sheet_over_thin_plate(0.7);
    let options = ClothOptions {
        gravity: 600.0,
        ..ClothOptions::default()
    };
    let report = settle(&mut mesh, &options).expect("settle");
    assert!(validate::check(&mesh).is_ok());
    assert!(report.resting, "the fast cloth did not rest: {report:?}");
    assert!(report.seconds < options.seconds, "{report:?}");
    assert!(report.contacts > 0, "nothing touches the plate: {report:?}");
    let (low, high) = cloth_vertex_heights(&mesh);
    assert!(low > 0.04, "the fast cloth tunneled through: {low}");
    assert!(high < 0.15, "the fast cloth bounced away: {high}");
}

#[test]
fn a_closed_solid_is_not_a_shell() {
    let mut cube = primitives::cube(1.0);
    let before = cube.clone();
    assert!(convert(&mut cube, &Selection::default(), DEFAULT_RESOLUTION).is_err());
    assert_eq!(cube, before);
    assert!(settle(&mut cube, &ClothOptions::default()).is_err());
    assert_eq!(cube, before);

    let mut shell = cut_cube_shell();
    let before = shell.clone();
    let defaults = ClothOptions::default();
    for bad in [
        ClothOptions {
            iterations: 0,
            ..defaults
        },
        ClothOptions {
            damping: 1.5,
            ..defaults
        },
        ClothOptions {
            friction: -0.1,
            ..defaults
        },
        ClothOptions {
            rest_speed: 0.0,
            ..defaults
        },
    ] {
        assert!(settle(&mut shell, &bad).is_err(), "{bad:?}");
        assert_eq!(shell, before);
    }
}

#[test]
fn prepared_setup_matches_settle_after_cpu_solve() {
    let options = ClothOptions::default();
    let mut expected_mesh = sheet_over_small_cube(0.45);
    let expected = settle(&mut expected_mesh, &options).expect("settle");

    let mut mesh = sheet_over_small_cube(0.45);
    let mut setup = prepare(&mesh, &options).expect("prepare");
    assert_eq!(setup.options(), &options);
    assert_eq!(setup.positions().len(), 4);
    assert_eq!(setup.cloth_tris().len(), 2);
    assert_eq!(setup.constraints().len(), 5);
    assert_eq!(setup.object_tris().len(), 12);
    assert_eq!(setup.object_normals().len(), 12);
    assert!(setup.collision_bounds().is_some());
    assert_eq!(setup.object_tri_bounds().len(), 12);
    let grid = setup.collision_grid();
    assert_eq!(grid.cells.len(), grid.dims.iter().product::<usize>());
    assert!(grid.cells.iter().any(|cell| !cell.is_empty()));

    let report = solve(&mut setup);
    assert_eq!(report, expected);
    setup.write_back(&mut mesh);
    assert_eq!(mesh, expected_mesh);

    // A fast drop uses adaptive substeps.
    let fast = ClothOptions {
        gravity: 600.0,
        ..options
    };
    let mut expected_mesh = sheet_over_thin_plate(0.7);
    let expected = settle(&mut expected_mesh, &fast).expect("settle");
    let mut mesh = sheet_over_thin_plate(0.7);
    let mut setup = prepare(&mesh, &fast).expect("prepare");
    assert_eq!(solve(&mut setup), expected);
    setup.write_back(&mut mesh);
    assert_eq!(mesh, expected_mesh);

    // A sheet that starts inside an object uses deep recovery in setup.
    let buried = ClothOptions {
        seconds: 1.0,
        ..options
    };
    let mut sheet = primitives::plane(0.06, 1);
    sheet.translate(Vec3::Y * 0.0);
    let mut expected_mesh = combine(&sheet, &primitives::cube(0.2));
    let expected = settle(&mut expected_mesh, &buried).expect("settle");
    let mut mesh = combine(&sheet, &primitives::cube(0.2));
    let mut setup = prepare(&mesh, &buried).expect("prepare");
    assert_eq!(solve(&mut setup), expected);
    setup.write_back(&mut mesh);
    assert_eq!(mesh, expected_mesh);
}
