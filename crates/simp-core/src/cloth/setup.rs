//! Shared cloth setup: from mesh to particle, constraint and object data.

use std::collections::BTreeSet;

use glam::Vec3;

use crate::mesh::ops::OpError;
use crate::mesh::{FaceId, Mesh, VertId};

use super::ClothOptions;
use super::collision::Collider;
use super::convert::islands;
use super::solver::Constraint;
use crate::mesh::triangulate::triangulate_into;

/// Read-only view of the fixed collision grid shared by solvers.
#[derive(Clone, Copy, Debug)]
pub struct CollisionGrid<'a> {
    /// Cell size in metres.
    pub cell: f32,
    /// Grid cell that holds the lower collision bounds corner.
    pub base: [i32; 3],
    /// Number of cells on each axis.
    pub dims: [usize; 3],
    /// Object triangle lists per cell, indexed as `x + dims[0] * (y + dims[1] * z)`.
    pub cells: &'a [Vec<usize>],
}

/// Prepared cloth data shared by the CPU solver and future GPU solvers.
///
/// `prepare` validates the settings and turns a mesh into cloth particles,
/// triangles, structural constraints, fixed object triangles and recovered
/// start positions. Solvers read this data and update `positions` in place.
pub struct ClothSetup {
    pub(super) options: ClothOptions,
    pub(super) verts: Vec<VertId>,
    pub(super) cloth_faces: usize,
    pub(super) object_faces: usize,
    pub(super) positions: Vec<Vec3>,
    pub(super) tris: Vec<[usize; 3]>,
    pub(super) structural: Vec<Constraint>,
    pub(super) collider: Collider,
}

impl ClothSetup {
    /// The validated settings used to build this setup.
    pub fn options(&self) -> &ClothOptions {
        &self.options
    }

    /// Cloth particle positions in particle order.
    pub fn positions(&self) -> &[Vec3] {
        &self.positions
    }

    /// Mutable cloth particle positions, for a solver that writes results.
    pub fn positions_mut(&mut self) -> &mut [Vec3] {
        &mut self.positions
    }

    /// Cloth triangles as particle indices.
    pub fn cloth_tris(&self) -> &[[usize; 3]] {
        &self.tris
    }

    /// Structural edge constraints between cloth particles.
    pub fn constraints(&self) -> &[Constraint] {
        &self.structural
    }

    /// Fixed object triangles, oriented outward.
    pub fn object_tris(&self) -> &[[Vec3; 3]] {
        self.collider.tris()
    }

    /// Outward unit normals for `object_tris`.
    pub fn object_normals(&self) -> &[Vec3] {
        self.collider.normals()
    }

    /// Bounds of the fixed object triangles, expanded by the thickness.
    /// `None` when there are no object triangles.
    pub fn collision_bounds(&self) -> Option<(Vec3, Vec3)> {
        self.collider.bounds()
    }

    /// Bounds of each fixed object triangle.
    pub fn object_tri_bounds(&self) -> &[(Vec3, Vec3)] {
        self.collider.tri_bounds()
    }

    /// Fixed collision grid over `collision_bounds`.
    pub fn collision_grid(&self) -> CollisionGrid<'_> {
        CollisionGrid {
            cell: self.collider.cell_size(),
            base: self.collider.grid_base(),
            dims: self.collider.grid_dims(),
            cells: self.collider.grid_cells(),
        }
    }

    /// Write the current cloth particle positions to the mesh vertices.
    ///
    /// `mesh` must be the mesh passed to `prepare`.
    pub fn write_back(&self, mesh: &mut Mesh) {
        assert!(
            self.verts
                .iter()
                .all(|vert| vert.index() < mesh.vert_count()),
            "write_back needs the mesh used for prepare"
        );
        for (vert, position) in self.verts.iter().zip(&self.positions) {
            mesh.set_position(*vert, *position);
        }
    }
}

/// Build the shared cloth setup for `mesh` and `options`.
///
/// Settings are checked before the mesh is read. Closed islands become fixed
/// objects and open islands become cloth. Cloth that starts deep inside an
/// object is moved out before rest lengths are measured.
pub fn prepare(mesh: &Mesh, options: &ClothOptions) -> Result<ClothSetup, OpError> {
    if !options.gravity.is_finite()
        || !options.thickness.is_finite()
        || options.thickness <= 0.0
        || !options.seconds.is_finite()
        || options.seconds <= 0.0
        || !options.damping.is_finite()
        || !(0.0..=1.0).contains(&options.damping)
        || !options.friction.is_finite()
        || !(0.0..=1.0).contains(&options.friction)
        || options.iterations == 0
        || options.iterations > 32
        || !options.rest_speed.is_finite()
        || options.rest_speed <= 0.0
    {
        return Err(OpError::Unsupported("the cloth settings are not valid"));
    }
    let islands = islands(mesh);
    let mut cloth_faces: Vec<FaceId> = islands
        .iter()
        .filter(|(_, open)| *open)
        .flat_map(|(faces, _)| faces.iter().copied())
        .collect();
    if cloth_faces.is_empty() {
        return Err(OpError::Unsupported(
            "there is no cloth shell; remove a face to make an opening",
        ));
    }
    cloth_faces.sort_unstable();
    let object_faces = islands
        .iter()
        .filter(|(_, open)| !*open)
        .map(|(faces, _)| faces.len())
        .sum();

    // Particle index by original vertex index.
    let mut used = BTreeSet::new();
    for face in &cloth_faces {
        used.extend(mesh.face_verts(*face));
    }
    let verts: Vec<_> = used.into_iter().collect();
    let mut particle_of = vec![usize::MAX; mesh.vert_count()];
    for (particle, vert) in verts.iter().enumerate() {
        particle_of[vert.index()] = particle;
    }
    let mut positions: Vec<Vec3> = verts.iter().map(|v| mesh.position(*v)).collect();

    // Triangulate cloth faces on the original positions.
    let all_positions: Vec<Vec3> = mesh.positions().collect();
    let mut tris: Vec<[usize; 3]> = Vec::new();
    let mut face_tris: Vec<[u32; 3]> = Vec::new();
    for face in &cloth_faces {
        face_tris.clear();
        let corners: Vec<u32> = mesh.face_verts(*face).iter().map(|v| v.raw()).collect();
        triangulate_into(&all_positions, &corners, &mut face_tris)?;
        tris.extend(face_tris.iter().map(|tri| {
            [
                particle_of[tri[0] as usize],
                particle_of[tri[1] as usize],
                particle_of[tri[2] as usize],
            ]
        }));
    }
    if tris.is_empty() {
        return Err(OpError::Unsupported("the cloth shell has no faces"));
    }

    // Fixed object triangles for collision. Each closed island is made to
    // face outward, so the push direction is correct even for a reversed mesh.
    let mut object_tris: Vec<[Vec3; 3]> = Vec::new();
    let mut object_normals: Vec<Vec3> = Vec::new();
    for (faces, open) in &islands {
        if *open {
            continue;
        }
        let mut tris: Vec<[Vec3; 3]> = Vec::new();
        for face in faces {
            face_tris.clear();
            let corners: Vec<u32> = mesh.face_verts(*face).iter().map(|v| v.raw()).collect();
            triangulate_into(&all_positions, &corners, &mut face_tris)?;
            tris.extend(face_tris.iter().map(|tri| {
                [
                    all_positions[tri[0] as usize],
                    all_positions[tri[1] as usize],
                    all_positions[tri[2] as usize],
                ]
            }));
        }
        let volume: f32 = tris.iter().map(|[a, b, c]| a.dot(b.cross(*c)) / 6.0).sum();
        if volume < 0.0 {
            for tri in &mut tris {
                tri.swap(1, 2);
            }
        }
        for [a, b, c] in tris {
            let n = (b - a).cross(c - a).normalize_or_zero();
            if n.length_squared() > 0.5 {
                object_tris.push([a, b, c]);
                object_normals.push(n);
            }
        }
    }
    let collider = Collider::new(object_tris, object_normals, options.thickness);

    // Recover cloth that starts inside a closed object before constraints are
    // solved. Rest lengths then use the recovered positions, so the shell does
    // not pull itself back into the object.
    for position in &mut positions {
        collider.recover_deep(position, options.thickness);
    }

    // Structural constraints on every triangle edge. There is no bending
    // constraint, so a shell folds freely and its sides hang instead of holding
    // the original box shape.
    let mut edges: BTreeSet<(usize, usize)> = BTreeSet::new();
    for &[a, b, c] in &tris {
        for (u, v) in [(a, b), (b, c), (c, a)] {
            edges.insert((u.min(v), u.max(v)));
        }
    }
    let structural: Vec<Constraint> = edges
        .iter()
        .map(|&(a, b)| Constraint::new(&positions, a, b))
        .collect();

    Ok(ClothSetup {
        options: *options,
        verts,
        cloth_faces: cloth_faces.len(),
        object_faces,
        positions,
        tris,
        structural,
        collider,
    })
}
