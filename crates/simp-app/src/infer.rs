//! Inference: make a drawn point land on geometry that is already there.
//!
//! Every target is tested in screen space, so the reach feels the same at any
//! zoom: a corner within the reach wins over an edge midpoint, which wins over a
//! point on an edge. Only geometry on the drawing plane is a target, because a
//! point off that plane would bend the shape and the draw would refuse it.
//!
//! The face cue is the caller's job: the surface point under the pointer is
//! already 0 px away, so it needs no search.

use eframe::egui::{Pos2, Rect};
use glam::Vec3;
use simp_core::{EdgeId, Mesh, VertId};
use simp_render::OrbitCamera;

use crate::gizmo::{ndc_of, screen_of};

/// How far a pointer may sit from a target and still snap, in pixels.
pub const REACH: f32 = 10.0;

/// What a snapped point sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// An existing corner.
    Endpoint,
    /// The middle of an edge.
    Midpoint,
    /// The nearest point on an edge.
    Edge,
    /// The face plane, under the pointer.
    Face,
}

/// A point a draw lands on exactly.
#[derive(Clone, Copy, Debug)]
pub struct Snap {
    pub at: Vec3,
    pub cue: Cue,
}

/// The point the pointer should land on, if geometry is close enough.
///
/// `plane` is a point and a normal: a target off that plane is skipped.
pub fn snap(
    mesh: &Mesh,
    camera: &OrbitCamera,
    rect: Rect,
    pointer: Pos2,
    reach: f32,
    plane: (Vec3, Vec3),
) -> Option<Snap> {
    let target = |at: Vec3| near(camera, rect, pointer, reach, plane, at);

    let corners = (0..mesh.vert_count()).map(|v| mesh.position(VertId::new(v as u32)));
    if let Some(at) = closest(corners, target) {
        return Some(Snap {
            at,
            cue: Cue::Endpoint,
        });
    }

    let middles = (0..mesh.edge_count()).map(|e| {
        let (a, b) = mesh.edge_verts(EdgeId::new(e as u32));
        (mesh.position(a) + mesh.position(b)) * 0.5
    });
    if let Some(at) = closest(middles, target) {
        return Some(Snap {
            at,
            cue: Cue::Midpoint,
        });
    }

    // The nearest point on an edge: take the pointer ray hit on the plane and
    // find the closest point on the edge in world space.
    let hit = on_plane(camera, rect, pointer, plane)?;
    let mut best: Option<(f32, Vec3)> = None;
    for e in 0..mesh.edge_count() {
        let (a, b) = mesh.edge_verts(EdgeId::new(e as u32));
        let (pa, pb) = (mesh.position(a), mesh.position(b));
        if plane.1.dot(pa - plane.0).abs() > 1e-4 || plane.1.dot(pb - plane.0).abs() > 1e-4 {
            continue;
        }
        let ab = pb - pa;
        let len2 = ab.length_squared();
        let at = if len2 < 1e-12 {
            pa
        } else {
            pa + ab * ((hit - pa).dot(ab) / len2).clamp(0.0, 1.0)
        };
        let Some(screen) = screen_of(camera, rect, at) else {
            continue;
        };
        let distance = screen.distance(pointer);
        if distance <= reach && best.is_none_or(|(best, _)| distance < best) {
            best = Some((distance, at));
        }
    }
    best.map(|(_, at)| Snap { at, cue: Cue::Edge })
}

/// Where the pointer ray meets the drawing plane, if it does.
fn on_plane(camera: &OrbitCamera, rect: Rect, pointer: Pos2, plane: (Vec3, Vec3)) -> Option<Vec3> {
    let aspect = rect.width() / rect.height().max(1.0);
    let (origin, direction) = camera.ray(ndc_of(rect, pointer), aspect);
    let facing = direction.dot(plane.1);
    if facing.abs() < 1e-4 {
        return None;
    }
    let t = (plane.0 - origin).dot(plane.1) / facing;
    (t > 0.0).then(|| origin + direction * t)
}

/// How far the pointer is from a point on the drawing plane, in pixels.
///
/// A point off the plane is not a target at all: it would bend the shape.
fn near(
    camera: &OrbitCamera,
    rect: Rect,
    pointer: Pos2,
    reach: f32,
    plane: (Vec3, Vec3),
    at: Vec3,
) -> Option<f32> {
    if plane.1.dot(at - plane.0).abs() > 1e-4 {
        return None;
    }
    let screen = screen_of(camera, rect, at)?;
    let distance = screen.distance(pointer);
    (distance <= reach).then_some(distance)
}

/// The point nearest the pointer among `items`.
fn closest(items: impl Iterator<Item = Vec3>, near: impl Fn(Vec3) -> Option<f32>) -> Option<Vec3> {
    let mut best: Option<(f32, Vec3)> = None;
    for at in items {
        if let Some(distance) = near(at)
            && best.is_none_or(|(best, _)| distance < best)
        {
            best = Some((distance, at));
        }
    }
    best.map(|(_, at)| at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Vec2;
    use simp_core::mesh::primitives;

    fn setup() -> (Mesh, OrbitCamera, Rect) {
        (
            primitives::by_name("cube", 1.0).expect("cube"),
            OrbitCamera::default(),
            Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0)),
        )
    }

    fn at(camera: &OrbitCamera, rect: Rect, point: Vec3) -> Pos2 {
        screen_of(camera, rect, point).expect("the point is in front of the camera")
    }

    /// The top face of the cube: the plane the test draws on.
    fn top() -> (Vec3, Vec3) {
        (Vec3::new(0.0, 0.5, 0.0), Vec3::Y)
    }

    #[test]
    fn a_pointer_near_a_corner_snaps_to_it() {
        let (mesh, camera, rect) = setup();
        let corner = Vec3::new(0.5, 0.5, 0.5);
        let pointer = at(&camera, rect, corner) + Vec2::new(3.0, 2.0);

        let snap = snap(&mesh, &camera, rect, pointer, REACH, top()).expect("a snap");
        assert_eq!(snap.cue, Cue::Endpoint);
        assert!(snap.at.distance(corner) < 1e-6, "{:?}", snap.at);
    }

    #[test]
    fn a_pointer_near_an_edge_midpoint_snaps_to_it() {
        let (mesh, camera, rect) = setup();
        // The middle of the edge along the top front of the cube.
        let middle = Vec3::new(0.0, 0.5, 0.5);
        let pointer = at(&camera, rect, middle) + Vec2::new(4.0, 0.0);

        let snap = snap(&mesh, &camera, rect, pointer, REACH, top()).expect("a snap");
        assert_eq!(snap.cue, Cue::Midpoint);
        assert!(snap.at.distance(middle) < 1e-5, "{:?}", snap.at);
    }

    #[test]
    fn a_pointer_near_an_edge_snaps_onto_the_edge() {
        let (mesh, camera, rect) = setup();
        // A third of the way along the same edge, away from its ends and middle.
        let on_edge = Vec3::new(-1.0 / 6.0, 0.5, 0.5);
        let pointer = at(&camera, rect, on_edge) + Vec2::new(0.0, 3.0);

        let snap = snap(&mesh, &camera, rect, pointer, REACH, top()).expect("a snap");
        assert_eq!(snap.cue, Cue::Edge);
        // The point sits on the edge, near the one asked for: a few pixels across
        // the screen move it along the edge too.
        assert!(
            (snap.at.y - 0.5).abs() < 1e-5 && (snap.at.z - 0.5).abs() < 1e-5,
            "the snap left the edge: {:?}",
            snap.at
        );
        assert!(snap.at.x > -0.5 && snap.at.x < 0.5, "{:?}", snap.at);
        assert!(snap.at.distance(on_edge) < 0.1, "{:?}", snap.at);
    }

    #[test]
    fn the_reach_is_a_screen_distance() {
        let (mesh, camera, rect) = setup();
        let corner = Vec3::new(0.5, 0.5, 0.5);
        let middle = at(&camera, rect, Vec3::new(0.0, 0.5, 0.0));
        let away = (at(&camera, rect, corner) - middle).normalized();
        let pointer = at(&camera, rect, corner) + away * (REACH + 4.0);

        assert!(
            snap(&mesh, &camera, rect, pointer, REACH, top()).is_none(),
            "a pointer past the reach still snapped"
        );
    }

    #[test]
    fn a_pointer_far_from_every_target_does_not_snap() {
        let (mesh, camera, rect) = setup();
        let pointer = at(&camera, rect, Vec3::new(0.0, 0.5, 0.0));
        assert!(snap(&mesh, &camera, rect, pointer, REACH, top()).is_none());
    }

    #[test]
    fn a_corner_off_the_drawing_plane_is_not_a_target() {
        let (mesh, camera, rect) = setup();
        // A bottom corner, right under the pointer, but not on the top plane.
        let under = Vec3::new(0.5, -0.5, 0.5);
        assert!(
            snap(&mesh, &camera, rect, at(&camera, rect, under), REACH, top()).is_none(),
            "a corner off the drawing plane was taken"
        );
    }
}
