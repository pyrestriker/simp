//! Keyframed bone paths.
//!
//! A path stores model-space head positions for one bone at chosen times in
//! seconds. Sampling interpolates between adjacent keys, and applying a path
//! sets the bone's local pose translation so its posed head reaches the
//! sampled position. Paths are independent of the skin weights.

use glam::{Mat4, Quat, Vec3};

use super::{Pose, PoseError, Rig};

/// One position, local rotation and local scale on a bone's path at a time in
/// seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoneKeyframe {
    pub time: f32,
    /// Model-space head position.
    pub position: Vec3,
    /// Local delta rotation in the bone's rest-local frame.
    pub rotation: Quat,
    /// Local delta scale around the bone's rest-local axes.
    pub scale: Vec3,
}

/// The keyed path of one bone.
#[derive(Clone, Debug, PartialEq)]
pub struct BonePath {
    pub bone: usize,
    pub keys: Vec<BoneKeyframe>,
}

/// All keyed bone paths in a document.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Animation {
    paths: Vec<BonePath>,
}

/// A bad keyframe or path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnimationError {
    InvalidBone { bone: usize, count: usize },
    NonFiniteTime,
    NegativeTime { time: String },
    MissingKey { bone: usize, time: String },
    NonFinitePosition,
    NonFiniteRotation,
    InvalidScale,
    InvalidKeyCount,
}

impl std::fmt::Display for AnimationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidBone { bone, count } => {
                write!(f, "animation bone {bone} is out of range for {count} bones")
            }
            Self::NonFiniteTime => write!(f, "animation key time is not a finite number"),
            Self::NegativeTime { time } => {
                write!(f, "animation key time {time} must be zero or greater")
            }
            Self::MissingKey { bone, time } => {
                write!(f, "bone {bone} has no key near {time} s")
            }
            Self::NonFinitePosition => write!(f, "animation key position is not a finite point"),
            Self::NonFiniteRotation => {
                write!(
                    f,
                    "animation key rotation is not a finite, non-zero rotation"
                )
            }
            Self::InvalidScale => write!(f, "animation key scale must be finite and positive"),
            Self::InvalidKeyCount => write!(f, "an animation path has no keys"),
        }
    }
}

impl std::error::Error for AnimationError {}

impl Animation {
    pub fn paths(&self) -> &[BonePath] {
        &self.paths
    }

    pub fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }

    pub fn key_count(&self) -> usize {
        self.paths.iter().map(|path| path.keys.len()).sum()
    }

    pub fn path(&self, bone: usize) -> Option<&BonePath> {
        self.paths.iter().find(|path| path.bone == bone)
    }

    pub fn keys(&self, bone: usize) -> &[BoneKeyframe] {
        self.path(bone).map_or(&[], |path| path.keys.as_slice())
    }

    pub fn has_path(&self, bone: usize) -> bool {
        self.path(bone).is_some_and(|path| !path.keys.is_empty())
    }

    /// Add or replace a key at `time` for `bone`, with no extra rotation or
    /// scale.
    pub fn set_key(
        &mut self,
        bone: usize,
        time: f32,
        position: Vec3,
    ) -> Result<(), AnimationError> {
        self.set_key_pose_scale(bone, time, position, Quat::IDENTITY, Vec3::ONE)
    }

    /// Add or replace a key at `time` for `bone` with a local delta rotation
    /// and unit scale.
    pub fn set_key_pose(
        &mut self,
        bone: usize,
        time: f32,
        position: Vec3,
        rotation: Quat,
    ) -> Result<(), AnimationError> {
        self.set_key_pose_scale(bone, time, position, rotation, Vec3::ONE)
    }

    /// Add or replace a key at `time` for `bone` with a local delta rotation
    /// and scale.
    pub fn set_key_pose_scale(
        &mut self,
        bone: usize,
        time: f32,
        position: Vec3,
        rotation: Quat,
        scale: Vec3,
    ) -> Result<(), AnimationError> {
        if !time.is_finite() {
            return Err(AnimationError::NonFiniteTime);
        }
        if time < 0.0 {
            return Err(AnimationError::NegativeTime {
                time: time.to_string(),
            });
        }
        if !position.is_finite() {
            return Err(AnimationError::NonFinitePosition);
        }
        if !rotation.is_finite() || rotation.length_squared() <= 1e-12 {
            return Err(AnimationError::NonFiniteRotation);
        }
        if !scale.is_finite() || scale.x <= 0.0 || scale.y <= 0.0 || scale.z <= 0.0 {
            return Err(AnimationError::InvalidScale);
        }
        let key = BoneKeyframe {
            time,
            position,
            rotation: rotation.normalize(),
            scale,
        };
        if let Some(path) = self.paths.iter_mut().find(|path| path.bone == bone) {
            if let Some(existing) = path.keys.iter_mut().find(|k| (k.time - time).abs() < 1e-4) {
                *existing = key;
            } else {
                path.keys.push(key);
                path.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
            }
            return Ok(());
        }
        self.paths.push(BonePath {
            bone,
            keys: vec![key],
        });
        self.paths.sort_by_key(|path| path.bone);
        Ok(())
    }

    /// Remove the key nearest `time` for `bone`. Returns true when one was removed.
    pub fn remove_key(&mut self, bone: usize, time: f32) -> bool {
        let Some(index) = self.paths.iter().position(|path| path.bone == bone) else {
            return false;
        };
        let keys = &mut self.paths[index].keys;
        let Some(nearest) = keys
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| (a.time - time).abs().total_cmp(&(b.time - time).abs()))
            .map(|(i, _)| i)
        else {
            return false;
        };
        if (keys[nearest].time - time).abs() > 0.05 {
            return false;
        }
        keys.remove(nearest);
        if keys.is_empty() {
            self.paths.remove(index);
        }
        true
    }

    /// Move the key nearest `from` on `bone` to `to`, keeping its pose. A key
    /// already within 0.0001 s of `to` is replaced. Returns an error when no
    /// key sits within 0.05 s of `from` or when a time is invalid.
    pub fn move_key(&mut self, bone: usize, from: f32, to: f32) -> Result<(), AnimationError> {
        if !from.is_finite() || !to.is_finite() {
            return Err(AnimationError::NonFiniteTime);
        }
        if from < 0.0 {
            return Err(AnimationError::NegativeTime {
                time: from.to_string(),
            });
        }
        if to < 0.0 {
            return Err(AnimationError::NegativeTime {
                time: to.to_string(),
            });
        }
        let Some(index) = self.paths.iter().position(|path| path.bone == bone) else {
            return Err(AnimationError::MissingKey {
                bone,
                time: from.to_string(),
            });
        };
        let keys = &mut self.paths[index].keys;
        let Some(nearest) = keys
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| (a.time - from).abs().total_cmp(&(b.time - from).abs()))
            .map(|(i, _)| i)
        else {
            return Err(AnimationError::MissingKey {
                bone,
                time: from.to_string(),
            });
        };
        if (keys[nearest].time - from).abs() > 0.05 {
            return Err(AnimationError::MissingKey {
                bone,
                time: from.to_string(),
            });
        }
        let mut moved = keys.remove(nearest);
        moved.time = to;
        if let Some(existing) = keys.iter_mut().find(|key| (key.time - to).abs() < 1e-4) {
            *existing = moved;
        } else {
            keys.push(moved);
            keys.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        Ok(())
    }

    pub fn clear_path(&mut self, bone: usize) -> bool {
        let before = self.paths.len();
        self.paths.retain(|path| path.bone != bone);
        self.paths.len() != before
    }

    pub fn clear(&mut self) {
        self.paths.clear();
    }

    /// Drop the path of one bone and shift higher bone indices down by one.
    pub fn remove_bone(&mut self, bone: usize) {
        self.paths.retain(|path| path.bone != bone);
        for path in &mut self.paths {
            if path.bone > bone {
                path.bone -= 1;
            }
        }
    }

    /// Sample the full key of `bone` at `time` in seconds, returning its
    /// model-space head position, local rotation and local scale. Returns
    /// `None` when the bone has no keys. Times before the first key or after
    /// the last key hold the nearest end key.
    pub fn sample_keyframe(&self, bone: usize, time: f32) -> Option<BoneKeyframe> {
        let path = self.path(bone)?;
        if path.keys.is_empty() {
            return None;
        }
        if path.keys.len() == 1 || time <= path.keys[0].time {
            return Some(path.keys[0]);
        }
        let last = path.keys[path.keys.len() - 1];
        if time >= last.time {
            return Some(last);
        }
        for pair in path.keys.windows(2) {
            let a = pair[0];
            let b = pair[1];
            if time >= a.time && time <= b.time {
                let span = b.time - a.time;
                let t = if span > 1e-6 {
                    ((time - a.time) / span).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                return Some(BoneKeyframe {
                    time,
                    position: a.position.lerp(b.position, t),
                    rotation: a.rotation.slerp(b.rotation, t),
                    scale: a.scale.lerp(b.scale, t),
                });
            }
        }
        Some(last)
    }

    /// Sample the path of `bone` at `time` in seconds, returning its
    /// model-space head position and local rotation. Returns `None` when the
    /// bone has no keys. Times before the first key or after the last key hold
    /// the nearest end key.
    pub fn sample_pose(&self, bone: usize, time: f32) -> Option<(Vec3, Quat)> {
        self.sample_keyframe(bone, time)
            .map(|key| (key.position, key.rotation))
    }

    /// Sample the model-space head position, local rotation and local scale of
    /// `bone` at `time`.
    pub fn sample_pose_scale(&self, bone: usize, time: f32) -> Option<(Vec3, Quat, Vec3)> {
        self.sample_keyframe(bone, time)
            .map(|key| (key.position, key.rotation, key.scale))
    }

    /// Sample only the model-space head position of `bone` at `time`.
    pub fn sample(&self, bone: usize, time: f32) -> Option<Vec3> {
        self.sample_pose(bone, time).map(|(position, _)| position)
    }

    /// Apply every keyed path to `pose` at `time`. Returns the bones that were
    /// moved, in order.
    pub fn apply(&self, rig: &Rig, pose: &mut Pose, time: f32) -> Result<Vec<usize>, PoseError> {
        let skeleton = rig.skeleton();
        if pose.bone_count() != skeleton.bone_count() {
            return Err(PoseError::BoneCount {
                pose: pose.bone_count(),
                skeleton: skeleton.bone_count(),
            });
        }
        let mut applied = Vec::new();
        let mut paths: Vec<&BonePath> = self
            .paths
            .iter()
            .filter(|path| !path.keys.is_empty())
            .collect();
        paths.sort_by_key(|path| path.bone);
        for path in paths {
            if path.bone >= skeleton.bone_count() {
                return Err(PoseError::UnknownBone {
                    bone: path.bone,
                    count: skeleton.bone_count(),
                });
            }
            let Some((target, rotation, scale)) = self.sample_pose_scale(path.bone, time) else {
                continue;
            };
            pose.set_rotation(path.bone, rotation)?;
            pose.set_scale(path.bone, scale)?;
            let world = pose.world_matrices(skeleton)?;
            let bone = skeleton.bone(path.bone);
            let parent_world = bone.parent().map_or(Mat4::IDENTITY, |parent| world[parent]);
            let rest_local = skeleton.rest_local(path.bone);
            let frame = parent_world * rest_local;
            let base_head = frame.transform_point3(Vec3::ZERO);
            let local = frame.inverse().transform_vector3(target - base_head);
            if !local.is_finite() {
                return Err(PoseError::NonFiniteTranslation { bone: path.bone });
            }
            pose.set_translation(path.bone, local)?;
            applied.push(path.bone);
        }
        Ok(applied)
    }

    /// Check paths against a skeleton's bone count and every key's values.
    pub fn validate(&self, bone_count: usize) -> Result<(), AnimationError> {
        for path in &self.paths {
            if path.bone >= bone_count {
                return Err(AnimationError::InvalidBone {
                    bone: path.bone,
                    count: bone_count,
                });
            }
            if path.keys.is_empty() {
                return Err(AnimationError::InvalidKeyCount);
            }
            for key in &path.keys {
                if !key.time.is_finite() {
                    return Err(AnimationError::NonFiniteTime);
                }
                if key.time < 0.0 {
                    return Err(AnimationError::NegativeTime {
                        time: key.time.to_string(),
                    });
                }
                if !key.position.is_finite() {
                    return Err(AnimationError::NonFinitePosition);
                }
                if !key.rotation.is_finite() || key.rotation.length_squared() <= 1e-12 {
                    return Err(AnimationError::NonFiniteRotation);
                }
                if !key.scale.is_finite()
                    || key.scale.x <= 0.0
                    || key.scale.y <= 0.0
                    || key.scale.z <= 0.0
                {
                    return Err(AnimationError::InvalidScale);
                }
            }
        }
        Ok(())
    }
}

/// World-space head position of one bone under `pose`.
pub fn posed_bone_head(rig: &Rig, pose: &Pose, bone: usize) -> Option<Vec3> {
    if bone >= rig.skeleton().bone_count() || pose.bone_count() != rig.skeleton().bone_count() {
        return None;
    }
    let world = pose.world_matrices(rig.skeleton()).ok()?;
    Some(world[bone].transform_point3(Vec3::ZERO))
}

/// Quaternion helper used by tests and callers that need a bone's rest turn.
pub fn bone_rest_rotation(rig: &Rig, bone: usize) -> Option<Quat> {
    if bone >= rig.skeleton().bone_count() {
        return None;
    }
    let (scale, rotation, _) = rig
        .skeleton()
        .rest_world(bone)
        .to_scale_rotation_translation();
    if scale.is_finite() && scale.length_squared() > 0.0 {
        Some(rotation)
    } else {
        Some(Quat::IDENTITY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_bone_rig() -> Rig {
        let mut rig = Rig::new(0);
        rig.add_bone("root", None, Vec3::ZERO, Vec3::Y)
            .expect("root");
        rig.add_bone("child", Some(0), Vec3::Y, Vec3::Y * 2.0)
            .expect("child");
        rig
    }

    #[test]
    fn keys_interpolate_and_apply_to_the_posed_head() {
        let rig = two_bone_rig();
        let mut animation = Animation::default();
        animation.set_key(0, 0.0, Vec3::ZERO).expect("first key");
        animation
            .set_key(0, 2.0, Vec3::new(2.0, 0.0, 0.0))
            .expect("second key");
        assert_eq!(animation.key_count(), 2);
        assert_eq!(animation.sample(0, -1.0), Some(Vec3::ZERO));
        let middle = animation.sample(0, 1.0).expect("middle sample");
        assert!(middle.distance(Vec3::X) < 1e-5, "sampled {middle:?}");
        assert_eq!(animation.sample(0, 5.0), Some(Vec3::new(2.0, 0.0, 0.0)));
        assert_eq!(animation.sample(1, 1.0), None);

        let mut pose = Pose::new(2);
        let moved = animation.apply(&rig, &mut pose, 1.0).expect("apply");
        assert_eq!(moved, vec![0]);
        let root = posed_bone_head(&rig, &pose, 0).expect("root head");
        assert!(root.distance(Vec3::X) < 1e-4, "root moved to {root:?}");
        let child = posed_bone_head(&rig, &pose, 1).expect("child head");
        assert!(
            child.distance(Vec3::new(1.0, 1.0, 0.0)) < 1e-4,
            "child inherits the parent move: {child:?}"
        );

        // Setting the same time replaces the key instead of adding one.
        animation
            .set_key(0, 2.0, Vec3::new(3.0, 0.0, 0.0))
            .expect("replace key");
        assert_eq!(animation.keys(0).len(), 2);
        assert_eq!(animation.sample(0, 2.0), Some(Vec3::new(3.0, 0.0, 0.0)));
    }

    #[test]
    fn move_key_retimes_replaces_target_and_reports_missing_keys() {
        let mut animation = Animation::default();
        let turn = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        animation
            .set_key_pose(0, 0.0, Vec3::X, Quat::IDENTITY)
            .expect("first key");
        animation
            .set_key_pose(0, 1.0, Vec3::Y, turn)
            .expect("second key");
        animation.set_key(0, 2.0, Vec3::Z).expect("third key");
        animation.move_key(0, 1.03, 1.5).expect("move second key");
        let keys = animation.keys(0);
        assert_eq!(keys.len(), 3);
        assert_eq!(keys[1].time, 1.5);
        assert_eq!(keys[1].position, Vec3::Y);
        assert!(keys[1].rotation.angle_between(turn) < 1e-5);
        assert_eq!(animation.sample(0, 1.5), Some(Vec3::Y));
        let (_, rotation) = animation.sample_pose(0, 1.5).expect("moved rotation");
        assert!(rotation.angle_between(turn) < 1e-5);

        // Moving onto another key's time replaces that key.
        animation.move_key(0, 1.5, 0.0).expect("replace at target");
        let keys = animation.keys(0);
        assert_eq!(keys.len(), 2);
        assert_eq!(keys[0].time, 0.0);
        assert_eq!(keys[0].position, Vec3::Y);
        assert_eq!(keys[1].time, 2.0);
        animation
            .move_key(0, 2.0, 2.0)
            .expect("same time is a no-op");
        assert_eq!(animation.keys(0).len(), 2);

        assert_eq!(
            animation.move_key(0, 5.0, 3.0),
            Err(AnimationError::MissingKey {
                bone: 0,
                time: "5".to_string(),
            })
        );
        assert!(matches!(
            animation.move_key(2, 0.0, 1.0),
            Err(AnimationError::MissingKey { bone: 2, .. })
        ));
        assert_eq!(
            animation.move_key(0, f32::NAN, 1.0),
            Err(AnimationError::NonFiniteTime)
        );
        assert!(matches!(
            animation.move_key(0, 0.0, -1.0),
            Err(AnimationError::NegativeTime { .. })
        ));
        assert_eq!(animation.keys(0).len(), 2, "failed moves keep keys");
    }

    #[test]
    fn remove_and_clear_paths_and_bone_removal_shift_indices() {
        let mut animation = Animation::default();
        animation.set_key(0, 0.0, Vec3::ZERO).expect("key 0");
        animation.set_key(0, 1.0, Vec3::Y).expect("key 1");
        animation.set_key(1, 0.0, Vec3::X).expect("child key");
        assert!(!animation.remove_key(0, 0.5));
        assert!(animation.remove_key(0, 0.04), "removes the near key");
        assert_eq!(animation.keys(0).len(), 1);
        assert_eq!(animation.keys(0)[0].time, 1.0);
        assert!(animation.remove_key(0, 1.0));
        assert!(!animation.has_path(0));
        assert!(animation.has_path(1));

        animation.remove_bone(0);
        assert!(animation.has_path(0), "bone 1 shifts down to 0");
        assert_eq!(animation.keys(0)[0].position, Vec3::X);
        assert!(animation.clear_path(0));
        assert!(animation.is_empty());
        assert!(!animation.clear_path(0));
    }

    #[test]
    fn bad_keys_and_bad_bones_are_refused() {
        let rig = two_bone_rig();
        let mut animation = Animation::default();
        assert_eq!(
            animation.set_key(0, f32::NAN, Vec3::ZERO),
            Err(AnimationError::NonFiniteTime)
        );
        assert_eq!(
            animation.set_key(0, -1.0, Vec3::ZERO),
            Err(AnimationError::NegativeTime {
                time: "-1".to_string()
            })
        );
        assert_eq!(
            animation.set_key(0, 0.0, Vec3::splat(f32::INFINITY)),
            Err(AnimationError::NonFinitePosition)
        );
        animation
            .set_key(2, 0.0, Vec3::ZERO)
            .expect("stores bad bone");
        assert_eq!(
            animation.validate(2),
            Err(AnimationError::InvalidBone { bone: 2, count: 2 })
        );
        let mut pose = Pose::new(2);
        assert!(animation.apply(&rig, &mut pose, 0.0).is_err());
    }

    #[test]
    fn keyed_rotations_interpolate_and_apply_to_bone_tails() {
        let rig = two_bone_rig();
        let mut animation = Animation::default();
        animation
            .set_key_pose(1, 0.0, Vec3::Y, Quat::IDENTITY)
            .expect("first key");
        animation
            .set_key_pose(
                1,
                2.0,
                Vec3::Y,
                Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
            )
            .expect("second key");
        let (_, rotation) = animation.sample_pose(1, 1.0).expect("middle sample");
        let expected = Quat::from_rotation_z(std::f32::consts::FRAC_PI_4);
        assert!(rotation.angle_between(expected) < 1e-4);

        let mut pose = Pose::new(2);
        animation.apply(&rig, &mut pose, 1.0).expect("apply");
        let world = pose.world_matrices(rig.skeleton()).expect("world");
        let tail = world[1].transform_point3(Vec3::new(0.0, 1.0, 0.0));
        let expected_tail = Vec3::new(0.0, 1.0, 0.0) + Vec3::new(-0.70710677, 0.70710677, 0.0);
        assert!(
            tail.distance(expected_tail) < 1e-3,
            "mid-rotation tail is {tail:?}"
        );
        assert!(
            animation
                .set_key_pose(0, 0.0, Vec3::ZERO, Quat::from_xyzw(0.0, 0.0, 0.0, 0.0))
                .is_err()
        );
    }

    #[test]
    fn keyed_scales_interpolate_and_grow_skinned_geometry() {
        let mut rig = Rig::new(1);
        rig.add_bone("root", None, Vec3::ZERO, Vec3::Y)
            .expect("root");
        rig.set_weights(0, &[crate::rig::Influence::new(0, 1.0)])
            .expect("weights");
        let mut animation = Animation::default();
        animation
            .set_key_pose_scale(0, 0.0, Vec3::ZERO, Quat::IDENTITY, Vec3::ONE)
            .expect("first key");
        animation
            .set_key_pose_scale(0, 2.0, Vec3::ZERO, Quat::IDENTITY, Vec3::splat(3.0))
            .expect("second key");
        let (_, _, scale) = animation.sample_pose_scale(0, 1.0).expect("middle sample");
        assert!((scale.x - 2.0).abs() < 1e-5, "sampled scale {scale:?}");

        let mut pose = Pose::new(1);
        animation.apply(&rig, &mut pose, 1.0).expect("apply");
        assert!((pose.bone(0).expect("root").scale.x - 2.0).abs() < 1e-5);
        let points = rig
            .deform(&pose, &[Vec3::new(0.0, 1.0, 0.0)])
            .expect("deform");
        assert!(
            points[0].distance(Vec3::new(0.0, 2.0, 0.0)) < 1e-4,
            "scaled vertex is {:?}",
            points[0]
        );
        assert_eq!(
            animation.set_key_pose_scale(0, 0.0, Vec3::ZERO, Quat::IDENTITY, Vec3::ZERO),
            Err(AnimationError::InvalidScale)
        );
        assert_eq!(
            pose.set_scale(0, Vec3::new(1.0, 0.0, 1.0)),
            Err(PoseError::NonFiniteScale { bone: 0 })
        );
        assert!(!pose.is_rest());
    }
}
