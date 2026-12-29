//! Keyframed hair layer transformations.
//!
//! Each key stores a translation, rotation and scale applied to every guide
//! about its own root. Roots stay on the surface under rotation and scale, so
//! scaling a key from a tiny value to one grows hair from its roots. Translation
//! moves the roots too. Times before the first key or after the last key hold
//! the nearest end key.

use glam::{Quat, Vec3};

/// How close two key times must be to replace the same key.
pub const HAIR_KEY_REPLACE_WINDOW: f32 = 1e-4;
/// How close a time must be to remove a key.
pub const HAIR_KEY_REMOVE_WINDOW: f32 = 0.05;

/// One transform key on a hair layer at a time in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HairKeyframe {
    pub time: f32,
    /// Object-space translation added after rotation and scale.
    pub translation: Vec3,
    /// Rotation around each guide root.
    pub rotation: Quat,
    /// Positive scale around each guide root, along object axes after rotation.
    pub scale: Vec3,
}

impl Default for HairKeyframe {
    fn default() -> Self {
        Self {
            time: 0.0,
            translation: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }
}

/// A bad hair keyframe or track.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HairKeyError {
    NonFiniteTime,
    NegativeTime { time: String },
    NonFiniteTranslation,
    NonFiniteRotation,
    InvalidScale,
    MissingKey { time: String },
}

impl std::fmt::Display for HairKeyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NonFiniteTime => write!(f, "hair key time is not a finite number"),
            Self::NegativeTime { time } => {
                write!(f, "hair key time {time} must be zero or greater")
            }
            Self::NonFiniteTranslation => {
                write!(f, "hair key translation is not a finite point")
            }
            Self::NonFiniteRotation => {
                write!(f, "hair key rotation is not a finite, non-zero rotation")
            }
            Self::InvalidScale => write!(f, "hair key scale must be finite and positive"),
            Self::MissingKey { time } => write!(f, "hair track has no key near {time} s"),
        }
    }
}

impl std::error::Error for HairKeyError {}

/// Transform keys for one hair layer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HairTrack {
    keys: Vec<HairKeyframe>,
}

impl HairTrack {
    pub fn keys(&self) -> &[HairKeyframe] {
        &self.keys
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    pub fn key_count(&self) -> usize {
        self.keys.len()
    }

    /// Add or replace a key at `time`.
    pub fn set_key(
        &mut self,
        time: f32,
        translation: Vec3,
        rotation: Quat,
        scale: Vec3,
    ) -> Result<(), HairKeyError> {
        if !time.is_finite() {
            return Err(HairKeyError::NonFiniteTime);
        }
        if time < 0.0 {
            return Err(HairKeyError::NegativeTime {
                time: time.to_string(),
            });
        }
        if !translation.is_finite() {
            return Err(HairKeyError::NonFiniteTranslation);
        }
        if !rotation.is_finite() || rotation.length_squared() <= 1e-12 {
            return Err(HairKeyError::NonFiniteRotation);
        }
        if !scale.is_finite() || scale.x <= 0.0 || scale.y <= 0.0 || scale.z <= 0.0 {
            return Err(HairKeyError::InvalidScale);
        }
        let key = HairKeyframe {
            time,
            translation,
            rotation: rotation.normalize(),
            scale,
        };
        if let Some(existing) = self
            .keys
            .iter_mut()
            .find(|key| (key.time - time).abs() < HAIR_KEY_REPLACE_WINDOW)
        {
            *existing = key;
        } else {
            self.keys.push(key);
            self.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        Ok(())
    }

    /// Remove the key nearest `time`. Returns true when one was removed.
    pub fn remove_key(&mut self, time: f32) -> bool {
        let Some(nearest) = self
            .keys
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| (a.time - time).abs().total_cmp(&(b.time - time).abs()))
            .map(|(index, _)| index)
        else {
            return false;
        };
        if (self.keys[nearest].time - time).abs() > HAIR_KEY_REMOVE_WINDOW {
            return false;
        }
        self.keys.remove(nearest);
        true
    }

    /// Move the key nearest `from` to `to`, keeping its transform. A key
    /// already within the replace window of `to` is replaced. Returns an error
    /// when no key is near `from` or when a time is invalid.
    pub fn move_key(&mut self, from: f32, to: f32) -> Result<(), HairKeyError> {
        if !from.is_finite() || !to.is_finite() {
            return Err(HairKeyError::NonFiniteTime);
        }
        if from < 0.0 {
            return Err(HairKeyError::NegativeTime {
                time: from.to_string(),
            });
        }
        if to < 0.0 {
            return Err(HairKeyError::NegativeTime {
                time: to.to_string(),
            });
        }
        let Some(nearest) = self
            .keys
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| (a.time - from).abs().total_cmp(&(b.time - from).abs()))
            .map(|(index, _)| index)
        else {
            return Err(HairKeyError::MissingKey {
                time: from.to_string(),
            });
        };
        if (self.keys[nearest].time - from).abs() > HAIR_KEY_REMOVE_WINDOW {
            return Err(HairKeyError::MissingKey {
                time: from.to_string(),
            });
        }
        let mut moved = self.keys.remove(nearest);
        moved.time = to;
        if let Some(existing) = self
            .keys
            .iter_mut()
            .find(|key| (key.time - to).abs() < HAIR_KEY_REPLACE_WINDOW)
        {
            *existing = moved;
        } else {
            self.keys.push(moved);
            self.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        Ok(())
    }

    pub fn clear(&mut self) {
        self.keys.clear();
    }

    /// Latest key time, or zero when there are no keys.
    pub fn end_time(&self) -> f32 {
        self.keys.last().map_or(0.0, |key| key.time)
    }

    /// Sample the track at `time`. Returns `None` when there are no keys.
    pub fn sample(&self, time: f32) -> Option<HairKeyframe> {
        if self.keys.is_empty() {
            return None;
        }
        if self.keys.len() == 1 || time <= self.keys[0].time {
            return Some(self.keys[0]);
        }
        let last = self.keys[self.keys.len() - 1];
        if time >= last.time {
            return Some(last);
        }
        for pair in self.keys.windows(2) {
            let a = pair[0];
            let b = pair[1];
            if time >= a.time && time <= b.time {
                let span = b.time - a.time;
                let t = if span > 1e-6 {
                    ((time - a.time) / span).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                return Some(HairKeyframe {
                    time,
                    translation: a.translation.lerp(b.translation, t),
                    rotation: a.rotation.slerp(b.rotation, t),
                    scale: a.scale.lerp(b.scale, t),
                });
            }
        }
        Some(last)
    }

    /// Check every key value.
    pub fn validate(&self) -> Result<(), HairKeyError> {
        for key in &self.keys {
            if !key.time.is_finite() {
                return Err(HairKeyError::NonFiniteTime);
            }
            if key.time < 0.0 {
                return Err(HairKeyError::NegativeTime {
                    time: key.time.to_string(),
                });
            }
            if !key.translation.is_finite() {
                return Err(HairKeyError::NonFiniteTranslation);
            }
            if !key.rotation.is_finite() || key.rotation.length_squared() <= 1e-12 {
                return Err(HairKeyError::NonFiniteRotation);
            }
            if !key.scale.is_finite()
                || key.scale.x <= 0.0
                || key.scale.y <= 0.0
                || key.scale.z <= 0.0
            {
                return Err(HairKeyError::InvalidScale);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_interpolate_and_hold_ends() {
        let mut track = HairTrack::default();
        assert!(track.sample(0.0).is_none());
        track
            .set_key(0.0, Vec3::ZERO, Quat::IDENTITY, Vec3::splat(0.001))
            .expect("first key");
        track
            .set_key(
                2.0,
                Vec3::new(1.0, 0.0, 0.0),
                Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
                Vec3::splat(1.0),
            )
            .expect("second key");
        assert_eq!(track.key_count(), 2);
        assert_eq!(track.end_time(), 2.0);
        let start = track.sample(-1.0).expect("start hold");
        assert_eq!(start.scale, Vec3::splat(0.001));
        let middle = track.sample(1.0).expect("middle");
        assert!((middle.scale.x - 0.5005).abs() < 1e-4);
        assert!((middle.translation.x - 0.5).abs() < 1e-5);
        let expected = Quat::from_rotation_y(std::f32::consts::FRAC_PI_4);
        assert!(middle.rotation.angle_between(expected) < 1e-4);
        let end = track.sample(5.0).expect("end hold");
        assert_eq!(end.scale, Vec3::ONE);
    }

    #[test]
    fn set_replace_remove_move_and_clear_keys() {
        let mut track = HairTrack::default();
        track
            .set_key(0.0, Vec3::ZERO, Quat::IDENTITY, Vec3::ONE)
            .expect("first");
        track
            .set_key(1.0, Vec3::X, Quat::IDENTITY, Vec3::splat(2.0))
            .expect("second");
        track
            .set_key(1.00001, Vec3::Y, Quat::IDENTITY, Vec3::splat(3.0))
            .expect("replace");
        assert_eq!(track.key_count(), 2);
        assert_eq!(track.keys()[1].translation, Vec3::Y);
        track.move_key(0.99, 1.5).expect("move");
        assert_eq!(track.keys()[1].time, 1.5);
        assert_eq!(track.keys()[1].scale, Vec3::splat(3.0));
        track.move_key(1.5, 0.0).expect("replace target");
        assert_eq!(track.key_count(), 1);
        assert_eq!(track.keys()[0].translation, Vec3::Y);
        assert!(track.remove_key(0.04));
        assert!(track.is_empty());
        assert!(!track.remove_key(0.0));
    }

    #[test]
    fn bad_keys_are_refused_and_keep_old_state() {
        let mut track = HairTrack::default();
        track
            .set_key(0.0, Vec3::ZERO, Quat::IDENTITY, Vec3::ONE)
            .expect("valid");
        for result in [
            track.set_key(f32::NAN, Vec3::ZERO, Quat::IDENTITY, Vec3::ONE),
            track.set_key(-1.0, Vec3::ZERO, Quat::IDENTITY, Vec3::ONE),
            track.set_key(0.0, Vec3::splat(f32::INFINITY), Quat::IDENTITY, Vec3::ONE),
            track.set_key(
                0.0,
                Vec3::ZERO,
                Quat::from_xyzw(0.0, 0.0, 0.0, 0.0),
                Vec3::ONE,
            ),
            track.set_key(0.0, Vec3::ZERO, Quat::IDENTITY, Vec3::new(1.0, 0.0, 1.0)),
        ] {
            assert!(result.is_err());
        }
        assert_eq!(track.key_count(), 1);
        assert_eq!(
            track.move_key(4.0, 5.0),
            Err(HairKeyError::MissingKey {
                time: "4".to_string()
            })
        );
        let mut tampered = track.clone();
        tampered.keys[0].scale = Vec3::ZERO;
        assert_eq!(tampered.validate(), Err(HairKeyError::InvalidScale));
    }
}
