//! Camera input policy: modifier drags, wheel zoom and wheel-tilt undo/redo.

use eframe::egui;
use egui::Vec2;
use simp_render::OrbitCamera;

/// Radians of camera orbit per point of middle-button drag.
pub const ORBIT_SPEED: f32 = 0.004;
/// Exponential zoom rate per point of Ctrl plus middle-button drag.
pub const DRAG_ZOOM_SPEED: f32 = 0.004;
/// Wheel zoom rate per point of vertical scroll.
pub const WHEEL_ZOOM_SPEED: f32 = 0.02;
/// Seconds to collapse a wheel-tilt press/release pair into one undo step.
pub const TILT_DEBOUNCE: f64 = 0.15;

/// One undo or redo step from a horizontal wheel tilt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TiltStep {
    Undo,
    Redo,
}

/// Stop egui from remapping an Alt plus horizontal wheel tilt into vertical
/// scroll zoom. Alt plus vertical wheel keeps zooming as before.
pub fn configure_scroll(ctx: &egui::Context) {
    ctx.options_mut(|options| {
        options.input_options.vertical_scroll_modifier = egui::Modifiers::NONE;
    });
}

/// Apply one middle-button drag to the orbit camera.
///
/// A plain drag orbits (horizontal reversed and slowed down), Ctrl zooms
/// exponentially and Alt pans so the model follows the pointer.
pub fn drag(
    camera: &mut OrbitCamera,
    delta: Vec2,
    modifiers: egui::Modifiers,
    viewport_height: f32,
) {
    if modifiers.ctrl {
        camera.zoom_by((delta.y * DRAG_ZOOM_SPEED).exp());
    } else if modifiers.alt {
        camera.pan(glam::Vec2::new(delta.x, delta.y), viewport_height);
    } else {
        // `OrbitCamera::orbit` subtracts yaw and adds pitch; negate both so
        // drag right moves the camera right and drag down lowers it.
        camera.orbit(-delta.x * ORBIT_SPEED, -delta.y * ORBIT_SPEED);
    }
}

/// Zoom the camera from vertical wheel scroll.
pub fn wheel_zoom(camera: &mut OrbitCamera, scroll: f32) {
    camera.zoom(scroll * WHEEL_ZOOM_SPEED);
}

/// Debounces wheel-tilt events into undo and redo steps.
#[derive(Default)]
pub struct TiltGate {
    last: Option<(f64, TiltStep)>,
}

impl TiltGate {
    /// Undo and redo steps from this frame's events. Only discrete mouse-wheel
    /// line notches count; Ctrl and Alt tilts and trackpad point swipes are
    /// ignored. X11 sends a press and release event for one tilt, so the same
    /// direction within `TILT_DEBOUNCE` collapses into one step.
    pub fn steps(&mut self, events: &[egui::Event], now: f64) -> Vec<TiltStep> {
        let mut steps = Vec::new();
        for event in events {
            let egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta,
                modifiers,
                ..
            } = event
            else {
                continue;
            };
            if delta.x == 0.0 || modifiers.ctrl || modifiers.alt {
                continue;
            }
            let step = if delta.x > 0.0 {
                TiltStep::Undo
            } else {
                TiltStep::Redo
            };
            let repeated = self
                .last
                .is_some_and(|(time, last_step)| last_step == step && now - time < TILT_DEBOUNCE);
            if repeated {
                continue;
            }
            self.last = Some((now, step));
            steps.push(step);
        }
        steps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_orbits_reversed_slower_and_levels_out() {
        let mut camera = OrbitCamera::default();
        let before = camera;
        drag(
            &mut camera,
            Vec2::new(100.0, 0.0),
            egui::Modifiers::NONE,
            800.0,
        );
        assert!(
            (camera.yaw - before.yaw - 0.4).abs() < 1e-5,
            "drag right turns the camera right at 0.004 rad/point: {}",
            camera.yaw - before.yaw
        );
        assert!((camera.pitch - before.pitch).abs() < 1e-6);
        assert!((camera.distance - before.distance).abs() < 1e-6);

        let after_right = camera;
        drag(
            &mut camera,
            Vec2::new(0.0, 100.0),
            egui::Modifiers::NONE,
            800.0,
        );
        assert!(
            (camera.pitch - after_right.pitch + 0.4).abs() < 1e-5,
            "drag down lowers the camera at 0.004 rad/point: {}",
            camera.pitch - after_right.pitch
        );
        assert!((camera.yaw - after_right.yaw).abs() < 1e-6);
    }

    #[test]
    fn ctrl_drag_zooms_and_alt_drag_pans() {
        let mut camera = OrbitCamera::default();
        let before = camera;
        drag(
            &mut camera,
            Vec2::new(0.0, -80.0),
            egui::Modifiers::CTRL,
            800.0,
        );
        let expected = before.distance * (-80.0 * DRAG_ZOOM_SPEED).exp();
        assert!((camera.distance - expected).abs() < 1e-5);
        assert!(camera.distance < before.distance, "drag up zooms in");
        assert!((camera.yaw - before.yaw).abs() < 1e-6);
        assert!((camera.pitch - before.pitch).abs() < 1e-6);
        assert!((camera.target - before.target).length() < 1e-6);

        let zoomed = camera;
        drag(
            &mut camera,
            Vec2::new(60.0, 30.0),
            egui::Modifiers::ALT,
            800.0,
        );
        assert!((camera.yaw - zoomed.yaw).abs() < 1e-6);
        assert!((camera.pitch - zoomed.pitch).abs() < 1e-6);
        assert!((camera.distance - zoomed.distance).abs() < 1e-6);
        assert!((camera.target - zoomed.target).length() > 1e-4);
    }

    #[test]
    fn wheel_zoom_scales_distance() {
        let mut camera = OrbitCamera::default();
        let before = camera.distance;
        wheel_zoom(&mut camera, 1.0);
        assert!((camera.distance - before * 0.998).abs() < 1e-5);
        wheel_zoom(&mut camera, 0.0);
        assert!((camera.distance - before * 0.998).abs() < 1e-5);
    }

    #[test]
    fn tilt_gate_collapses_pairs_and_filters_events() {
        let line = |x: f32, modifiers: egui::Modifiers| egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: Vec2::new(x, 0.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers,
        };
        let left = line(1.0, egui::Modifiers::NONE);
        let right = line(-1.0, egui::Modifiers::NONE);
        let mut gate = TiltGate::default();
        assert_eq!(
            gate.steps(&[left.clone(), left.clone()], 0.0),
            vec![TiltStep::Undo],
            "a same-frame press/release pair counts as one tilt"
        );
        assert_eq!(
            gate.steps(std::slice::from_ref(&left), 0.08),
            vec![],
            "a release event in the next frame is ignored"
        );
        assert_eq!(
            gate.steps(std::slice::from_ref(&left), 0.20),
            vec![TiltStep::Undo],
            "a new tilt after the debounce window counts"
        );
        assert_eq!(
            gate.steps(std::slice::from_ref(&right), 0.21),
            vec![TiltStep::Redo],
            "opposite direction is never debounced"
        );

        let alt = line(1.0, egui::Modifiers::ALT);
        let ctrl = line(1.0, egui::Modifiers::CTRL);
        let point = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: Vec2::new(-12.0, 0.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Trackpad,
            modifiers: egui::Modifiers::NONE,
        };
        assert_eq!(gate.steps(&[alt, ctrl, point], 1.0), vec![]);
    }
}
