//! SIMP wgpu renderer: an orbit camera, a grid, lit meshes, double-sided hair
//! ribbons, and an offscreen viewport that egui shows inside a panel.

pub mod camera;
pub mod card;
pub mod shot;
mod vector_base;
pub mod viewport;

pub use camera::OrbitCamera;
pub use viewport::{COLOR_FORMAT, Viewport};

/// One test at a time may create and use a headless wgpu device.
#[cfg(test)]
pub(crate) fn gpu_test_guard() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}
