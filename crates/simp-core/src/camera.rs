//! Keyframed orbit camera track.
//!
//! A camera key stores an orbit target, distance, yaw and pitch at a time in
//! seconds. Sampling interpolates linearly between adjacent keys and holds the
//! first and last key outside their range. The values match the app and
//! headless-render orbit camera: Y is up, yaw turns around +Y and pitch is the
//! angle above the horizon.

use glam::Vec3;

/// Smallest orbit camera distance in metres, matching the app zoom clamp.
pub const MIN_CAMERA_DISTANCE: f32 = 0.2;
/// Largest orbit camera distance in metres, matching the app zoom clamp.
pub const MAX_CAMERA_DISTANCE: f32 = 200.0;
/// Largest absolute orbit pitch in radians, matching the app orbit clamp.
pub const MAX_CAMERA_PITCH: f32 = 1.55;

/// One orbit camera key at a time in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraKeyframe {
    pub time: f32,
    /// Orbit target point in metres.
    pub target: Vec3,
    /// Orbit distance from the target in metres.
    pub distance: f32,
    /// Radians around +Y.
    pub yaw: f32,
    /// Radians above the horizon.
    pub pitch: f32,
}

/// Sampled orbit camera values, without display settings such as field of view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraPose {
    pub target: Vec3,
    pub distance: f32,
    pub yaw: f32,
    pub pitch: f32,
}

impl Default for CameraPose {
    /// Default orbit camera values used by the app and `simp shot --view iso`.
    fn default() -> Self {
        Self {
            target: Vec3::ZERO,
            distance: 3.0,
            yaw: 0.7,
            pitch: 0.5,
        }
    }
}

/// All keyed orbit camera keys in a document, sorted by time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CameraTrack {
    keys: Vec<CameraKeyframe>,
}

/// A bad camera key or track.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CameraError {
    NonFiniteTime,
    NegativeTime { time: String },
    NonFiniteTarget,
    NonFiniteYaw,
    InvalidDistance { distance: String },
    InvalidPitch { pitch: String },
}

impl std::fmt::Display for CameraError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NonFiniteTime => write!(f, "camera key time is not a finite number"),
            Self::NegativeTime { time } => {
                write!(f, "camera key time {time} must be zero or greater")
            }
            Self::NonFiniteTarget => write!(f, "camera key target is not a finite point"),
            Self::NonFiniteYaw => write!(f, "camera key yaw is not a finite number"),
            Self::InvalidDistance { distance } => write!(
                f,
                "camera key distance {distance} must be between {MIN_CAMERA_DISTANCE} and {MAX_CAMERA_DISTANCE} m"
            ),
            Self::InvalidPitch { pitch } => write!(
                f,
                "camera key pitch {pitch} must be between -{MAX_CAMERA_PITCH} and {MAX_CAMERA_PITCH} rad"
            ),
        }
    }
}

impl std::error::Error for CameraError {}

fn validate_key(
    time: f32,
    target: Vec3,
    distance: f32,
    yaw: f32,
    pitch: f32,
) -> Result<(), CameraError> {
    if !time.is_finite() {
        return Err(CameraError::NonFiniteTime);
    }
    if time < 0.0 {
        return Err(CameraError::NegativeTime {
            time: time.to_string(),
        });
    }
    if !target.is_finite() {
        return Err(CameraError::NonFiniteTarget);
    }
    if !yaw.is_finite() {
        return Err(CameraError::NonFiniteYaw);
    }
    if !distance.is_finite() || !(MIN_CAMERA_DISTANCE..=MAX_CAMERA_DISTANCE).contains(&distance) {
        return Err(CameraError::InvalidDistance {
            distance: distance.to_string(),
        });
    }
    if !pitch.is_finite() || !(-MAX_CAMERA_PITCH..=MAX_CAMERA_PITCH).contains(&pitch) {
        return Err(CameraError::InvalidPitch {
            pitch: pitch.to_string(),
        });
    }
    Ok(())
}

impl CameraTrack {
    pub fn keys(&self) -> &[CameraKeyframe] {
        &self.keys
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    pub fn key_count(&self) -> usize {
        self.keys.len()
    }

    /// Last key time in seconds, or 0 when the track has no keys.
    pub fn end_time(&self) -> f32 {
        self.keys.last().map_or(0.0, |key| key.time)
    }

    /// Add or replace a key at `time`. A key already within 0.0001 s of
    /// `time` is replaced; otherwise the key is inserted in time order.
    pub fn set_key(
        &mut self,
        time: f32,
        target: Vec3,
        distance: f32,
        yaw: f32,
        pitch: f32,
    ) -> Result<(), CameraError> {
        validate_key(time, target, distance, yaw, pitch)?;
        let key = CameraKeyframe {
            time,
            target,
            distance,
            yaw,
            pitch,
        };
        if let Some(existing) = self
            .keys
            .iter_mut()
            .find(|existing| (existing.time - time).abs() < 1e-4)
        {
            *existing = key;
        } else {
            self.keys.push(key);
            self.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        Ok(())
    }

    /// Remove the key nearest `time` when it is within 0.05 s. Returns true
    /// when a key was removed.
    pub fn remove_key(&mut self, time: f32) -> bool {
        let Some((index, nearest)) = self
            .keys
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| (a.time - time).abs().total_cmp(&(b.time - time).abs()))
            .map(|(index, key)| (index, key.time))
        else {
            return false;
        };
        if (nearest - time).abs() > 0.05 {
            return false;
        }
        self.keys.remove(index);
        true
    }

    pub fn clear(&mut self) {
        self.keys.clear();
    }

    /// Sample the track at `time` in seconds. Before the first key and after
    /// the last key the nearest end key holds. Returns `None` when empty.
    pub fn sample(&self, time: f32) -> Option<CameraPose> {
        let first = *self.keys.first()?;
        let pose = |key: &CameraKeyframe| CameraPose {
            target: key.target,
            distance: key.distance,
            yaw: key.yaw,
            pitch: key.pitch,
        };
        let time = if time.is_finite() { time } else { 0.0 };
        if self.keys.len() == 1 || time <= first.time {
            return Some(pose(&first));
        }
        let last = *self.keys.last()?;
        if time >= last.time {
            return Some(pose(&last));
        }
        for pair in self.keys.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if time >= a.time && time <= b.time {
                let span = b.time - a.time;
                let t = if span > 1e-6 {
                    ((time - a.time) / span).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                return Some(CameraPose {
                    target: a.target.lerp(b.target, t),
                    distance: a.distance + (b.distance - a.distance) * t,
                    yaw: a.yaw + (b.yaw - a.yaw) * t,
                    pitch: a.pitch + (b.pitch - a.pitch) * t,
                });
            }
        }
        Some(pose(&last))
    }

    /// Validate every key. Returns the first bad key error.
    pub fn validate(&self) -> Result<(), CameraError> {
        for key in &self.keys {
            validate_key(key.time, key.target, key.distance, key.yaw, key.pitch)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    #[test]
    fn default_pose_matches_the_app_orbit_defaults() {
        let pose = CameraPose::default();
        assert_eq!(pose.target, Vec3::ZERO);
        assert!(approx(pose.distance, 3.0));
        assert!(approx(pose.yaw, 0.7));
        assert!(approx(pose.pitch, 0.5));
    }

    #[test]
    fn keys_sort_replace_and_interpolate_with_end_holds() {
        let mut track = CameraTrack::default();
        assert!(track.sample(0.0).is_none());
        track
            .set_key(2.0, Vec3::new(2.0, 0.0, 0.0), 5.0, 1.0, 0.2)
            .unwrap();
        track
            .set_key(0.0, Vec3::new(0.0, 0.0, 0.0), 3.0, 0.5, 0.4)
            .unwrap();
        assert_eq!(track.key_count(), 2);
        assert!(approx(track.keys()[0].time, 0.0));
        assert_eq!(track.end_time(), 2.0);

        let before = track.sample(-1.0).unwrap();
        assert_eq!(before.target, Vec3::ZERO);
        assert!(approx(before.distance, 3.0));
        let middle = track.sample(1.0).unwrap();
        assert!(middle.target.distance(Vec3::new(1.0, 0.0, 0.0)) < 1e-5);
        assert!(approx(middle.distance, 4.0));
        assert!(approx(middle.yaw, 0.75));
        assert!(approx(middle.pitch, 0.3));
        let after = track.sample(9.0).unwrap();
        assert!(after.target.distance(Vec3::new(2.0, 0.0, 0.0)) < 1e-5);
        assert!(approx(after.distance, 5.0));

        track
            .set_key(0.00005, Vec3::new(0.0, 1.0, 0.0), 4.0, 0.6, 0.1)
            .unwrap();
        assert_eq!(track.key_count(), 2, "nearby key is replaced");
        assert_eq!(track.keys()[0].target, Vec3::new(0.0, 1.0, 0.0));
    }

    #[test]
    fn remove_and_clear_work() {
        let mut track = CameraTrack::default();
        for (index, time) in [0.0, 1.0, 2.0].into_iter().enumerate() {
            track
                .set_key(time, Vec3::new(index as f32, 0.0, 0.0), 3.0, 0.7, 0.5)
                .unwrap();
        }
        assert!(!track.remove_key(1.5), "no key within 0.05 s");
        assert!(track.remove_key(1.02), "nearest key within 0.05 s");
        assert_eq!(track.key_count(), 2);
        track.clear();
        assert!(track.is_empty());
        assert!(track.sample(0.0).is_none());
    }

    #[test]
    fn bad_keys_are_refused_without_changing_the_track() {
        let mut track = CameraTrack::default();
        track.set_key(0.0, Vec3::ZERO, 3.0, 0.7, 0.5).unwrap();
        let before = track.clone();
        for (params, needle) in [
            ((f32::NAN, Vec3::ZERO, 3.0, 0.7, 0.5), "not a finite number"),
            ((-1.0, Vec3::ZERO, 3.0, 0.7, 0.5), "zero or greater"),
            (
                (1.0, Vec3::new(f32::INFINITY, 0.0, 0.0), 3.0, 0.7, 0.5),
                "finite point",
            ),
            ((1.0, Vec3::ZERO, 3.0, f32::NAN, 0.5), "yaw"),
            ((1.0, Vec3::ZERO, 0.1, 0.7, 0.5), "between 0.2 and 200"),
            ((1.0, Vec3::ZERO, 3.0, 0.7, 1.56), "pitch"),
        ] {
            let error = track
                .set_key(params.0, params.1, params.2, params.3, params.4)
                .expect_err("bad camera key must fail");
            assert!(error.to_string().contains(needle), "{error}");
            assert_eq!(track, before);
        }
    }
}
