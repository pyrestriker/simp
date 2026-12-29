//! Skeleton and skin weights: the bone model behind Animate mode.
//!
//! A [`Skeleton`] is one tree of named bones. Each [`Bone`] stores its parent,
//! rest head and rest tail in object space (metres, Y up). The bone direction
//! is tail minus head; its rest frame has +Y along that direction, so the rest
//! local, world and inverse bind transforms follow from the tree.
//!
//! [`SkinWeights`] stores up to [`MAX_INFLUENCES`] non-negative bone weights
//! for each mesh vertex. Setters normalize each weighted vertex to sum 1.
//! [`Rig`] ties a skeleton to its weights and keeps their bone count in step.
//! Validation reports a vertex with no weight, a weight sum more than
//! [`WEIGHT_SUM_TOLERANCE`] from 1, out-of-range bones and bad trees.
//!
//! [`auto_bone`] builds a skeleton from mesh shape, [`distance_weights`] binds
//! vertices to nearby bones, [`paint_weights`] edits weights with brush dabs,
//! and [`Pose`] deforms rest positions with skinning matrices.
//!
//! [`RoundPath`], [`ShufflePath`] and [`Wiggle`] are procedural motion
//! generators that sample model-space offsets for selected bones. Clips and
//! export build on this module.

use glam::{Mat4, Vec3};

mod auto;
mod keyframe;
mod pose;
mod presets;
mod procedural;
mod skeleton;
#[cfg(test)]
mod tests;
mod weights;

pub use auto::{
    AutoBoneError, DEFAULT_DISTANCE_POWER, MAX_DISTANCE_POWER, MIN_DISTANCE_POWER, auto_bone,
    distance_weights,
};
pub use keyframe::{
    Animation, AnimationError, BoneKeyframe, BonePath, bone_rest_rotation, posed_bone_head,
};
pub use pose::{BonePose, Pose, PoseError};
pub use presets::{AnimationPreset, PRESET_SAMPLE_COUNT, PresetError};
pub use procedural::{
    BoneMotion, MAX_CURVATURE_POINTS, MIN_CURVATURE_POINTS, PhaseRole, ProceduralAnimation,
    ProceduralError, RoundPath, RoundPhase, SWIRL_PINK, SWIRL_RADIUS_RATIO, ShufflePath, Wiggle,
};
pub use skeleton::{Bone, BoneEditPart, JOINT_EPSILON, MIN_BONE_LENGTH, Skeleton, SkeletonError};
pub(crate) use weights::check_raw_influences;
pub use weights::{
    DEFAULT_WEIGHT_RADIUS, DEFAULT_WEIGHT_STRENGTH, Influence, SkinWeights, WeightDab, WeightError,
    WeightPaintError, WeightPaintMode, paint_weights,
};

/// Most bones one skeleton can hold.
pub const MAX_BONES: usize = 256;
/// Most bones that can influence one vertex.
pub const MAX_INFLUENCES: usize = 4;
/// Allowed error between a vertex weight sum and 1.
pub const WEIGHT_SUM_TOLERANCE: f32 = 1e-4;

/// Main bone names used by auto-bone and the animation presets.
pub const HIPS: &str = "hips";
pub const SPINE: &str = "spine";
pub const CHEST: &str = "chest";
pub const NECK: &str = "neck";
pub const HEAD: &str = "head";
pub const UPPER_ARM_L: &str = "upper_arm_l";
pub const FOREARM_L: &str = "forearm_l";
pub const HAND_L: &str = "hand_l";
pub const UPPER_ARM_R: &str = "upper_arm_r";
pub const FOREARM_R: &str = "forearm_r";
pub const HAND_R: &str = "hand_r";
pub const THIGH_L: &str = "thigh_l";
pub const SHIN_L: &str = "shin_l";
pub const FOOT_L: &str = "foot_l";
pub const THIGH_R: &str = "thigh_r";
pub const SHIN_R: &str = "shin_r";
pub const FOOT_R: &str = "foot_r";

/// The 17 main bone names in parent-first order.
pub const MAIN_BONES: [&str; 17] = [
    HIPS,
    SPINE,
    CHEST,
    NECK,
    HEAD,
    UPPER_ARM_L,
    FOREARM_L,
    HAND_L,
    UPPER_ARM_R,
    FOREARM_R,
    HAND_R,
    THIGH_L,
    SHIN_L,
    FOOT_L,
    THIGH_R,
    SHIN_R,
    FOOT_R,
];

/// One rig: a skeleton and the skin weights for a mesh with the same bone
/// count. Vertex count is checked when the rig is validated against a mesh.
#[derive(Clone, Debug, PartialEq)]
pub struct Rig {
    skeleton: Skeleton,
    weights: SkinWeights,
}

impl Rig {
    /// An empty rig for a mesh with `vertex_count` vertices.
    pub fn new(vertex_count: usize) -> Self {
        Self {
            skeleton: Skeleton::new(),
            weights: SkinWeights::new(vertex_count, 0),
        }
    }

    /// Join a skeleton and weights that already have the same bone count.
    pub fn from_parts(skeleton: Skeleton, weights: SkinWeights) -> Result<Self, RigError> {
        if skeleton.bone_count() != weights.bone_count() {
            return Err(RigError::BoneCount {
                skeleton: skeleton.bone_count(),
                weights: weights.bone_count(),
            });
        }
        Ok(Self { skeleton, weights })
    }

    pub fn skeleton(&self) -> &Skeleton {
        &self.skeleton
    }

    pub fn weights(&self) -> &SkinWeights {
        &self.weights
    }

    /// Add a bone and let the weights use its new bone index.
    pub fn add_bone(
        &mut self,
        name: &str,
        parent: Option<usize>,
        head: Vec3,
        tail: Vec3,
    ) -> Result<usize, RigError> {
        let index = self.skeleton.add_bone(name, parent, head, tail)?;
        self.weights.set_bone_count(self.skeleton.bone_count())?;
        Ok(index)
    }

    /// Append unweighted vertices up to `vertex_count`, each fully weighted to
    /// `bone`. Existing weights are untouched; nothing happens when the weights
    /// already cover that many vertices.
    pub fn extend_vertices_weighted(
        &mut self,
        vertex_count: usize,
        bone: usize,
    ) -> Result<(), RigError> {
        if vertex_count <= self.weights.vertex_count() {
            return Ok(());
        }
        if bone >= self.skeleton.bone_count() {
            return Err(WeightError::UnknownBone {
                vertex: self.weights.vertex_count(),
                bone,
            }
            .into());
        }
        while self.weights.vertex_count() < vertex_count {
            self.weights.push_vertex(&[Influence::new(bone, 1.0)])?;
        }
        Ok(())
    }

    /// Move a bone's rest head and tail.
    pub fn set_bone_rest(&mut self, index: usize, head: Vec3, tail: Vec3) -> Result<(), RigError> {
        self.skeleton.set_bone_rest(index, head, tail)?;
        Ok(())
    }

    /// Edit a bone's rest shape while keeping connected joints attached.
    pub fn edit_bone_connected(
        &mut self,
        index: usize,
        part: BoneEditPart,
        head: Vec3,
        tail: Vec3,
    ) -> Result<(), RigError> {
        self.skeleton.edit_bone_connected(index, part, head, tail)?;
        Ok(())
    }

    /// Rename a bone.
    pub fn rename_bone(&mut self, index: usize, name: &str) -> Result<(), RigError> {
        self.skeleton.rename_bone(index, name)?;
        Ok(())
    }

    /// Move a bone to another parent in the tree.
    pub fn set_parent(&mut self, index: usize, parent: Option<usize>) -> Result<(), RigError> {
        self.skeleton.set_parent(index, parent)?;
        Ok(())
    }

    /// Remove one bone, lift its children to its parent, remap the remaining
    /// weights and keep every vertex weighted when bones remain.
    pub fn remove_bone(&mut self, index: usize) -> Result<(), RigError> {
        if index >= self.skeleton.bone_count() {
            return Err(SkeletonError::UnknownBone { bone: index }.into());
        }
        let vertex_count = self.weights.vertex_count();
        if self.skeleton.bone_count() == 1 {
            self.skeleton.remove_bone(index)?;
            self.weights = SkinWeights::new(vertex_count, 0);
            return Ok(());
        }
        let parent = self.skeleton.bone(index).parent();
        let fallback = match parent {
            Some(parent) => Some(if parent > index { parent - 1 } else { parent }),
            None => Some(0),
        };
        self.skeleton.remove_bone(index)?;
        self.weights
            .remove_bone(index, fallback)
            .map_err(RigError::from)?;
        Ok(())
    }

    /// Set and normalize all influences of one vertex.
    pub fn set_weights(&mut self, vertex: usize, influences: &[Influence]) -> Result<(), RigError> {
        self.weights.set_weights(vertex, influences)?;
        Ok(())
    }

    /// Paint one bone's weight on one vertex, keeping the vertex normalized.
    pub fn set_bone_weight(
        &mut self,
        vertex: usize,
        bone: usize,
        weight: f32,
    ) -> Result<(), RigError> {
        self.weights.set_bone_weight(vertex, bone, weight)?;
        Ok(())
    }

    /// Sample a procedural animation for a bone selection validated against
    /// this rig's skeleton.
    pub fn sample_procedural(
        &self,
        animation: &ProceduralAnimation,
        bones: &[usize],
        time: f32,
    ) -> Result<Vec<BoneMotion>, ProceduralError> {
        animation.sample_skeleton(self.skeleton(), bones, time)
    }

    /// The model-space path one selected bone follows under a procedural
    /// animation, anchored at the bone's rest head.
    pub fn procedural_path(
        &self,
        animation: &ProceduralAnimation,
        bone: usize,
        selection_index: usize,
        selection_len: usize,
        samples: usize,
    ) -> Result<Vec<Vec3>, ProceduralError> {
        animation.model_path_for_bone(
            self.skeleton(),
            bone,
            selection_index,
            selection_len,
            samples,
        )
    }

    /// Build a rig from mesh shape and bind distance weights. The skeleton
    /// comes from [`auto_bone`]; the weights use [`DEFAULT_DISTANCE_POWER`].
    pub fn auto_bone(mesh: &crate::mesh::Mesh) -> Result<Self, RigError> {
        let skeleton = auto_bone(mesh)?;
        let weights = distance_weights(&skeleton, mesh.positions(), DEFAULT_DISTANCE_POWER)?;
        Self::from_parts(skeleton, weights)
    }

    /// Recompute every vertex weight from bone distances, keeping the
    /// skeleton. The mesh must have the same vertex count as the weights.
    pub fn assign_distance_weights(
        &mut self,
        mesh: &crate::mesh::Mesh,
        power: f32,
    ) -> Result<(), RigError> {
        if self.weights.vertex_count() != mesh.vert_count() {
            return Err(RigError::VertexCount {
                expected: mesh.vert_count(),
                found: self.weights.vertex_count(),
            });
        }
        self.weights = distance_weights(&self.skeleton, mesh.positions(), power)?;
        Ok(())
    }

    /// Skin matrices for a pose: `world_pose * inverse_bind`, one per bone.
    pub fn skin_matrices(&self, pose: &Pose) -> Result<Vec<Mat4>, PoseError> {
        pose.skin_matrices(&self.skeleton)
    }

    /// Deform rest model-space positions with a pose and this rig's weights.
    pub fn deform(&self, pose: &Pose, positions: &[Vec3]) -> Result<Vec<Vec3>, PoseError> {
        pose.deform_positions(&self.skeleton, &self.weights, positions)
    }

    /// Move, turn and scale every rest bone about `pivot`, matching a
    /// whole-object mesh transform: `pivot + rotation * (p - pivot) * scale +
    /// translation`. Weights and the local pose stay unchanged.
    pub fn transform_rest(
        &mut self,
        pivot: Vec3,
        translation: Vec3,
        rotation: glam::Quat,
        scale: f32,
    ) -> Result<(), RigError> {
        self.transform_rest_scaled(pivot, translation, rotation, Vec3::splat(scale))
    }

    /// Move, turn and scale every rest bone about `pivot` with one scale per
    /// axis, matching a whole-object mesh transform: `pivot + rotation * (p -
    /// pivot) * scale + translation`. Every scale part must be greater than
    /// zero. Weights and the local pose stay unchanged.
    pub fn transform_rest_scaled(
        &mut self,
        pivot: Vec3,
        translation: Vec3,
        rotation: glam::Quat,
        scale: Vec3,
    ) -> Result<(), RigError> {
        if !pivot.is_finite()
            || !translation.is_finite()
            || !rotation.is_finite()
            || !scale.is_finite()
            || scale.min_element() <= 0.0
        {
            return Err(RigError::Transform);
        }
        let mut next = self.skeleton.clone();
        let transform = |point: Vec3| pivot + (rotation * (point - pivot)) * scale + translation;
        for index in 0..next.bone_count() {
            let head = transform(next.bone(index).head());
            let tail = transform(next.bone(index).tail());
            next.set_bone_rest(index, head, tail)?;
        }
        self.skeleton = next;
        Ok(())
    }

    /// Check the tree, the bone counts, the mesh vertex count and every
    /// vertex weight.
    pub fn validate(&self, vertex_count: usize) -> Result<(), RigError> {
        self.skeleton.validate()?;
        if self.skeleton.bone_count() != self.weights.bone_count() {
            return Err(RigError::BoneCount {
                skeleton: self.skeleton.bone_count(),
                weights: self.weights.bone_count(),
            });
        }
        if self.weights.vertex_count() != vertex_count {
            return Err(RigError::VertexCount {
                expected: vertex_count,
                found: self.weights.vertex_count(),
            });
        }
        self.weights.validate()?;
        Ok(())
    }
}

/// A skeleton, weight, auto-bone or rig mismatch error.
#[derive(Clone, Debug, PartialEq)]
pub enum RigError {
    Skeleton(SkeletonError),
    Weights(WeightError),
    AutoBone(AutoBoneError),
    BoneCount { skeleton: usize, weights: usize },
    VertexCount { expected: usize, found: usize },
    DistancePower { power: f32 },
    NoBones,
    NonFinitePosition { vertex: usize },
    Transform,
}

impl From<AutoBoneError> for RigError {
    fn from(error: AutoBoneError) -> Self {
        Self::AutoBone(error)
    }
}

impl From<SkeletonError> for RigError {
    fn from(error: SkeletonError) -> Self {
        Self::Skeleton(error)
    }
}

impl From<WeightError> for RigError {
    fn from(error: WeightError) -> Self {
        Self::Weights(error)
    }
}

impl std::fmt::Display for RigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Skeleton(error) => write!(f, "{error}"),
            Self::Weights(error) => write!(f, "{error}"),
            Self::AutoBone(error) => write!(f, "{error}"),
            Self::BoneCount { skeleton, weights } => write!(
                f,
                "the skeleton has {skeleton} bones but the weights expect {weights}"
            ),
            Self::VertexCount { expected, found } => write!(
                f,
                "the mesh has {expected} vertices but the weights have {found}"
            ),
            Self::DistancePower { power } => write!(
                f,
                "distance falloff power {power} is outside {MIN_DISTANCE_POWER}..={MAX_DISTANCE_POWER}"
            ),
            Self::NoBones => write!(f, "there are no bones to bind weights to"),
            Self::NonFinitePosition { vertex } => {
                write!(f, "vertex {vertex} has a position that is not finite")
            }
            Self::Transform => {
                write!(f, "rig transform needs finite values and a positive scale")
            }
        }
    }
}

impl std::error::Error for RigError {}
