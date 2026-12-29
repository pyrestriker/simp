//! Named timeline markers.
//!
//! A marker names one time in seconds, for example `Start` and `Stop` around
//! an animation section. Names are trimmed and unique: setting an existing
//! name moves that marker. Markers sort by time, then by name, so two names can
//! share one time (such as adjacent sections that start and stop together).

/// Longest marker name in characters.
pub const MAX_MARKER_NAME_LEN: usize = 64;

/// Latest marker time in seconds, matching the animation time limit.
pub const MAX_MARKER_TIME: f32 = 600.0;

/// One named marker at a time in seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct TimelineMarker {
    pub time: f32,
    pub name: String,
}

/// All named timeline markers in a document, sorted by time then name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarkerTrack {
    markers: Vec<TimelineMarker>,
}

/// A bad marker or marker track.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarkerError {
    NonFiniteTime,
    NegativeTime { time: String },
    TooLongTime { time: String },
    EmptyName,
    UntrimmedName,
    NameTooLong { max: usize },
    InvalidOrder,
}

impl std::fmt::Display for MarkerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NonFiniteTime => write!(f, "marker time is not a finite number"),
            Self::NegativeTime { time } => {
                write!(f, "marker time {time} must be zero or greater")
            }
            Self::TooLongTime { time } => {
                write!(
                    f,
                    "marker time {time} must be at most {MAX_MARKER_TIME:.0} s"
                )
            }
            Self::EmptyName => write!(f, "marker name must not be empty"),
            Self::UntrimmedName => {
                write!(f, "marker name must not start or end with spaces")
            }
            Self::NameTooLong { max } => {
                write!(f, "marker name must be at most {max} characters")
            }
            Self::InvalidOrder => {
                write!(f, "markers must be sorted by time and have unique names")
            }
        }
    }
}

impl std::error::Error for MarkerError {}

fn check_time(time: f32) -> Result<(), MarkerError> {
    if !time.is_finite() {
        return Err(MarkerError::NonFiniteTime);
    }
    if time < 0.0 {
        return Err(MarkerError::NegativeTime {
            time: time.to_string(),
        });
    }
    if time > MAX_MARKER_TIME {
        return Err(MarkerError::TooLongTime {
            time: time.to_string(),
        });
    }
    Ok(())
}

fn check_name(name: &str) -> Result<&str, MarkerError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(MarkerError::EmptyName);
    }
    if name.chars().count() > MAX_MARKER_NAME_LEN {
        return Err(MarkerError::NameTooLong {
            max: MAX_MARKER_NAME_LEN,
        });
    }
    Ok(name)
}

impl MarkerTrack {
    pub fn markers(&self) -> &[TimelineMarker] {
        &self.markers
    }

    pub fn is_empty(&self) -> bool {
        self.markers.is_empty()
    }

    /// Last marker time in seconds, or 0 when there are no markers.
    pub fn end_time(&self) -> f32 {
        self.markers.last().map_or(0.0, |marker| marker.time)
    }

    /// Marker with `name`, comparing trimmed names.
    pub fn marker(&self, name: &str) -> Option<&TimelineMarker> {
        let name = name.trim();
        self.markers.iter().find(|marker| marker.name == name)
    }

    /// Add a marker, or move the existing marker with the same name to `time`.
    /// The name is trimmed; the stored names stay unique and sorted by time,
    /// then name.
    pub fn set_marker(&mut self, time: f32, name: &str) -> Result<(), MarkerError> {
        check_time(time)?;
        let name = check_name(name)?;
        if let Some(existing) = self.markers.iter_mut().find(|marker| marker.name == name) {
            existing.time = time;
        } else {
            self.markers.push(TimelineMarker {
                time,
                name: name.to_string(),
            });
        }
        self.markers
            .sort_by(|a, b| a.time.total_cmp(&b.time).then_with(|| a.name.cmp(&b.name)));
        Ok(())
    }

    /// Remove the marker with `name`. Returns true when a marker was removed.
    pub fn remove_marker(&mut self, name: &str) -> bool {
        let name = name.trim();
        let before = self.markers.len();
        self.markers.retain(|marker| marker.name != name);
        self.markers.len() != before
    }

    fn nearest_index(&self, time: f32, tolerance: f32) -> Option<usize> {
        if !time.is_finite() || !tolerance.is_finite() || tolerance < 0.0 {
            return None;
        }
        self.markers
            .iter()
            .enumerate()
            .filter(|(_, marker)| (marker.time - time).abs() <= tolerance)
            .min_by(|(_, a), (_, b)| {
                (a.time - time)
                    .abs()
                    .total_cmp(&(b.time - time).abs())
                    .then_with(|| a.time.total_cmp(&b.time))
                    .then_with(|| a.name.cmp(&b.name))
            })
            .map(|(index, _)| index)
    }

    /// Marker nearest `time` within `tolerance` seconds, if any.
    pub fn nearest(&self, time: f32, tolerance: f32) -> Option<&TimelineMarker> {
        self.markers.get(self.nearest_index(time, tolerance)?)
    }

    /// Remove and return the marker nearest `time` within `tolerance` seconds.
    pub fn remove_nearest(&mut self, time: f32, tolerance: f32) -> Option<TimelineMarker> {
        let index = self.nearest_index(time, tolerance)?;
        Some(self.markers.remove(index))
    }

    pub fn clear(&mut self) {
        self.markers.clear();
    }

    /// Build a track from raw saved marker records, refusing untrimmed names,
    /// bad times and unsorted or duplicate records.
    pub(crate) fn from_markers(markers: Vec<TimelineMarker>) -> Result<Self, MarkerError> {
        let track = Self { markers };
        track.validate()?;
        Ok(track)
    }

    /// Check every marker time and name, and that names are unique and sorted.
    pub fn validate(&self) -> Result<(), MarkerError> {
        for (index, marker) in self.markers.iter().enumerate() {
            check_time(marker.time)?;
            let name = check_name(&marker.name)?;
            if name != marker.name {
                return Err(MarkerError::UntrimmedName);
            }
            if self.markers[..index]
                .iter()
                .any(|earlier| earlier.name == marker.name)
            {
                return Err(MarkerError::InvalidOrder);
            }
            if let Some(next) = self.markers.get(index + 1) {
                let ordered = marker.time < next.time
                    || (marker.time == next.time && marker.name < next.name);
                if !ordered {
                    return Err(MarkerError::InvalidOrder);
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
    fn markers_sort_replace_moves_and_keep_one_per_name() {
        let mut track = MarkerTrack::default();
        assert!(track.is_empty());
        assert_eq!(track.end_time(), 0.0);
        track.set_marker(1.25, "  walk_stop ").expect("stop marker");
        track.set_marker(0.0, "walk_start").expect("start marker");
        track
            .set_marker(0.0, "run_start")
            .expect("same-time marker");
        assert_eq!(track.markers().len(), 3);
        let names: Vec<&str> = track.markers().iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["run_start", "walk_start", "walk_stop"]);
        assert_eq!(track.end_time(), 1.25);
        assert_eq!(
            track.marker("walk_stop").map(|marker| marker.time),
            Some(1.25)
        );

        // Setting an existing name moves it and re-sorts.
        track.set_marker(0.5, "walk_stop").expect("moved marker");
        assert_eq!(track.markers().len(), 3);
        let names: Vec<&str> = track.markers().iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["run_start", "walk_start", "walk_stop"]);
        assert_eq!(
            track.marker("walk_stop").map(|marker| marker.time),
            Some(0.5)
        );
    }

    #[test]
    fn markers_remove_by_name_or_nearest_time_and_clear() {
        let mut track = MarkerTrack::default();
        track.set_marker(0.0, "start").unwrap();
        track.set_marker(1.0, "middle").unwrap();
        track.set_marker(2.0, "stop").unwrap();
        assert!(track.nearest(0.94, 0.05).is_none());
        assert_eq!(
            track.nearest(1.03, 0.05).map(|m| m.name.as_str()),
            Some("middle")
        );
        assert_eq!(
            track.remove_nearest(1.02, 0.05).map(|m| m.name),
            Some("middle".to_string())
        );
        assert_eq!(track.markers().len(), 2);
        assert!(track.remove_marker("start"));
        assert!(!track.remove_marker("start"));
        assert_eq!(track.markers().len(), 1);
        track.clear();
        assert!(track.is_empty());
        assert!(track.remove_nearest(0.0, 0.05).is_none());
        assert!(track.nearest(f32::NAN, 1.0).is_none());
        assert!(track.nearest(0.0, -1.0).is_none());
    }

    #[test]
    fn bad_markers_are_refused_without_changing_the_track() {
        let mut track = MarkerTrack::default();
        track.set_marker(1.0, "Start").unwrap();
        let before = track.clone();
        for (time, name, needle) in [
            (f32::NAN, "Start", "not a finite number"),
            (-1.0, "Start", "zero or greater"),
            (MAX_MARKER_TIME + 1.0, "Start", "at most 600 s"),
            (2.0, "  ", "must not be empty"),
            (2.0, &"x".repeat(MAX_MARKER_NAME_LEN + 1), "at most 64"),
        ] {
            let error = track.set_marker(time, name).expect_err("bad marker");
            assert!(error.to_string().contains(needle), "{error}");
            assert_eq!(track, before);
        }
        track.set_marker(MAX_MARKER_TIME, "Stop").unwrap();
        track.validate().expect("track is sorted and unique");
        let mut unsorted = track.clone();
        unsorted.markers.reverse();
        assert_eq!(unsorted.validate(), Err(MarkerError::InvalidOrder));
        let untrimmed = MarkerTrack::from_markers(vec![TimelineMarker {
            time: 0.0,
            name: " Start".into(),
        }]);
        assert_eq!(untrimmed, Err(MarkerError::UntrimmedName));
        let duplicate = MarkerTrack::from_markers(vec![
            TimelineMarker {
                time: 0.0,
                name: "Start".into(),
            },
            TimelineMarker {
                time: 1.0,
                name: "Start".into(),
            },
        ]);
        assert_eq!(duplicate, Err(MarkerError::InvalidOrder));
        let distant_duplicate = MarkerTrack::from_markers(vec![
            TimelineMarker {
                time: 0.0,
                name: "Start".into(),
            },
            TimelineMarker {
                time: 1.0,
                name: "Stop".into(),
            },
            TimelineMarker {
                time: 2.0,
                name: "Start".into(),
            },
        ]);
        assert_eq!(distant_duplicate, Err(MarkerError::InvalidOrder));
    }
}
