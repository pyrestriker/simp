//! Cubic Bezier curves stored on one mesh face, without changing the mesh.
//!
//! Control points live in a face-local 2D frame built from the face centroid
//! and its first edge. The frame scales with the face, so a moved, rotated or
//! uniformly scaled face carries its curves with it.

use glam::{Vec2, Vec3};

use crate::mesh::{FaceId, Mesh};

/// Straight samples used to draw and pick a surface curve.
pub const SURFACE_CURVE_SEGMENTS: u32 = 24;
/// Finer samples used when checking that a curve stays inside its face.
const VALIDATION_SEGMENTS: u32 = 64;
/// Default red surface-curve colour in shots and Animate previews.
pub const DEFAULT_SURFACE_CURVE_COLOR: [u8; 3] = [255, 55, 70];
/// Default surface-curve line width in pixels.
pub const DEFAULT_SURFACE_CURVE_WIDTH: f32 = 4.0;
/// Largest surface-curve width in pixels.
pub const MAX_SURFACE_CURVE_WIDTH: f32 = 1024.0;
/// Largest surface-curve key time in seconds.
pub const MAX_SURFACE_CURVE_TIME: f32 = 600.0;
/// Keys closer than this time are treated as the same surface-curve key.
pub const SURFACE_CURVE_KEY_TIME_EPSILON: f32 = 1e-4;

/// A 2D frame on one face plane. `u` and `v` have the same length, set by the
/// face's first edge, so local coordinates stay valid when the face scales.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaceFrame {
    pub origin: Vec3,
    pub u: Vec3,
    pub v: Vec3,
}

impl FaceFrame {
    /// Build the frame for a face, or `None` for a missing or flat face.
    pub fn of(mesh: &Mesh, face: FaceId) -> Option<Self> {
        if face.index() >= mesh.face_count() {
            return None;
        }
        let corners = mesh.face_positions(face);
        if corners.len() < 3 {
            return None;
        }
        let normal = mesh.face_normal(face);
        if normal.length_squared() < 0.5 {
            return None;
        }
        let origin = corners.iter().copied().sum::<Vec3>() / corners.len() as f32;
        let u = (0..corners.len())
            .map(|i| corners[(i + 1) % corners.len()] - corners[i])
            .find(|edge| edge.length_squared() > 1e-12)?;
        let v = normal.cross(u);
        Some(Self { origin, u, v })
    }

    /// Convert a face-local point to world space.
    pub fn to_world(self, local: Vec2) -> Vec3 {
        self.origin + self.u * local.x + self.v * local.y
    }

    /// Convert a point on the face plane to face-local coordinates.
    pub fn to_local(self, world: Vec3) -> Vec2 {
        let offset = world - self.origin;
        Vec2::new(
            offset.dot(self.u) / self.u.length_squared(),
            offset.dot(self.v) / self.v.length_squared(),
        )
    }
}

/// One cubic Bezier curve stored on a single face.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceCurve {
    pub id: u32,
    pub face: FaceId,
    /// Four control points in face-local coordinates: start, two handles, end.
    pub points: [[f32; 2]; 4],
    /// Join the last point to the first with a straight closing edge.
    pub closed: bool,
    /// sRGB line colour for this curve in shots and the Animate preview.
    pub color: [u8; 3],
    /// Line width in pixels for this curve in shots and the Animate preview.
    pub width: f32,
}

impl SurfaceCurve {
    /// Sample the cubic in face-local coordinates.
    pub fn sample_local(&self, segments: u32) -> Vec<Vec2> {
        let count = segments.max(1);
        let p: Vec<Vec2> = self.points.iter().map(|q| Vec2::from_array(*q)).collect();
        let mut out: Vec<Vec2> = (0..=count)
            .map(|i| {
                let t = i as f32 / count as f32;
                let rest = 1.0 - t;
                p[0] * (rest * rest * rest)
                    + p[1] * (3.0 * rest * rest * t)
                    + p[2] * (3.0 * rest * t * t)
                    + p[3] * (t * t * t)
            })
            .collect();
        if self.closed {
            out.push(p[0]);
        }
        out
    }

    /// Sample the curve in world space for one face frame.
    pub fn world_samples(&self, frame: FaceFrame, segments: u32) -> Vec<Vec3> {
        self.sample_local(segments)
            .into_iter()
            .map(|point| frame.to_world(point))
            .collect()
    }
}

/// All surface curves in a document, with stable ids.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceCurves {
    next_id: u32,
    curves: Vec<SurfaceCurve>,
}

impl Default for SurfaceCurves {
    fn default() -> Self {
        Self::new()
    }
}

impl SurfaceCurves {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            curves: Vec::new(),
        }
    }

    pub fn curves(&self) -> &[SurfaceCurve] {
        &self.curves
    }

    pub fn is_empty(&self) -> bool {
        self.curves.is_empty()
    }

    pub fn len(&self) -> usize {
        self.curves.len()
    }

    pub fn get(&self, id: u32) -> Option<&SurfaceCurve> {
        self.curves.iter().find(|curve| curve.id == id)
    }

    /// Add one curve on `face` with the default colour and width after
    /// validating that it lies on that face.
    pub fn add(
        &mut self,
        mesh: &Mesh,
        face: FaceId,
        points: [[f32; 2]; 4],
        closed: bool,
    ) -> Result<u32, String> {
        self.add_with_style(
            mesh,
            face,
            points,
            closed,
            DEFAULT_SURFACE_CURVE_COLOR,
            DEFAULT_SURFACE_CURVE_WIDTH,
        )
    }

    /// Add one curve on `face` with its own colour and width.
    pub fn add_with_style(
        &mut self,
        mesh: &Mesh,
        face: FaceId,
        points: [[f32; 2]; 4],
        closed: bool,
        color: [u8; 3],
        width: f32,
    ) -> Result<u32, String> {
        let id = self.next_id;
        self.insert(
            mesh,
            SurfaceCurve {
                id,
                face,
                points,
                closed,
                color,
                width,
            },
        )?;
        Ok(id)
    }

    /// Add one curve with a fixed id and the default colour and width, for
    /// loading older saved documents.
    pub fn add_with_id(
        &mut self,
        mesh: &Mesh,
        id: u32,
        face: FaceId,
        points: [[f32; 2]; 4],
        closed: bool,
    ) -> Result<(), String> {
        self.insert(
            mesh,
            SurfaceCurve {
                id,
                face,
                points,
                closed,
                color: DEFAULT_SURFACE_CURVE_COLOR,
                width: DEFAULT_SURFACE_CURVE_WIDTH,
            },
        )
    }

    /// Add one fully described curve with its fixed id, for loading saved
    /// documents.
    pub fn add_saved(&mut self, mesh: &Mesh, curve: SurfaceCurve) -> Result<(), String> {
        self.insert(mesh, curve)
    }

    fn insert(&mut self, mesh: &Mesh, curve: SurfaceCurve) -> Result<(), String> {
        if curve.id == 0 {
            return Err("surface curve id must be positive".into());
        }
        if self.curves.iter().any(|item| item.id == curve.id) {
            return Err(format!("duplicate surface curve id: {}", curve.id));
        }
        validate_curve(mesh, &curve)?;
        self.next_id = self.next_id.max(curve.id.saturating_add(1));
        self.curves.push(curve);
        Ok(())
    }

    /// Change one curve's own colour and/or width after validating it.
    pub fn set_style(
        &mut self,
        mesh: &Mesh,
        id: u32,
        color: Option<[u8; 3]>,
        width: Option<f32>,
    ) -> Result<(), String> {
        let Some(index) = self.curves.iter().position(|curve| curve.id == id) else {
            return Err(format!("unknown surface curve id: {id}"));
        };
        let mut curve = self.curves[index].clone();
        if let Some(color) = color {
            curve.color = color;
        }
        if let Some(width) = width {
            curve.width = width;
        }
        validate_curve(mesh, &curve)?;
        self.curves[index] = curve;
        Ok(())
    }

    /// Remove one curve by id.
    pub fn remove(&mut self, id: u32) -> Result<(), String> {
        let Some(index) = self.curves.iter().position(|curve| curve.id == id) else {
            return Err(format!("unknown surface curve id: {id}"));
        };
        self.curves.remove(index);
        Ok(())
    }

    /// Remove every curve, keeping the next id counter.
    pub fn clear(&mut self) {
        self.curves.clear();
    }

    /// Validate every curve against the current mesh.
    pub fn validate(&self, mesh: &Mesh) -> Result<(), String> {
        for curve in &self.curves {
            validate_curve(mesh, curve)?;
        }
        Ok(())
    }
}

/// How every surface curve draws at one time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceCurveStyle {
    pub visible: bool,
    pub opacity: f32,
    pub color: [u8; 3],
    pub width: f32,
}

impl Default for SurfaceCurveStyle {
    fn default() -> Self {
        Self {
            visible: true,
            opacity: 1.0,
            color: DEFAULT_SURFACE_CURVE_COLOR,
            width: DEFAULT_SURFACE_CURVE_WIDTH,
        }
    }
}

/// One surface-curve style key at a time in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceCurveKey {
    pub time: f32,
    pub visible: bool,
    pub opacity: f32,
    pub color: [u8; 3],
    pub width: f32,
}

impl SurfaceCurveKey {
    pub fn style(&self) -> SurfaceCurveStyle {
        SurfaceCurveStyle {
            visible: self.visible,
            opacity: self.opacity,
            color: self.color,
            width: self.width,
        }
    }
}

/// A document-wide animated style track shared by every surface curve. Width,
/// opacity and colour interpolate linearly between keys; visibility is
/// discrete and holds from each key until the next. Before the first key the
/// first key's style holds, and with no keys the default style is used.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SurfaceCurveTrack {
    keys: Vec<SurfaceCurveKey>,
}

impl SurfaceCurveTrack {
    pub fn keys(&self) -> &[SurfaceCurveKey] {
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

    /// Style sampled at `time`. A non-finite time samples at zero.
    pub fn style_at(&self, time: f32) -> SurfaceCurveStyle {
        let Some(first) = self.keys.first() else {
            return SurfaceCurveStyle::default();
        };
        let time = if time.is_finite() { time } else { 0.0 };
        if time <= first.time {
            return first.style();
        }
        let Some(last) = self.keys.last() else {
            return first.style();
        };
        if time >= last.time {
            return last.style();
        }
        let mut visible = first.visible;
        for key in &self.keys {
            if key.time <= time + 1e-6 {
                visible = key.visible;
            } else {
                break;
            }
        }
        for pair in self.keys.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if time <= b.time {
                let span = b.time - a.time;
                let t = if span <= 1e-6 {
                    1.0
                } else {
                    ((time - a.time) / span).clamp(0.0, 1.0)
                };
                let color = [0, 1, 2].map(|channel| {
                    (a.color[channel] as f32
                        + (b.color[channel] as f32 - a.color[channel] as f32) * t)
                        .round()
                        .clamp(0.0, 255.0) as u8
                });
                return SurfaceCurveStyle {
                    visible,
                    opacity: a.opacity + (b.opacity - a.opacity) * t,
                    color,
                    width: a.width + (b.width - a.width) * t,
                };
            }
        }
        last.style()
    }

    /// Index of the key nearest `time` when it lies within `window` seconds.
    fn nearest_index(&self, time: f32, window: f32) -> Option<usize> {
        let (index, _) = self
            .keys
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| (a.time - time).abs().total_cmp(&(b.time - time).abs()))?;
        ((self.keys[index].time - time).abs() <= window).then_some(index)
    }

    /// Replace a key within 0.0001 s of the new key's time, else insert in
    /// time order.
    fn insert_or_replace(&mut self, key: SurfaceCurveKey) {
        if let Some(existing) = self
            .keys
            .iter_mut()
            .find(|existing| (existing.time - key.time).abs() < SURFACE_CURVE_KEY_TIME_EPSILON)
        {
            *existing = key;
        } else {
            self.keys.push(key);
            self.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
    }

    /// Add or replace the style key at `time`. A key within 0.0001 s of
    /// `time` is replaced; otherwise keys stay in time order.
    pub fn set_key(&mut self, time: f32, style: SurfaceCurveStyle) -> Result<(), String> {
        validate_surface_curve_style(time, style)?;
        self.insert_or_replace(SurfaceCurveKey {
            time,
            visible: style.visible,
            opacity: style.opacity,
            color: style.color,
            width: style.width,
        });
        Ok(())
    }

    /// Remove the key nearest `time` when it is within 0.05 s.
    pub fn remove_key(&mut self, time: f32) -> bool {
        let Some(index) = self.nearest_index(time, 0.05) else {
            return false;
        };
        self.keys.remove(index);
        true
    }

    /// Move the key nearest `from` to `to`, keeping its style. A key within
    /// 0.0001 s of `to` is replaced. Returns an error when no key sits within
    /// 0.05 s of `from` or a time is invalid.
    pub fn move_key(&mut self, from: f32, to: f32) -> Result<(), String> {
        if !from.is_finite() || !to.is_finite() {
            return Err("surface curve key time must be a finite number".into());
        }
        if !(0.0..=MAX_SURFACE_CURVE_TIME).contains(&from)
            || !(0.0..=MAX_SURFACE_CURVE_TIME).contains(&to)
        {
            return Err("surface curve key time must be between 0 and 600 s".into());
        }
        let Some(index) = self.nearest_index(from, 0.05) else {
            return Err(format!("no surface curve key within 0.05 s of {from} s"));
        };
        let mut moved = self.keys.remove(index);
        moved.time = to;
        self.insert_or_replace(moved);
        Ok(())
    }

    pub fn clear(&mut self) {
        self.keys.clear();
    }

    pub fn validate(&self) -> Result<(), String> {
        for key in &self.keys {
            validate_surface_curve_style(key.time, key.style())?;
        }
        for pair in self.keys.windows(2) {
            if pair[1].time - pair[0].time <= SURFACE_CURVE_KEY_TIME_EPSILON {
                return Err("surface curve key times must be at least 0.0001 s apart".into());
            }
        }
        Ok(())
    }
}

fn validate_surface_curve_style(time: f32, style: SurfaceCurveStyle) -> Result<(), String> {
    if !time.is_finite() {
        return Err("surface curve key time must be a finite number".into());
    }
    if !(0.0..=MAX_SURFACE_CURVE_TIME).contains(&time) {
        return Err("surface curve key time must be between 0 and 600 s".into());
    }
    if !style.opacity.is_finite() || !(0.0..=1.0).contains(&style.opacity) {
        return Err("surface curve opacity must be between 0 and 1".into());
    }
    if !style.width.is_finite() || !(0.0..=MAX_SURFACE_CURVE_WIDTH).contains(&style.width) {
        return Err("surface curve width must be between 0 and 1024 px".into());
    }
    Ok(())
}

/// Check that one curve lies on a live face, has a real shape and has a valid
/// line width.
pub fn validate_curve(mesh: &Mesh, curve: &SurfaceCurve) -> Result<(), String> {
    if !curve.width.is_finite() || !(0.0..=MAX_SURFACE_CURVE_WIDTH).contains(&curve.width) {
        return Err("surface curve width must be between 0 and 1024 px".into());
    }
    let frame = FaceFrame::of(mesh, curve.face)
        .ok_or_else(|| "the curve face does not exist or has no plane".to_string())?;
    for point in &curve.points {
        if !point[0].is_finite() || !point[1].is_finite() {
            return Err("curve points must be finite numbers".into());
        }
    }
    let samples = curve.sample_local(VALIDATION_SEGMENTS);
    if samples
        .windows(2)
        .all(|pair| pair[0].distance(pair[1]) <= 1e-6)
    {
        return Err("the curve has no length".into());
    }
    let corners: Vec<Vec2> = mesh
        .face_positions(curve.face)
        .into_iter()
        .map(|point| frame.to_local(point))
        .collect();
    if samples
        .iter()
        .any(|point| !point_in_polygon(*point, &corners))
    {
        return Err("the curve must stay on one face".into());
    }
    if curve.closed {
        let start = Vec2::from_array(curve.points[0]);
        let end = Vec2::from_array(curve.points[3]);
        for step in 0..=VALIDATION_SEGMENTS {
            let t = step as f32 / VALIDATION_SEGMENTS as f32;
            let point = end.lerp(start, t);
            if !point_in_polygon(point, &corners) {
                return Err("the curve must stay on one face".into());
            }
        }
    }
    Ok(())
}

/// `true` when a 2D point is inside or on the edge of a polygon.
fn point_in_polygon(point: Vec2, polygon: &[Vec2]) -> bool {
    let mut inside = false;
    let n = polygon.len();
    for i in 0..n {
        let a = polygon[i];
        let b = polygon[(i + 1) % n];
        if point_segment_distance_sq(point, a, b) <= 1e-10 {
            return true;
        }
        if (a.y > point.y) != (b.y > point.y) {
            let x = a.x + (point.y - a.y) * (b.x - a.x) / (b.y - a.y);
            if point.x < x {
                inside = !inside;
            }
        }
    }
    inside
}

fn point_segment_distance_sq(point: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_squared();
    if len_sq <= 1e-12 {
        return point.distance_squared(a);
    }
    let t = ((point - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    point.distance_squared(a + ab * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::primitives;

    fn cube() -> Mesh {
        primitives::by_name("cube", 1.0).expect("cube")
    }

    fn top_points() -> [[f32; 2]; 4] {
        [[-0.3, 0.0], [-0.1, 0.35], [0.1, -0.35], [0.3, 0.0]]
    }

    #[test]
    fn a_face_frame_maps_points_to_and_from_world_space() {
        let mesh = cube();
        let face = FaceId::new(4);
        let frame = FaceFrame::of(&mesh, face).expect("frame");
        let local = Vec2::new(0.12, -0.08);
        let back = frame.to_local(frame.to_world(local));
        assert!(back.distance(local) < 1e-5, "{back:?}");
        assert!((frame.to_world(local).y - 0.5).abs() < 1e-5);
    }

    #[test]
    fn curves_add_sample_and_remove_on_one_face() {
        let mesh = cube();
        let mut curves = SurfaceCurves::new();
        let id = curves
            .add(&mesh, FaceId::new(4), top_points(), false)
            .expect("add");
        assert_eq!(curves.len(), 1);
        let curve = curves.get(id).expect("curve");
        let frame = FaceFrame::of(&mesh, curve.face).expect("frame");
        let samples = curve.world_samples(frame, 24);
        assert_eq!(samples.len(), 25);
        assert!(samples.iter().all(|p| (p.y - 0.5).abs() < 1e-5));
        assert!(samples[0].x < -0.29);
        assert!(samples[24].x > 0.29);
        curves.remove(id).expect("remove");
        assert!(curves.is_empty());
        assert!(curves.remove(id).is_err());
    }

    #[test]
    fn a_curve_must_stay_on_its_face_and_have_length() {
        let mesh = cube();
        let mut curves = SurfaceCurves::new();
        let outside = [[0.0, 0.0], [1.2, 0.2], [1.2, -0.2], [0.0, 0.0]];
        let error = curves
            .add(&mesh, FaceId::new(4), outside, false)
            .expect_err("outside");
        assert!(error.contains("one face"), "{error}");
        let flat = [[0.0, 0.0]; 4];
        let error = curves
            .add(&mesh, FaceId::new(4), flat, false)
            .expect_err("no length");
        assert!(error.contains("no length"), "{error}");
        assert!(curves.is_empty());
    }

    #[test]
    fn curves_carry_their_own_color_and_width() {
        let mesh = cube();
        let mut curves = SurfaceCurves::new();
        let first = curves
            .add(&mesh, FaceId::new(4), top_points(), false)
            .expect("add default curve");
        let default = curves.get(first).expect("curve");
        assert_eq!(default.color, DEFAULT_SURFACE_CURVE_COLOR);
        assert_eq!(default.width, 4.0);
        let second = curves
            .add_with_style(
                &mesh,
                FaceId::new(4),
                top_points(),
                false,
                [12, 34, 56],
                10.0,
            )
            .expect("add styled curve");
        curves
            .set_style(&mesh, first, Some([1, 2, 3]), Some(7.5))
            .expect("set style");
        assert_eq!(curves.get(first).expect("first").color, [1, 2, 3]);
        assert_eq!(curves.get(first).expect("first").width, 7.5);
        assert_eq!(curves.get(second).expect("second").color, [12, 34, 56]);
        assert_eq!(curves.get(second).expect("second").width, 10.0);
        curves
            .set_style(&mesh, second, None, Some(2.0))
            .expect("change width only");
        assert_eq!(curves.get(second).expect("second").color, [12, 34, 56]);
        assert_eq!(curves.get(second).expect("second").width, 2.0);
        for width in [-1.0, 1024.1, f32::NAN, f32::INFINITY] {
            let error = curves
                .set_style(&mesh, first, None, Some(width))
                .expect_err("bad width");
            assert!(error.contains("width"), "{error}");
        }
        assert!(curves.set_style(&mesh, 99, None, Some(1.0)).is_err());
        let error = curves
            .add_with_style(
                &mesh,
                FaceId::new(4),
                top_points(),
                false,
                [0, 0, 0],
                2000.0,
            )
            .expect_err("bad added width");
        assert!(error.contains("width"), "{error}");
    }

    #[test]
    fn curve_style_keys_interpolate_and_step_visibility() {
        let mut track = SurfaceCurveTrack::default();
        assert_eq!(track.style_at(1.0), SurfaceCurveStyle::default());
        track
            .set_key(
                0.0,
                SurfaceCurveStyle {
                    visible: false,
                    opacity: 1.0,
                    color: [0, 100, 200],
                    width: 0.0,
                },
            )
            .expect("hidden key");
        track
            .set_key(
                2.0,
                SurfaceCurveStyle {
                    visible: true,
                    opacity: 0.0,
                    color: [200, 100, 0],
                    width: 10.0,
                },
            )
            .expect("visible key");
        let before = track.style_at(1.0);
        assert!(!before.visible);
        assert_eq!(before.color, [100, 100, 100]);
        assert!((before.width - 5.0).abs() < 1e-6);
        assert!((before.opacity - 0.5).abs() < 1e-6);
        assert!(
            !track.style_at(1.999).visible,
            "visibility holds until the key"
        );
        assert!(track.style_at(2.0).visible);
        assert_eq!(track.style_at(3.0).opacity, 0.0);
        assert_eq!(track.end_time(), 2.0);
        assert_eq!(track.key_count(), 2);
    }

    #[test]
    fn curve_style_keys_replace_remove_and_validate() {
        let mut track = SurfaceCurveTrack::default();
        let style = SurfaceCurveStyle::default();
        track.set_key(1.0, style).expect("key");
        track.set_key(1.00005, style).expect("replace near key");
        assert_eq!(track.key_count(), 1);
        assert!(track.remove_key(1.04));
        assert!(!track.remove_key(1.0), "already removed");
        assert!(track.is_empty());
        assert!(track.set_key(f32::NAN, style).is_err());
        assert!(track.set_key(-1.0, style).is_err());
        assert!(
            track
                .set_key(
                    0.0,
                    SurfaceCurveStyle {
                        opacity: 1.5,
                        ..style
                    }
                )
                .is_err()
        );
        assert!(
            track
                .set_key(
                    0.0,
                    SurfaceCurveStyle {
                        width: -1.0,
                        ..style
                    }
                )
                .is_err()
        );
    }

    #[test]
    fn curve_style_keys_move_retimes_and_replaces_target() {
        let mut track = SurfaceCurveTrack::default();
        let hidden = SurfaceCurveStyle {
            visible: false,
            opacity: 0.25,
            color: [10, 20, 30],
            width: 2.0,
        };
        let shown = SurfaceCurveStyle {
            visible: true,
            opacity: 1.0,
            color: [200, 100, 50],
            width: 12.0,
        };
        track.set_key(0.0, hidden).expect("first key");
        track.set_key(1.0, shown).expect("middle key");
        track.set_key(2.0, hidden).expect("last key");
        track.move_key(1.03, 1.5).expect("move middle");
        assert_eq!(track.key_count(), 3);
        assert_eq!(track.keys()[1].time, 1.5);
        assert_eq!(track.keys()[1].style(), shown);
        track.move_key(2.0, 1.5).expect("replace target");
        assert_eq!(track.key_count(), 2);
        assert_eq!(track.keys()[1].time, 1.5);
        assert_eq!(track.keys()[1].style(), hidden);
        assert!(track.move_key(0.7, 0.8).unwrap_err().contains("0.05 s"));
        for (from, to) in [
            (f32::NAN, 1.0),
            (0.0, f32::INFINITY),
            (-1.0, 0.5),
            (0.0, 600.1),
        ] {
            assert!(
                track.move_key(from, to).is_err(),
                "bad times {from} -> {to}"
            );
        }
    }

    #[test]
    fn moving_the_mesh_carries_its_curves() {
        let mut mesh = cube();
        let mut curves = SurfaceCurves::new();
        let id = curves
            .add(&mesh, FaceId::new(4), top_points(), false)
            .expect("add");
        let frame = FaceFrame::of(&mesh, FaceId::new(4)).expect("frame");
        let before = curves.get(id).expect("curve").world_samples(frame, 24)[12];
        let verts: std::collections::BTreeSet<_> = (0..mesh.vert_count())
            .map(|index| crate::mesh::VertId::new(index as u32))
            .collect();
        mesh.transform_verts(&verts, Vec3::ZERO, Vec3::new(1.0, 2.0, 3.0), 2.0);
        let frame = FaceFrame::of(&mesh, FaceId::new(4)).expect("frame");
        let after = curves.get(id).expect("curve").world_samples(frame, 24)[12];
        assert!((after - (before * 2.0 + Vec3::new(1.0, 2.0, 3.0))).length() < 1e-5);
    }
}
