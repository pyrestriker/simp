//! Basic looping animation presets.
//!
//! Each preset writes ordinary keyed bone paths for the named main bones it
//! finds on the skeleton. Bones a skeleton does not have are skipped. The root
//! bone carries the vertical bob. The last key repeats the first, so playback
//! loops without a jump.

use std::f32::consts::TAU;

use glam::{EulerRot, Quat, Vec3};

use super::{
    Animation, AnimationError, CHEST, FOOT_L, FOOT_R, FOREARM_L, FOREARM_R, HAND_L, HAND_R, HEAD,
    HIPS, Pose, PoseError, SHIN_L, SHIN_R, SPINE, Skeleton, SkeletonError, THIGH_L, THIGH_R,
    UPPER_ARM_L, UPPER_ARM_R,
};

/// Number of intervals between the first and last key of every preset.
pub const PRESET_SAMPLE_COUNT: usize = 8;

/// One basic looping animation preset for Animate mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimationPreset {
    Idle,
    Walk,
    Run,
    Talk,
    Wave,
}

impl AnimationPreset {
    /// Every preset in shelf display order.
    pub const ALL: [Self; 5] = [Self::Idle, Self::Walk, Self::Run, Self::Talk, Self::Wave];

    /// Lower-case command name used by `anim.add_preset`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Walk => "walk",
            Self::Run => "run",
            Self::Talk => "talk",
            Self::Wave => "wave",
        }
    }

    /// Short button label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::Walk => "Walk",
            Self::Run => "Run",
            Self::Talk => "Talk",
            Self::Wave => "Wave",
        }
    }

    /// Parse a command preset name, ignoring case and surrounding spaces.
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "idle" => Some(Self::Idle),
            "walk" => Some(Self::Walk),
            "run" => Some(Self::Run),
            "talk" => Some(Self::Talk),
            "wave" => Some(Self::Wave),
            _ => None,
        }
    }

    /// Length of one loop in seconds.
    pub fn duration(self) -> f32 {
        match self {
            Self::Idle => 2.0,
            Self::Walk => 1.0,
            Self::Run => 0.6,
            Self::Talk => 2.0,
            Self::Wave => 1.2,
        }
    }

    /// Build a fresh keyed clip for `skeleton`. Paths target only the named
    /// main bones present on the skeleton; the root (or hips, when present)
    /// carries the bob. The last key repeats the first exactly.
    pub fn build(self, skeleton: &Skeleton) -> Result<Animation, PresetError> {
        skeleton.validate()?;
        if skeleton.is_empty() {
            return Err(PresetError::EmptySkeleton);
        }
        let duration = self.duration();
        let targets = self.targets(skeleton);
        let mut animation = Animation::default();
        for step in 0..=PRESET_SAMPLE_COUNT {
            // The closing key reuses phase 0, so first and last keys match.
            let phase = if step == PRESET_SAMPLE_COUNT {
                0.0
            } else {
                step as f32 / PRESET_SAMPLE_COUNT as f32
            };
            let time = duration * step as f32 / PRESET_SAMPLE_COUNT as f32;
            let pose = self.pose_at(skeleton, phase)?;
            let world = pose.world_matrices(skeleton)?;
            for &bone in &targets {
                let bone_pose = pose.bone(bone).ok_or(PoseError::UnknownBone {
                    bone,
                    count: skeleton.bone_count(),
                })?;
                animation.set_key_pose(
                    bone,
                    time,
                    world[bone].transform_point3(Vec3::ZERO),
                    bone_pose.rotation,
                )?;
            }
        }
        animation.validate(skeleton.bone_count())?;
        Ok(animation)
    }

    /// Replace `animation` with this preset, leaving it unchanged on error.
    pub fn replace(
        self,
        skeleton: &Skeleton,
        animation: &mut Animation,
    ) -> Result<(), PresetError> {
        let next = self.build(skeleton)?;
        *animation = next;
        Ok(())
    }

    fn targets(self, skeleton: &Skeleton) -> Vec<usize> {
        let mut targets = Vec::new();
        targets.push(motion_bone(skeleton));
        let mut push = |name: &str| {
            if let Some(bone) = skeleton.find(name)
                && !targets.contains(&bone)
            {
                targets.push(bone);
            }
        };
        match self {
            Self::Idle => {
                for name in [
                    SPINE,
                    CHEST,
                    HEAD,
                    UPPER_ARM_L,
                    FOREARM_L,
                    UPPER_ARM_R,
                    FOREARM_R,
                ] {
                    push(name);
                }
            }
            Self::Walk | Self::Run => {
                for name in [
                    HIPS,
                    SPINE,
                    CHEST,
                    HEAD,
                    THIGH_L,
                    SHIN_L,
                    FOOT_L,
                    THIGH_R,
                    SHIN_R,
                    FOOT_R,
                    UPPER_ARM_L,
                    FOREARM_L,
                    UPPER_ARM_R,
                    FOREARM_R,
                ] {
                    push(name);
                }
            }
            Self::Talk => {
                for name in [
                    SPINE,
                    CHEST,
                    HEAD,
                    UPPER_ARM_L,
                    FOREARM_L,
                    HAND_L,
                    UPPER_ARM_R,
                    FOREARM_R,
                    HAND_R,
                ] {
                    push(name);
                }
            }
            Self::Wave => {
                for name in [SPINE, CHEST, HEAD] {
                    push(name);
                }
                if let Some((_, chain)) = wave_chain(skeleton) {
                    for name in chain {
                        push(name);
                    }
                }
            }
        }
        targets.sort_unstable();
        targets.dedup();
        targets
    }

    fn pose_at(self, skeleton: &Skeleton, phase: f32) -> Result<Pose, PresetError> {
        let mut pose = Pose::new(skeleton.bone_count());
        let angle = TAU * phase;
        let s = angle.sin();
        let s2 = (2.0 * angle).sin();
        let c2 = (2.0 * angle).cos();
        let motion_bone = motion_bone(skeleton);
        match self {
            Self::Idle => {
                let bob = 0.012 * s;
                pose.translate_bone_world(skeleton, motion_bone, Vec3::new(0.0, bob, 0.0))?;
                rotate_named(&mut pose, skeleton, SPINE, euler(2.0 * s, 0.0, 1.0 * s2))?;
                rotate_named(&mut pose, skeleton, CHEST, euler(3.0 * s, 1.5 * s, -s2))?;
                rotate_named(
                    &mut pose,
                    skeleton,
                    HEAD,
                    euler(-2.0 * s, -2.0 * s, 0.6 * s2),
                )?;
                rotate_named(&mut pose, skeleton, UPPER_ARM_L, arm_raise(1.0, 3.0 * s2))?;
                rotate_named(&mut pose, skeleton, UPPER_ARM_R, arm_raise(-1.0, 3.0 * s2))?;
                rotate_named(&mut pose, skeleton, FOREARM_L, arm_raise(1.0, 2.0 * s))?;
                rotate_named(&mut pose, skeleton, FOREARM_R, arm_raise(-1.0, 2.0 * s))?;
            }
            Self::Walk | Self::Run => {
                let run = self == Self::Run;
                let bob_amp = if run { 0.035 } else { 0.02 };
                let stride = if run { 42.0 } else { 26.0 };
                let swing_amp = if run { 36.0 } else { 22.0 };
                let elbow = if run { 65.0 } else { 20.0 };
                let bob = bob_amp * (1.0 - c2) * 0.5;
                pose.translate_bone_world(skeleton, motion_bone, Vec3::new(0.0, bob, 0.0))?;
                if run {
                    rotate_named(&mut pose, skeleton, HIPS, euler(4.0, 5.0 * s, 0.0))?;
                    rotate_named(&mut pose, skeleton, SPINE, euler(7.0, -3.0 * s, 0.0))?;
                    rotate_named(&mut pose, skeleton, CHEST, euler(4.0, -4.0 * s, 0.0))?;
                    rotate_named(&mut pose, skeleton, HEAD, euler(-6.0, 2.0 * s, 0.0))?;
                } else {
                    rotate_named(&mut pose, skeleton, HIPS, euler(0.0, 4.0 * s, 0.0))?;
                    rotate_named(&mut pose, skeleton, SPINE, euler(2.0, -2.0 * s, 0.0))?;
                    rotate_named(&mut pose, skeleton, CHEST, euler(1.5, -3.0 * s, 0.0))?;
                    rotate_named(&mut pose, skeleton, HEAD, euler(0.0, 1.5 * s, 0.0))?;
                }
                rotate_named(&mut pose, skeleton, THIGH_L, rot_x(-stride * s))?;
                rotate_named(&mut pose, skeleton, THIGH_R, rot_x(stride * s))?;
                let min_bend = if run { 12.0 } else { 0.0 };
                let bend = if run { 38.0 } else { 18.0 };
                rotate_named(
                    &mut pose,
                    skeleton,
                    SHIN_L,
                    rot_x(min_bend + bend * (1.0 - s) * 0.5),
                )?;
                rotate_named(
                    &mut pose,
                    skeleton,
                    SHIN_R,
                    rot_x(min_bend + bend * (1.0 + s) * 0.5),
                )?;
                rotate_named(&mut pose, skeleton, FOOT_L, rot_x(8.0 * s))?;
                rotate_named(&mut pose, skeleton, FOOT_R, rot_x(-8.0 * s))?;
                let lateral =
                    arm_lateral(skeleton, UPPER_ARM_L) || arm_lateral(skeleton, UPPER_ARM_R);
                let lower = if lateral {
                    if run { -35.0 } else { -50.0 }
                } else {
                    0.0
                };
                rotate_named(
                    &mut pose,
                    skeleton,
                    UPPER_ARM_L,
                    arm_swing(skeleton, UPPER_ARM_L, 1.0, swing_amp * s) * arm_raise(1.0, lower),
                )?;
                rotate_named(
                    &mut pose,
                    skeleton,
                    UPPER_ARM_R,
                    arm_swing(skeleton, UPPER_ARM_R, -1.0, swing_amp * s) * arm_raise(-1.0, lower),
                )?;
                rotate_named(
                    &mut pose,
                    skeleton,
                    FOREARM_L,
                    arm_elbow(skeleton, FOREARM_L, 1.0, elbow + 6.0 * s),
                )?;
                rotate_named(
                    &mut pose,
                    skeleton,
                    FOREARM_R,
                    arm_elbow(skeleton, FOREARM_R, -1.0, elbow - 6.0 * s),
                )?;
            }
            Self::Talk => {
                let bob = 0.006 * s;
                pose.translate_bone_world(skeleton, motion_bone, Vec3::new(0.0, bob, 0.0))?;
                rotate_named(&mut pose, skeleton, SPINE, euler(0.0, 4.0 * s, 1.5 * s))?;
                rotate_named(
                    &mut pose,
                    skeleton,
                    CHEST,
                    euler(2.5 * s2, 2.5 * s, 1.5 * s),
                )?;
                rotate_named(
                    &mut pose,
                    skeleton,
                    HEAD,
                    euler(6.0 * s2 + 1.5 * s, 10.0 * s, 4.0 * s),
                )?;
                let lateral =
                    arm_lateral(skeleton, UPPER_ARM_L) || arm_lateral(skeleton, UPPER_ARM_R);
                if lateral {
                    rotate_named(
                        &mut pose,
                        skeleton,
                        UPPER_ARM_L,
                        arm_raise(1.0, -35.0 + 7.0 * s),
                    )?;
                    rotate_named(
                        &mut pose,
                        skeleton,
                        UPPER_ARM_R,
                        arm_raise(-1.0, -35.0 - 7.0 * s),
                    )?;
                } else {
                    rotate_named(
                        &mut pose,
                        skeleton,
                        UPPER_ARM_L,
                        arm_swing(skeleton, UPPER_ARM_L, 1.0, 8.0 * s),
                    )?;
                    rotate_named(
                        &mut pose,
                        skeleton,
                        UPPER_ARM_R,
                        arm_swing(skeleton, UPPER_ARM_R, -1.0, 8.0 * s),
                    )?;
                }
                rotate_named(
                    &mut pose,
                    skeleton,
                    FOREARM_L,
                    arm_elbow(skeleton, FOREARM_L, 1.0, 50.0 + 18.0 * s),
                )?;
                rotate_named(
                    &mut pose,
                    skeleton,
                    FOREARM_R,
                    arm_elbow(skeleton, FOREARM_R, -1.0, 50.0 - 18.0 * s),
                )?;
                rotate_named(
                    &mut pose,
                    skeleton,
                    HAND_L,
                    arm_elbow(skeleton, HAND_L, 1.0, 12.0 * s2),
                )?;
                rotate_named(
                    &mut pose,
                    skeleton,
                    HAND_R,
                    arm_elbow(skeleton, HAND_R, -1.0, -12.0 * s2),
                )?;
            }
            Self::Wave => {
                let bob = 0.01 * (1.0 - c2) * 0.5;
                pose.translate_bone_world(skeleton, motion_bone, Vec3::new(0.0, bob, 0.0))?;
                rotate_named(&mut pose, skeleton, SPINE, euler(0.0, 0.0, 2.0 * s))?;
                rotate_named(&mut pose, skeleton, CHEST, euler(0.0, 0.0, 4.0 * s))?;
                rotate_named(&mut pose, skeleton, HEAD, euler(2.0 * s, 0.0, -5.0 * s))?;
                if let Some((side, [upper, forearm, hand])) = wave_chain(skeleton) {
                    rotate_named(&mut pose, skeleton, upper, arm_raise(side, 105.0 + 4.0 * s))?;
                    rotate_named(&mut pose, skeleton, forearm, arm_raise(side, 22.0 * s))?;
                    rotate_named(
                        &mut pose,
                        skeleton,
                        hand,
                        arm_raise(side, 10.0 * (angle - 0.6).sin()),
                    )?;
                }
            }
        }
        Ok(pose)
    }
}

/// Why a preset could not be built from a skeleton.
#[derive(Clone, Debug, PartialEq)]
pub enum PresetError {
    EmptySkeleton,
    Skeleton(SkeletonError),
    Pose(PoseError),
    Animation(AnimationError),
}

impl From<SkeletonError> for PresetError {
    fn from(error: SkeletonError) -> Self {
        Self::Skeleton(error)
    }
}

impl From<PoseError> for PresetError {
    fn from(error: PoseError) -> Self {
        Self::Pose(error)
    }
}

impl From<AnimationError> for PresetError {
    fn from(error: AnimationError) -> Self {
        Self::Animation(error)
    }
}

impl std::fmt::Display for PresetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptySkeleton => write!(
                f,
                "an animation preset needs a skeleton with at least one bone"
            ),
            Self::Skeleton(error) => write!(f, "animation preset skeleton: {error}"),
            Self::Pose(error) => write!(f, "animation preset pose: {error}"),
            Self::Animation(error) => write!(f, "animation preset keys: {error}"),
        }
    }
}

impl std::error::Error for PresetError {}

fn degrees(value: f32) -> f32 {
    value.to_radians()
}

fn rot_x(deg: f32) -> Quat {
    Quat::from_rotation_x(degrees(deg))
}

fn euler(x: f32, y: f32, z: f32) -> Quat {
    Quat::from_euler(EulerRot::XYZ, degrees(x), degrees(y), degrees(z))
}

fn rest_rotation(skeleton: &Skeleton, bone: usize) -> Quat {
    let (_, rotation, _) = skeleton.rest_world(bone).to_scale_rotation_translation();
    if rotation.is_finite() && rotation.length_squared() > 0.0 {
        rotation
    } else {
        Quat::IDENTITY
    }
}

fn set_world_rotation(
    pose: &mut Pose,
    skeleton: &Skeleton,
    bone: usize,
    world: Quat,
) -> Result<(), PoseError> {
    let rest = rest_rotation(skeleton, bone);
    let local = rest.inverse() * world * rest;
    pose.set_rotation(bone, local)
}

fn rotate_named(
    pose: &mut Pose,
    skeleton: &Skeleton,
    name: &str,
    world: Quat,
) -> Result<(), PoseError> {
    if let Some(bone) = skeleton.find(name) {
        set_world_rotation(pose, skeleton, bone, world)?;
    }
    Ok(())
}

/// True when the arm rests sideways (T-pose) rather than hanging down.
fn arm_lateral(skeleton: &Skeleton, name: &str) -> bool {
    skeleton
        .find(name)
        .map(|bone| {
            let direction = skeleton.bone(bone).direction();
            direction.x.abs() > direction.y.abs()
        })
        .unwrap_or(true)
}

/// Raise (positive) or lower (negative) an arm from its rest direction around
/// model Z. `side` is +1 for the left arm and -1 for the right arm.
fn arm_raise(side: f32, deg: f32) -> Quat {
    Quat::from_rotation_z(side * degrees(deg))
}

/// Swing an arm forward and back. A sideways arm swings around model Y and a
/// hanging arm swings around model X, with opposite signed directions.
fn arm_swing(skeleton: &Skeleton, upper: &str, side: f32, deg: f32) -> Quat {
    if arm_lateral(skeleton, upper) {
        Quat::from_rotation_y(degrees(deg))
    } else {
        Quat::from_rotation_x(side * degrees(deg))
    }
}

/// Bend an elbow or wrist toward the front/up. Sideways arms bend around model
/// Z; hanging arms bend around model X.
fn arm_elbow(skeleton: &Skeleton, limb: &str, side: f32, deg: f32) -> Quat {
    if arm_lateral(skeleton, limb) {
        Quat::from_rotation_z(side * degrees(deg))
    } else {
        Quat::from_rotation_x(-degrees(deg))
    }
}

/// Bone that carries the vertical bob: hips when present, else the root.
fn motion_bone(skeleton: &Skeleton) -> usize {
    skeleton
        .find(HIPS)
        .or_else(|| skeleton.root())
        .expect("a non-empty skeleton has a root")
}

/// Waving arm side (+1 left, -1 right) and its chain; the right arm wins, and
/// the left arm is the fallback. `None` when neither arm chain exists.
fn wave_chain(skeleton: &Skeleton) -> Option<(f32, [&'static str; 3])> {
    for (side, chain) in [
        (-1.0, [UPPER_ARM_R, FOREARM_R, HAND_R]),
        (1.0, [UPPER_ARM_L, FOREARM_L, HAND_L]),
    ] {
        if chain.iter().any(|name| skeleton.find(name).is_some()) {
            return Some((side, chain));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rig::{MAIN_BONES, Rig};

    fn full_skeleton() -> Skeleton {
        let mut skeleton = Skeleton::new();
        let hips = skeleton
            .add_bone(
                HIPS,
                None,
                Vec3::new(0.0, -0.1, 0.0),
                Vec3::new(0.0, 0.05, 0.0),
            )
            .expect("hips");
        let spine = skeleton
            .add_bone(
                SPINE,
                Some(hips),
                Vec3::new(0.0, 0.05, 0.0),
                Vec3::new(0.0, 0.2, 0.0),
            )
            .expect("spine");
        let chest = skeleton
            .add_bone(
                CHEST,
                Some(spine),
                Vec3::new(0.0, 0.2, 0.0),
                Vec3::new(0.0, 0.35, 0.0),
            )
            .expect("chest");
        skeleton
            .add_bone(
                HEAD,
                Some(chest),
                Vec3::new(0.0, 0.35, 0.0),
                Vec3::new(0.0, 0.5, 0.0),
            )
            .expect("head");
        for (upper, fore, hand, sign) in [
            (UPPER_ARM_L, FOREARM_L, HAND_L, 1.0f32),
            (UPPER_ARM_R, FOREARM_R, HAND_R, -1.0f32),
        ] {
            let shoulder = Vec3::new(0.0, 0.35, 0.0);
            let elbow = shoulder + Vec3::new(0.2 * sign, 0.0, 0.0);
            let wrist = elbow + Vec3::new(0.2 * sign, 0.0, 0.0);
            let tip = wrist + Vec3::new(0.1 * sign, 0.0, 0.0);
            let upper_bone = skeleton
                .add_bone(upper, Some(chest), shoulder, elbow)
                .expect("upper arm");
            let fore_bone = skeleton
                .add_bone(fore, Some(upper_bone), elbow, wrist)
                .expect("forearm");
            skeleton
                .add_bone(hand, Some(fore_bone), wrist, tip)
                .expect("hand");
        }
        for (thigh, shin, foot, sign) in [
            (THIGH_L, SHIN_L, FOOT_L, 1.0f32),
            (THIGH_R, SHIN_R, FOOT_R, -1.0f32),
        ] {
            let hip = Vec3::new(0.15 * sign, -0.1, 0.0);
            let knee = hip + Vec3::new(0.0, -0.2, 0.0);
            let ankle = knee + Vec3::new(0.0, -0.2, 0.0);
            let toe = ankle + Vec3::new(0.0, 0.0, 0.12);
            let thigh_bone = skeleton
                .add_bone(thigh, Some(hips), hip, knee)
                .expect("thigh");
            let shin_bone = skeleton
                .add_bone(shin, Some(thigh_bone), knee, ankle)
                .expect("shin");
            skeleton
                .add_bone(foot, Some(shin_bone), ankle, toe)
                .expect("foot");
        }
        skeleton.validate().expect("full skeleton");
        skeleton
    }

    fn partial_skeleton() -> Skeleton {
        let mut skeleton = Skeleton::new();
        let hips = skeleton
            .add_bone(HIPS, None, Vec3::ZERO, Vec3::Y)
            .expect("hips");
        let spine = skeleton
            .add_bone(SPINE, Some(hips), Vec3::Y, Vec3::Y * 2.0)
            .expect("spine");
        let chest = skeleton
            .add_bone(CHEST, Some(spine), Vec3::Y * 2.0, Vec3::Y * 3.0)
            .expect("chest");
        skeleton
            .add_bone(HEAD, Some(chest), Vec3::Y * 3.0, Vec3::Y * 4.0)
            .expect("head");
        skeleton
    }

    #[test]
    fn preset_names_and_durations_are_stable() {
        assert_eq!(AnimationPreset::ALL.len(), 5);
        for preset in AnimationPreset::ALL {
            assert_eq!(AnimationPreset::from_name(preset.name()), Some(preset));
            assert_eq!(
                AnimationPreset::from_name(&format!(" {} ", preset.label())),
                Some(preset)
            );
            assert!(preset.duration() > 0.0);
        }
        assert_eq!(AnimationPreset::from_name("dance"), None);
    }

    fn test_rig(skeleton: &Skeleton) -> Rig {
        Rig::from_parts(
            skeleton.clone(),
            crate::rig::SkinWeights::new(0, skeleton.bone_count()),
        )
        .expect("rig")
    }

    #[test]
    fn all_presets_key_main_bones_as_exact_loops() {
        let skeleton = full_skeleton();
        let rig = test_rig(&skeleton);
        for preset in AnimationPreset::ALL {
            let animation = preset.build(&skeleton).expect("preset");
            animation
                .validate(skeleton.bone_count())
                .expect("valid animation");
            assert!(!animation.is_empty(), "{} is empty", preset.name());
            assert!(
                animation.paths().len() >= 4,
                "{} keys a useful set of bones",
                preset.name()
            );
            let duration = preset.duration();
            for path in animation.paths() {
                let keys = &path.keys;
                assert_eq!(
                    keys.len(),
                    PRESET_SAMPLE_COUNT + 1,
                    "{} path {} should have 9 keys",
                    preset.name(),
                    path.bone
                );
                let first = keys[0];
                let last = keys[keys.len() - 1];
                assert!(first.time.abs() < 1e-6);
                assert!((last.time - duration).abs() < 1e-5);
                assert!(
                    first.position.distance(last.position) < 1e-5,
                    "{} bone {} loops in position",
                    preset.name(),
                    path.bone
                );
                assert!(
                    first.rotation.angle_between(last.rotation) < 1e-5,
                    "{} bone {} loops in rotation",
                    preset.name(),
                    path.bone
                );
            }
            let mut start = Pose::new(skeleton.bone_count());
            animation.apply(&rig, &mut start, 0.0).expect("start");
            let mut end = Pose::new(skeleton.bone_count());
            animation.apply(&rig, &mut end, duration).expect("end");
            for bone in 0..skeleton.bone_count() {
                let a = start.bone(bone).expect("start bone");
                let b = end.bone(bone).expect("end bone");
                assert!(
                    a.rotation.angle_between(b.rotation) < 1e-5
                        && a.translation.distance(b.translation) < 1e-5,
                    "{} bone {bone} pose loops",
                    preset.name()
                );
            }
            let mut posed = Pose::new(skeleton.bone_count());
            animation
                .apply(&rig, &mut posed, duration * 0.25)
                .expect("quarter pose");
            assert!(
                !posed.is_rest(),
                "{} preset poses bones at quarter time",
                preset.name()
            );
            match preset {
                AnimationPreset::Idle => {
                    assert!(animation.has_path(skeleton.find(CHEST).unwrap()));
                    assert!(animation.has_path(skeleton.find(HEAD).unwrap()));
                }
                AnimationPreset::Walk | AnimationPreset::Run => {
                    for name in [THIGH_L, THIGH_R, UPPER_ARM_L, UPPER_ARM_R] {
                        assert!(
                            animation.has_path(skeleton.find(name).unwrap()),
                            "{} keys {name}",
                            preset.name()
                        );
                    }
                }
                AnimationPreset::Talk => {
                    assert!(animation.has_path(skeleton.find(HEAD).unwrap()));
                    assert!(animation.has_path(skeleton.find(FOREARM_L).unwrap()));
                    assert!(animation.has_path(skeleton.find(FOREARM_R).unwrap()));
                }
                AnimationPreset::Wave => {
                    for name in [UPPER_ARM_R, FOREARM_R, HAND_R] {
                        assert!(
                            animation.has_path(skeleton.find(name).unwrap()),
                            "wave keys {name}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn run_is_larger_than_walk_and_wave_lifts_the_right_arm() {
        let skeleton = full_skeleton();
        let walk = AnimationPreset::Walk.build(&skeleton).expect("walk");
        let run = AnimationPreset::Run.build(&skeleton).expect("run");
        let thigh = skeleton.find(THIGH_L).unwrap();
        let walk_angle = walk
            .sample_pose(thigh, AnimationPreset::Walk.duration() * 0.25)
            .expect("walk thigh")
            .1
            .angle_between(Quat::IDENTITY);
        let run_angle = run
            .sample_pose(thigh, AnimationPreset::Run.duration() * 0.25)
            .expect("run thigh")
            .1
            .angle_between(Quat::IDENTITY);
        assert!(
            run_angle > walk_angle * 1.3,
            "run stride {run_angle} should exceed walk {walk_angle}"
        );
        assert!(run.keys(thigh).len() == walk.keys(thigh).len());
        assert!(AnimationPreset::Run.duration() < AnimationPreset::Walk.duration());

        let wave = AnimationPreset::Wave.build(&skeleton).expect("wave");
        let rig = test_rig(&skeleton);
        let arm = skeleton.find(UPPER_ARM_R).unwrap();
        let mut pose = Pose::new(skeleton.bone_count());
        wave.apply(&rig, &mut pose, AnimationPreset::Wave.duration() * 0.5)
            .expect("wave pose");
        let rest_tail = skeleton.rest_world(arm).transform_point3(Vec3::new(
            0.0,
            skeleton.bone(arm).length(),
            0.0,
        ));
        let posed_tail = pose.world_matrices(&skeleton).expect("wave matrices")[arm]
            .transform_point3(Vec3::new(0.0, skeleton.bone(arm).length(), 0.0));
        assert!(
            posed_tail.y > rest_tail.y + 0.15,
            "wave lifts the right arm: rest {rest_tail:?}, posed {posed_tail:?}"
        );
        let head = wave
            .sample_pose(skeleton.find(HEAD).unwrap(), 0.0)
            .expect("wave head")
            .1;
        assert!(head.angle_between(Quat::IDENTITY) < 1e-5);
    }

    #[test]
    fn presets_skip_missing_main_bones_and_handle_a_single_root() {
        let partial = partial_skeleton();
        for preset in AnimationPreset::ALL {
            let animation = preset.build(&partial).expect("partial preset");
            animation
                .validate(partial.bone_count())
                .expect("partial valid");
            assert!(!animation.is_empty());
            assert!(
                animation
                    .paths()
                    .iter()
                    .all(|path| path.bone < partial.bone_count())
            );
        }
        let mut single = Skeleton::new();
        single
            .add_bone("root", None, Vec3::ZERO, Vec3::Y)
            .expect("root");
        let single_rig = test_rig(&single);
        for preset in AnimationPreset::ALL {
            let animation = preset.build(&single).expect("single root preset");
            assert!(animation.has_path(0), "{} keys the root", preset.name());
            assert_eq!(animation.paths().len(), 1);
            let mut pose = Pose::new(1);
            animation
                .apply(&single_rig, &mut pose, preset.duration() * 0.25)
                .expect("single root pose");
        }
        assert_eq!(
            AnimationPreset::Idle.build(&Skeleton::new()).unwrap_err(),
            PresetError::EmptySkeleton
        );
        let mut animation = Animation::default();
        let built = AnimationPreset::Talk.build(&partial).expect("talk");
        animation.set_key(0, 0.0, Vec3::ZERO).expect("old key");
        AnimationPreset::Talk
            .replace(&partial, &mut animation)
            .expect("replace");
        assert_eq!(animation, built);
    }

    #[test]
    fn wave_uses_the_left_arm_when_the_right_arm_is_missing() {
        let mut skeleton = Skeleton::new();
        let root = skeleton
            .add_bone("root", None, Vec3::ZERO, Vec3::Y)
            .expect("root");
        skeleton
            .add_bone(
                UPPER_ARM_L,
                Some(root),
                Vec3::new(0.0, 0.5, 0.0),
                Vec3::new(0.4, 0.5, 0.0),
            )
            .expect("left arm");
        let wave = AnimationPreset::Wave.build(&skeleton).expect("wave");
        assert!(wave.has_path(skeleton.find(UPPER_ARM_L).unwrap()));
        assert!(!wave.has_path(skeleton.find(UPPER_ARM_R).unwrap_or(99)));
    }

    #[test]
    fn presets_key_only_main_bones_and_leave_extra_bones_to_follow() {
        let mut skeleton = full_skeleton();
        skeleton
            .add_bone(
                "tail",
                Some(skeleton.find(HIPS).unwrap()),
                Vec3::new(0.0, 0.0, -0.1),
                Vec3::new(0.0, 0.0, -0.4),
            )
            .expect("tail");
        for preset in AnimationPreset::ALL {
            let animation = preset.build(&skeleton).expect("preset");
            let names: Vec<String> = animation
                .paths()
                .iter()
                .map(|path| skeleton.bone(path.bone).name().to_string())
                .collect();
            assert!(
                names.iter().all(|name| MAIN_BONES.contains(&name.as_str())),
                "{} keyed a non-main bone: {names:?}",
                preset.name()
            );
            assert!(!names.iter().any(|name| name == "tail"));
        }
    }

    #[test]
    fn idle_is_gentler_than_talk_and_all_presets_deform_a_rig() {
        let skeleton = full_skeleton();
        let idle = AnimationPreset::Idle.build(&skeleton).expect("idle");
        let talk = AnimationPreset::Talk.build(&skeleton).expect("talk");
        let head = skeleton.find(HEAD).unwrap();
        let idle_angle = idle
            .sample_pose(head, 0.5)
            .expect("idle head")
            .1
            .angle_between(Quat::IDENTITY);
        let talk_angle = talk
            .sample_pose(head, 0.25)
            .expect("talk head")
            .1
            .angle_between(Quat::IDENTITY);
        assert!(
            talk_angle > idle_angle,
            "talk head {talk_angle} should move more than idle {idle_angle}"
        );
        let mesh = crate::primitives::cube(1.0);
        let positions: Vec<Vec3> = mesh.positions().collect();
        let weights = super::super::distance_weights(&skeleton, positions.iter().copied(), 4.0)
            .expect("weights");
        let rig = Rig::from_parts(skeleton, weights).expect("rig");
        for preset in AnimationPreset::ALL {
            let animation = preset.build(rig.skeleton()).expect("preset");
            let mut pose = Pose::new(rig.skeleton().bone_count());
            animation
                .apply(&rig, &mut pose, preset.duration() * 0.25)
                .expect("preset pose");
            let deformed = rig.deform(&pose, &positions).expect("deform");
            assert!(
                positions
                    .iter()
                    .zip(&deformed)
                    .any(|(rest, posed)| rest.distance(*posed) > 1e-3),
                "the {} preset deforms weighted vertices",
                preset.name()
            );
            let head =
                crate::rig::posed_bone_head(&rig, &pose, rig.skeleton().find(THIGH_L).unwrap())
                    .expect("posed thigh");
            assert!(head.is_finite());
        }
    }
}
