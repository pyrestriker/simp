//! Keyed visibility of connected mesh parts.
//!
//! A connected part is a mesh island of faces joined through edges. Parts are
//! numbered from 0 in face order, so a file with separate append primitives
//! keeps stable part indices until the topology changes. Visibility keys are
//! discrete: each key applies at its time and holds until the next key. Before
//! the first key a part is visible, so a single key can hide a part from a
//! chosen time onward.

/// One visibility key at a time in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartVisibilityKey {
    pub time: f32,
    pub visible: bool,
}

/// Keyed visibility for one connected mesh part.
#[derive(Clone, Debug, PartialEq)]
pub struct PartVisibilityPath {
    pub part: usize,
    pub keys: Vec<PartVisibilityKey>,
}

/// All keyed part visibility paths in a document, sorted by part index.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartVisibility {
    paths: Vec<PartVisibilityPath>,
}

/// A bad part visibility key or track.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PartVisibilityError {
    InvalidPart { part: usize, count: usize },
    NonFiniteTime,
    NegativeTime { time: String },
    InvalidKeyCount,
}

impl std::fmt::Display for PartVisibilityError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidPart { part, count } => {
                write!(
                    f,
                    "visibility part {part} is out of range for {count} parts"
                )
            }
            Self::NonFiniteTime => write!(f, "visibility key time is not a finite number"),
            Self::NegativeTime { time } => {
                write!(f, "visibility key time {time} must be zero or greater")
            }
            Self::InvalidKeyCount => write!(f, "a visibility path has no keys"),
        }
    }
}

impl std::error::Error for PartVisibilityError {}

impl PartVisibility {
    pub fn paths(&self) -> &[PartVisibilityPath] {
        &self.paths
    }

    pub fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }

    pub fn key_count(&self) -> usize {
        self.paths.iter().map(|path| path.keys.len()).sum()
    }

    pub fn path(&self, part: usize) -> Option<&PartVisibilityPath> {
        self.paths.iter().find(|path| path.part == part)
    }

    pub fn keys(&self, part: usize) -> &[PartVisibilityKey] {
        self.path(part).map_or(&[], |path| path.keys.as_slice())
    }

    pub fn has_keys(&self, part: usize) -> bool {
        self.path(part).is_some_and(|path| !path.keys.is_empty())
    }

    /// Last key time in seconds, or 0 when the track has no keys.
    pub fn end_time(&self) -> f32 {
        self.paths
            .iter()
            .filter_map(|path| path.keys.last())
            .map(|key| key.time)
            .fold(0.0, f32::max)
    }

    /// Add or replace the visibility key at `time` for `part`. A key already
    /// within 0.0001 s of `time` is replaced; otherwise keys stay in time order.
    pub fn set_key(
        &mut self,
        part: usize,
        time: f32,
        visible: bool,
    ) -> Result<(), PartVisibilityError> {
        if !time.is_finite() {
            return Err(PartVisibilityError::NonFiniteTime);
        }
        if time < 0.0 {
            return Err(PartVisibilityError::NegativeTime {
                time: time.to_string(),
            });
        }
        let key = PartVisibilityKey { time, visible };
        if let Some(path) = self.paths.iter_mut().find(|path| path.part == part) {
            if let Some(existing) = path
                .keys
                .iter_mut()
                .find(|existing| (existing.time - time).abs() < 1e-4)
            {
                *existing = key;
            } else {
                path.keys.push(key);
                path.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
            }
            return Ok(());
        }
        self.paths.push(PartVisibilityPath {
            part,
            keys: vec![key],
        });
        self.paths.sort_by_key(|path| path.part);
        Ok(())
    }

    /// Remove the key nearest `time` for `part` when it is within 0.05 s.
    /// Returns true when a key was removed.
    pub fn remove_key(&mut self, part: usize, time: f32) -> bool {
        let Some(index) = self.paths.iter().position(|path| path.part == part) else {
            return false;
        };
        let keys = &mut self.paths[index].keys;
        let Some(nearest) = keys
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| (a.time - time).abs().total_cmp(&(b.time - time).abs()))
            .map(|(index, _)| index)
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

    /// Remove every key of one part. Returns true when the part had keys.
    pub fn clear_part(&mut self, part: usize) -> bool {
        let before = self.paths.len();
        self.paths.retain(|path| path.part != part);
        self.paths.len() != before
    }

    pub fn clear(&mut self) {
        self.paths.clear();
    }

    /// True when `part` is visible at `time`. A part with no keys is visible.
    /// Before the first key a part is visible; from a key time through the next
    /// key (and after the last key) the key's visibility holds.
    pub fn is_visible(&self, part: usize, time: f32) -> bool {
        let Some(path) = self.path(part) else {
            return true;
        };
        let time = if time.is_finite() { time } else { 0.0 };
        let mut visible = true;
        for key in &path.keys {
            if key.time <= time + 1e-6 {
                visible = key.visible;
            } else {
                break;
            }
        }
        visible
    }

    /// Check every key and every part index against `part_count`.
    pub fn validate(&self, part_count: usize) -> Result<(), PartVisibilityError> {
        for path in &self.paths {
            if path.part >= part_count {
                return Err(PartVisibilityError::InvalidPart {
                    part: path.part,
                    count: part_count,
                });
            }
            if path.keys.is_empty() {
                return Err(PartVisibilityError::InvalidKeyCount);
            }
            for key in &path.keys {
                if !key.time.is_finite() {
                    return Err(PartVisibilityError::NonFiniteTime);
                }
                if key.time < 0.0 {
                    return Err(PartVisibilityError::NegativeTime {
                        time: key.time.to_string(),
                    });
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_hold_step_values_and_default_visible_before_the_first_key() {
        let mut track = PartVisibility::default();
        assert!(!track.has_keys(0));
        assert!(track.is_visible(0, 0.0));
        track.set_key(1, 1.0, false).expect("hide key");
        assert!(track.is_visible(1, 0.0), "before the first key is visible");
        assert!(track.is_visible(1, 0.999), "still visible before the key");
        assert!(!track.is_visible(1, 1.0), "hidden at the key");
        assert!(!track.is_visible(1, 9.0), "last key holds");
        track.set_key(1, 2.0, true).expect("show key");
        assert!(
            !track.is_visible(1, 1.999),
            "hidden holds until the next key"
        );
        assert!(track.is_visible(1, 2.0));
        assert!(track.is_visible(1, 8.0));
        assert_eq!(track.key_count(), 2);
        assert_eq!(track.end_time(), 2.0);
        assert_eq!(track.keys(1).len(), 2);
        assert_eq!(track.keys(0).len(), 0);
    }

    #[test]
    fn keys_replace_nearby_times_remove_and_clear_parts() {
        let mut track = PartVisibility::default();
        track.set_key(3, 1.0, false).expect("part 3");
        track.set_key(0, 0.5, false).expect("part 0");
        assert_eq!(track.paths()[0].part, 0);
        track.set_key(0, 0.50005, true).expect("replace nearby key");
        assert_eq!(track.key_count(), 2, "nearby key replaced");
        assert!(track.is_visible(0, 0.6));
        assert!(!track.remove_key(0, 1.0), "too far from the key");
        assert!(track.remove_key(0, 0.52));
        assert!(!track.has_keys(0));
        assert!(track.has_keys(3));
        assert!(track.clear_part(3));
        assert!(track.is_empty());
        assert!(!track.clear_part(3));
    }

    #[test]
    fn bad_keys_and_out_of_range_parts_are_reported() {
        let mut track = PartVisibility::default();
        assert_eq!(
            track.set_key(0, f32::NAN, false),
            Err(PartVisibilityError::NonFiniteTime)
        );
        assert_eq!(
            track.set_key(0, -1.0, false),
            Err(PartVisibilityError::NegativeTime {
                time: "-1".to_string()
            })
        );
        track.set_key(2, 0.0, false).expect("stores part");
        assert_eq!(
            track.validate(2),
            Err(PartVisibilityError::InvalidPart { part: 2, count: 2 })
        );
        track.validate(3).expect("part 2 is valid for 3 parts");
        track.clear();
        track.validate(0).expect("empty track valid for no parts");
    }
}
