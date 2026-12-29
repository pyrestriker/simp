//! Polygon accumulator shared by the generator modules.

use std::f32::consts::TAU;

use glam::{Quat, Vec3};

use super::{PolyCount, Rng};
use crate::mesh::{FaceId, Mesh, primitives};

/// Polygon accumulator. Each pushed part is a closed component; its winding is
/// flipped when its signed volume is negative, so every part faces outward.
pub(super) struct Builder {
    positions: Vec<Vec3>,
    faces: Vec<Vec<u32>>,
    poly: PolyCount,
    /// Spheres kept free of generated fur (eyes, noses), in builder space.
    pub(super) bare_spots: Vec<(Vec3, f32)>,
}

impl Builder {
    pub(super) fn new(poly: PolyCount) -> Self {
        Self {
            positions: Vec::new(),
            faces: Vec::new(),
            poly,
            bare_spots: Vec::new(),
        }
    }

    /// Keep generated fur off faces near `center` (eyes and noses).
    pub(super) fn add_bare_spot(&mut self, center: Vec3, radius: f32) {
        self.bare_spots.push((center, radius));
    }

    fn is_high(&self) -> bool {
        self.poly == PolyCount::High
    }

    fn sides(&self, low: usize) -> usize {
        if self.is_high() { low * 2 } else { low }
    }

    fn subdivisions(&self, low: u32) -> u32 {
        if self.is_high() { low + 1 } else { low }
    }

    /// Largest axis ratio of an ellipsoid mesh in this polygon budget: the
    /// low-poly icosphere stops short of its poles, while High reaches them.
    pub(super) fn ellipsoid_extent(&self) -> f32 {
        if self.is_high() { 1.0 } else { 0.850_650_8 }
    }

    fn push(&mut self, positions: Vec<Vec3>, mut faces: Vec<Vec<u32>>) {
        if positions.is_empty() || faces.is_empty() {
            return;
        }
        if signed_volume(&positions, &faces) < 0.0 {
            for face in &mut faces {
                face.reverse();
            }
        }
        let offset = self.positions.len() as u32;
        self.positions.extend(positions);
        for face in faces {
            self.faces
                .push(face.into_iter().map(|v| v + offset).collect());
        }
    }

    fn append_mesh(&mut self, mesh: &Mesh, transform: impl Fn(Vec3) -> Vec3) {
        let positions: Vec<Vec3> = mesh.positions().map(transform).collect();
        let faces: Vec<Vec<u32>> = (0..mesh.face_count())
            .map(|index| {
                mesh.face_verts(FaceId::new(index as u32))
                    .into_iter()
                    .map(|v| v.raw())
                    .collect()
            })
            .collect();
        self.push(positions, faces);
    }

    pub(super) fn add_ellipsoid(&mut self, center: Vec3, radii: Vec3, subdivisions: u32) {
        let mesh = primitives::icosphere(1.0, self.subdivisions(subdivisions));
        self.append_mesh(&mesh, |p| {
            center + Vec3::new(p.x * radii.x, p.y * radii.y, p.z * radii.z)
        });
    }

    pub(super) fn add_cone(&mut self, base: Vec3, tip: Vec3, radius: f32, sides: u32) {
        let sides = self.sides(sides as usize) as u32;
        let direction = tip - base;
        let height = direction.length();
        if height <= 1e-5 || radius <= 1e-5 {
            return;
        }
        let rotation = Quat::from_rotation_arc(Vec3::Y, direction / height);
        let mesh = primitives::cone(radius, height, sides);
        self.append_mesh(&mesh, |p| base + rotation * p);
    }

    /// A closed tube along `points` with one radius per point. Side quads are
    /// split into triangles so bends stay planar.
    pub(super) fn add_tube(&mut self, points: &[Vec3], radii: &[f32], sides: usize) {
        let sides = self.sides(sides);
        if points.len() < 2 || radii.len() != points.len() || sides < 3 {
            return;
        }
        let count = points.len();
        let mut rings: Vec<Vec<Vec3>> = Vec::with_capacity(count);
        let mut previous_tangent = Vec3::ZERO;
        let mut u = Vec3::ZERO;
        for index in 0..count {
            let raw = if index == 0 {
                points[1] - points[0]
            } else if index == count - 1 {
                points[count - 1] - points[count - 2]
            } else {
                points[index + 1] - points[index - 1]
            };
            let tangent = if raw.length_squared() > 1e-10 {
                raw.normalize()
            } else if previous_tangent.length_squared() > 0.5 {
                previous_tangent
            } else {
                Vec3::Y
            };
            if index == 0 {
                let reference = if tangent.cross(Vec3::Y).length_squared() > 0.01 {
                    Vec3::Y
                } else {
                    Vec3::X
                };
                u = tangent.cross(reference).normalize();
            } else {
                let rotation = Quat::from_rotation_arc(previous_tangent, tangent);
                u = rotation * u;
                u = (u - tangent * u.dot(tangent)).normalize_or_zero();
                if u.length_squared() < 0.5 {
                    let reference = if tangent.cross(Vec3::Y).length_squared() > 0.01 {
                        Vec3::Y
                    } else {
                        Vec3::X
                    };
                    u = tangent.cross(reference).normalize();
                }
            }
            let v = tangent.cross(u).normalize();
            let radius = radii[index].max(1e-4);
            let ring = (0..sides)
                .map(|side| {
                    let angle = TAU * side as f32 / sides as f32;
                    points[index] + (u * angle.cos() + v * angle.sin()) * radius
                })
                .collect();
            rings.push(ring);
            previous_tangent = tangent;
        }

        let mut positions = Vec::with_capacity(count * sides);
        for ring in &rings {
            positions.extend(ring.iter().copied());
        }
        let vertex = |ring: usize, side: usize| (ring * sides + side % sides) as u32;
        let mut faces = Vec::new();
        for ring in 0..count - 1 {
            for side in 0..sides {
                let a = vertex(ring, side);
                let b = vertex(ring, side + 1);
                let c = vertex(ring + 1, side + 1);
                let d = vertex(ring + 1, side);
                faces.push(vec![a, b, c]);
                faces.push(vec![a, c, d]);
            }
        }
        faces.push((0..sides).rev().map(|side| vertex(0, side)).collect());
        faces.push((0..sides).map(|side| vertex(count - 1, side)).collect());
        self.push(positions, faces);
    }

    /// A closed octahedron stretched along `axis`, `side` and their normal.
    pub(super) fn add_diamond(
        &mut self,
        center: Vec3,
        axis: Vec3,
        side_hint: Vec3,
        half_axis: f32,
        half_side: f32,
        half_normal: f32,
    ) {
        let axis = axis.normalize_or_zero();
        let side = (side_hint - axis * side_hint.dot(axis)).normalize_or_zero();
        if axis.length_squared() < 0.5 || side.length_squared() < 0.5 {
            return;
        }
        let normal = axis.cross(side).normalize();
        let point = |a: f32, s: f32, n: f32| {
            center + axis * (a * half_axis) + side * (s * half_side) + normal * (n * half_normal)
        };
        let positions = vec![
            point(1.0, 0.0, 0.0),
            point(-1.0, 0.0, 0.0),
            point(0.0, 1.0, 0.0),
            point(0.0, -1.0, 0.0),
            point(0.0, 0.0, 1.0),
            point(0.0, 0.0, -1.0),
        ];
        let mut faces = Vec::with_capacity(8);
        for sx in [-1.0, 1.0] {
            for sy in [-1.0, 1.0] {
                for sz in [-1.0, 1.0] {
                    let x = if sx > 0.0 { 0 } else { 1 };
                    let y = if sy > 0.0 { 2 } else { 3 };
                    let z = if sz > 0.0 { 4 } else { 5 };
                    if sx * sy * sz > 0.0 {
                        faces.push(vec![x, y, z]);
                    } else {
                        faces.push(vec![x, z, y]);
                    }
                }
            }
        }
        self.push(positions, faces);
    }

    /// A closed box centred at `center` with half extents `half`, turned by
    /// `rotation`.
    pub(super) fn add_box(&mut self, center: Vec3, half: Vec3, rotation: Quat) {
        if half.min_element() <= 1e-5 {
            return;
        }
        let mesh = primitives::cube(2.0);
        self.append_mesh(&mesh, |p| {
            center + rotation * Vec3::new(p.x * half.x, p.y * half.y, p.z * half.z)
        });
    }

    /// An axis-aligned box centred at `center`.
    pub(super) fn add_block(&mut self, center: Vec3, half: Vec3) {
        self.add_box(center, half, Quat::IDENTITY);
    }

    /// A faceted rock or lump: an icosphere with each corner pushed in or out
    /// by up to `roughness` of its radius, then scaled by `radii`.
    pub(super) fn add_rock(
        &mut self,
        center: Vec3,
        radii: Vec3,
        subdivisions: u32,
        roughness: f32,
        rng: &mut Rng,
    ) {
        let mesh = primitives::icosphere(1.0, self.subdivisions(subdivisions));
        let positions: Vec<Vec3> = mesh
            .positions()
            .map(|p| {
                let scale = 1.0 + rng.range(-roughness, roughness);
                center + Vec3::new(p.x * radii.x, p.y * radii.y, p.z * radii.z) * scale
            })
            .collect();
        let faces: Vec<Vec<u32>> = (0..mesh.face_count())
            .map(|index| {
                mesh.face_verts(FaceId::new(index as u32))
                    .into_iter()
                    .map(|v| v.raw())
                    .collect()
            })
            .collect();
        self.push(positions, faces);
    }

    /// A gable roof: ridge along Z at `height` above `base`, spanning
    /// ±`half_width` in X and ±`half_depth` in Z around `base`.
    pub(super) fn add_gable(&mut self, base: Vec3, half_width: f32, half_depth: f32, height: f32) {
        if half_width <= 1e-5 || half_depth <= 1e-5 || height <= 1e-5 {
            return;
        }
        let (w, d, h) = (half_width, half_depth, height);
        let positions = vec![
            base + Vec3::new(-w, 0.0, d),
            base + Vec3::new(w, 0.0, d),
            base + Vec3::new(0.0, h, d),
            base + Vec3::new(-w, 0.0, -d),
            base + Vec3::new(w, 0.0, -d),
            base + Vec3::new(0.0, h, -d),
        ];
        let faces = vec![
            vec![0, 1, 2],
            vec![3, 5, 4],
            vec![0, 2, 5, 3],
            vec![1, 4, 5, 2],
            vec![0, 3, 4, 1],
        ];
        self.push(positions, faces);
    }

    /// A closed scalloped fan shell that opens `opening` radians across,
    /// stands `height` tall and turns with `tilt`.
    pub(super) fn add_shell(
        &mut self,
        center: Vec3,
        radius: f32,
        height: f32,
        ribs: usize,
        opening: f32,
        tilt: Quat,
    ) {
        let ribs = self.sides(ribs).max(3);
        let mut positions = Vec::new();
        let local = |x: f32, y: f32, z: f32| center + tilt * Vec3::new(x, y, z);
        for index in 0..=ribs {
            let t = index as f32 / ribs as f32;
            let theta = -opening + 2.0 * opening * t;
            let scallop = 1.0 + 0.06 * if index % 2 == 0 { 1.0 } else { -1.0 };
            let r = radius * scallop;
            positions.push(local(theta.sin() * r, 0.06, theta.cos() * r));
        }
        let top = positions.len() as u32;
        positions.push(local(0.0, height, 0.04));
        let bottom = positions.len() as u32;
        positions.push(local(0.0, 0.0, 0.04));
        let mut faces = Vec::new();
        for index in 0..ribs {
            let a = index as u32;
            let b = (index + 1) as u32;
            faces.push(vec![top, a, b]);
            faces.push(vec![bottom, b, a]);
        }
        faces.push(vec![top, bottom, 0]);
        faces.push(vec![top, ribs as u32, bottom]);
        self.push(positions, faces);
    }

    /// Number of vertices pushed so far.
    pub(super) fn position_count(&self) -> usize {
        self.positions.len()
    }

    /// Move vertices added since `start` in Y so their lowest point sits at
    /// `ground_y`.
    pub(super) fn settle_y_since(&mut self, start: usize, ground_y: f32) {
        let points = &mut self.positions[start..];
        let lowest = points
            .iter()
            .map(|point| point.y)
            .fold(f32::INFINITY, f32::min);
        let shift = ground_y - lowest;
        for point in points {
            point.y += shift;
        }
    }

    pub(super) fn min_y(&self) -> f32 {
        self.positions
            .iter()
            .map(|p| p.y)
            .fold(f32::INFINITY, f32::min)
    }

    pub(super) fn finish(mut self, size: f32) -> Result<Mesh, String> {
        if self.positions.is_empty() {
            return Err("generator made no geometry".into());
        }
        let min_y = self.min_y();
        for point in &mut self.positions {
            point.y -= min_y;
            *point *= size;
        }
        Mesh::from_polygons(self.positions, self.faces).map_err(|error| error.to_string())
    }
}

fn signed_volume(positions: &[Vec3], faces: &[Vec<u32>]) -> f64 {
    let mut six = 0.0f64;
    for face in faces {
        if face.len() < 3 {
            continue;
        }
        let a = positions[face[0] as usize];
        for index in 1..face.len() - 1 {
            let b = positions[face[index] as usize];
            let c = positions[face[index + 1] as usize];
            six += triple(a, b, c);
        }
    }
    six / 6.0
}

fn triple(a: Vec3, b: Vec3, c: Vec3) -> f64 {
    let (a, b, c) = (
        (a.x as f64, a.y as f64, a.z as f64),
        (b.x as f64, b.y as f64, b.z as f64),
        (c.x as f64, c.y as f64, c.z as f64),
    );
    a.0 * (b.1 * c.2 - b.2 * c.1) + a.1 * (b.2 * c.0 - b.0 * c.2) + a.2 * (b.0 * c.1 - b.1 * c.0)
}
