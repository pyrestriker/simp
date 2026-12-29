//! Cloth solver, settings and reports.

use glam::Vec3;

use crate::mesh::Mesh;
use crate::mesh::ops::OpError;

use super::collision::CandidateCache;
use super::setup::{ClothSetup, prepare};
use super::{DEFAULT_SECONDS, DEFAULT_THICKNESS};

/// Fixed simulation step, in seconds.
pub(super) const DT: f32 = 1.0 / 240.0;
/// Largest travel in one solver substep, as a share of the contact gap.
const SUBSTEP_TRAVEL: f32 = 0.5;
/// Cap on substeps inside one fixed step, so an extreme gravity cannot hang.
const MAX_SUBSTEPS: u32 = 256;

/// Settings for converting and settling cloth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClothOptions {
    /// Downward acceleration, in metres per second squared.
    pub gravity: f32,
    /// Minimum gap kept between the cloth and an object, in metres.
    pub thickness: f32,
    /// Constraint solver passes per step.
    pub iterations: u32,
    /// Velocity kept after one step, as a share from 0 to 1.
    pub damping: f32,
    /// Tangential motion removed at a contact, as a share from 0 to 1.
    pub friction: f32,
    /// Longest time a drop may take, in simulation seconds.
    pub seconds: f32,
    /// Speed under which the cloth counts as still, in metres per second.
    pub rest_speed: f32,
}

impl Default for ClothOptions {
    fn default() -> Self {
        Self {
            gravity: 9.81,
            thickness: DEFAULT_THICKNESS,
            iterations: 8,
            damping: 0.985,
            friction: 0.5,
            seconds: DEFAULT_SECONDS,
            rest_speed: 0.05,
        }
    }
}

/// What one `settle` call did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClothReport {
    /// Vertices in the open cloth shells.
    pub cloth_verts: usize,
    /// Cloth faces, triangles included.
    pub cloth_faces: usize,
    /// Faces of the closed objects the cloth can rest on.
    pub object_faces: usize,
    /// Simulation steps run.
    pub steps: u32,
    /// Simulated time run, in seconds.
    pub seconds: f32,
    /// `true` when the simulation stopped because the cloth was still.
    pub resting: bool,
    /// Cloth vertices touching an object at the end.
    pub contacts: usize,
    /// Fastest cloth vertex at the end, in metres per second.
    pub max_speed: f32,
}

/// Let every open shell fall and rest on the closed islands of `mesh`.
///
/// Closed islands are fixed objects. Their triangles push the cloth out by
/// `options.thickness`. The open shell keeps its topology; only its vertex
/// positions change.
pub fn settle(mesh: &mut Mesh, options: &ClothOptions) -> Result<ClothReport, OpError> {
    settle_with_hook(mesh, options, |_| {})
}

/// Run the CPU solver on a prepared cloth setup.
///
/// The setup holds the validated settings and fixed mesh data, so a GPU solver
/// can replace this step without repeating setup. The setup positions update
/// in place.
pub fn solve(setup: &mut ClothSetup) -> ClothReport {
    solve_with_hook(setup, |_| {})
}

pub(super) fn settle_with_hook<F>(
    mesh: &mut Mesh,
    options: &ClothOptions,
    hook: F,
) -> Result<ClothReport, OpError>
where
    F: FnMut(&mut [Vec3]),
{
    let mut setup = prepare(mesh, options)?;
    let report = solve_with_hook(&mut setup, hook);
    setup.write_back(mesh);
    Ok(report)
}

pub(super) fn solve_with_hook<F>(setup: &mut ClothSetup, mut hook: F) -> ClothReport
where
    F: FnMut(&mut [Vec3]),
{
    let options = setup.options;
    let cloth_verts = setup.verts.len();
    let cloth_faces = setup.cloth_faces;
    let object_faces = setup.object_faces;
    let positions = &mut setup.positions;
    let tris = &setup.tris;
    let structural = &setup.structural;
    let collider = &setup.collider;
    let iterations = options.iterations;
    let max_steps = (options.seconds / DT).ceil() as u32;
    let min_steps = (0.4 / DT) as u32;
    let max_travel = (options.thickness * SUBSTEP_TRAVEL).max(1e-5);
    let mut velocities = vec![Vec3::ZERO; positions.len()];
    let mut before = vec![Vec3::ZERO; positions.len()];
    let mut contacts = vec![false; positions.len()];
    let mut normals = vec![Vec3::ZERO; positions.len()];
    let mut cache = CandidateCache::default();
    let mut calm = 0u32;
    let mut steps = 0u32;
    let mut resting = false;
    let mut max_speed = f32::INFINITY;
    let gravity = Vec3::new(0.0, -options.gravity, 0.0);
    let kick = gravity * DT;

    for step in 0..max_steps {
        steps = step + 1;
        // Split one fixed step when the cloth would move farther than half the
        // contact gap. Fast cloth then cannot jump across an object triangle.
        let mut base_travel = gravity.length() * DT * DT;
        for velocity in &velocities {
            let moved = (*velocity * options.damping + kick) * DT;
            base_travel = base_travel.max(moved.length());
        }
        let substeps = ((base_travel / max_travel).ceil() as u32).clamp(1, MAX_SUBSTEPS);
        let h = DT / substeps as f32;
        let damp = options.damping.powf(1.0 / substeps as f32);
        for _ in 0..substeps {
            for ((position, velocity), previous) in positions
                .iter_mut()
                .zip(velocities.iter_mut())
                .zip(before.iter_mut())
            {
                *velocity = *velocity * damp + gravity * h;
                *previous = *position;
                *position += *velocity * h;
            }
            // Cache nearby object triangles for this substep. A large solver
            // correction triggers a rebuild on the next iteration; a move
            // inside a face pass can delay a new contact by one iteration.
            cache.rebuild(
                collider,
                positions.as_slice(),
                tris.as_slice(),
                options.thickness,
            );
            // Tests use this hook to force a large layout change after the
            // cache build and before constraints and collision.
            hook(positions.as_mut_slice());
            contacts.fill(false);
            for _ in 0..iterations {
                for constraint in structural {
                    constraint.solve(positions);
                }
                cache.refresh_if_needed(
                    collider,
                    positions.as_slice(),
                    tris.as_slice(),
                    options.thickness,
                );
                if collider.has_tris() {
                    for (i, position) in positions.iter_mut().enumerate() {
                        if let Some(n) = collider.push_out(position, options.thickness) {
                            contacts[i] = true;
                            normals[i] = n;
                        }
                    }
                    for (triangle, &[a, b, c]) in tris.iter().enumerate() {
                        let nearby = cache.nearby(triangle);
                        if nearby.is_empty() {
                            continue;
                        }
                        let mut corners = [positions[a], positions[b], positions[c]];
                        let applied =
                            collider.push_triangle_out(&mut corners, options.thickness, nearby);
                        let indices = [a, b, c];
                        for k in 0..3 {
                            if let Some(normal) = applied[k] {
                                positions[indices[k]] = corners[k];
                                contacts[indices[k]] = true;
                                normals[indices[k]] = normal;
                            }
                        }
                    }
                }
            }
            // Friction at contacts, applied once per substep so the cloth can
            // drape without sticking to every triangle it brushes.
            for i in 0..positions.len() {
                let mut velocity = (positions[i] - before[i]) / h;
                if contacts[i] {
                    let n = normals[i];
                    let tangent = velocity - n * velocity.dot(n);
                    velocity = tangent * (1.0 - options.friction);
                }
                velocities[i] = velocity;
            }
        }
        max_speed = velocities
            .iter()
            .map(|velocity| velocity.length())
            .fold(0.0f32, f32::max);
        if max_speed < options.rest_speed {
            calm += 1;
            if calm >= 24 && steps >= min_steps {
                resting = true;
                break;
            }
        } else {
            calm = 0;
        }
    }

    ClothReport {
        cloth_verts,
        cloth_faces,
        object_faces,
        steps,
        seconds: steps as f32 * DT,
        resting,
        contacts: contacts.iter().filter(|c| **c).count(),
        max_speed,
    }
}

/// One structural edge constraint between two cloth particles.
#[derive(Clone, Copy, Debug)]
pub struct Constraint {
    /// First particle index.
    pub a: usize,
    /// Second particle index.
    pub b: usize,
    /// Rest distance between the particles, in metres.
    pub rest: f32,
}

impl Constraint {
    pub(super) fn new(initial: &[Vec3], a: usize, b: usize) -> Self {
        Self {
            a,
            b,
            rest: initial[a].distance(initial[b]),
        }
    }

    fn solve(&self, positions: &mut [Vec3]) {
        let diff = positions[self.b] - positions[self.a];
        let len = diff.length();
        if len <= 1e-9 {
            return;
        }
        let correction = diff * (((len - self.rest) / len) * 0.5);
        positions[self.a] += correction;
        positions[self.b] -= correction;
    }
}
