//! The edit ops.
//!
//! Each op takes the linked mesh, works on [`Polys`](super::Polys), and rebuilds
//! the mesh, so the result always has valid links. An op returns the selection
//! it leaves behind.

mod auto_mesh;
mod bevel;
mod draw;
mod extrude;
mod inset;
mod loopcut;
mod mirror;
mod pushpull;
mod remove;
mod slice;
mod split;

pub use auto_mesh::{
    AUTO_MESH_BRIDGE_DISTANCE_DEFAULT, AUTO_MESH_BRIDGE_DISTANCE_MAX,
    AUTO_MESH_BRIDGE_DISTANCE_MIN, AUTO_MESH_SMOOTH_ITERATIONS_DEFAULT,
    AUTO_MESH_SMOOTH_ITERATIONS_MAX, AutoMeshOptions, AutoMeshPoly, AutoMeshReport, auto_mesh,
};
pub use bevel::{BEVEL_PROFILE_DEFAULT, BEVEL_PROFILE_MAX, BEVEL_PROFILE_MIN, bevel};
pub use draw::{Draw, Shape, bake_curves, draw};
pub use extrude::extrude;
pub use inset::inset;
pub use loopcut::loop_cut;
pub use mirror::mirror;
pub use pushpull::push_pull;
pub use remove::{delete, merge_by_distance};
pub use slice::slice;
pub use split::{Keep, split};

use super::MeshError;

/// World axis for mirror and symmetry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

/// An op could not run.
#[derive(Clone, Debug, PartialEq)]
pub enum OpError {
    /// The selection holds no element the op acts on.
    EmptySelection,
    /// The result would not be a valid mesh.
    Mesh(MeshError),
    /// The topology does not support this op, for example a loop cut across an
    /// n-gon.
    Unsupported(&'static str),
}

impl From<MeshError> for OpError {
    fn from(err: MeshError) -> Self {
        OpError::Mesh(err)
    }
}

impl std::fmt::Display for OpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OpError::EmptySelection => write!(f, "nothing is selected"),
            OpError::Mesh(err) => write!(f, "{err}"),
            OpError::Unsupported(why) => write!(f, "unsupported topology: {why}"),
        }
    }
}

impl std::error::Error for OpError {}
