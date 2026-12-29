//! The six v1 primitives: cube, plane, cylinder, cone, icosphere, quad sphere.
//!
//! Every primitive is built from quads where it can be, sits on the ground
//! (lowest point at y = 0) when it is a solid, and has outward normals.

use glam::Vec3;

use super::Mesh;

/// Smallest dimension a primitive keeps, so a zero size still builds a mesh.
const EPS: f32 = 1e-4;

/// Look up a low-poly primitive by its command name.
pub fn by_name(name: &str, size: f32) -> Option<Mesh> {
    by_name_with_poly(name, size, super::generate::PolyCount::Low)
}

/// Look up a primitive by its command name and polygon budget. High-poly
/// rims get more sides and curved shapes get more segments; the cube and the
/// plane keep their topology (the plane gets a 4x4 grid at high).
pub fn by_name_with_poly(name: &str, size: f32, poly: super::generate::PolyCount) -> Option<Mesh> {
    use super::generate::PolyCount;
    let high = poly == PolyCount::High;
    match name {
        "cube" => Some(cube(size)),
        "plane" => Some(plane(size, if high { 4 } else { 1 })),
        "cylinder" => Some(cylinder(size * 0.5, size, if high { 32 } else { 16 })),
        "cone" => Some(cone(size * 0.5, size, if high { 32 } else { 16 })),
        "icosphere" => Some(icosphere(size * 0.5, if high { 2 } else { 1 })),
        "quadsphere" => Some(quad_sphere(size * 0.5, if high { 3 } else { 2 })),
        _ => None,
    }
}

fn build(positions: Vec<Vec3>, faces: Vec<Vec<u32>>) -> Mesh {
    Mesh::from_polygons(positions, faces).expect("a primitive is manifold")
}

/// A cube with edge length `size`, centred on the origin.
pub fn cube(size: f32) -> Mesh {
    let h = size.abs().max(EPS) * 0.5;
    let positions = vec![
        Vec3::new(-h, -h, h),
        Vec3::new(h, -h, h),
        Vec3::new(h, h, h),
        Vec3::new(-h, h, h),
        Vec3::new(-h, -h, -h),
        Vec3::new(h, -h, -h),
        Vec3::new(h, h, -h),
        Vec3::new(-h, h, -h),
    ];
    let faces = vec![
        vec![0, 1, 2, 3], // +Z
        vec![5, 4, 7, 6], // -Z
        vec![4, 0, 3, 7], // -X
        vec![1, 5, 6, 2], // +X
        vec![3, 2, 6, 7], // +Y
        vec![4, 5, 1, 0], // -Y
    ];
    build(positions, faces)
}

/// A plane on the XZ axes (Y up), `size` metres wide, `segments` cells per side.
pub fn plane(size: f32, segments: u32) -> Mesh {
    let size = size.abs().max(EPS);
    let n = segments.max(1);
    let half = size * 0.5;
    let step = size / n as f32;
    let stride = n + 1;
    let index = |i: u32, j: u32| j * stride + i;

    let mut positions = Vec::with_capacity((stride * stride) as usize);
    for j in 0..=n {
        for i in 0..=n {
            positions.push(Vec3::new(
                -half + i as f32 * step,
                0.0,
                -half + j as f32 * step,
            ));
        }
    }

    let mut faces = Vec::with_capacity((n * n) as usize);
    for j in 0..n {
        for i in 0..n {
            // Counter-clockwise seen from +Y.
            faces.push(vec![
                index(i, j),
                index(i, j + 1),
                index(i + 1, j + 1),
                index(i + 1, j),
            ]);
        }
    }
    build(positions, faces)
}

/// A cylinder around the Y axis, base at y = 0, with `sides` side quads and one
/// n-gon cap on each end.
pub fn cylinder(radius: f32, height: f32, sides: u32) -> Mesh {
    let r = radius.abs().max(EPS);
    let h = height.abs().max(EPS);
    let s = sides.clamp(3, 64);
    let ring = |y: f32| -> Vec<Vec3> {
        (0..s)
            .map(|i| {
                let a = std::f32::consts::TAU * i as f32 / s as f32;
                Vec3::new(r * a.cos(), y, r * a.sin())
            })
            .collect()
    };

    let mut positions = ring(0.0);
    positions.extend(ring(h));

    let bottom = |i: u32| i;
    let top = |i: u32| s + i;

    let mut faces = Vec::with_capacity(s as usize + 2);
    for i in 0..s {
        let j = (i + 1) % s;
        faces.push(vec![bottom(i), top(i), top(j), bottom(j)]);
    }
    // The top cap must face +Y, so it winds against the ring order.
    faces.push((0..s).rev().map(top).collect());
    // Bottom cap looks along -Y in ring order.
    faces.push((0..s).map(bottom).collect());

    build(positions, faces)
}

/// A cone around the Y axis, base radius `radius` at y = 0, apex at y = height,
/// with `sides` triangular faces and one n-gon base.
pub fn cone(radius: f32, height: f32, sides: u32) -> Mesh {
    let r = radius.abs().max(EPS);
    let h = height.abs().max(EPS);
    let s = sides.clamp(3, 64);

    let mut positions: Vec<Vec3> = (0..s)
        .map(|i| {
            let a = std::f32::consts::TAU * i as f32 / s as f32;
            Vec3::new(r * a.cos(), 0.0, r * a.sin())
        })
        .collect();
    let apex = positions.len() as u32;
    positions.push(Vec3::new(0.0, h, 0.0));

    let mut faces = Vec::with_capacity(s as usize + 1);
    for i in 0..s {
        let j = (i + 1) % s;
        faces.push(vec![i, apex, j]);
    }
    // Base faces -Y, so it winds in ring order.
    faces.push((0..s).collect());

    build(positions, faces)
}

/// An icosphere of `radius`, refined `subdivisions` times (0-3).
pub fn icosphere(radius: f32, subdivisions: u32) -> Mesh {
    let r = radius.abs().max(EPS);
    let levels = subdivisions.min(3);

    let t = (1.0 + 5.0_f32.sqrt()) * 0.5;
    let base = [
        [-1.0, t, 0.0],
        [1.0, t, 0.0],
        [-1.0, -t, 0.0],
        [1.0, -t, 0.0],
        [0.0, -1.0, t],
        [0.0, 1.0, t],
        [0.0, -1.0, -t],
        [0.0, 1.0, -t],
        [t, 0.0, -1.0],
        [t, 0.0, 1.0],
        [-t, 0.0, -1.0],
        [-t, 0.0, 1.0],
    ];
    let mut positions: Vec<Vec3> = base
        .iter()
        .map(|p| Vec3::from_array(*p).normalize() * r)
        .collect();
    let mut faces: Vec<[u32; 3]> = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];

    for _ in 0..levels {
        let mut midpoints: std::collections::HashMap<(u32, u32), u32> =
            std::collections::HashMap::new();
        let mut refined = Vec::with_capacity(faces.len() * 4);
        let mut midpoint = |a: u32, b: u32, positions: &mut Vec<Vec3>| -> u32 {
            let key = (a.min(b), a.max(b));
            *midpoints.entry(key).or_insert_with(|| {
                let mid = (positions[a as usize] + positions[b as usize]) * 0.5;
                positions.push(mid.normalize() * r);
                (positions.len() - 1) as u32
            })
        };
        for [a, b, c] in faces {
            let ab = midpoint(a, b, &mut positions);
            let bc = midpoint(b, c, &mut positions);
            let ca = midpoint(c, a, &mut positions);
            refined.push([a, ab, ca]);
            refined.push([b, bc, ab]);
            refined.push([c, ca, bc]);
            refined.push([ab, bc, ca]);
        }
        faces = refined;
    }

    build(positions, faces.into_iter().map(|f| f.to_vec()).collect())
}

/// A quad sphere of `radius`: a cube with `segments` cells per side (clamped to
/// 1-16), with every corner pushed out to the sphere. All faces are quads.
pub fn quad_sphere(radius: f32, segments: u32) -> Mesh {
    let r = radius.abs().max(EPS);
    let n = segments.clamp(1, 16) as i32;
    let mut positions = Vec::new();
    let mut faces = Vec::new();
    let mut index = std::collections::HashMap::new();
    let mut vert = |grid: [i32; 3]| -> u32 {
        *index.entry(grid).or_insert_with(|| {
            let p = Vec3::from_array(grid.map(|c| c as f32 / n as f32));
            positions.push(p.normalize() * r);
            (positions.len() - 1) as u32
        })
    };
    for axis in 0..3 {
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;
        for sign in [-n, n] {
            for i in 0..n {
                for j in 0..n {
                    let corner = |di: i32, dj: i32| {
                        let mut g = [0; 3];
                        g[axis] = sign;
                        g[u] = -n + 2 * (i + di);
                        g[v] = -n + 2 * (j + dj);
                        g
                    };
                    let (a, b, c, d) = (
                        vert(corner(0, 0)),
                        vert(corner(1, 0)),
                        vert(corner(1, 1)),
                        vert(corner(0, 1)),
                    );
                    // The quad a-b-c-d faces +axis; the far side winds the other way.
                    faces.push(if sign > 0 {
                        vec![a, b, c, d]
                    } else {
                        vec![d, c, b, a]
                    });
                }
            }
        }
    }
    build(positions, faces)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::FaceId;

    fn assert_closed(mesh: &Mesh) {
        assert!(
            mesh.boundary_edges().is_empty(),
            "{} boundary edges",
            mesh.boundary_edges().len()
        );
    }

    /// Every face normal points away from `centre`.
    fn assert_outward(mesh: &Mesh, centre: Vec3) {
        for f in 0..mesh.face_count() {
            let f = FaceId::new(f as u32);
            let normal = mesh.face_normal(f);
            let out = mesh.face_centroid(f) - centre;
            assert!(
                normal.dot(out) > 0.0,
                "face {f:?} normal {normal:?} points inwards (out {out:?})"
            );
        }
    }

    #[test]
    fn cube_counts() {
        let m = cube(1.0);
        assert_eq!(m.vert_count(), 8);
        assert_eq!(m.edge_count(), 12);
        assert_eq!(m.face_count(), 6);
        assert_eq!(m.triangle_count(), 12);
        assert_closed(&m);
        assert_outward(&m, Vec3::ZERO);
        let (min, max) = m.bounds().unwrap();
        assert!((min.x + 0.5).abs() < 1e-6 && (max.y - 0.5).abs() < 1e-6);
    }

    #[test]
    fn plane_is_a_quad_grid_facing_up() {
        let m = plane(1.0, 2);
        assert_eq!(m.vert_count(), 9);
        assert_eq!(m.edge_count(), 12);
        assert_eq!(m.face_count(), 4);
        assert_eq!(m.boundary_edges().len(), 8, "a 2x2 grid has 8 border edges");
        for f in 0..m.face_count() {
            let f = FaceId::new(f as u32);
            assert_eq!(m.face_normal(f), Vec3::Y);
            assert_eq!(m.face_degree(f), 4);
        }
        let (min, max) = m.bounds().unwrap();
        assert!(min.y.abs() < 1e-6 && max.y.abs() < 1e-6);
        assert!((min.x + 0.5).abs() < 1e-6 && (max.x - 0.5).abs() < 1e-6);
    }

    #[test]
    fn plane_segments_zero_still_builds() {
        assert_eq!(plane(1.0, 0).face_count(), 1);
    }

    #[test]
    fn cylinder_has_side_quads_and_two_caps() {
        let m = cylinder(0.5, 1.0, 8);
        assert_eq!(m.vert_count(), 16);
        assert_eq!(m.face_count(), 10, "8 sides plus 2 caps");
        assert_closed(&m);
        assert_outward(&m, Vec3::new(0.0, 0.5, 0.0));

        let mut quads = 0;
        let mut caps = 0;
        for f in 0..m.face_count() {
            match m.face_degree(FaceId::new(f as u32)) {
                4 => quads += 1,
                8 => caps += 1,
                other => panic!("unexpected face with {other} corners"),
            }
        }
        assert_eq!((quads, caps), (8, 2));

        let (min, max) = m.bounds().unwrap();
        assert!(min.y.abs() < 1e-6);
        assert!((max.y - 1.0).abs() < 1e-6);
    }

    #[test]
    fn cone_has_a_triangular_side_fan() {
        let m = cone(0.5, 1.0, 8);
        assert_eq!(m.vert_count(), 9, "8 ring verts plus the apex");
        assert_eq!(m.face_count(), 9, "8 sides plus the base");
        assert_closed(&m);
        assert_outward(&m, Vec3::new(0.0, 0.25, 0.0));

        let tris = (0..m.face_count())
            .filter(|f| m.face_degree(FaceId::new(*f as u32)) == 3)
            .count();
        assert_eq!(tris, 8);
        let (min, max) = m.bounds().unwrap();
        assert!(min.y.abs() < 1e-6);
        assert!((max.y - 1.0).abs() < 1e-6);
    }

    #[test]
    fn icosphere_level_zero_is_an_icosahedron() {
        let m = icosphere(1.0, 0);
        assert_eq!(m.vert_count(), 12);
        assert_eq!(m.edge_count(), 30);
        assert_eq!(m.face_count(), 20);
        assert_eq!(m.triangle_count(), 20);
        assert_closed(&m);
        assert_outward(&m, Vec3::ZERO);
        for p in m.positions() {
            assert!(
                (p.length() - 1.0).abs() < 1e-5,
                "vert {p:?} is off the sphere"
            );
        }
    }

    #[test]
    fn icosphere_refines_and_stays_closed() {
        let m = icosphere(1.0, 1);
        assert_eq!(m.vert_count(), 42);
        assert_eq!(m.face_count(), 80);
        assert_eq!(m.triangle_count(), 80);
        assert_closed(&m);
        assert_outward(&m, Vec3::ZERO);
        for p in m.positions() {
            assert!((p.length() - 1.0).abs() < 1e-4);
        }
    }

    #[test]
    fn icosphere_levels_are_clamped() {
        assert_eq!(
            icosphere(1.0, 9).face_count(),
            icosphere(1.0, 3).face_count()
        );
    }

    #[test]
    fn quad_sphere_is_a_closed_grid_of_quads() {
        let m = quad_sphere(1.0, 2);
        assert_eq!(m.vert_count(), 26);
        assert_eq!(m.edge_count(), 48);
        assert_eq!(m.face_count(), 24);
        assert_closed(&m);
        assert_outward(&m, Vec3::ZERO);
        for f in 0..m.face_count() {
            let f = FaceId::new(f as u32);
            assert_eq!(m.face_degree(f), 4, "face {f:?} is not a quad");
        }
        for p in m.positions() {
            assert!(
                (p.length() - 1.0).abs() < 1e-5,
                "vert {p:?} is off the sphere"
            );
        }
    }

    #[test]
    fn quad_sphere_segments_are_clamped() {
        assert_eq!(quad_sphere(1.0, 0).face_count(), 6, "one cell per side");
        assert_eq!(
            quad_sphere(1.0, 99).face_count(),
            quad_sphere(1.0, 16).face_count()
        );
    }

    #[test]
    fn sides_are_clamped() {
        assert_eq!(cylinder(0.5, 1.0, 1).face_count(), 5, "3 sides plus 2 caps");
        assert_eq!(cone(0.5, 1.0, 0).face_count(), 4, "3 sides plus the base");
    }

    #[test]
    fn by_name_covers_the_six_and_rejects_others() {
        for name in [
            "cube",
            "plane",
            "cylinder",
            "cone",
            "icosphere",
            "quadsphere",
        ] {
            let mesh = by_name(name, 1.0).unwrap_or_else(|| panic!("{name} is missing"));
            assert!(mesh.face_count() > 0, "{name} is empty");
        }
        assert!(by_name("torus", 1.0).is_none());
        assert!(by_name("", 1.0).is_none());
    }

    #[test]
    fn zero_size_still_builds_a_manifold() {
        for name in ["cube", "cylinder", "cone", "icosphere", "quadsphere"] {
            let mesh = by_name(name, 0.0).expect("primitive");
            assert!(mesh.boundary_edges().is_empty(), "{name} has a hole");
        }
    }
}
