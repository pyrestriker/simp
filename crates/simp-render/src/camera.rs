//! Orbit camera: yaw, pitch and distance around a target point, Y up.

use glam::camera::rh::{proj::directx::perspective, view::look_at_mat4};
use glam::{Mat4, Vec2, Vec3};
use simp_core::CameraPose;

#[derive(Clone, Copy, Debug)]
pub struct OrbitCamera {
    pub target: Vec3,
    pub distance: f32,
    /// Radians around +Y.
    pub yaw: f32,
    /// Radians above the horizon, clamped to just short of the poles.
    pub pitch: f32,
    pub fov_y: f32,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            target: Vec3::ZERO,
            distance: 3.0,
            yaw: 0.7,
            pitch: 0.5,
            fov_y: 45f32.to_radians(),
        }
    }
}

impl From<CameraPose> for OrbitCamera {
    fn from(pose: CameraPose) -> Self {
        Self {
            target: pose.target,
            distance: pose.distance,
            yaw: pose.yaw,
            pitch: pose.pitch,
            ..Self::default()
        }
    }
}

impl OrbitCamera {
    pub fn eye(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        self.target + Vec3::new(cp * sy, sp, cp * cy) * self.distance
    }

    pub fn view(&self) -> Mat4 {
        look_at_mat4(self.eye(), self.target, Vec3::Y)
    }

    pub fn projection(&self, aspect: f32) -> Mat4 {
        // DirectX convention: NDC depth 0..1 with Y up, which is what wgpu uses.
        perspective(self.fov_y, aspect.max(0.01), 0.01, 500.0)
    }

    pub fn view_projection(&self, aspect: f32) -> Mat4 {
        self.projection(aspect) * self.view()
    }

    /// Project a world point to normalised device coordinates: x and y in
    /// -1..1. A point on or behind the camera plane has no screen position, so
    /// it comes back as `None`.
    pub fn project(&self, point: Vec3, aspect: f32) -> Option<Vec2> {
        let clip = self.view_projection(aspect) * point.extend(1.0);
        if clip.w <= 1e-6 {
            return None;
        }
        Some(Vec2::new(clip.x / clip.w, clip.y / clip.w))
    }

    /// A ray through a normalised device coordinate, as `(origin, direction)`.
    /// The origin sits on the near plane, so the ray starts in front of the eye.
    pub fn ray(&self, ndc: Vec2, aspect: f32) -> (Vec3, Vec3) {
        let inverse = self.view_projection(aspect).inverse();
        let near = inverse.project_point3(Vec3::new(ndc.x, ndc.y, 0.0));
        let far = inverse.project_point3(Vec3::new(ndc.x, ndc.y, 1.0));
        (near, (far - near).normalize_or_zero())
    }

    pub fn orbit(&mut self, delta_yaw: f32, delta_pitch: f32) {
        self.yaw -= delta_yaw;
        self.pitch = (self.pitch + delta_pitch).clamp(-1.55, 1.55);
    }

    pub fn zoom(&mut self, scroll: f32) {
        self.zoom_by(1.0 - scroll * 0.1);
    }

    /// Change the orbit distance by `factor`: less than 1 moves closer, more
    /// than 1 moves away. Clamped to the same range as wheel zoom.
    pub fn zoom_by(&mut self, factor: f32) {
        self.distance = (self.distance * factor).clamp(0.2, 200.0);
    }

    /// Pan the camera target in the view plane, so the model follows a pointer
    /// drag of `delta` points in a viewport `viewport_height` points tall.
    pub fn pan(&mut self, delta: Vec2, viewport_height: f32) {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let right = Vec3::new(cy, 0.0, -sy);
        let up = Vec3::new(-sy * sp, cp, -cy * sp);
        let world_per_point =
            2.0 * self.distance * (self.fov_y * 0.5).tan() / viewport_height.max(1.0);
        self.target += (-right * delta.x + up * delta.y) * world_per_point;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_camera_matches_the_core_camera_pose() {
        let camera = OrbitCamera::from(CameraPose::default());
        let default = OrbitCamera::default();
        assert!(camera.target.distance(default.target) < 1e-6);
        assert!((camera.distance - default.distance).abs() < 1e-6);
        assert!((camera.yaw - default.yaw).abs() < 1e-6);
        assert!((camera.pitch - default.pitch).abs() < 1e-6);
        assert!((camera.fov_y - default.fov_y).abs() < 1e-6);
    }

    #[test]
    fn default_camera_looks_at_the_target_from_above() {
        let c = OrbitCamera::default();
        assert!(c.eye().y > 0.0);
        let vp = c.view_projection(16.0 / 9.0);
        let projected = vp.project_point3(c.target);
        assert!(projected.is_finite());
    }

    #[test]
    fn the_centre_ray_points_at_the_target() {
        let c = OrbitCamera::default();
        let (origin, direction) = c.ray(Vec2::ZERO, 16.0 / 9.0);
        let to_target = (c.target - origin).normalize();
        assert!(
            direction.dot(to_target) > 0.999,
            "{direction:?} vs {to_target:?}"
        );

        let ndc = c
            .project(c.target, 16.0 / 9.0)
            .expect("the target is in front");
        assert!(ndc.x.abs() < 1e-4 && ndc.y.abs() < 1e-4, "{ndc:?}");
    }

    #[test]
    fn a_point_behind_the_camera_reports_no_screen_position() {
        let c = OrbitCamera::default();
        let behind = c.eye() + (c.eye() - c.target).normalize() * 2.0;
        assert!(c.project(behind, 1.5).is_none());
    }

    #[test]
    fn pitch_and_distance_are_clamped() {
        let mut c = OrbitCamera::default();
        c.orbit(0.0, 100.0);
        assert!(c.pitch <= 1.55);
        c.zoom(1000.0);
        assert!(c.distance >= 0.2);
    }

    #[test]
    fn zoom_by_scales_and_clamps_distance() {
        let mut c = OrbitCamera::default();
        c.zoom_by(0.5);
        assert!((c.distance - 1.5).abs() < 1e-5);
        c.zoom_by(1e-6);
        assert!(c.distance >= 0.2);
        c.zoom_by(1e9);
        assert!(c.distance <= 200.0);
    }

    #[test]
    fn pan_moves_the_target_in_the_view_plane() {
        let mut c = OrbitCamera::default();
        let before = c.target;
        c.pan(Vec2::new(10.0, 0.0), 100.0);
        assert!(
            c.target.x < before.x,
            "drag right moves the target left so the model follows"
        );
        assert!((c.target.y - before.y).abs() < 1e-6);
        assert!((c.distance - OrbitCamera::default().distance).abs() < 1e-6);

        let mut c = OrbitCamera::default();
        c.pan(Vec2::new(0.0, 10.0), 100.0);
        assert!(
            c.target.y > before.y,
            "drag down moves the target up so the model follows"
        );
        assert!(c.target.x.abs() > 1e-4);
        assert!((c.distance - OrbitCamera::default().distance).abs() < 1e-6);
    }
}
