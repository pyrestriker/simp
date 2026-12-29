//! Edge smoothing: soft normals, Taubin smoothing and Catmull-Clark subdivision.

pub mod normals;
pub mod subdiv;
pub mod taubin;

pub use subdiv::{
    MAX_SUBDIV_FACES, MAX_SUBDIV_LEVEL, SubdivTarget, Tessellation, subdivide,
    subdivide_with_selection,
};
pub use taubin::{LAMBDA, MU, taubin, taubin_selected_verts};
