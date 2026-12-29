//! Gizmo maths: which handle is under the pointer, and how far a drag moves it.
//!
//! Drawing lives in `main.rs`. This file holds no UI state, so the picking and
//! drag rules can be tested without a window.

use egui::{Pos2, Rect};
use glam::{Vec2 as GVec2, Vec3};
use simp_render::OrbitCamera;

/// Length of an axis handle as a share of the camera distance, so the gizmo keeps
/// the same size on screen at every zoom.
pub const HANDLE_SCREEN: f32 = 0.12;

/// Which part of the gizmo the pointer grabbed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    X,
    Y,
    Z,
    /// The centre square: uniform size.
    Uniform,
}

impl Handle {
    /// World direction of an axis handle. The centre has none.
    pub fn axis(self) -> Vec3 {
        match self {
            Handle::X => Vec3::X,
            Handle::Y => Vec3::Y,
            Handle::Z => Vec3::Z,
            Handle::Uniform => Vec3::ZERO,
        }
    }

    pub fn color(self) -> egui::Color32 {
        match self {
            Handle::X => egui::Color32::from_rgb(232, 92, 92),
            Handle::Y => egui::Color32::from_rgb(120, 210, 120),
            Handle::Z => egui::Color32::from_rgb(110, 150, 240),
            Handle::Uniform => egui::Color32::from_rgb(240, 240, 240),
        }
    }
}

/// Turn a point in the viewport rectangle into normalised device coordinates.
pub fn ndc_of(rect: Rect, pos: Pos2) -> GVec2 {
    GVec2::new(
        2.0 * (pos.x - rect.left()) / rect.width().max(1.0) - 1.0,
        1.0 - 2.0 * (pos.y - rect.top()) / rect.height().max(1.0),
    )
}

/// Where a world point lands in the viewport, or `None` when it is behind.
pub fn screen_of(camera: &OrbitCamera, rect: Rect, point: Vec3) -> Option<Pos2> {
    let aspect = rect.width() / rect.height().max(1.0);
    let ndc = camera.project(point, aspect)?;
    Some(Pos2::new(
        rect.left() + (ndc.x + 1.0) * 0.5 * rect.width(),
        rect.top() + (1.0 - ndc.y) * 0.5 * rect.height(),
    ))
}

/// Handle length in metres for the current camera distance.
pub fn handle_length(camera: &OrbitCamera) -> f32 {
    (camera.distance * HANDLE_SCREEN).max(1e-3)
}

/// Pixels from a point to a screen-space segment.
pub fn segment_distance(point: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_sq();
    if len2 < 1e-6 {
        return point.distance(a);
    }
    let t = ((point - a).dot(ab) / len2).clamp(0.0, 1.0);
    point.distance(a + ab * t)
}

/// The Size handle nearest the pointer: the centre square for uniform size, or
/// an axis line for size along one axis.
pub fn size_handle_at(
    camera: &OrbitCamera,
    rect: Rect,
    centre: Vec3,
    pointer: Pos2,
    reach: f32,
) -> Option<Handle> {
    handle_at(camera, rect, centre, pointer, reach, true)
}

/// The Move handle nearest the pointer: an axis arrow only. The centre square
/// is not a Move handle, so a press at the centre can select instead of resize.
pub fn move_handle_at(
    camera: &OrbitCamera,
    rect: Rect,
    centre: Vec3,
    pointer: Pos2,
    reach: f32,
) -> Option<Handle> {
    handle_at(camera, rect, centre, pointer, reach, false)
}

/// The handle nearest the pointer. `uniform` enables the centre square.
fn handle_at(
    camera: &OrbitCamera,
    rect: Rect,
    centre: Vec3,
    pointer: Pos2,
    reach: f32,
    uniform: bool,
) -> Option<Handle> {
    let origin = screen_of(camera, rect, centre)?;
    if pointer.distance(origin) <= reach * 0.8 {
        return uniform.then_some(Handle::Uniform);
    }
    axis_handle_at(camera, rect, centre, origin, pointer, reach)
}

/// The axis handle nearest the pointer, when one is within `reach` pixels.
fn axis_handle_at(
    camera: &OrbitCamera,
    rect: Rect,
    centre: Vec3,
    origin: Pos2,
    pointer: Pos2,
    reach: f32,
) -> Option<Handle> {
    let length = handle_length(camera);
    let mut best: Option<(f32, Handle)> = None;
    for handle in [Handle::X, Handle::Y, Handle::Z] {
        let Some(tip) = screen_of(camera, rect, centre + handle.axis() * length) else {
            continue;
        };
        let distance = segment_distance(pointer, origin, tip);
        if distance <= reach && best.is_none_or(|(best, _)| distance < best) {
            best = Some((distance, handle));
        }
    }
    best.map(|(_, handle)| handle)
}

/// World movement along a handle axis for a pointer drag from `from` to `to`.
///
/// The axis is measured in screen space, so the drag follows the pointer even
/// when the axis is seen at a steep angle. An axis that points almost straight
/// at the camera has no usable screen length, so the drag does nothing.
pub fn axis_drag(
    camera: &OrbitCamera,
    rect: Rect,
    centre: Vec3,
    handle: Handle,
    from: Pos2,
    to: Pos2,
) -> Vec3 {
    axis_drag_along(camera, rect, centre, handle.axis(), from, to)
}

/// World movement along any axis for a pointer drag from `from` to `to`.
///
/// The axis is measured in screen space, so the drag follows the pointer even
/// when the axis is seen at a steep angle. An axis that points almost straight
/// at the camera has no usable screen length, so the drag does nothing.
pub fn axis_drag_along(
    camera: &OrbitCamera,
    rect: Rect,
    centre: Vec3,
    axis: Vec3,
    from: Pos2,
    to: Pos2,
) -> Vec3 {
    if axis == Vec3::ZERO {
        return Vec3::ZERO;
    }
    let (Some(origin), Some(tip)) = (
        screen_of(camera, rect, centre),
        screen_of(camera, rect, centre + axis * handle_length(camera)),
    ) else {
        return Vec3::ZERO;
    };
    let dir = tip - origin;
    let len2 = dir.length_sq();
    if len2 < 1.0 {
        return Vec3::ZERO;
    }
    let start = (from - origin).dot(dir) / len2;
    let end = (to - origin).dot(dir) / len2;
    axis * ((end - start) * handle_length(camera))
}

/// Points on a rotation ring when it is drawn and picked.
pub const ROTATE_SEGMENTS: usize = 64;

/// A point on the rotation ring for `axis`, `radius` from `centre` at `angle`
/// radians. The basis is right-handed about `axis`, so a positive angle is a
/// positive rotation about the axis.
pub fn ring_point(centre: Vec3, axis: Vec3, radius: f32, angle: f32) -> Vec3 {
    let (u, v) = ring_basis(axis);
    centre + (u * angle.cos() + v * angle.sin()) * radius
}

/// Two perpendicular unit vectors `(u, v)` with `u × v` along `axis`.
fn ring_basis(axis: Vec3) -> (Vec3, Vec3) {
    let axis = axis.normalize_or_zero();
    if axis.x.abs() >= axis.y.abs() && axis.x.abs() >= axis.z.abs() {
        (Vec3::Y, Vec3::Z)
    } else if axis.y.abs() >= axis.z.abs() {
        (Vec3::Z, Vec3::X)
    } else {
        (Vec3::X, Vec3::Y)
    }
}

/// The rotation ring nearest the pointer: X, Y or Z within `reach` pixels.
pub fn rotate_handle_at(
    camera: &OrbitCamera,
    rect: Rect,
    centre: Vec3,
    pointer: Pos2,
    reach: f32,
) -> Option<Handle> {
    screen_of(camera, rect, centre)?;
    let radius = handle_length(camera);
    let mut best: Option<(f32, Handle)> = None;
    for axis in [Handle::X, Handle::Y, Handle::Z] {
        let mut previous: Option<Pos2> = None;
        for step in 0..=ROTATE_SEGMENTS {
            let angle = step as f32 * std::f32::consts::TAU / ROTATE_SEGMENTS as f32;
            let point = screen_of(camera, rect, ring_point(centre, axis.axis(), radius, angle));
            if let (Some(a), Some(b)) = (previous, point) {
                let distance = segment_distance(pointer, a, b);
                if distance <= reach && best.is_none_or(|(best, _)| distance < best) {
                    best = Some((distance, axis));
                }
            }
            previous = point;
        }
    }
    best.map(|(_, handle)| handle)
}

/// Signed rotation in radians for a drag of a rotation ring, from `from` to
/// `to`. The pointer ray meets the ring plane at the handle, so the angle is
/// exact in world space. When the ring is seen almost edge-on, a screen-space
/// angle about the centre is the fallback.
pub fn rotate_drag(
    camera: &OrbitCamera,
    rect: Rect,
    centre: Vec3,
    handle: Handle,
    from: Pos2,
    to: Pos2,
) -> f32 {
    if handle == Handle::Uniform {
        return 0.0;
    }
    let axis = handle.axis();
    let angle_at = |pointer: Pos2| plane_angle(camera, rect, centre, axis, pointer);
    match (angle_at(from), angle_at(to)) {
        (Some(a), Some(b)) => normalize_angle(b - a),
        _ => {
            let Some(origin) = screen_of(camera, rect, centre) else {
                return 0.0;
            };
            let start = from - origin;
            let end = to - origin;
            if start.length_sq() < 1e-4 || end.length_sq() < 1e-4 {
                return 0.0;
            }
            let screen_angle = (start.x * end.y - start.y * end.x).atan2(start.dot(end));
            let facing = axis.dot(camera.eye() - centre);
            -screen_angle * if facing >= 0.0 { 1.0 } else { -1.0 }
        }
    }
}

/// Angle of the pointer on the plane through `centre` with normal `axis`.
fn plane_angle(
    camera: &OrbitCamera,
    rect: Rect,
    centre: Vec3,
    axis: Vec3,
    pointer: Pos2,
) -> Option<f32> {
    let aspect = rect.width() / rect.height().max(1.0);
    let (origin, direction) = camera.ray(ndc_of(rect, pointer), aspect);
    let denom = direction.dot(axis);
    if denom.abs() < 0.05 {
        return None;
    }
    let t = (centre - origin).dot(axis) / denom;
    let hit = origin + direction * t;
    let relative = hit - centre;
    let (u, v) = ring_basis(axis);
    Some(relative.dot(v).atan2(relative.dot(u)))
}

fn normalize_angle(angle: f32) -> f32 {
    let tau = std::f32::consts::TAU;
    angle - (angle / tau).round() * tau
}

/// Pixels of uniform Size drag that double or halve the selection.
const SCALE_DRAG_PIXELS: f32 = 48.0;

/// Scale factor for a drag of the Size centre square.
///
/// Outward motion grows the selection and inward radial motion shrinks it. A
/// press near the exact centre has no radial direction, so a drag in any
/// direction grows. `SCALE_DRAG_PIXELS` of drag doubles or halves the size.
pub fn scale_drag(camera: &OrbitCamera, rect: Rect, centre: Vec3, from: Pos2, to: Pos2) -> f32 {
    let Some(origin) = screen_of(camera, rect, centre) else {
        return 1.0;
    };
    let start = from - origin;
    let radius = start.length();
    let along = if radius < 2.0 {
        // A press at the centre has no radial direction: any drag grows.
        (to - from).length()
    } else {
        // Signed radial motion along the press direction. Crossing the centre
        // gives a negative value, so the selection keeps shrinking.
        let dir = start / radius;
        (to - origin).dot(dir) - radius
    };
    (1.0 + along / SCALE_DRAG_PIXELS).clamp(0.02, 50.0)
}

/// Scale factor for a drag of an axis handle: one handle length out doubles the
/// size along that axis, one handle length in halves it. A handle seen edge-on
/// does not change the size. The factor stays positive.
pub fn axis_scale_drag(
    camera: &OrbitCamera,
    rect: Rect,
    centre: Vec3,
    handle: Handle,
    from: Pos2,
    to: Pos2,
) -> f32 {
    if handle == Handle::Uniform {
        return 1.0;
    }
    let length = handle_length(camera);
    let delta = axis_drag(camera, rect, centre, handle, from, to);
    let along = delta.dot(handle.axis()) / length;
    (1.0 + along).clamp(0.02, 50.0)
}

/// Round a vector to a grid step, for snapping a drag to whole centimetres.
pub fn snap_vector(value: Vec3, step: f32) -> Vec3 {
    if step <= 0.0 {
        return value;
    }
    (value / step).round() * step
}

/// Screen-space distance used for clicks on handles and elements.
pub const REACH: f32 = 9.0;

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Vec2 as EVec2;

    fn rect() -> Rect {
        Rect::from_min_size(Pos2::new(0.0, 0.0), EVec2::new(800.0, 600.0))
    }

    fn camera() -> OrbitCamera {
        OrbitCamera::default()
    }

    #[test]
    fn the_centre_square_is_grabbed_at_the_gizmo_centre() {
        let c = camera();
        let centre = Vec3::ZERO;
        let at = screen_of(&c, rect(), centre).expect("in front");
        assert_eq!(
            size_handle_at(&c, rect(), centre, at, REACH),
            Some(Handle::Uniform)
        );
    }

    #[test]
    fn the_move_tool_has_no_centre_handle() {
        let c = camera();
        let centre = Vec3::ZERO;
        let at = screen_of(&c, rect(), centre).expect("in front");
        assert_eq!(move_handle_at(&c, rect(), centre, at, REACH), None);
        let tip =
            screen_of(&c, rect(), centre + Vec3::X * handle_length(&c) * 0.8).expect("in front");
        assert_eq!(
            move_handle_at(&c, rect(), centre, tip, REACH),
            Some(Handle::X)
        );
    }

    #[test]
    fn an_axis_handle_is_grabbed_near_its_tip() {
        let c = camera();
        let centre = Vec3::ZERO;
        let length = handle_length(&c);
        for handle in [Handle::X, Handle::Y, Handle::Z] {
            let tip =
                screen_of(&c, rect(), centre + handle.axis() * length * 0.8).expect("in front");
            assert_eq!(
                size_handle_at(&c, rect(), centre, tip, REACH),
                Some(handle),
                "{handle:?}"
            );
            assert_eq!(
                move_handle_at(&c, rect(), centre, tip, REACH),
                Some(handle),
                "{handle:?}"
            );
        }
        let far = Pos2::new(790.0, 590.0);
        assert_eq!(
            size_handle_at(&c, rect(), centre, far, REACH),
            None,
            "empty space"
        );
        assert_eq!(
            move_handle_at(&c, rect(), centre, far, REACH),
            None,
            "empty space"
        );
    }

    #[test]
    fn dragging_an_axis_by_its_screen_length_moves_one_handle_length() {
        let c = camera();
        let centre = Vec3::ZERO;
        let length = handle_length(&c);
        let origin = screen_of(&c, rect(), centre).expect("in front");
        let tip = screen_of(&c, rect(), centre + Vec3::X * length).expect("in front");
        let delta = axis_drag(&c, rect(), centre, Handle::X, origin, tip);
        assert!((delta - Vec3::X * length).length() < 1e-3, "{delta:?}");
        assert_eq!(delta.y, 0.0);
        assert_eq!(delta.z, 0.0);
    }

    #[test]
    fn a_scale_drag_grows_outward_and_shrinks_inward() {
        let c = camera();
        let origin = screen_of(&c, rect(), Vec3::ZERO).expect("in front");
        let from = origin + EVec2::new(6.0, 0.0);
        let out = origin + EVec2::new(6.0 + SCALE_DRAG_PIXELS, 0.0);
        let factor = scale_drag(&c, rect(), Vec3::ZERO, from, out);
        assert!((factor - 2.0).abs() < 1e-3, "{factor}");
        let inward = origin - EVec2::new(18.0, 0.0);
        let factor = scale_drag(&c, rect(), Vec3::ZERO, from, inward);
        assert!((factor - 0.5).abs() < 1e-3, "{factor}");
        let guard = scale_drag(&c, rect(), Vec3::ZERO, origin, origin);
        assert!((guard - 1.0).abs() < 1e-6, "{guard}");
    }

    #[test]
    fn a_small_outward_drag_from_the_centre_grows() {
        let c = camera();
        let origin = screen_of(&c, rect(), Vec3::ZERO).expect("in front");
        for step in [EVec2::new(4.0, 0.0), EVec2::new(0.0, 3.0)] {
            let factor = scale_drag(&c, rect(), Vec3::ZERO, origin, origin + step);
            assert!(factor > 1.0, "outward {step:?} shrank to {factor}");
            let expected = 1.0 + step.length() / SCALE_DRAG_PIXELS;
            assert!((factor - expected).abs() < 1e-4, "{factor} != {expected}");
        }
        let doubled = origin + EVec2::new(SCALE_DRAG_PIXELS, 0.0);
        let factor = scale_drag(&c, rect(), Vec3::ZERO, origin, doubled);
        assert!((factor - 2.0).abs() < 1e-3, "{factor}");
    }

    #[test]
    fn a_centre_drag_can_shrink_the_selection() {
        let c = camera();
        let origin = screen_of(&c, rect(), Vec3::ZERO).expect("in front");
        let from = origin + EVec2::new(6.0, 0.0);
        let across = origin - EVec2::new(18.0, 0.0);
        let factor = scale_drag(&c, rect(), Vec3::ZERO, from, across);
        assert!((factor - 0.5).abs() < 1e-3, "{factor}");
    }

    #[test]
    fn an_axis_scale_drag_doubles_or_halves_along_that_axis() {
        let c = camera();
        let centre = Vec3::ZERO;
        let length = handle_length(&c);
        let origin = screen_of(&c, rect(), centre).expect("in front");
        let tip = screen_of(&c, rect(), centre + Vec3::X * length).expect("in front");
        let grab = origin + (tip - origin) * 0.5;
        let out = axis_scale_drag(&c, rect(), centre, Handle::X, grab, grab + (tip - origin));
        assert!((out - 2.0).abs() < 1e-3, "{out}");
        let inward = axis_scale_drag(&c, rect(), centre, Handle::X, grab, origin);
        assert!((inward - 0.5).abs() < 1e-3, "{inward}");
        let uniform = axis_scale_drag(&c, rect(), centre, Handle::Uniform, grab, grab);
        assert!((uniform - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_rotation_ring_is_grabbed_on_its_ring() {
        let c = camera();
        let centre = Vec3::ZERO;
        let radius = handle_length(&c);
        for handle in [Handle::X, Handle::Y, Handle::Z] {
            let at = screen_of(&c, rect(), ring_point(centre, handle.axis(), radius, 0.9))
                .expect("in front");
            assert_eq!(
                rotate_handle_at(&c, rect(), centre, at, REACH),
                Some(handle),
                "{handle:?}"
            );
        }
        assert_eq!(
            rotate_handle_at(&c, rect(), centre, Pos2::new(5.0, 5.0), REACH),
            None,
            "empty space"
        );
    }

    #[test]
    fn a_rotation_drag_follows_the_world_angle_on_the_ring_plane() {
        let c = camera();
        let centre = Vec3::ZERO;
        let radius = handle_length(&c);
        for handle in [Handle::X, Handle::Y, Handle::Z] {
            let from = screen_of(&c, rect(), ring_point(centre, handle.axis(), radius, 0.4))
                .expect("in front");
            let to = screen_of(&c, rect(), ring_point(centre, handle.axis(), radius, 1.1))
                .expect("in front");
            let angle = rotate_drag(&c, rect(), centre, handle, from, to);
            assert!(
                (angle - 0.7).abs() < 0.02,
                "{handle:?}: {angle} should be 0.7"
            );
            let back = rotate_drag(&c, rect(), centre, handle, to, from);
            assert!(
                (back + 0.7).abs() < 0.02,
                "{handle:?}: {back} should be -0.7"
            );
        }
    }

    #[test]
    fn snapping_rounds_to_the_step() {
        assert_eq!(
            snap_vector(Vec3::new(0.127, -0.02, 0.0), 0.05),
            Vec3::new(0.15, 0.0, 0.0)
        );
        assert_eq!(
            snap_vector(Vec3::new(0.127, 0.0, 0.0), 0.0),
            Vec3::new(0.127, 0.0, 0.0)
        );
    }

    #[test]
    fn a_point_behind_the_camera_has_no_screen_position() {
        let c = camera();
        let behind = c.eye() + (c.eye() - c.target).normalize();
        assert!(screen_of(&c, rect(), behind).is_none());
    }

    #[test]
    fn ndc_maps_the_rectangle_corners() {
        let r = rect();
        assert_eq!(ndc_of(r, r.left_top()), GVec2::new(-1.0, 1.0));
        assert_eq!(ndc_of(r, r.right_bottom()), GVec2::new(1.0, -1.0));
    }
}
