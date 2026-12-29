//! Pose deformation: local bone rotations, translations and scales, skin
//! matrices and deformed vertex positions.

use glam::{EulerRot, Mat4, Quat, Vec3};

use super::{Skeleton, SkinWeights};

/// One bone's local pose delta: rotation, translation and scale in the bone's
/// rest local frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BonePose {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Default for BonePose {
    fn default() -> Self {
        Self {
            translation: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }
}

impl BonePose {
    /// True when this bone has no rotation, translation or scale.
    pub fn is_rest(&self) -> bool {
        self.translation == Vec3::ZERO && self.rotation == Quat::IDENTITY && self.scale == Vec3::ONE
    }

    /// The local delta transform for this bone.
    pub fn matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.translation)
    }
}

/// A pose for every bone in a skeleton. Bones start at rest. Rotations and
/// translations are local deltas; children inherit their parent's pose.
#[derive(Clone, Debug, PartialEq)]
pub struct Pose {
    bones: Vec<BonePose>,
}

impl Default for Pose {
    fn default() -> Self {
        Self::new(0)
    }
}

impl Pose {
    /// A rest pose with `bone_count` bones.
    pub fn new(bone_count: usize) -> Self {
        Self {
            bones: vec![BonePose::default(); bone_count],
        }
    }

    pub fn bone_count(&self) -> usize {
        self.bones.len()
    }

    pub fn bone(&self, bone: usize) -> Option<&BonePose> {
        self.bones.get(bone)
    }

    /// True when every bone is at rest.
    pub fn is_rest(&self) -> bool {
        self.bones.iter().all(BonePose::is_rest)
    }

    /// Reset every bone to rest.
    pub fn clear(&mut self) {
        for bone in &mut self.bones {
            *bone = BonePose::default();
        }
    }

    fn check_bone(&self, bone: usize) -> Result<(), PoseError> {
        if bone >= self.bones.len() {
            return Err(PoseError::UnknownBone {
                bone,
                count: self.bones.len(),
            });
        }
        Ok(())
    }

    /// Set a bone's local rotation. The quaternion must be finite and not zero.
    pub fn set_rotation(&mut self, bone: usize, rotation: Quat) -> Result<(), PoseError> {
        self.check_bone(bone)?;
        if !rotation.is_finite() || rotation.length_squared() <= 1e-12 {
            return Err(PoseError::NonFiniteRotation { bone });
        }
        self.bones[bone].rotation = rotation.normalize();
        Ok(())
    }

    /// Set a bone's local rotation from Euler angles in degrees around the
    /// bone's local X, Y and Z axes, in that order.
    pub fn set_rotation_degrees(&mut self, bone: usize, degrees: Vec3) -> Result<(), PoseError> {
        self.check_bone(bone)?;
        if !degrees.is_finite() {
            return Err(PoseError::NonFiniteRotation { bone });
        }
        let radians = degrees * (std::f32::consts::PI / 180.0);
        let rotation = Quat::from_euler(EulerRot::XYZ, radians.x, radians.y, radians.z);
        self.set_rotation(bone, rotation)
    }

    /// Set a bone's local translation in metres in the bone's rest-local frame.
    pub fn set_translation(&mut self, bone: usize, translation: Vec3) -> Result<(), PoseError> {
        self.check_bone(bone)?;
        if !translation.is_finite() {
            return Err(PoseError::NonFiniteTranslation { bone });
        }
        self.bones[bone].translation = translation;
        Ok(())
    }

    /// Set a bone's local scale. Every component must be finite and greater
    /// than zero; the scale is applied around the bone's posed head.
    pub fn set_scale(&mut self, bone: usize, scale: Vec3) -> Result<(), PoseError> {
        self.check_bone(bone)?;
        if !scale.is_finite() || scale.x <= 0.0 || scale.y <= 0.0 || scale.z <= 0.0 {
            return Err(PoseError::NonFiniteScale { bone });
        }
        self.bones[bone].scale = scale;
        Ok(())
    }

    /// Overwrite a bone's rotation and translation; keep its scale.
    pub fn set_bone(
        &mut self,
        bone: usize,
        rotation: Quat,
        translation: Vec3,
    ) -> Result<(), PoseError> {
        self.check_bone(bone)?;
        if !rotation.is_finite() || rotation.length_squared() <= 1e-12 {
            return Err(PoseError::NonFiniteRotation { bone });
        }
        if !translation.is_finite() {
            return Err(PoseError::NonFiniteTranslation { bone });
        }
        self.bones[bone].rotation = rotation.normalize();
        self.bones[bone].translation = translation;
        Ok(())
    }

    /// Turn a bone by a world-space rotation around its posed head, keeping
    /// its local translation. The bone's children and weighted mesh follow.
    pub fn rotate_bone_world(
        &mut self,
        skeleton: &Skeleton,
        bone: usize,
        rotation: Quat,
    ) -> Result<(), PoseError> {
        self.check_skeleton(skeleton)?;
        skeleton.validate()?;
        self.check_bone(bone)?;
        if !rotation.is_finite() || rotation.length_squared() <= 1e-12 {
            return Err(PoseError::NonFiniteRotation { bone });
        }
        let rotation = rotation.normalize();
        let world = self.world_matrices(skeleton)?;
        let parent_world = skeleton
            .bone(bone)
            .parent()
            .map_or(Mat4::IDENTITY, |parent| world[parent]);
        let base = parent_world * skeleton.rest_local(bone);
        let (_, base_rotation, _) = base.to_scale_rotation_translation();
        let local = base_rotation.inverse() * rotation * base_rotation;
        let current = self.bones[bone].rotation;
        self.set_rotation(bone, local * current)
    }

    /// Move a bone by a world-space delta, keeping its local rotation. The
    /// bone's children and weighted mesh follow.
    pub fn translate_bone_world(
        &mut self,
        skeleton: &Skeleton,
        bone: usize,
        delta: Vec3,
    ) -> Result<(), PoseError> {
        self.check_skeleton(skeleton)?;
        skeleton.validate()?;
        self.check_bone(bone)?;
        if !delta.is_finite() {
            return Err(PoseError::NonFiniteTranslation { bone });
        }
        let world = self.world_matrices(skeleton)?;
        let parent_world = skeleton
            .bone(bone)
            .parent()
            .map_or(Mat4::IDENTITY, |parent| world[parent]);
        let base = parent_world * skeleton.rest_local(bone);
        let local_delta = base.inverse().transform_vector3(delta);
        let current = self.bones[bone].translation;
        self.set_translation(bone, current + local_delta)
    }

    /// Local delta matrices in bone order.
    pub fn local_deltas(&self) -> Vec<Mat4> {
        self.bones.iter().map(BonePose::matrix).collect()
    }

    /// World pose matrices: rest local transform times local delta, inherited
    /// from parent to child.
    pub fn world_matrices(&self, skeleton: &Skeleton) -> Result<Vec<Mat4>, PoseError> {
        self.check_skeleton(skeleton)?;
        skeleton.validate()?;
        let mut world = vec![Mat4::IDENTITY; self.bones.len()];
        for index in 0..self.bones.len() {
            let local = skeleton.rest_local(index) * self.bones[index].matrix();
            world[index] = match skeleton.bone(index).parent() {
                Some(parent) => world[parent] * local,
                None => local,
            };
        }
        Ok(world)
    }

    /// Skin matrices `world_pose * inverse_bind`, one per bone.
    pub fn skin_matrices(&self, skeleton: &Skeleton) -> Result<Vec<Mat4>, PoseError> {
        let world = self.world_matrices(skeleton)?;
        let inverse_bind = skeleton.inverse_bind_matrices();
        Ok(world
            .into_iter()
            .zip(inverse_bind)
            .map(|(pose, inverse)| pose * inverse)
            .collect())
    }

    /// Deform rest model-space positions with this pose and a set of weights.
    pub fn deform_positions(
        &self,
        skeleton: &Skeleton,
        weights: &SkinWeights,
        positions: &[Vec3],
    ) -> Result<Vec<Vec3>, PoseError> {
        self.check_skeleton(skeleton)?;
        skeleton.validate()?;
        if weights.vertex_count() != positions.len() {
            return Err(PoseError::VertexCount {
                expected: weights.vertex_count(),
                found: positions.len(),
            });
        }
        if weights.bone_count() != self.bones.len() {
            return Err(PoseError::WeightBoneCount {
                pose: self.bones.len(),
                weights: weights.bone_count(),
            });
        }
        weights.validate()?;
        let skin = self.skin_matrices(skeleton)?;
        let mut out = Vec::with_capacity(positions.len());
        for (vertex, &position) in positions.iter().enumerate() {
            if !position.is_finite() {
                return Err(PoseError::NonFinitePosition { vertex });
            }
            let mut deformed = Vec3::ZERO;
            for influence in weights.weights(vertex) {
                deformed += skin[influence.bone].transform_point3(position) * influence.weight;
            }
            if !deformed.is_finite() {
                return Err(PoseError::NonFinitePosition { vertex });
            }
            out.push(deformed);
        }
        Ok(out)
    }

    fn check_skeleton(&self, skeleton: &Skeleton) -> Result<(), PoseError> {
        if self.bones.len() != skeleton.bone_count() {
            return Err(PoseError::BoneCount {
                pose: self.bones.len(),
                skeleton: skeleton.bone_count(),
            });
        }
        Ok(())
    }
}

/// A pose or rig mismatch that prevents deformation.
#[derive(Clone, Debug, PartialEq)]
pub enum PoseError {
    BoneCount { pose: usize, skeleton: usize },
    WeightBoneCount { pose: usize, weights: usize },
    UnknownBone { bone: usize, count: usize },
    NonFiniteRotation { bone: usize },
    NonFiniteTranslation { bone: usize },
    NonFiniteScale { bone: usize },
    VertexCount { expected: usize, found: usize },
    NonFinitePosition { vertex: usize },
    Skeleton(super::SkeletonError),
    Weights(super::WeightError),
}

impl From<super::SkeletonError> for PoseError {
    fn from(error: super::SkeletonError) -> Self {
        Self::Skeleton(error)
    }
}

impl From<super::WeightError> for PoseError {
    fn from(error: super::WeightError) -> Self {
        Self::Weights(error)
    }
}

impl std::fmt::Display for PoseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BoneCount { pose, skeleton } => write!(
                f,
                "the pose has {pose} bones but the skeleton has {skeleton}"
            ),
            Self::WeightBoneCount { pose, weights } => write!(
                f,
                "the pose has {pose} bones but the weights expect {weights}"
            ),
            Self::UnknownBone { bone, count } => {
                write!(f, "pose bone {bone} is out of range for {count} bones")
            }
            Self::NonFiniteRotation { bone } => {
                write!(f, "pose bone {bone} has a rotation that is not finite")
            }
            Self::NonFiniteTranslation { bone } => {
                write!(f, "pose bone {bone} has a translation that is not finite")
            }
            Self::NonFiniteScale { bone } => {
                write!(
                    f,
                    "pose bone {bone} has a scale that is not finite and positive"
                )
            }
            Self::VertexCount { expected, found } => write!(
                f,
                "the weights have {expected} vertices but there are {found} positions"
            ),
            Self::NonFinitePosition { vertex } => {
                write!(
                    f,
                    "pose deformation gave vertex {vertex} a non-finite position"
                )
            }
            Self::Skeleton(error) => write!(f, "{error}"),
            Self::Weights(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for PoseError {}
