//! Bone tree: named bones with rest head/tail positions and parent links.

use std::collections::BTreeSet;

use glam::{Mat4, Quat, Vec3};

use super::MAX_BONES;

/// Shortest accepted bone length in metres.
pub const MIN_BONE_LENGTH: f32 = 1e-6;
/// Rest endpoints within this distance count as the same connected joint.
pub const JOINT_EPSILON: f32 = 1e-4;

/// Which part of a bone a connected rest edit moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoneEditPart {
    Head,
    Tail,
    Whole,
}

/// One bone in a skeleton. Positions are in rest object space, metres, Y up.
#[derive(Clone, Debug, PartialEq)]
pub struct Bone {
    name: String,
    parent: Option<usize>,
    head: Vec3,
    tail: Vec3,
}

impl Bone {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn parent(&self) -> Option<usize> {
        self.parent
    }

    /// Rest joint position in object space.
    pub fn head(&self) -> Vec3 {
        self.head
    }

    /// Rest tail position in object space.
    pub fn tail(&self) -> Vec3 {
        self.tail
    }

    /// Length of the rest bone in metres.
    pub fn length(&self) -> f32 {
        (self.tail - self.head).length()
    }

    /// Unit direction from head to tail, or zero for a zero-length bone.
    pub fn direction(&self) -> Vec3 {
        (self.tail - self.head).normalize_or_zero()
    }
}

/// A tree of bones. An empty skeleton is allowed; a non-empty one has one
/// root bone, and every other bone has a parent in the tree.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Skeleton {
    bones: Vec<Bone>,
}

impl Skeleton {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn bone_count(&self) -> usize {
        self.bones.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bones.is_empty()
    }

    pub fn bones(&self) -> &[Bone] {
        &self.bones
    }

    pub fn bone(&self, index: usize) -> &Bone {
        &self.bones[index]
    }

    /// Index of the root bone, or `None` for an empty skeleton.
    pub fn root(&self) -> Option<usize> {
        self.bones.iter().position(|bone| bone.parent.is_none())
    }

    /// Index of the first bone with this exact name.
    pub fn find(&self, name: &str) -> Option<usize> {
        self.bones.iter().position(|bone| bone.name == name)
    }

    /// Direct children of a bone in index order.
    pub fn children(&self, parent: usize) -> impl Iterator<Item = usize> + '_ {
        self.bones
            .iter()
            .enumerate()
            .filter_map(move |(index, bone)| (bone.parent == Some(parent)).then_some(index))
    }

    /// True when `ancestor` is a strict ancestor of `descendant`.
    pub fn is_ancestor(&self, ancestor: usize, descendant: usize) -> bool {
        if ancestor >= self.bones.len() || descendant >= self.bones.len() {
            return false;
        }
        let mut current = self.bones[descendant].parent;
        let mut steps = 0;
        while let Some(parent) = current {
            if parent == ancestor {
                return true;
            }
            let Some(bone) = self.bones.get(parent) else {
                return false;
            };
            current = bone.parent;
            steps += 1;
            if steps > self.bones.len() {
                return false;
            }
        }
        false
    }

    /// Add a bone and return its index. The first bone must be a root; later
    /// bones need an existing parent.
    pub fn add_bone(
        &mut self,
        name: &str,
        parent: Option<usize>,
        head: Vec3,
        tail: Vec3,
    ) -> Result<usize, SkeletonError> {
        if self.bones.len() >= MAX_BONES {
            return Err(SkeletonError::TooManyBones {
                count: self.bones.len() + 1,
            });
        }
        if name.trim().is_empty() {
            return Err(SkeletonError::EmptyBoneName);
        }
        if self.bones.iter().any(|bone| bone.name == name) {
            return Err(SkeletonError::DuplicateBoneName(name.to_string()));
        }
        let index = self.bones.len();
        check_rest(index, head, tail)?;
        match parent {
            Some(parent) if parent >= self.bones.len() => {
                return Err(SkeletonError::UnknownParent {
                    bone: index,
                    parent,
                });
            }
            None if !self.bones.is_empty() => {
                return Err(SkeletonError::MultipleRoots {
                    count: self.root_count() + 1,
                });
            }
            _ => {}
        }
        self.bones.push(Bone {
            name: name.to_string(),
            parent,
            head,
            tail,
        });
        Ok(index)
    }

    /// Change a bone's rest head and tail.
    pub fn set_bone_rest(
        &mut self,
        index: usize,
        head: Vec3,
        tail: Vec3,
    ) -> Result<(), SkeletonError> {
        if index >= self.bones.len() {
            return Err(SkeletonError::UnknownBone { bone: index });
        }
        check_rest(index, head, tail)?;
        self.bones[index].head = head;
        self.bones[index].tail = tail;
        Ok(())
    }

    /// True when this bone's head sits on its parent's tail.
    pub fn is_connected(&self, index: usize) -> bool {
        let Some(bone) = self.bones.get(index) else {
            return false;
        };
        bone.parent
            .and_then(|parent| self.bones.get(parent))
            .is_some_and(|parent| bone.head.distance(parent.tail) <= JOINT_EPSILON)
    }

    /// Edit a bone's rest head, tail or whole segment while keeping connected
    /// joints together. A connected head drag also moves the parent's tail and
    /// the heads of siblings at that joint; a tail drag moves the heads of
    /// connected children; a whole-bone drag moves its connected subtree and
    /// the attached parent joint. A failed edit leaves the skeleton unchanged.
    pub fn edit_bone_connected(
        &mut self,
        index: usize,
        part: BoneEditPart,
        head: Vec3,
        tail: Vec3,
    ) -> Result<(), SkeletonError> {
        if index >= self.bones.len() {
            return Err(SkeletonError::UnknownBone { bone: index });
        }
        let old_head = self.bones[index].head;
        let old_tail = self.bones[index].tail;
        let mut next = self.clone();
        match part {
            BoneEditPart::Head => {
                next.bones[index].head = head;
                if let Some(parent) = next.bones[index].parent
                    && old_head.distance(next.bones[parent].tail) <= JOINT_EPSILON
                {
                    next.bones[parent].tail = head;
                    for other in 0..next.bones.len() {
                        if other != index
                            && next.bones[other].parent == Some(parent)
                            && next.bones[other].head.distance(old_head) <= JOINT_EPSILON
                        {
                            next.bones[other].head = head;
                        }
                    }
                }
            }
            BoneEditPart::Tail => {
                next.bones[index].tail = tail;
                for other in 0..next.bones.len() {
                    if next.bones[other].parent == Some(index)
                        && next.bones[other].head.distance(old_tail) <= JOINT_EPSILON
                    {
                        next.bones[other].head = tail;
                    }
                }
            }
            BoneEditPart::Whole => {
                let mut delta = head - old_head;
                if delta.length_squared() <= JOINT_EPSILON * JOINT_EPSILON {
                    delta = tail - old_tail;
                }
                let parent = next.bones[index].parent;
                if let Some(parent) = parent
                    && old_head.distance(next.bones[parent].tail) <= JOINT_EPSILON
                {
                    next.bones[parent].tail += delta;
                    for other in 0..next.bones.len() {
                        if other != index
                            && next.bones[other].parent == Some(parent)
                            && next.bones[other].head.distance(old_head) <= JOINT_EPSILON
                        {
                            next.bones[other].head += delta;
                        }
                    }
                }
                for other in 0..next.bones.len() {
                    if other == index || next.is_ancestor(index, other) {
                        next.bones[other].head += delta;
                        next.bones[other].tail += delta;
                    }
                }
            }
        }
        next.validate()?;
        *self = next;
        Ok(())
    }

    /// Rename a bone. Names must be non-empty and unique.
    pub fn rename_bone(&mut self, index: usize, name: &str) -> Result<(), SkeletonError> {
        if index >= self.bones.len() {
            return Err(SkeletonError::UnknownBone { bone: index });
        }
        if name.trim().is_empty() {
            return Err(SkeletonError::EmptyBoneName);
        }
        if self
            .bones
            .iter()
            .enumerate()
            .any(|(other, bone)| other != index && bone.name == name)
        {
            return Err(SkeletonError::DuplicateBoneName(name.to_string()));
        }
        self.bones[index].name = name.to_string();
        Ok(())
    }

    /// Remove a bone and lift its children to its parent.
    ///
    /// A root bone with more than one child is refused, because lifting all of
    /// its children would make several roots. Remove the extra children first,
    /// or remove the whole subtree with [`Self::remove_subtree`].
    pub fn remove_bone(&mut self, index: usize) -> Result<(), SkeletonError> {
        if index >= self.bones.len() {
            return Err(SkeletonError::UnknownBone { bone: index });
        }
        let parent = self.bones[index].parent;
        let children = self.children(index).count();
        if parent.is_none() && children > 1 {
            return Err(SkeletonError::RootWithChildren { children });
        }
        self.bones.remove(index);
        for bone in &mut self.bones {
            let Some(link) = bone.parent else {
                continue;
            };
            if link == index {
                bone.parent = parent.map(|p| if p > index { p - 1 } else { p });
            } else if link > index {
                bone.parent = Some(link - 1);
            }
        }
        Ok(())
    }

    /// Remove a bone and every bone below it.
    pub fn remove_subtree(&mut self, index: usize) -> Result<(), SkeletonError> {
        if index >= self.bones.len() {
            return Err(SkeletonError::UnknownBone { bone: index });
        }
        let mut doomed = vec![false; self.bones.len()];
        doomed[index] = true;
        for i in index + 1..self.bones.len() {
            if let Some(parent) = self.bones[i].parent
                && doomed[parent]
            {
                doomed[i] = true;
            }
        }
        let mut remap = vec![0usize; self.bones.len()];
        let mut next = 0usize;
        for (i, gone) in doomed.iter().enumerate() {
            if !gone {
                remap[i] = next;
                next += 1;
            }
        }
        let mut kept = Vec::with_capacity(next);
        for (i, mut bone) in self.bones.drain(..).enumerate() {
            if doomed[i] {
                continue;
            }
            bone.parent = bone.parent.map(|parent| remap[parent]);
            kept.push(bone);
        }
        self.bones = kept;
        Ok(())
    }

    /// Change a bone's parent. Rest positions stay in object space. Cycles and
    /// a second root are refused.
    pub fn set_parent(&mut self, index: usize, parent: Option<usize>) -> Result<(), SkeletonError> {
        if index >= self.bones.len() {
            return Err(SkeletonError::UnknownBone { bone: index });
        }
        match parent {
            Some(parent) => {
                if parent >= self.bones.len() {
                    return Err(SkeletonError::UnknownParent {
                        bone: index,
                        parent,
                    });
                }
                if parent == index || self.is_ancestor(index, parent) {
                    return Err(SkeletonError::ParentCycle {
                        bone: index,
                        parent,
                    });
                }
                self.bones[index].parent = Some(parent);
            }
            None if self.bones[index].parent.is_some() => {
                // A valid tree already has a root, so detaching a child would
                // leave two roots.
                return Err(SkeletonError::MultipleRoots {
                    count: self.root_count() + 1,
                });
            }
            None => {}
        }
        Ok(())
    }

    /// Check every bone, parent link and root count.
    pub fn validate(&self) -> Result<(), SkeletonError> {
        if self.bones.len() > MAX_BONES {
            return Err(SkeletonError::TooManyBones {
                count: self.bones.len(),
            });
        }
        let mut names = BTreeSet::new();
        let mut roots = 0usize;
        for (index, bone) in self.bones.iter().enumerate() {
            if bone.name.trim().is_empty() {
                return Err(SkeletonError::EmptyBoneName);
            }
            if !names.insert(bone.name.as_str()) {
                return Err(SkeletonError::DuplicateBoneName(bone.name.clone()));
            }
            check_rest(index, bone.head, bone.tail)?;
            match bone.parent {
                Some(parent) => {
                    if parent >= self.bones.len() {
                        return Err(SkeletonError::UnknownParent {
                            bone: index,
                            parent,
                        });
                    }
                    let mut current = Some(parent);
                    let mut steps = 0;
                    while let Some(path) = current {
                        if path == index {
                            return Err(SkeletonError::ParentCycle {
                                bone: index,
                                parent,
                            });
                        }
                        current = self.bones.get(path).and_then(|bone| bone.parent);
                        steps += 1;
                        if steps > self.bones.len() {
                            return Err(SkeletonError::ParentCycle {
                                bone: index,
                                parent,
                            });
                        }
                    }
                }
                None => roots += 1,
            }
        }
        if !self.bones.is_empty() && roots != 1 {
            return Err(SkeletonError::MultipleRoots { count: roots });
        }
        Ok(())
    }

    /// Rest world transform of a bone: origin at its rest head, +Y along the
    /// bone toward its tail. This is also its joint bind transform.
    pub fn rest_world(&self, index: usize) -> Mat4 {
        let bone = &self.bones[index];
        let direction = bone.direction();
        let direction = if direction == Vec3::ZERO {
            Vec3::Y
        } else {
            direction
        };
        let rotation = Quat::from_rotation_arc(Vec3::Y, direction);
        Mat4::from_rotation_translation(rotation, bone.head)
    }

    /// Rest transform in the parent bone's frame. A root bone uses its world
    /// rest transform.
    pub fn rest_local(&self, index: usize) -> Mat4 {
        let world = self.rest_world(index);
        match self.bones[index].parent {
            Some(parent) => self.rest_world(parent).inverse() * world,
            None => world,
        }
    }

    /// Rest world transforms in bone index order.
    pub fn rest_world_matrices(&self) -> Vec<Mat4> {
        (0..self.bones.len())
            .map(|index| self.rest_world(index))
            .collect()
    }

    /// Inverse bind matrices in bone index order, for GLB skin export and
    /// skinning math.
    pub fn inverse_bind_matrices(&self) -> Vec<Mat4> {
        self.rest_world_matrices()
            .into_iter()
            .map(|matrix| matrix.inverse())
            .collect()
    }

    fn root_count(&self) -> usize {
        self.bones
            .iter()
            .filter(|bone| bone.parent.is_none())
            .count()
    }
}

fn check_rest(index: usize, head: Vec3, tail: Vec3) -> Result<(), SkeletonError> {
    if !head.is_finite() || !tail.is_finite() {
        return Err(SkeletonError::NonFiniteBone { bone: index });
    }
    let delta = tail - head;
    let length = delta.length();
    if !delta.is_finite() || !length.is_finite() {
        return Err(SkeletonError::NonFiniteBone { bone: index });
    }
    if length <= MIN_BONE_LENGTH {
        return Err(SkeletonError::ZeroLengthBone { bone: index });
    }
    Ok(())
}

/// A bone tree could not be built or is not valid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SkeletonError {
    TooManyBones { count: usize },
    EmptyBoneName,
    DuplicateBoneName(String),
    UnknownBone { bone: usize },
    UnknownParent { bone: usize, parent: usize },
    ParentCycle { bone: usize, parent: usize },
    MultipleRoots { count: usize },
    RootWithChildren { children: usize },
    NonFiniteBone { bone: usize },
    ZeroLengthBone { bone: usize },
}

impl std::fmt::Display for SkeletonError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooManyBones { count } => {
                write!(
                    f,
                    "a skeleton can hold at most {MAX_BONES} bones, not {count}"
                )
            }
            Self::EmptyBoneName => write!(f, "a bone needs a name"),
            Self::DuplicateBoneName(name) => write!(f, "a bone named {name} already exists"),
            Self::UnknownBone { bone } => write!(f, "bone {bone} does not exist"),
            Self::UnknownParent { bone, parent } => {
                write!(f, "bone {bone} has parent {parent}, which does not exist")
            }
            Self::ParentCycle { bone, parent } => write!(
                f,
                "bone {bone} cannot use bone {parent} as parent because it would make a cycle"
            ),
            Self::MultipleRoots { count } => {
                write!(f, "a skeleton needs exactly one root bone, not {count}")
            }
            Self::RootWithChildren { children } => write!(
                f,
                "the root bone has {children} child bones; remove the extra children first"
            ),
            Self::NonFiniteBone { bone } => {
                write!(
                    f,
                    "bone {bone} has a rest position or length that is not finite"
                )
            }
            Self::ZeroLengthBone { bone } => write!(f, "bone {bone} has zero length"),
        }
    }
}

impl std::error::Error for SkeletonError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn chain() -> Skeleton {
        let mut skeleton = Skeleton::new();
        skeleton
            .add_bone("hips", None, Vec3::ZERO, Vec3::Y)
            .unwrap();
        skeleton
            .add_bone("spine", Some(0), Vec3::Y, Vec3::Y * 2.0)
            .unwrap();
        skeleton
    }

    #[test]
    fn validate_catches_corrupted_bones() {
        let mut skeleton = chain();
        skeleton.bones[0].tail = Vec3::ZERO;
        assert_eq!(
            skeleton.validate(),
            Err(SkeletonError::ZeroLengthBone { bone: 0 })
        );

        let mut skeleton = chain();
        skeleton.bones[0].name = "  ".to_string();
        assert_eq!(skeleton.validate(), Err(SkeletonError::EmptyBoneName));

        let mut skeleton = chain();
        skeleton.bones[1].name = "hips".to_string();
        assert_eq!(
            skeleton.validate(),
            Err(SkeletonError::DuplicateBoneName("hips".to_string()))
        );

        let mut skeleton = chain();
        skeleton.bones[1].parent = Some(7);
        assert_eq!(
            skeleton.validate(),
            Err(SkeletonError::UnknownParent { bone: 1, parent: 7 })
        );

        let mut skeleton = chain();
        skeleton.bones[0].parent = Some(1);
        skeleton.bones[1].parent = Some(0);
        assert_eq!(
            skeleton.validate(),
            Err(SkeletonError::ParentCycle { bone: 0, parent: 1 })
        );

        let mut skeleton = chain();
        skeleton.bones[0].head = Vec3::NAN;
        assert_eq!(
            skeleton.validate(),
            Err(SkeletonError::NonFiniteBone { bone: 0 })
        );

        let mut skeleton = chain();
        skeleton.bones[1].parent = None;
        assert_eq!(
            skeleton.validate(),
            Err(SkeletonError::MultipleRoots { count: 2 })
        );
    }
}
