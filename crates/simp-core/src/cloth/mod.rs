//! Cloth: convert open shells to a cloth surface and let them rest on objects.
//!
//! A shell is a connected face island with at least one boundary edge. `convert`
//! replaces each shell with a refined triangle mesh, so it can bend over the
//! things under it without losing its surface. `settle` treats every open shell
//! as cloth and every closed island as a fixed object, then runs a position
//! based simulation until the cloth rests on those objects. Contact tests cover
//! cloth vertices, edges and faces against the object triangles.

mod collision;
mod convert;
mod setup;
mod solver;
#[cfg(test)]
mod tests;

pub use convert::convert;
pub use setup::{ClothSetup, CollisionGrid, prepare};
pub use solver::{ClothOptions, ClothReport, Constraint, settle, solve};

/// Maximum edge length of a converted cloth shell, in metres.
pub const DEFAULT_RESOLUTION: f32 = 0.12;
/// How close a cloth point may come to an object before it is pushed off.
pub const DEFAULT_THICKNESS: f32 = 0.02;
/// How long a drop may run before it stops, in simulation seconds.
pub const DEFAULT_SECONDS: f32 = 6.0;
