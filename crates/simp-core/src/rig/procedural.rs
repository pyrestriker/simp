//! Procedural bone paths: Round Path, Shuffle Path and Wiggle.
//!
//! The paths produce [`BoneMotion`] offsets in model space (metres, Y up).
//! Add the translation to a bone's rest head and apply the rotation to its
//! rest orientation; the caller composes that with the model transform. The
//! same path therefore stays relative to the model when the model moves or
//! turns.
//!
//! - [`RoundPath`] is a closed spline loop. Its curvature points can be edited
//!   with a path tool, and each selected bone can use a primary or alternate
//!   phase, shiftable by `alternate_by` plus a shared `offset`. This gives a
//!   walk-style left/right alternation when the roles alternate.
//! - [`ShufflePath`] sends bones back and forth along a line from end to end.
//!   It can also rotate them around the path axis. [`ShufflePath::swirl_points`]
//!   gives a helix preview around the line; draw it in [`SWIRL_PINK`].
//! - [`Wiggle`] gives each selected bone its own small loop in the model XZ
//!   plane, with phase spaced across the selection so the motion travels like
//!   a wave.
//!
//! `duration` is the length of one cycle in seconds at speed 1, and `speed` is
//! a positive rate multiplier. The effective cycle period is `duration / speed`.
//! Phase values (`alternate_by`, `offset`) are in turns: 0.5 is half a cycle.

use std::collections::BTreeSet;
use std::f32::consts::TAU;

use glam::{Mat3, Quat, Vec3};

use super::{MAX_BONES, Skeleton};

/// Fewest curvature points a round path can have.
pub const MIN_CURVATURE_POINTS: usize = 3;
/// Most curvature points a round path can have.
pub const MAX_CURVATURE_POINTS: usize = 64;
/// Radius of the shuffle swirl preview as a fraction of the path length.
pub const SWIRL_RADIUS_RATIO: f32 = 0.08;
/// Pink colour of the shuffle swirl preview, RGBA.
pub const SWIRL_PINK: [u8; 4] = [255, 105, 180, 255];

/// One bone's procedural offset in model space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoneMotion {
    /// Index of the selected bone in the skeleton.
    pub bone: usize,
    /// Offset added to the bone's rest head, in model space metres.
    pub translation: Vec3,
    /// Rotation delta around the bone's rest head, in model space.
    pub rotation: Quat,
}

/// The radio choice for one selected bone in a round path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhaseRole {
    /// Follow the base path phase plus the shared offset.
    Primary,
    /// Follow the base path phase shifted by `alternate_by` plus the shared
    /// offset.
    Alternate,
}

/// Per-bone phase choices for a round path.
#[derive(Clone, Debug, PartialEq)]
pub struct RoundPhase {
    alternate_by: f32,
    offset: f32,
    roles: Vec<PhaseRole>,
}

impl Default for RoundPhase {
    fn default() -> Self {
        Self {
            alternate_by: 0.5,
            offset: 0.0,
            roles: Vec::new(),
        }
    }
}

impl RoundPhase {
    /// Phase shift, in turns, given to bones with [`PhaseRole::Alternate`].
    pub fn alternate_by(&self) -> f32 {
        self.alternate_by
    }

    /// Phase shift, in turns, added to every selected bone.
    pub fn offset(&self) -> f32 {
        self.offset
    }

    /// Radio choices in selection order. Missing entries act as Primary.
    pub fn roles(&self) -> &[PhaseRole] {
        &self.roles
    }

    pub fn set_alternate_by(&mut self, turns: f32) -> Result<(), ProceduralError> {
        if !turns.is_finite() {
            return Err(ProceduralError::Phase {
                field: "alternate-by",
            });
        }
        self.alternate_by = turns;
        Ok(())
    }

    pub fn set_offset(&mut self, turns: f32) -> Result<(), ProceduralError> {
        if !turns.is_finite() {
            return Err(ProceduralError::Phase { field: "offset" });
        }
        self.offset = turns;
        Ok(())
    }

    /// Set the radio choice for one selection slot. Slots before it that have
    /// no choice yet become Primary.
    pub fn set_role(
        &mut self,
        selection_index: usize,
        role: PhaseRole,
    ) -> Result<(), ProceduralError> {
        if selection_index >= MAX_BONES {
            return Err(ProceduralError::PhaseIndex {
                index: selection_index,
                max: MAX_BONES,
            });
        }
        if self.roles.len() <= selection_index {
            self.roles.resize(selection_index + 1, PhaseRole::Primary);
        }
        self.roles[selection_index] = role;
        Ok(())
    }

    /// Replace all radio choices in selection order.
    pub fn set_roles(&mut self, roles: &[PhaseRole]) -> Result<(), ProceduralError> {
        if roles.len() > MAX_BONES {
            return Err(ProceduralError::PhaseIndex {
                index: roles.len(),
                max: MAX_BONES,
            });
        }
        self.roles = roles.to_vec();
        Ok(())
    }

    /// Total phase shift in turns for one selection slot: `offset`, plus
    /// `alternate_by` when that slot's role is Alternate.
    pub fn shift_for(&self, selection_index: usize) -> f32 {
        let role = self
            .roles
            .get(selection_index)
            .copied()
            .unwrap_or(PhaseRole::Primary);
        let alternate = match role {
            PhaseRole::Primary => 0.0,
            PhaseRole::Alternate => self.alternate_by,
        };
        self.offset + alternate
    }
}

/// A closed round path for selected bones. Points are offsets relative to the
/// model origin. The loop lies in the plane that contains `direction`, and
/// `tilt` rotates that plane around `direction`.
#[derive(Clone, Debug, PartialEq)]
pub struct RoundPath {
    size: f32,
    direction: Vec3,
    tilt: f32,
    speed: f32,
    duration: f32,
    points: Vec<Vec3>,
    phase: RoundPhase,
}

impl Default for RoundPath {
    fn default() -> Self {
        Self::new(1.0, Vec3::Z, 0.0, 8).expect("a 1 m round path is valid")
    }
}

impl RoundPath {
    /// Build a round path with `curvature_points` points on a round loop of
    /// diameter `size` metres. `direction` is the loop's forward axis and
    /// `tilt` (radians) rotates the loop plane around that axis.
    pub fn new(
        size: f32,
        direction: Vec3,
        tilt: f32,
        curvature_points: usize,
    ) -> Result<Self, ProceduralError> {
        let size = check_size(size)?;
        let direction = check_direction(direction)?;
        check_tilt(tilt)?;
        check_curvature_points(curvature_points)?;
        let points = circle_points(size, direction, tilt, curvature_points);
        Ok(Self {
            size,
            direction,
            tilt,
            speed: 1.0,
            duration: 1.0,
            points,
            phase: RoundPhase::default(),
        })
    }

    pub fn size(&self) -> f32 {
        self.size
    }

    pub fn direction(&self) -> Vec3 {
        self.direction
    }

    pub fn tilt(&self) -> f32 {
        self.tilt
    }

    pub fn speed(&self) -> f32 {
        self.speed
    }

    pub fn duration(&self) -> f32 {
        self.duration
    }

    pub fn curvature_points(&self) -> usize {
        self.points.len()
    }

    pub fn points(&self) -> &[Vec3] {
        &self.points
    }

    pub fn point(&self, index: usize) -> Option<Vec3> {
        self.points.get(index).copied()
    }

    pub fn phase(&self) -> &RoundPhase {
        &self.phase
    }

    /// Change the number of curvature points, keeping the loop shape. The
    /// first point stays at the same place and the rest are resampled evenly
    /// along the closed spline.
    pub fn set_curvature_points(&mut self, count: usize) -> Result<(), ProceduralError> {
        check_curvature_points(count)?;
        if count == self.points.len() {
            return Ok(());
        }
        let old = self.points.clone();
        let mut points = Vec::with_capacity(count);
        for index in 0..count {
            let point = sample_closed(&old, index as f32 / count as f32);
            if !point.is_finite() {
                return Err(ProceduralError::Point { index });
            }
            points.push(point);
        }
        self.points = points;
        Ok(())
    }

    /// Move one curvature point (the Path tool edit).
    pub fn set_point(&mut self, index: usize, point: Vec3) -> Result<(), ProceduralError> {
        if index >= self.points.len() {
            return Err(ProceduralError::PointIndex {
                index,
                count: self.points.len(),
            });
        }
        if !point.is_finite() {
            return Err(ProceduralError::Point { index });
        }
        self.points[index] = point;
        Ok(())
    }

    /// Restore the default round loop from `size`, `direction` and `tilt`.
    pub fn reset_points(&mut self) {
        self.points = circle_points(self.size, self.direction, self.tilt, self.points.len());
    }

    /// Change the loop diameter, scaling the current points around their
    /// centre.
    pub fn set_size(&mut self, size: f32) -> Result<(), ProceduralError> {
        let size = check_size(size)?;
        let factor = size / self.size;
        let center = centroid(&self.points);
        let scaled: Vec<Vec3> = self
            .points
            .iter()
            .map(|point| center + (*point - center) * factor)
            .collect();
        check_points(&scaled)?;
        self.points = scaled;
        self.size = size;
        Ok(())
    }

    /// Change the forward axis, rotating the current points around their
    /// centre along the shortest arc so edits keep their shape. This stays
    /// continuous near the model Y axis.
    pub fn set_direction(&mut self, direction: Vec3) -> Result<(), ProceduralError> {
        let direction = check_direction(direction)?;
        let delta = Quat::from_rotation_arc(self.direction, direction);
        let rotated = rotated_points(&self.points, delta)?;
        self.points = rotated;
        self.direction = direction;
        Ok(())
    }

    /// Change the tilt in radians, rotating the current points around
    /// `direction` through their centre.
    pub fn set_tilt(&mut self, tilt: f32) -> Result<(), ProceduralError> {
        check_tilt(tilt)?;
        let delta = Quat::from_axis_angle(self.direction, tilt - self.tilt);
        let rotated = rotated_points(&self.points, delta)?;
        self.points = rotated;
        self.tilt = tilt;
        Ok(())
    }

    pub fn set_speed(&mut self, speed: f32) -> Result<(), ProceduralError> {
        self.speed = check_speed(speed)?;
        Ok(())
    }

    pub fn set_duration(&mut self, duration: f32) -> Result<(), ProceduralError> {
        self.duration = check_duration(duration)?;
        Ok(())
    }

    pub fn set_phase_alternate_by(&mut self, turns: f32) -> Result<(), ProceduralError> {
        self.phase.set_alternate_by(turns)
    }

    pub fn set_phase_offset(&mut self, turns: f32) -> Result<(), ProceduralError> {
        self.phase.set_offset(turns)
    }

    pub fn set_phase_role(
        &mut self,
        selection_index: usize,
        role: PhaseRole,
    ) -> Result<(), ProceduralError> {
        self.phase.set_role(selection_index, role)
    }

    pub fn set_phase_roles(&mut self, roles: &[PhaseRole]) -> Result<(), ProceduralError> {
        self.phase.set_roles(roles)
    }

    /// Point on the closed path at `phase` turns (wraps at one turn).
    /// Non-finite phases act as zero.
    pub fn sample_at(&self, phase: f32) -> Vec3 {
        let turns = safe_turns(phase);
        sample_closed(&self.points, turns)
    }

    /// Evenly spaced points around the whole closed loop, for drawing it.
    pub fn preview_points(&self, samples: usize) -> Vec<Vec3> {
        let samples = samples.max(MIN_CURVATURE_POINTS);
        (0..samples)
            .map(|index| self.sample_at(index as f32 / samples as f32))
            .collect()
    }

    /// The path one selection slot follows, including its phase role and the
    /// shared offset. Useful for drawing alternating paths separately.
    pub fn path_for_bone(&self, selection_index: usize, samples: usize) -> Vec<Vec3> {
        let samples = samples.max(MIN_CURVATURE_POINTS);
        let shift = self.phase.shift_for(selection_index);
        (0..samples)
            .map(|index| self.sample_at(shift + index as f32 / samples as f32))
            .collect()
    }

    /// The actual model-space path one bone follows: rest head plus the
    /// phase-shifted loop. Returns an error for an unknown bone.
    pub fn model_path_for_bone(
        &self,
        skeleton: &Skeleton,
        bone: usize,
        selection_index: usize,
        samples: usize,
    ) -> Result<Vec<Vec3>, ProceduralError> {
        let head = bone_head(skeleton, bone)?;
        Ok(self
            .path_for_bone(selection_index, samples)
            .into_iter()
            .map(|offset| head + offset)
            .collect())
    }

    /// Validate a bone selection against a skeleton and sample every bone.
    pub fn sample_skeleton(
        &self,
        skeleton: &Skeleton,
        bones: &[usize],
        time: f32,
    ) -> Result<Vec<BoneMotion>, ProceduralError> {
        check_selection(skeleton, bones)?;
        Ok(self.sample_selection(bones, time))
    }

    /// Evaluate the path for every selected bone at `time` seconds. Non-finite
    /// times act as zero.
    pub fn sample_selection(&self, bones: &[usize], time: f32) -> Vec<BoneMotion> {
        let cycles = cycles_at(time, self.speed, self.duration);
        bones
            .iter()
            .enumerate()
            .map(|(selection_index, &bone)| {
                let phase = cycles + self.phase.shift_for(selection_index);
                BoneMotion {
                    bone,
                    translation: self.sample_at(phase),
                    rotation: Quat::IDENTITY,
                }
            })
            .collect()
    }
}

/// A Shuffle Path: bones travel from end to end and back along a line through
/// the model origin, and can rotate around the path axis.
#[derive(Clone, Debug, PartialEq)]
pub struct ShufflePath {
    direction: Vec3,
    rotation: f32,
    length: f32,
    duration: f32,
    speed: f32,
}

impl Default for ShufflePath {
    fn default() -> Self {
        Self::new(Vec3::Z, 0.0, 1.0, 1.0, 1.0).expect("a 1 m shuffle path is valid")
    }
}

impl ShufflePath {
    /// Build a shuffle path along `direction`, with `length` metres between
    /// the two ends. `rotation` is in radians per full cycle, around
    /// `direction`.
    pub fn new(
        direction: Vec3,
        rotation: f32,
        length: f32,
        duration: f32,
        speed: f32,
    ) -> Result<Self, ProceduralError> {
        let direction = check_direction(direction)?;
        check_rotation(rotation)?;
        let length = check_length(length)?;
        let duration = check_duration(duration)?;
        let speed = check_speed(speed)?;
        Ok(Self {
            direction,
            rotation,
            length,
            duration,
            speed,
        })
    }

    pub fn direction(&self) -> Vec3 {
        self.direction
    }

    pub fn rotation(&self) -> f32 {
        self.rotation
    }

    pub fn length(&self) -> f32 {
        self.length
    }

    pub fn duration(&self) -> f32 {
        self.duration
    }

    pub fn speed(&self) -> f32 {
        self.speed
    }

    pub fn set_direction(&mut self, direction: Vec3) -> Result<(), ProceduralError> {
        self.direction = check_direction(direction)?;
        Ok(())
    }

    pub fn set_rotation(&mut self, rotation: f32) -> Result<(), ProceduralError> {
        check_rotation(rotation)?;
        self.rotation = rotation;
        Ok(())
    }

    pub fn set_length(&mut self, length: f32) -> Result<(), ProceduralError> {
        self.length = check_length(length)?;
        Ok(())
    }

    pub fn set_duration(&mut self, duration: f32) -> Result<(), ProceduralError> {
        self.duration = check_duration(duration)?;
        Ok(())
    }

    pub fn set_speed(&mut self, speed: f32) -> Result<(), ProceduralError> {
        self.speed = check_speed(speed)?;
        Ok(())
    }

    /// Phase in turns at `time` seconds. Non-finite times act as zero.
    pub fn phase_at(&self, time: f32) -> f32 {
        cycles_at(time, self.speed, self.duration)
    }

    /// Offset along the path at `phase` turns. At phase 0 the bone is at the
    /// start end, at 0.5 it is at the far end, and at 1 it is back at the
    /// start. The line is centred on the model origin.
    pub fn translation_at_phase(&self, phase: f32) -> Vec3 {
        let u = safe_turns(phase);
        let along = 1.0 - (2.0 * u - 1.0).abs();
        self.direction * ((along - 0.5) * self.length)
    }

    /// Rotation delta at `phase` turns. It turns around `direction` at
    /// `rotation` radians per cycle and stays continuous over cycles.
    pub fn rotation_at_phase(&self, phase: f32) -> Quat {
        let angle = safe_angle(self.rotation * phase);
        Quat::from_axis_angle(self.direction, angle)
    }

    /// Rotation speed in radians per second, including `speed` and `duration`.
    pub fn rotation_speed(&self) -> f32 {
        let speed = self.rotation * self.speed / self.duration;
        if speed.is_finite() { speed } else { 0.0 }
    }

    /// Straight path points from the start end to the far end.
    pub fn preview_points(&self, samples: usize) -> Vec<Vec3> {
        let samples = samples.max(2);
        (0..samples)
            .map(|index| {
                let u = index as f32 / (samples - 1) as f32;
                self.direction * ((u - 0.5) * self.length)
            })
            .collect()
    }

    /// Radius of the pink swirl preview around the path.
    pub fn swirl_radius(&self) -> f32 {
        self.length * SWIRL_RADIUS_RATIO
    }

    /// Helix preview points around the path. The helix runs from one end to
    /// the other, makes `rotation / TAU` turns, and uses [`Self::swirl_radius`]
    /// for its distance from the line. Draw it in [`SWIRL_PINK`]. Returns an
    /// empty list when `rotation` is zero.
    pub fn swirl_points(&self, samples: usize) -> Vec<Vec3> {
        self.swirl_points_at(0.0, samples)
    }

    /// Animated helix preview points around the path at `time` seconds. The
    /// helix has the same shape as [`Self::swirl_points`] and spins around the
    /// path at [`Self::rotation_speed`], so speed and duration change its
    /// motion. Non-finite times act as zero.
    pub fn swirl_points_at(&self, time: f32, samples: usize) -> Vec<Vec3> {
        if self.rotation == 0.0 {
            return Vec::new();
        }
        let samples = samples.max(2);
        let (side, up) = perpendicular_basis(self.direction);
        let radius = self.swirl_radius();
        let spin = safe_angle(self.rotation_speed() * time);
        (0..samples)
            .map(|index| {
                let u = index as f32 / (samples - 1) as f32;
                let axial = self.direction * ((u - 0.5) * self.length);
                let angle = safe_angle(self.rotation * u) + spin;
                axial + (side * angle.cos() + up * angle.sin()) * radius
            })
            .collect()
    }

    /// The model-space path one bone follows: rest head plus the shuffle line.
    pub fn model_path_for_bone(
        &self,
        skeleton: &Skeleton,
        bone: usize,
        samples: usize,
    ) -> Result<Vec<Vec3>, ProceduralError> {
        let head = bone_head(skeleton, bone)?;
        Ok(self
            .preview_points(samples)
            .into_iter()
            .map(|offset| head + offset)
            .collect())
    }

    /// Validate a bone selection against a skeleton and sample every bone.
    pub fn sample_skeleton(
        &self,
        skeleton: &Skeleton,
        bones: &[usize],
        time: f32,
    ) -> Result<Vec<BoneMotion>, ProceduralError> {
        check_selection(skeleton, bones)?;
        Ok(self.sample_selection(bones, time))
    }

    /// Evaluate the shuffle path for every selected bone at `time` seconds.
    pub fn sample_selection(&self, bones: &[usize], time: f32) -> Vec<BoneMotion> {
        let phase = self.phase_at(time);
        let translation = self.translation_at_phase(phase);
        let rotation = self.rotation_at_phase(phase);
        bones
            .iter()
            .map(|&bone| BoneMotion {
                bone,
                translation,
                rotation,
            })
            .collect()
    }
}

/// A Wiggle: each selected bone follows its own loop in the model XZ plane,
/// with phase spaced evenly across the selection. `width` is the full span
/// along model X and `length` is the full span along model Z.
#[derive(Clone, Debug, PartialEq)]
pub struct Wiggle {
    width: f32,
    length: f32,
    duration: f32,
    speed: f32,
}

impl Default for Wiggle {
    fn default() -> Self {
        Self::new(0.2, 0.2, 1.0, 1.0).expect("a 0.2 m wiggle is valid")
    }
}

impl Wiggle {
    pub fn new(
        width: f32,
        length: f32,
        duration: f32,
        speed: f32,
    ) -> Result<Self, ProceduralError> {
        let width = check_span("width", width)?;
        let length = check_span("length", length)?;
        let duration = check_duration(duration)?;
        let speed = check_speed(speed)?;
        Ok(Self {
            width,
            length,
            duration,
            speed,
        })
    }

    pub fn width(&self) -> f32 {
        self.width
    }

    pub fn length(&self) -> f32 {
        self.length
    }

    pub fn duration(&self) -> f32 {
        self.duration
    }

    pub fn speed(&self) -> f32 {
        self.speed
    }

    pub fn set_width(&mut self, width: f32) -> Result<(), ProceduralError> {
        self.width = check_span("width", width)?;
        Ok(())
    }

    pub fn set_length(&mut self, length: f32) -> Result<(), ProceduralError> {
        self.length = check_span("length", length)?;
        Ok(())
    }

    pub fn set_duration(&mut self, duration: f32) -> Result<(), ProceduralError> {
        self.duration = check_duration(duration)?;
        Ok(())
    }

    pub fn set_speed(&mut self, speed: f32) -> Result<(), ProceduralError> {
        self.speed = check_speed(speed)?;
        Ok(())
    }

    /// Phase shift in turns for one bone of a selection: `selection_index`
    /// spread evenly over `selection_len` bones, so the motion travels across
    /// the selection.
    pub fn phase_offset(&self, selection_index: usize, selection_len: usize) -> f32 {
        if selection_len == 0 {
            0.0
        } else {
            selection_index as f32 / selection_len as f32
        }
    }

    /// Offset on one individual wiggle loop at `phase` turns. Non-finite
    /// phases act as zero.
    pub fn offset_at_phase(&self, phase: f32) -> Vec3 {
        let angle = TAU * safe_turns(phase);
        Vec3::new(
            self.width * 0.5 * angle.cos(),
            0.0,
            self.length * 0.5 * angle.sin(),
        )
    }

    /// One selection slot's individual wiggle loop.
    pub fn path_for_bone(
        &self,
        selection_index: usize,
        selection_len: usize,
        samples: usize,
    ) -> Vec<Vec3> {
        let samples = samples.max(MIN_CURVATURE_POINTS);
        let shift = self.phase_offset(selection_index, selection_len);
        (0..samples)
            .map(|index| self.offset_at_phase(shift + index as f32 / samples as f32))
            .collect()
    }

    /// Individual loops for every selected bone, each tagged with its bone
    /// index and in selection order.
    pub fn individual_paths(&self, bones: &[usize], samples: usize) -> Vec<(usize, Vec<Vec3>)> {
        let selection_len = bones.len();
        bones
            .iter()
            .enumerate()
            .map(|(index, &bone)| (bone, self.path_for_bone(index, selection_len, samples)))
            .collect()
    }

    /// The actual model-space wiggle loop one bone follows: rest head plus its
    /// phase-shifted loop. Returns an error for an unknown bone.
    pub fn model_path_for_bone(
        &self,
        skeleton: &Skeleton,
        bone: usize,
        selection_index: usize,
        selection_len: usize,
        samples: usize,
    ) -> Result<Vec<Vec3>, ProceduralError> {
        let head = bone_head(skeleton, bone)?;
        Ok(self
            .path_for_bone(selection_index, selection_len, samples)
            .into_iter()
            .map(|offset| head + offset)
            .collect())
    }

    /// Individual model-space loops for every selected bone, each anchored at
    /// its rest head. Validates the selection against the skeleton.
    pub fn individual_model_paths(
        &self,
        skeleton: &Skeleton,
        bones: &[usize],
        samples: usize,
    ) -> Result<Vec<(usize, Vec<Vec3>)>, ProceduralError> {
        check_selection(skeleton, bones)?;
        let selection_len = bones.len();
        bones
            .iter()
            .enumerate()
            .map(|(index, &bone)| {
                self.model_path_for_bone(skeleton, bone, index, selection_len, samples)
                    .map(|path| (bone, path))
            })
            .collect()
    }

    /// Validate a bone selection against a skeleton and sample every bone.
    pub fn sample_skeleton(
        &self,
        skeleton: &Skeleton,
        bones: &[usize],
        time: f32,
    ) -> Result<Vec<BoneMotion>, ProceduralError> {
        check_selection(skeleton, bones)?;
        Ok(self.sample_selection(bones, time))
    }

    /// Evaluate the wiggle for every selected bone at `time` seconds.
    /// Non-finite times act as zero.
    pub fn sample_selection(&self, bones: &[usize], time: f32) -> Vec<BoneMotion> {
        let cycles = cycles_at(time, self.speed, self.duration);
        let selection_len = bones.len();
        bones
            .iter()
            .enumerate()
            .map(|(index, &bone)| {
                let phase = cycles + self.phase_offset(index, selection_len);
                BoneMotion {
                    bone,
                    translation: self.offset_at_phase(phase),
                    rotation: Quat::IDENTITY,
                }
            })
            .collect()
    }
}

/// The three procedural animation kinds behind one UI tag.
#[derive(Clone, Debug, PartialEq)]
pub enum ProceduralAnimation {
    Round(RoundPath),
    Shuffle(ShufflePath),
    Wiggle(Wiggle),
}

impl From<RoundPath> for ProceduralAnimation {
    fn from(path: RoundPath) -> Self {
        Self::Round(path)
    }
}

impl From<ShufflePath> for ProceduralAnimation {
    fn from(path: ShufflePath) -> Self {
        Self::Shuffle(path)
    }
}

impl From<Wiggle> for ProceduralAnimation {
    fn from(wiggle: Wiggle) -> Self {
        Self::Wiggle(wiggle)
    }
}

impl ProceduralAnimation {
    pub fn duration(&self) -> f32 {
        match self {
            Self::Round(path) => path.duration(),
            Self::Shuffle(path) => path.duration(),
            Self::Wiggle(wiggle) => wiggle.duration(),
        }
    }

    pub fn speed(&self) -> f32 {
        match self {
            Self::Round(path) => path.speed(),
            Self::Shuffle(path) => path.speed(),
            Self::Wiggle(wiggle) => wiggle.speed(),
        }
    }

    pub fn set_duration(&mut self, duration: f32) -> Result<(), ProceduralError> {
        match self {
            Self::Round(path) => path.set_duration(duration),
            Self::Shuffle(path) => path.set_duration(duration),
            Self::Wiggle(wiggle) => wiggle.set_duration(duration),
        }
    }

    pub fn set_speed(&mut self, speed: f32) -> Result<(), ProceduralError> {
        match self {
            Self::Round(path) => path.set_speed(speed),
            Self::Shuffle(path) => path.set_speed(speed),
            Self::Wiggle(wiggle) => wiggle.set_speed(speed),
        }
    }

    /// Evaluate the active path for every selected bone at `time` seconds.
    pub fn sample(&self, bones: &[usize], time: f32) -> Vec<BoneMotion> {
        match self {
            Self::Round(path) => path.sample_selection(bones, time),
            Self::Shuffle(path) => path.sample_selection(bones, time),
            Self::Wiggle(wiggle) => wiggle.sample_selection(bones, time),
        }
    }

    /// Validate a bone selection against a skeleton and sample every bone.
    pub fn sample_skeleton(
        &self,
        skeleton: &Skeleton,
        bones: &[usize],
        time: f32,
    ) -> Result<Vec<BoneMotion>, ProceduralError> {
        check_selection(skeleton, bones)?;
        Ok(self.sample(bones, time))
    }

    /// The actual model-space path one selected bone follows. `selection_index`
    /// and `selection_len` choose the phase for Round and Wiggle paths; Shuffle
    /// Path ignores them because all selected bones share its path.
    pub fn model_path_for_bone(
        &self,
        skeleton: &Skeleton,
        bone: usize,
        selection_index: usize,
        selection_len: usize,
        samples: usize,
    ) -> Result<Vec<Vec3>, ProceduralError> {
        match self {
            Self::Round(path) => path.model_path_for_bone(skeleton, bone, selection_index, samples),
            Self::Shuffle(path) => path.model_path_for_bone(skeleton, bone, samples),
            Self::Wiggle(wiggle) => {
                wiggle.model_path_for_bone(skeleton, bone, selection_index, selection_len, samples)
            }
        }
    }
}

/// A procedural path parameter or edit is not valid.
#[derive(Clone, Debug, PartialEq)]
pub enum ProceduralError {
    CurvaturePoints { count: usize },
    Size { size: f32 },
    Direction,
    Duration { duration: f32 },
    Speed { speed: f32 },
    Length { length: f32 },
    Span { field: &'static str, value: f32 },
    Tilt { tilt: f32 },
    Rotation { rotation: f32 },
    Phase { field: &'static str },
    PhaseIndex { index: usize, max: usize },
    PointIndex { index: usize, count: usize },
    Point { index: usize },
    UnknownBone { bone: usize, count: usize },
    DuplicateBone { bone: usize },
}

impl std::fmt::Display for ProceduralError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CurvaturePoints { count } => write!(
                f,
                "a round path needs {MIN_CURVATURE_POINTS} to {MAX_CURVATURE_POINTS} curvature points, not {count}"
            ),
            Self::Size { size } => write!(f, "path size {size} must be finite and positive"),
            Self::Direction => write!(f, "path direction must be finite and non-zero"),
            Self::Duration { duration } => {
                write!(f, "path duration {duration} must be finite and positive")
            }
            Self::Speed { speed } => write!(f, "path speed {speed} must be finite and positive"),
            Self::Length { length } => {
                write!(
                    f,
                    "shuffle path length {length} must be finite and positive"
                )
            }
            Self::Span { field, value } => {
                write!(
                    f,
                    "wiggle {field} {value} must be finite and zero or positive"
                )
            }
            Self::Tilt { tilt } => write!(f, "path tilt {tilt} must be finite"),
            Self::Rotation { rotation } => {
                write!(f, "shuffle path rotation {rotation} must be finite")
            }
            Self::Phase { field } => write!(f, "phase {field} must be finite"),
            Self::PhaseIndex { index, max } => {
                write!(f, "phase selection index {index} must be less than {max}")
            }
            Self::PointIndex { index, count } => {
                write!(f, "path point {index} is out of range for {count} points")
            }
            Self::Point { index } => write!(f, "path point {index} must be finite"),
            Self::UnknownBone { bone, count } => {
                write!(f, "bone {bone} is out of range for {count} bones")
            }
            Self::DuplicateBone { bone } => {
                write!(f, "bone {bone} is selected more than once")
            }
        }
    }
}

impl std::error::Error for ProceduralError {}

fn check_curvature_points(count: usize) -> Result<(), ProceduralError> {
    if !(MIN_CURVATURE_POINTS..=MAX_CURVATURE_POINTS).contains(&count) {
        return Err(ProceduralError::CurvaturePoints { count });
    }
    Ok(())
}

fn check_size(size: f32) -> Result<f32, ProceduralError> {
    if !size.is_finite() || size <= 0.0 {
        return Err(ProceduralError::Size { size });
    }
    Ok(size)
}

fn check_length(length: f32) -> Result<f32, ProceduralError> {
    if !length.is_finite() || length <= 0.0 {
        return Err(ProceduralError::Length { length });
    }
    Ok(length)
}

fn check_span(field: &'static str, value: f32) -> Result<f32, ProceduralError> {
    if !value.is_finite() || value < 0.0 {
        return Err(ProceduralError::Span { field, value });
    }
    Ok(value)
}

fn check_duration(duration: f32) -> Result<f32, ProceduralError> {
    if !duration.is_finite() || duration <= 0.0 {
        return Err(ProceduralError::Duration { duration });
    }
    Ok(duration)
}

fn check_speed(speed: f32) -> Result<f32, ProceduralError> {
    if !speed.is_finite() || speed <= 0.0 {
        return Err(ProceduralError::Speed { speed });
    }
    Ok(speed)
}

fn check_direction(direction: Vec3) -> Result<Vec3, ProceduralError> {
    if !direction.is_finite() {
        return Err(ProceduralError::Direction);
    }
    let length = direction.length();
    if !length.is_finite() || length <= 1e-6 {
        return Err(ProceduralError::Direction);
    }
    Ok(direction / length)
}

fn check_tilt(tilt: f32) -> Result<(), ProceduralError> {
    if !tilt.is_finite() {
        return Err(ProceduralError::Tilt { tilt });
    }
    Ok(())
}

fn check_rotation(rotation: f32) -> Result<(), ProceduralError> {
    if !rotation.is_finite() {
        return Err(ProceduralError::Rotation { rotation });
    }
    Ok(())
}

fn check_points(points: &[Vec3]) -> Result<(), ProceduralError> {
    for (index, point) in points.iter().enumerate() {
        if !point.is_finite() {
            return Err(ProceduralError::Point { index });
        }
    }
    Ok(())
}

fn centroid(points: &[Vec3]) -> Vec3 {
    let sum = points
        .iter()
        .fold(Vec3::ZERO, |total, point| total + *point);
    sum / points.len() as f32
}

/// Shared frame for a unit forward direction: forward, up and normal axes,
/// where up is the model Y axis projected off forward (model Z fallback near
/// the Y axis).
fn frame(direction: Vec3) -> (Vec3, Vec3, Vec3) {
    let candidate = if direction.dot(Vec3::Y).abs() > 0.999 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    let up = (candidate - direction * candidate.dot(direction)).normalize();
    let normal = direction.cross(up);
    (direction, up, normal)
}

/// Orientation that maps local +X to the forward axis, local +Y to the plane
/// up axis, and local +Z to the plane normal, then tilts around local +X.
fn orientation(direction: Vec3, tilt: f32) -> Quat {
    let (forward, up, normal) = frame(direction);
    let basis = Mat3::from_cols(forward, up, normal);
    Quat::from_mat3(&basis) * Quat::from_rotation_x(tilt)
}

fn circle_points(size: f32, direction: Vec3, tilt: f32, count: usize) -> Vec<Vec3> {
    let rotation = orientation(direction, tilt);
    let radius = size * 0.5;
    (0..count)
        .map(|index| {
            let angle = TAU * index as f32 / count as f32;
            rotation * Vec3::new(angle.cos() * radius, angle.sin() * radius, 0.0)
        })
        .collect()
}

fn rotated_points(points: &[Vec3], rotation: Quat) -> Result<Vec<Vec3>, ProceduralError> {
    let center = centroid(points);
    let rotated: Vec<Vec3> = points
        .iter()
        .map(|point| center + rotation * (*point - center))
        .collect();
    check_points(&rotated)?;
    Ok(rotated)
}

fn perpendicular_basis(direction: Vec3) -> (Vec3, Vec3) {
    let (_, up, normal) = frame(direction);
    (normal, up)
}

fn safe_turns(phase: f32) -> f32 {
    if phase.is_finite() {
        phase.rem_euclid(1.0)
    } else {
        0.0
    }
}

fn cycles_at(time: f32, speed: f32, duration: f32) -> f32 {
    if !time.is_finite() {
        return 0.0;
    }
    let cycles = time * speed / duration;
    if cycles.is_finite() { cycles } else { 0.0 }
}

fn safe_angle(angle: f32) -> f32 {
    if angle.is_finite() {
        angle.rem_euclid(TAU)
    } else {
        0.0
    }
}

fn bone_head(skeleton: &Skeleton, bone: usize) -> Result<Vec3, ProceduralError> {
    if bone >= skeleton.bone_count() {
        return Err(ProceduralError::UnknownBone {
            bone,
            count: skeleton.bone_count(),
        });
    }
    Ok(skeleton.bone(bone).head())
}

fn check_selection(skeleton: &Skeleton, bones: &[usize]) -> Result<(), ProceduralError> {
    let mut seen = BTreeSet::new();
    for &bone in bones {
        if bone >= skeleton.bone_count() {
            return Err(ProceduralError::UnknownBone {
                bone,
                count: skeleton.bone_count(),
            });
        }
        if !seen.insert(bone) {
            return Err(ProceduralError::DuplicateBone { bone });
        }
    }
    Ok(())
}

/// Uniform closed Catmull-Rom spline through `points`, at `phase` turns.
fn sample_closed(points: &[Vec3], phase: f32) -> Vec3 {
    let count = points.len();
    let scaled = phase.rem_euclid(1.0) * count as f32;
    let segment = scaled.floor() as usize;
    let index = segment % count;
    let u = scaled - scaled.floor();
    let p0 = points[(index + count - 1) % count];
    let p1 = points[index];
    let p2 = points[(index + 1) % count];
    let p3 = points[(index + 2) % count];
    let u2 = u * u;
    let u3 = u2 * u;
    0.5 * ((2.0 * p1)
        + (-p0 + p2) * u
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * u2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * u3)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(a: f32, b: f32) {
        assert!((a - b).abs() < 1e-4, "{a} != {b}");
    }

    fn assert_vec_close(a: Vec3, b: Vec3) {
        assert!(
            a.distance(b) < 1e-4,
            "expected {b:?}, got {a:?} (distance {})",
            a.distance(b)
        );
    }

    fn assert_quat_same_rotation(a: Quat, b: Quat) {
        assert!(
            a.dot(b).abs() > 1.0 - 1e-4,
            "expected the same rotation as {b:?}, got {a:?}"
        );
    }

    #[test]
    fn round_path_builds_a_closed_circle_and_validates_parameters() {
        let path = RoundPath::new(2.0, Vec3::Z, 0.0, 8).expect("round path");
        assert_eq!(path.size(), 2.0);
        assert_eq!(path.curvature_points(), 8);
        assert_eq!(path.points().len(), 8);
        assert_vec_close(path.direction(), Vec3::Z);
        assert_close(path.tilt(), 0.0);
        assert_close(path.speed(), 1.0);
        assert_close(path.duration(), 1.0);
        for (index, point) in path.points().iter().enumerate() {
            assert_close(point.length(), 1.0);
            assert_close(point.x, 0.0);
            assert_eq!(path.point(index), Some(*point));
        }
        assert_eq!(path.point(99), None);
        assert_vec_close(path.point(0).unwrap(), Vec3::Z);
        assert!(path.points()[1].y > 0.0);

        let tilted = RoundPath::new(2.0, Vec3::Z, std::f32::consts::FRAC_PI_2, 4)
            .expect("tilted round path");
        assert_close(tilted.points()[1].length(), 1.0);
        assert_close(tilted.points()[1].y, 0.0);
        assert_close(tilted.points()[1].x.abs(), 1.0);

        assert_eq!(
            RoundPath::new(0.0, Vec3::Z, 0.0, 8).unwrap_err(),
            ProceduralError::Size { size: 0.0 }
        );
        assert_eq!(
            RoundPath::new(-1.0, Vec3::Z, 0.0, 8).unwrap_err(),
            ProceduralError::Size { size: -1.0 }
        );
        assert!(matches!(
            RoundPath::new(f32::NAN, Vec3::Z, 0.0, 8).unwrap_err(),
            ProceduralError::Size { size } if size.is_nan()
        ));
        assert_eq!(
            RoundPath::new(1.0, Vec3::ZERO, 0.0, 8).unwrap_err(),
            ProceduralError::Direction
        );
        assert_eq!(
            RoundPath::new(1.0, Vec3::new(f32::NAN, 1.0, 0.0), 0.0, 8).unwrap_err(),
            ProceduralError::Direction
        );
        assert_eq!(
            RoundPath::new(1.0, Vec3::Z, f32::INFINITY, 8).unwrap_err(),
            ProceduralError::Tilt {
                tilt: f32::INFINITY
            }
        );
        assert_eq!(
            RoundPath::new(1.0, Vec3::Z, 0.0, 2).unwrap_err(),
            ProceduralError::CurvaturePoints { count: 2 }
        );
        assert_eq!(
            RoundPath::new(1.0, Vec3::Z, 0.0, MAX_CURVATURE_POINTS + 1).unwrap_err(),
            ProceduralError::CurvaturePoints {
                count: MAX_CURVATURE_POINTS + 1
            }
        );
    }

    #[test]
    fn round_path_samples_and_edits_the_closed_spline() {
        let mut path = RoundPath::new(2.0, Vec3::Z, 0.0, 4).expect("square-ish loop");
        for (index, point) in path.points().iter().enumerate() {
            assert_vec_close(path.sample_at(index as f32 / 4.0), *point);
        }
        assert_vec_close(path.sample_at(1.0), path.points()[0]);
        assert_vec_close(path.sample_at(-0.75), path.points()[1]);
        let midpoint = path.sample_at(0.125);
        assert!(midpoint.is_finite());
        assert!(midpoint.distance(path.points()[0]) > 1e-3);
        assert!(midpoint.distance(path.points()[1]) > 1e-3);
        assert_eq!(path.preview_points(0).len(), MIN_CURVATURE_POINTS);
        assert_eq!(path.preview_points(12).len(), 12);
        assert_vec_close(path.preview_points(12)[0], path.points()[0]);

        // The Path tool moves one curvature point.
        let moved = Vec3::new(0.0, 3.0, 0.25);
        path.set_point(1, moved).expect("move point");
        assert_eq!(path.point(1), Some(moved));
        assert_vec_close(path.sample_at(0.25), moved);
        assert_ne!(path.sample_at(0.125), midpoint);

        assert_eq!(
            path.set_point(9, Vec3::ZERO).unwrap_err(),
            ProceduralError::PointIndex { index: 9, count: 4 }
        );
        assert_eq!(
            path.set_point(0, Vec3::NAN).unwrap_err(),
            ProceduralError::Point { index: 0 }
        );
        assert_vec_close(path.point(0).unwrap(), Vec3::Z);

        // Changing the curvature point count resamples the loop.
        let before = path.preview_points(16);
        path.set_curvature_points(16).expect("resample");
        assert_eq!(path.curvature_points(), 16);
        assert_eq!(path.points().len(), 16);
        assert_vec_close(path.point(0).unwrap(), before[0]);
        let after = path.preview_points(16);
        for (a, b) in before.iter().zip(&after) {
            assert!(a.distance(*b) < 0.15, "{a:?} != {b:?}");
        }
        path.set_curvature_points(16)
            .expect("same count is a no-op");
        assert_eq!(path.curvature_points(), 16);
        assert_eq!(
            path.set_curvature_points(2).unwrap_err(),
            ProceduralError::CurvaturePoints { count: 2 }
        );
        assert_eq!(path.curvature_points(), 16);

        path.reset_points();
        assert_vec_close(path.point(0).unwrap(), Vec3::Z);
        assert_close(path.point(1).unwrap().length(), 1.0);
    }

    #[test]
    fn round_path_size_direction_and_tilt_transform_edited_points() {
        let mut path = RoundPath::new(2.0, Vec3::Z, 0.0, 8).expect("round path");
        path.set_point(0, Vec3::new(0.0, 0.0, 2.0)).expect("edit");
        let center = centroid(path.points());
        let radii: Vec<f32> = path
            .points()
            .iter()
            .map(|point| point.distance(center))
            .collect();

        path.set_size(4.0).expect("grow");
        assert_close(path.size(), 4.0);
        for (before, point) in radii.iter().zip(path.points()) {
            assert_close(point.distance(center), before * 2.0);
        }

        path.set_direction(Vec3::X).expect("turn plane");
        assert_vec_close(path.direction(), Vec3::X);
        for point in path.points() {
            assert!(
                (point.z - center.z).abs() < 1e-4,
                "the loop now lies in a plane parallel to XY: {point:?}"
            );
        }

        path.set_tilt(std::f32::consts::FRAC_PI_2).expect("tilt");
        assert_close(path.tilt(), std::f32::consts::FRAC_PI_2);
        for point in path.points() {
            assert!(
                (point.y - center.y).abs() < 1e-4,
                "a quarter tilt around X turns the XY loop into an XZ loop: {point:?}"
            );
        }
        assert!(
            path.points()
                .iter()
                .any(|point| (point.z - center.z).abs() > 1e-3)
        );

        path.reset_points();
        assert_close(path.tilt(), std::f32::consts::FRAC_PI_2);
        assert_close(path.direction().length(), 1.0);
        for point in path.points() {
            assert_close(point.distance(Vec3::ZERO), 2.0);
        }

        let snapshot = path.clone();
        assert_eq!(
            path.set_size(0.0).unwrap_err(),
            ProceduralError::Size { size: 0.0 }
        );
        assert_eq!(
            path.set_direction(Vec3::ZERO).unwrap_err(),
            ProceduralError::Direction
        );
        assert!(matches!(
            path.set_tilt(f32::NAN).unwrap_err(),
            ProceduralError::Tilt { tilt } if tilt.is_nan()
        ));
        assert_eq!(path, snapshot, "failed setters keep the old path");
    }

    #[test]
    fn round_path_phase_roles_alternate_and_offset_selected_bones() {
        let mut path = RoundPath::new(2.0, Vec3::Z, 0.0, 8).expect("round path");
        assert_close(path.phase().alternate_by(), 0.5);
        assert_close(path.phase().offset(), 0.0);
        assert!(path.phase().roles().is_empty());
        assert_close(path.phase().shift_for(0), 0.0);

        path.set_phase_alternate_by(0.5).expect("alternate");
        path.set_phase_roles(&[PhaseRole::Primary, PhaseRole::Alternate])
            .expect("roles");
        path.set_phase_offset(0.25).expect("offset");
        assert_close(path.phase().shift_for(0), 0.25);
        assert_close(path.phase().shift_for(1), 0.75);
        assert_close(path.phase().shift_for(2), 0.25);

        let motions = path.sample_selection(&[4, 9], 0.0);
        assert_eq!(motions.len(), 2);
        assert_eq!(motions[0].bone, 4);
        assert_eq!(motions[1].bone, 9);
        assert_vec_close(motions[0].translation, path.sample_at(0.25));
        assert_vec_close(motions[1].translation, path.sample_at(0.75));
        assert_eq!(motions[0].rotation, Quat::IDENTITY);
        assert_eq!(motions[1].rotation, Quat::IDENTITY);
        assert!(
            motions[0].translation.y > 0.0,
            "phase 0.25 is on the top of the loop"
        );
        assert!(
            motions[1].translation.y < 0.0,
            "the alternate bone is on the other side of the loop"
        );

        // A gap role fills earlier slots with Primary.
        path.set_phase_role(4, PhaseRole::Alternate)
            .expect("role 4");
        assert_eq!(
            path.phase().roles(),
            &[
                PhaseRole::Primary,
                PhaseRole::Alternate,
                PhaseRole::Primary,
                PhaseRole::Primary,
                PhaseRole::Alternate
            ]
        );
        assert_close(path.phase().shift_for(3), 0.25);
        assert_close(path.phase().shift_for(4), 0.75);
        assert_eq!(
            path.set_phase_role(MAX_BONES, PhaseRole::Alternate)
                .unwrap_err(),
            ProceduralError::PhaseIndex {
                index: MAX_BONES,
                max: MAX_BONES
            }
        );

        // Phase changes include speed and duration.
        path.set_phase_roles(&[PhaseRole::Primary, PhaseRole::Alternate])
            .expect("roles");
        path.set_phase_offset(0.0).expect("clear offset");
        path.set_speed(2.0).expect("speed");
        path.set_duration(2.0).expect("duration");
        let fast = path.sample_selection(&[0, 1], 1.0);
        assert_vec_close(fast[0].translation, path.sample_at(1.0));
        assert_vec_close(fast[1].translation, path.sample_at(0.5));
        path.set_duration(1.0).expect("duration");
        let half = path.sample_selection(&[0, 1], 0.25);
        assert_vec_close(half[0].translation, path.sample_at(0.5));
        assert_vec_close(half[1].translation, path.sample_at(0.0));

        let shifted = path.path_for_bone(1, 8);
        assert_eq!(shifted.len(), 8);
        assert_vec_close(shifted[0], path.sample_at(0.5));

        let snapshot = path.clone();
        assert_eq!(
            path.set_phase_alternate_by(f32::NAN).unwrap_err(),
            ProceduralError::Phase {
                field: "alternate-by"
            }
        );
        assert_eq!(
            path.set_phase_offset(f32::INFINITY).unwrap_err(),
            ProceduralError::Phase { field: "offset" }
        );
        assert_eq!(
            path.set_phase_roles(&vec![PhaseRole::Primary; MAX_BONES + 1])
                .unwrap_err(),
            ProceduralError::PhaseIndex {
                index: MAX_BONES + 1,
                max: MAX_BONES
            }
        );
        assert_eq!(
            path.set_speed(0.0).unwrap_err(),
            ProceduralError::Speed { speed: 0.0 }
        );
        assert_eq!(
            path.set_duration(-1.0).unwrap_err(),
            ProceduralError::Duration { duration: -1.0 }
        );
        assert_eq!(path, snapshot, "failed setters keep the old phase");
    }

    #[test]
    fn shuffle_path_ping_pongs_from_end_to_end() {
        let path =
            ShufflePath::new(Vec3::new(3.0, 0.0, 0.0), 0.0, 4.0, 2.0, 1.0).expect("shuffle path");
        assert_vec_close(path.direction(), Vec3::X);
        assert_close(path.length(), 4.0);
        assert_close(path.rotation(), 0.0);
        assert_close(path.phase_at(0.0), 0.0);
        assert_close(path.phase_at(1.0), 0.5);
        assert_close(path.phase_at(2.0), 1.0);
        assert_vec_close(path.translation_at_phase(0.0), Vec3::new(-2.0, 0.0, 0.0));
        assert_vec_close(path.translation_at_phase(0.25), Vec3::ZERO);
        assert_vec_close(path.translation_at_phase(0.5), Vec3::new(2.0, 0.0, 0.0));
        assert_vec_close(path.translation_at_phase(0.75), Vec3::ZERO);
        assert_vec_close(path.translation_at_phase(1.0), Vec3::new(-2.0, 0.0, 0.0));
        assert_vec_close(path.translation_at_phase(-0.25), Vec3::ZERO);

        let motions = path.sample_selection(&[2, 5], 0.0);
        assert_eq!(motions.len(), 2);
        assert_eq!(motions[0].bone, 2);
        assert_eq!(motions[1].bone, 5);
        assert_vec_close(motions[0].translation, Vec3::new(-2.0, 0.0, 0.0));
        assert_vec_close(motions[1].translation, Vec3::new(-2.0, 0.0, 0.0));
        assert_eq!(motions[0].rotation, Quat::IDENTITY);
        assert_eq!(motions[1].rotation, Quat::IDENTITY);
        let other_end = path.sample_selection(&[2, 5], 1.0);
        assert_vec_close(other_end[0].translation, Vec3::new(2.0, 0.0, 0.0));
        assert_vec_close(other_end[1].translation, Vec3::new(2.0, 0.0, 0.0));

        let line = path.preview_points(5);
        assert_eq!(line.len(), 5);
        assert_vec_close(line[0], Vec3::new(-2.0, 0.0, 0.0));
        assert_vec_close(line[2], Vec3::ZERO);
        assert_vec_close(line[4], Vec3::new(2.0, 0.0, 0.0));
        assert_eq!(path.preview_points(0).len(), 2);
    }

    #[test]
    fn shuffle_path_rotation_and_pink_swirl_preview() {
        let mut path =
            ShufflePath::new(Vec3::Y, TAU, 2.0, 2.0, 1.0).expect("spinning shuffle path");
        assert_eq!(SWIRL_PINK, [255, 105, 180, 255]);
        assert_close(path.rotation_speed(), std::f32::consts::PI);
        assert_close(path.swirl_radius(), 2.0 * SWIRL_RADIUS_RATIO);
        assert_eq!(
            path.rotation_at_phase(0.0),
            Quat::IDENTITY,
            "phase zero has no rotation"
        );
        let quarter = path.rotation_at_phase(0.25);
        assert_vec_close(quarter * Vec3::X, Vec3::new(0.0, 0.0, -1.0));
        assert_quat_same_rotation(path.rotation_at_phase(1.0), Quat::IDENTITY);
        assert_vec_close(path.translation_at_phase(0.25), Vec3::ZERO);

        let motions = path.sample_selection(&[7], 1.0);
        assert_vec_close(motions[0].translation, Vec3::new(0.0, 1.0, 0.0));
        assert_quat_same_rotation(motions[0].rotation, path.rotation_at_phase(0.5));
        assert_vec_close(motions[0].rotation * Vec3::X, Vec3::new(-1.0, 0.0, 0.0));

        let swirl = path.swirl_points(33);
        assert_eq!(swirl.len(), 33);
        let direction = path.direction();
        let radius = path.swirl_radius();
        for (index, point) in swirl.iter().enumerate() {
            let u = index as f32 / 32.0;
            let radial = *point - direction * point.dot(direction);
            assert_close(radial.length(), radius);
            let axial = direction * ((u - 0.5) * path.length());
            assert_vec_close(*point - radial, axial);
        }
        // One full turn from end to end: the ends sit at the same radial side,
        // and the halfway point sits on the opposite side.
        let end_radial = swirl[0] - direction * swirl[0].dot(direction);
        let mid_radial = swirl[16] - direction * swirl[16].dot(direction);
        assert_vec_close(end_radial, -mid_radial);
        assert_vec_close(
            swirl[0] - direction * swirl[0].dot(direction),
            swirl[32] - direction * swirl[32].dot(direction),
        );

        // No rotation gives no swirl preview.
        path.set_rotation(0.0).expect("stop rotation");
        assert!(path.swirl_points(33).is_empty());

        let snapshot = path.clone();
        assert_eq!(
            path.set_direction(Vec3::ZERO).unwrap_err(),
            ProceduralError::Direction
        );
        assert!(matches!(
            path.set_rotation(f32::NAN).unwrap_err(),
            ProceduralError::Rotation { rotation } if rotation.is_nan()
        ));
        assert_eq!(
            path.set_length(0.0).unwrap_err(),
            ProceduralError::Length { length: 0.0 }
        );
        assert_eq!(
            path.set_duration(0.0).unwrap_err(),
            ProceduralError::Duration { duration: 0.0 }
        );
        assert_eq!(
            path.set_speed(f32::INFINITY).unwrap_err(),
            ProceduralError::Speed {
                speed: f32::INFINITY
            }
        );
        assert_eq!(path, snapshot, "failed setters keep the old shuffle path");

        path.set_direction(Vec3::new(0.0, 0.0, 5.0))
            .expect("direction is normalized");
        assert_vec_close(path.direction(), Vec3::Z);
        path.set_length(3.0).expect("length");
        path.set_rotation(std::f32::consts::PI).expect("rotation");
        path.set_duration(4.0).expect("duration");
        path.set_speed(2.0).expect("speed");
        assert_close(path.length(), 3.0);
        assert_close(path.rotation(), std::f32::consts::PI);
        assert_close(path.duration(), 4.0);
        assert_close(path.speed(), 2.0);
        assert_close(path.phase_at(1.0), 0.5);
        assert_close(path.rotation_speed(), std::f32::consts::FRAC_PI_2);
        let half_turn = path.swirl_points(3);
        assert_eq!(half_turn.len(), 3);
        let axis = path.direction();
        let end_radial = half_turn[0] - axis * half_turn[0].dot(axis);
        let far_radial = half_turn[2] - axis * half_turn[2].dot(axis);
        assert_vec_close(end_radial, -far_radial);
    }

    #[test]
    fn wiggle_gives_each_selected_bone_its_own_phase_loop() {
        let wiggle = Wiggle::new(2.0, 4.0, 2.0, 1.0).expect("wiggle");
        assert_vec_close(wiggle.offset_at_phase(0.0), Vec3::new(1.0, 0.0, 0.0));
        assert_vec_close(wiggle.offset_at_phase(0.25), Vec3::new(0.0, 0.0, 2.0));
        assert_vec_close(wiggle.offset_at_phase(0.5), Vec3::new(-1.0, 0.0, 0.0));
        assert_vec_close(wiggle.offset_at_phase(0.75), Vec3::new(0.0, 0.0, -2.0));
        for step in 0..16 {
            let point = wiggle.offset_at_phase(step as f32 / 16.0);
            assert_close(point.y, 0.0);
            let ellipse = (point.x / 1.0).powi(2) + (point.z / 2.0).powi(2);
            assert_close(ellipse, 1.0);
        }
        assert_close(wiggle.phase_offset(0, 4), 0.0);
        assert_close(wiggle.phase_offset(1, 4), 0.25);
        assert_close(wiggle.phase_offset(2, 4), 0.5);
        assert_close(wiggle.phase_offset(3, 4), 0.75);
        assert_close(wiggle.phase_offset(0, 0), 0.0);

        let bones = [10, 11, 12, 13];
        let motions = wiggle.sample_selection(&bones, 0.0);
        assert_eq!(motions.len(), 4);
        for (index, motion) in motions.iter().enumerate() {
            assert_eq!(motion.bone, bones[index]);
            assert_eq!(motion.rotation, Quat::IDENTITY);
            assert_vec_close(
                motion.translation,
                wiggle.offset_at_phase(index as f32 / 4.0),
            );
        }
        assert_vec_close(motions[0].translation, Vec3::new(1.0, 0.0, 0.0));
        assert_vec_close(motions[1].translation, Vec3::new(0.0, 0.0, 2.0));
        assert_vec_close(motions[2].translation, Vec3::new(-1.0, 0.0, 0.0));
        assert_vec_close(motions[3].translation, Vec3::new(0.0, 0.0, -2.0));
        let half_cycle = wiggle.sample_selection(&bones, 1.0);
        assert_vec_close(half_cycle[0].translation, Vec3::new(-1.0, 0.0, 0.0));
        assert_vec_close(half_cycle[1].translation, Vec3::new(0.0, 0.0, -2.0));

        let paths = wiggle.individual_paths(&bones, 8);
        assert_eq!(paths.len(), 4);
        for (index, (bone, points)) in paths.iter().enumerate() {
            assert_eq!(*bone, bones[index]);
            assert_eq!(points.len(), 8);
            assert_vec_close(points[0], motions[index].translation);
            for point in points {
                assert_close(point.y, 0.0);
                assert_close((point.x / 1.0).powi(2) + (point.z / 2.0).powi(2), 1.0);
            }
        }
        assert_ne!(paths[0].1, paths[1].1);
        let single = wiggle.sample_selection(&[42], 0.0);
        assert_eq!(single.len(), 1);
        assert_vec_close(single[0].translation, Vec3::new(1.0, 0.0, 0.0));
    }

    #[test]
    fn wiggle_setters_validate_and_allow_zero_spans() {
        let mut wiggle = Wiggle::new(0.0, 0.0, 1.0, 1.0).expect("zero wiggle");
        assert_vec_close(wiggle.offset_at_phase(0.37), Vec3::ZERO);
        wiggle.set_width(0.5).expect("width");
        wiggle.set_length(1.5).expect("length");
        wiggle.set_duration(2.0).expect("duration");
        wiggle.set_speed(0.5).expect("speed");
        assert_close(wiggle.width(), 0.5);
        assert_close(wiggle.length(), 1.5);
        assert_close(wiggle.duration(), 2.0);
        assert_close(wiggle.speed(), 0.5);
        assert_vec_close(wiggle.offset_at_phase(0.0), Vec3::new(0.25, 0.0, 0.0));

        let snapshot = wiggle.clone();
        assert_eq!(
            wiggle.set_width(-0.1).unwrap_err(),
            ProceduralError::Span {
                field: "width",
                value: -0.1
            }
        );
        assert!(matches!(
            wiggle.set_length(f32::NAN).unwrap_err(),
            ProceduralError::Span { field: "length", value } if value.is_nan()
        ));
        assert_eq!(
            wiggle.set_duration(0.0).unwrap_err(),
            ProceduralError::Duration { duration: 0.0 }
        );
        assert_eq!(
            wiggle.set_speed(-2.0).unwrap_err(),
            ProceduralError::Speed { speed: -2.0 }
        );
        assert_eq!(wiggle, snapshot, "failed setters keep the old wiggle");
    }

    #[test]
    fn procedural_animation_enum_samples_and_shares_time_controls() {
        let mut round: ProceduralAnimation = RoundPath::default().into();
        let mut shuffle: ProceduralAnimation = ShufflePath::default().into();
        let wiggle: ProceduralAnimation = Wiggle::default().into();
        assert!(matches!(round, ProceduralAnimation::Round(_)));
        assert!(matches!(shuffle, ProceduralAnimation::Shuffle(_)));
        assert!(matches!(wiggle, ProceduralAnimation::Wiggle(_)));
        assert_close(round.duration(), 1.0);
        assert_close(shuffle.speed(), 1.0);

        let bones = [0, 1];
        let expected_round = match &round {
            ProceduralAnimation::Round(path) => path.sample_selection(&bones, 0.25),
            _ => unreachable!(),
        };
        assert_eq!(round.sample(&bones, 0.25), expected_round);
        let expected_shuffle = match &shuffle {
            ProceduralAnimation::Shuffle(path) => path.sample_selection(&bones, 0.25),
            _ => unreachable!(),
        };
        assert_eq!(shuffle.sample(&bones, 0.25), expected_shuffle);
        let expected_wiggle = match &wiggle {
            ProceduralAnimation::Wiggle(wiggle) => wiggle.sample_selection(&bones, 0.25),
            _ => unreachable!(),
        };
        assert_eq!(wiggle.sample(&bones, 0.25), expected_wiggle);

        round.set_duration(2.0).expect("round duration");
        shuffle.set_duration(4.0).expect("shuffle duration");
        assert_close(round.duration(), 2.0);
        assert_close(shuffle.duration(), 4.0);
        round.set_speed(2.0).expect("round speed");
        shuffle.set_speed(0.5).expect("shuffle speed");
        assert_close(round.speed(), 2.0);
        assert_close(shuffle.speed(), 0.5);
        assert_eq!(
            round.set_duration(0.0).unwrap_err(),
            ProceduralError::Duration { duration: 0.0 }
        );
        assert!(matches!(
            shuffle.set_speed(f32::NAN).unwrap_err(),
            ProceduralError::Speed { speed } if speed.is_nan()
        ));
    }

    #[test]
    fn path_sampling_wraps_negative_and_large_times_without_bad_values() {
        let round = RoundPath::new(2.0, Vec3::Z, 0.0, 8).expect("round");
        assert_vec_close(
            round.sample_selection(&[0], -0.25)[0].translation,
            round.sample_at(0.75),
        );
        assert_vec_close(
            round.sample_selection(&[0], 1000.25)[0].translation,
            round.sample_at(0.25),
        );

        let shuffle =
            ShufflePath::new(Vec3::X, std::f32::consts::FRAC_PI_2, 2.0, 1.0, 1.0).expect("shuffle");
        assert_vec_close(
            shuffle.sample_selection(&[0], -0.25)[0].translation,
            shuffle.translation_at_phase(0.75),
        );
        let negative_rotation = shuffle.sample_selection(&[0], -0.25)[0].rotation;
        assert_quat_same_rotation(negative_rotation, shuffle.rotation_at_phase(-0.25));
        assert!(negative_rotation.is_finite());

        let wiggle = Wiggle::new(2.0, 4.0, 1.0, 1.0).expect("wiggle");
        assert_vec_close(
            wiggle.sample_selection(&[0], -0.25)[0].translation,
            wiggle.offset_at_phase(0.75),
        );
        assert_vec_close(
            wiggle.sample_selection(&[0], 40.25)[0].translation,
            wiggle.offset_at_phase(0.25),
        );
        assert!(
            shuffle
                .sample_selection(&[0], 1000.0)
                .iter()
                .all(|motion| motion.translation.is_finite() && motion.rotation.is_finite())
        );
    }

    #[test]
    fn empty_selection_returns_no_motions() {
        assert!(RoundPath::default().sample_selection(&[], 0.3).is_empty());
        assert!(ShufflePath::default().sample_selection(&[], 0.3).is_empty());
        assert!(Wiggle::default().sample_selection(&[], 0.3).is_empty());
        assert!(Wiggle::default().individual_paths(&[], 8).is_empty());
    }

    fn two_bone_skeleton() -> (Skeleton, usize, usize) {
        let mut skeleton = Skeleton::new();
        let hips = skeleton
            .add_bone(
                "hips",
                None,
                Vec3::new(0.0, 1.0, 0.0),
                Vec3::new(0.0, 2.0, 0.0),
            )
            .expect("hips");
        let side = skeleton
            .add_bone(
                "side",
                Some(hips),
                Vec3::new(0.5, 1.5, 0.0),
                Vec3::new(1.0, 1.5, 0.0),
            )
            .expect("side");
        (skeleton, hips, side)
    }

    #[test]
    fn skeleton_paths_anchor_at_rest_heads_and_validate_selection() {
        let (skeleton, hips, side) = two_bone_skeleton();
        let mut round = RoundPath::new(2.0, Vec3::Z, 0.0, 8).expect("round");
        let raw = round.path_for_bone(0, 8);
        let model_path = round
            .model_path_for_bone(&skeleton, hips, 0, 8)
            .expect("hips path");
        assert_eq!(model_path.len(), raw.len());
        for (point, offset) in model_path.iter().zip(raw) {
            assert_vec_close(*point, skeleton.bone(hips).head() + offset);
        }

        round
            .set_phase_roles(&[PhaseRole::Primary, PhaseRole::Alternate])
            .expect("roles");
        let side_path = round
            .model_path_for_bone(&skeleton, side, 1, 8)
            .expect("side path");
        assert_vec_close(
            side_path[0],
            skeleton.bone(side).head() + round.sample_at(round.phase().shift_for(1)),
        );
        let motions = round
            .sample_skeleton(&skeleton, &[hips, side], 0.0)
            .expect("sampled selection");
        assert_eq!(motions, round.sample_selection(&[hips, side], 0.0));
        assert_eq!(
            round
                .sample_skeleton(&skeleton, &[hips, 9], 0.0)
                .unwrap_err(),
            ProceduralError::UnknownBone { bone: 9, count: 2 }
        );
        assert_eq!(
            round.model_path_for_bone(&skeleton, 9, 0, 8).unwrap_err(),
            ProceduralError::UnknownBone { bone: 9, count: 2 }
        );
        assert_eq!(
            round
                .sample_skeleton(&skeleton, &[hips, hips], 0.0)
                .unwrap_err(),
            ProceduralError::DuplicateBone { bone: hips }
        );

        let shuffle = ShufflePath::new(Vec3::X, 0.0, 2.0, 1.0, 1.0).expect("shuffle");
        let shuffle_path = shuffle
            .model_path_for_bone(&skeleton, hips, 5)
            .expect("shuffle path");
        assert_vec_close(shuffle_path[0], Vec3::new(-1.0, 1.0, 0.0));
        assert_vec_close(shuffle_path[2], Vec3::new(0.0, 1.0, 0.0));
        assert_vec_close(shuffle_path[4], Vec3::new(1.0, 1.0, 0.0));

        let wiggle = Wiggle::new(2.0, 4.0, 1.0, 1.0).expect("wiggle");
        let paths = wiggle
            .individual_model_paths(&skeleton, &[hips, side], 8)
            .expect("individual model paths");
        assert_eq!(paths.len(), 2);
        assert_eq!(paths[0].0, hips);
        assert_eq!(paths[1].0, side);
        assert_vec_close(paths[0].1[0], Vec3::new(1.0, 1.0, 0.0));
        assert_vec_close(paths[1].1[0], Vec3::new(-0.5, 1.5, 0.0));
        assert_ne!(paths[0].1, paths[1].1);

        let animation: ProceduralAnimation = round.clone().into();
        assert_eq!(
            animation
                .model_path_for_bone(&skeleton, side, 1, 2, 8)
                .expect("enum path"),
            side_path
        );
        assert_eq!(
            animation
                .sample_skeleton(&skeleton, &[hips, side], 0.0)
                .expect("enum skeleton sample"),
            motions
        );
        assert_eq!(
            animation
                .sample_skeleton(&skeleton, &[hips, hips], 0.0)
                .unwrap_err(),
            ProceduralError::DuplicateBone { bone: hips }
        );

        let mut rig = super::super::Rig::new(0);
        rig.add_bone(
            "hips",
            None,
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(0.0, 2.0, 0.0),
        )
        .expect("rig bone");
        let from_rig = rig
            .sample_procedural(&animation, &[0], 0.0)
            .expect("rig sample");
        assert_eq!(from_rig, animation.sample(&[0], 0.0));
        assert_eq!(
            rig.procedural_path(&animation, 0, 0, 1, 8)
                .expect("rig path"),
            animation
                .model_path_for_bone(rig.skeleton(), 0, 0, 1, 8)
                .expect("direct path")
        );
        assert_eq!(
            rig.sample_procedural(&animation, &[7], 0.0).unwrap_err(),
            ProceduralError::UnknownBone { bone: 7, count: 1 }
        );
    }

    #[test]
    fn direction_changes_near_model_y_stay_continuous() {
        let near_a = Vec3::new(0.0, 0.995, (1.0f32 - 0.995 * 0.995).sqrt());
        let near_b = Vec3::new(0.0, 0.99995, (1.0f32 - 0.99995 * 0.99995).sqrt());
        assert!(
            near_a.dot(Vec3::Y) < 0.999 && near_b.dot(Vec3::Y) > 0.999,
            "the test crosses the old basis fallback"
        );
        let mut path = RoundPath::new(2.0, near_a, 0.0, 8).expect("near Y");
        let before = path.points().to_vec();
        path.set_direction(near_b).expect("small direction change");
        for (old, new) in before.iter().zip(path.points()) {
            assert!(
                old.distance(*new) < 0.1,
                "small direction change near Y must not snap the loop: {old:?} -> {new:?}"
            );
        }
        path.set_direction(Vec3::new(0.0, -1.0, 0.0))
            .expect("flip direction");
        assert!(path.points().iter().all(|point| point.is_finite()));
    }

    #[test]
    fn non_finite_times_produce_finite_idle_motions() {
        let round = RoundPath::new(2.0, Vec3::Z, 0.0, 8).expect("round");
        let shuffle = ShufflePath::new(Vec3::Y, TAU, 2.0, 2.0, 1.0).expect("shuffle");
        let wiggle = Wiggle::new(2.0, 4.0, 1.0, 1.0).expect("wiggle");
        let animation = ProceduralAnimation::Wiggle(wiggle.clone());
        assert_vec_close(round.sample_at(f32::NAN), round.sample_at(0.0));
        assert_vec_close(
            shuffle.translation_at_phase(f32::INFINITY),
            shuffle.translation_at_phase(0.0),
        );
        assert_eq!(shuffle.rotation_at_phase(f32::NAN), Quat::IDENTITY);
        assert_vec_close(
            wiggle.offset_at_phase(f32::NEG_INFINITY),
            wiggle.offset_at_phase(0.0),
        );
        for time in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::MAX] {
            for path in [
                ProceduralAnimation::Round(round.clone()),
                ProceduralAnimation::Shuffle(shuffle.clone()),
                animation.clone(),
            ] {
                let motions = path.sample(&[0, 1], time);
                assert_eq!(motions.len(), 2);
                assert!(motions.iter().all(|motion| {
                    motion.translation.is_finite() && motion.rotation.is_finite()
                }));
            }
            let swirl = shuffle.swirl_points_at(time, 9);
            assert!(swirl.iter().all(|point| point.is_finite()));
        }
        for time in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(
                round.sample_selection(&[0], time),
                round.sample_selection(&[0], 0.0)
            );
            assert_eq!(
                shuffle.sample_selection(&[0], time),
                shuffle.sample_selection(&[0], 0.0)
            );
            assert_eq!(
                wiggle.sample_selection(&[0], time),
                wiggle.sample_selection(&[0], 0.0)
            );
        }
    }

    #[test]
    fn swirl_preview_tracks_rotation_speed_length_and_time() {
        let mut path = ShufflePath::new(Vec3::Y, TAU, 2.0, 2.0, 1.0).expect("shuffle");
        assert_close(path.rotation_speed(), std::f32::consts::PI);
        let shape = path.swirl_points(9);
        let moving = path.swirl_points_at(0.5, 9);
        assert_ne!(shape, moving, "time turns the swirl with rotation speed");
        assert_close(path.swirl_radius(), 2.0 * SWIRL_RADIUS_RATIO);
        for point in &moving {
            let radial = *point - path.direction() * point.dot(path.direction());
            assert_close(radial.length(), path.swirl_radius());
        }

        path.set_speed(2.0).expect("faster");
        assert_close(path.rotation_speed(), TAU);
        let faster = path.swirl_points_at(0.5, 9);
        assert_ne!(moving, faster, "speed changes the swirl motion");
        assert_close(path.swirl_radius(), 2.0 * SWIRL_RADIUS_RATIO);

        path.set_duration(4.0).expect("longer cycle");
        assert_close(path.rotation_speed(), TAU * 0.5);
        let slower = path.swirl_points_at(0.5, 9);
        assert_ne!(faster, slower, "duration changes the swirl motion");

        path.set_length(4.0).expect("longer path");
        assert_close(path.swirl_radius(), 4.0 * SWIRL_RADIUS_RATIO);
        let wider = path.swirl_points_at(0.5, 9);
        for point in &wider {
            let radial = *point - path.direction() * point.dot(path.direction());
            assert_close(radial.length(), path.swirl_radius());
        }
        assert_eq!(shape.len(), wider.len());
        let axis = path.direction();
        assert_close(wider[0].dot(axis), -2.0);
        assert_close(wider[8].dot(axis), 2.0);
    }
}
