//! Headless rendering: the same viewport passes as the app, without a window.

use std::future::Future;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};

use glam::{Mat4, Vec2, Vec3};
use simp_core::{Paint, TriMesh};

use crate::{OrbitCamera, Viewport};

/// Width and height of a headless shot in pixels, like the app window.
pub const SHOT_SIZE: [u32; 2] = [1280, 800];

/// Camera preset for `simp shot --view`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotView {
    /// Default three-quarter view from above.
    Iso,
    /// Looking along -Z at the +Z side.
    Front,
    /// Looking along +Z at the -Z side.
    Back,
    /// Looking along +X at the -X side.
    Left,
    /// Looking along -X at the +X side.
    Right,
    /// Looking down from above.
    Top,
    /// Looking up from below.
    Bottom,
}

impl ShotView {
    /// Every view and its `--view` name, in manual order.
    pub const ALL: [(Self, &'static str); 7] = [
        (Self::Iso, "iso"),
        (Self::Front, "front"),
        (Self::Back, "back"),
        (Self::Left, "left"),
        (Self::Right, "right"),
        (Self::Top, "top"),
        (Self::Bottom, "bottom"),
    ];

    /// Parse a case-insensitive view name.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .find(|(_, candidate)| candidate.eq_ignore_ascii_case(name))
            .map(|(view, _)| *view)
    }

    /// An orbit camera that frames the box `min`..`max` from this view.
    pub fn camera(self, min: Vec3, max: Vec3) -> OrbitCamera {
        let default = OrbitCamera::default();
        let (yaw, pitch) = match self {
            Self::Iso => (default.yaw, default.pitch),
            Self::Front => (0.0, 0.0),
            Self::Back => (std::f32::consts::PI, 0.0),
            Self::Right => (std::f32::consts::FRAC_PI_2, 0.0),
            Self::Left => (-std::f32::consts::FRAC_PI_2, 0.0),
            Self::Top => (0.0, 1.55),
            Self::Bottom => (0.0, -1.55),
        };
        OrbitCamera {
            target: (min + max) * 0.5,
            distance: ((max - min).length() * 1.7).max(1.0),
            yaw,
            pitch,
            ..default
        }
    }
}

/// Surface curve polylines in world space, with the line style to draw them.
pub struct CurveOverlay<'a> {
    /// One world-space polyline per surface curve.
    pub lines: &'a [Vec<Vec3>],
    /// sRGB line colour.
    pub color: [u8; 3],
    /// Line opacity from 0 (hidden) to 1 (opaque).
    pub opacity: f32,
    /// Line width in pixels.
    pub width: f32,
}

/// The geometry, colour and camera for one headless shot.
pub struct HeadlessScene<'a> {
    /// Triangles to draw. UVs must match the paint layout when `paint` is set.
    pub mesh: &'a TriMesh,
    /// Hair ribbon triangles, or an empty mesh for no hair.
    pub hair: &'a TriMesh,
    /// sRGB hair colour, from the hair settings.
    pub hair_color: [u8; 3],
    /// Painted layers to show, or `None` for the flat material colour.
    pub paint: Option<&'a Paint>,
    /// Camera for the shot.
    pub camera: &'a OrbitCamera,
}

/// Render one frame into RGBA8 pixels with no window, using the app viewport's
/// grid, lighting, paint and hair passes.
pub fn render(scene: &HeadlessScene<'_>, width: u32, height: u32) -> Result<Vec<u8>, String> {
    let mut renderer = HeadlessRenderer::new(scene)?;
    renderer.render(scene.mesh, scene.camera, width, height)
}

/// Reusable offscreen renderer for animation frames. It creates the GPU
/// device, pipelines, hair and paint once; later frames replace only the mesh
/// buffers and camera. Use [`HeadlessRenderer::new`] with the first frame's
/// scene, then call [`HeadlessRenderer::render`] for each frame.
pub struct HeadlessRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    viewport: Viewport,
}

impl HeadlessRenderer {
    /// Create the offscreen renderer and upload the fixed hair and paint data
    /// from `scene`. The mesh is uploaded by the first `render` call.
    pub fn new(scene: &HeadlessScene<'_>) -> Result<Self, String> {
        let (device, queue) = request_device()?;
        let mut viewport = Viewport::new(&device, &TriMesh::default());
        viewport.set_hair(&device, scene.hair, scene.hair_color);
        viewport.set_paint(&device, &queue, scene.paint);
        Ok(Self {
            device,
            queue,
            viewport,
        })
    }

    /// Replace the hair ribbons and colour for later frames (for example a
    /// keyed hair scale that grows foliage over time).
    pub fn set_hair(&mut self, hair: &TriMesh, color: [u8; 3]) {
        self.viewport.set_hair(&self.device, hair, color);
    }

    /// Render `mesh` from `camera` into RGBA8 pixels with no window.
    pub fn render(
        &mut self,
        mesh: &TriMesh,
        camera: &OrbitCamera,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, String> {
        if width == 0 || height == 0 {
            return Err("shot width and height must be at least 1 pixel".into());
        }
        self.viewport.set_mesh(&self.device, mesh);
        self.viewport.render(
            &self.device,
            &self.queue,
            camera,
            Mat4::IDENTITY,
            [width, height],
        );
        Ok(self.viewport.read_pixels(&self.device, &self.queue))
    }
}

/// Draw surface curve polylines over rendered RGBA8 pixels. Samples behind a
/// visible triangle are hidden, so curves on the far side of the mesh do not
/// show through it. The mesh is the same triangle mesh that was rendered.
pub fn draw_curve_overlay(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    camera: &OrbitCamera,
    mesh: &TriMesh,
    overlay: &CurveOverlay<'_>,
) {
    if width == 0 || height == 0 || pixels.len() != width as usize * height as usize * 4 {
        return;
    }
    let opacity = if overlay.opacity.is_finite() {
        overlay.opacity.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if opacity <= 0.0 || !overlay.width.is_finite() || overlay.width <= 0.0 {
        return;
    }
    let aspect = width as f32 / height as f32;
    let eye = camera.eye();
    let radius = (overlay.width * 0.5).max(0.5);
    let paint = LinePaint {
        color: overlay.color,
        opacity,
    };
    for line in overlay.lines {
        let screened: Vec<Option<Vec2>> = line
            .iter()
            .map(|point| {
                let ndc = camera.project(*point, aspect)?;
                if !ndc.x.is_finite() || !ndc.y.is_finite() {
                    return None;
                }
                let x = (ndc.x * 0.5 + 0.5) * width as f32;
                let y = (0.5 - ndc.y * 0.5) * height as f32;
                Some(Vec2::new(x, y))
            })
            .collect();
        let visible: Vec<bool> = line
            .iter()
            .map(|point| {
                let ray = *point - eye;
                let distance = ray.length();
                distance > 1e-5 && !occluded(eye, ray / distance, distance, mesh)
            })
            .collect();
        for index in 0..line.len().saturating_sub(1) {
            if !visible[index] || !visible[index + 1] {
                continue;
            }
            let (Some(a), Some(b)) = (screened[index], screened[index + 1]) else {
                continue;
            };
            draw_line_segment(pixels, width, height, a, b, paint, radius);
        }
    }
}

/// `true` when a triangle hides a point at `distance` along the unit ray.
fn occluded(eye: Vec3, direction: Vec3, distance: f32, mesh: &TriMesh) -> bool {
    // A curve point sits on its own face, so ignore hits within this margin
    // of the point itself (the face under the curve is not an occluder).
    const SURFACE_MARGIN: f32 = 0.002;
    let limit = distance - SURFACE_MARGIN;
    for triangle in mesh.indices.as_chunks::<3>().0 {
        let a = Vec3::from_array(mesh.positions[triangle[0] as usize]);
        let b = Vec3::from_array(mesh.positions[triangle[1] as usize]);
        let c = Vec3::from_array(mesh.positions[triangle[2] as usize]);
        if let Some(t) = ray_triangle(eye, direction, a, b, c)
            && t > 1e-5
            && t < limit
        {
            return true;
        }
    }
    false
}

/// Ray-triangle hit distance, or `None` when the ray misses.
fn ray_triangle(origin: Vec3, direction: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Option<f32> {
    let e1 = b - a;
    let e2 = c - a;
    let p = direction.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-9 {
        return None;
    }
    let inv = 1.0 / det;
    let s = origin - a;
    let u = s.dot(p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = direction.dot(q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = e2.dot(q) * inv;
    (t > 1e-5).then_some(t)
}

/// Colour and opacity for one blended curve line.
#[derive(Clone, Copy)]
struct LinePaint {
    color: [u8; 3],
    opacity: f32,
}

/// Blend an anti-aliased round line segment into RGBA8 pixels.
fn draw_line_segment(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    a: Vec2,
    b: Vec2,
    paint: LinePaint,
    radius: f32,
) {
    let min_x = (a.x.min(b.x) - radius - 0.5).floor().max(0.0) as i32;
    let max_x = (a.x.max(b.x) + radius + 0.5).ceil().min(width as f32 - 1.0) as i32;
    let min_y = (a.y.min(b.y) - radius - 0.5).floor().max(0.0) as i32;
    let max_y = (a.y.max(b.y) + radius + 0.5)
        .ceil()
        .min(height as f32 - 1.0) as i32;
    if min_x > max_x || min_y > max_y {
        return;
    }
    let ab = b - a;
    let length_sq = ab.length_squared();
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let point = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            let t = if length_sq < 1e-9 {
                0.0
            } else {
                ((point - a).dot(ab) / length_sq).clamp(0.0, 1.0)
            };
            let delta = point - (a + ab * t);
            let coverage = (radius + 0.5 - delta.length()).clamp(0.0, 1.0) * paint.opacity;
            if coverage <= 0.0 {
                continue;
            }
            let index = (y as usize * width as usize + x as usize) * 4;
            for channel in 0..3 {
                let under = pixels[index + channel] as f32;
                pixels[index + channel] = (under * (1.0 - coverage)
                    + paint.color[channel] as f32 * coverage)
                    .round() as u8;
            }
            pixels[index + 3] = 255;
        }
    }
}

struct ThreadWaker(std::thread::Thread);

impl Wake for ThreadWaker {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.0.unpark();
    }
}

fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let waker = Waker::from(Arc::new(ThreadWaker(std::thread::current())));
    let mut context = Context::from_waker(&waker);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => return output,
            Poll::Pending => std::thread::park(),
        }
    }
}

fn request_device() -> Result<(wgpu::Device, wgpu::Queue), String> {
    let instance = wgpu::Instance::default();
    let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
        .map_err(|error| format!("no GPU adapter for shot: {error}"))?;
    block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("simp shot device"),
        ..Default::default()
    }))
    .map_err(|error| format!("cannot create GPU device for shot: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn front_camera() -> OrbitCamera {
        OrbitCamera {
            target: Vec3::ZERO,
            distance: 3.0,
            yaw: 0.0,
            pitch: 0.0,
            ..OrbitCamera::default()
        }
    }

    fn background(width: u32, height: u32) -> Vec<u8> {
        let mut pixels = vec![0; width as usize * height as usize * 4];
        for pixel in pixels.as_chunks_mut::<4>().0 {
            *pixel = [80, 80, 80, 255];
        }
        pixels
    }

    fn painted(pixels: &[u8]) -> bool {
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[0] > 150 && pixel[2] < 160)
    }

    #[test]
    fn a_curve_line_draws_when_nothing_covers_it() {
        let (width, height) = (96, 64);
        let mut pixels = background(width, height);
        let line = vec![Vec3::new(-0.3, 0.0, 0.0), Vec3::new(0.3, 0.0, 0.0)];
        let overlay = CurveOverlay {
            lines: std::slice::from_ref(&line),
            color: [240, 50, 60],
            opacity: 1.0,
            width: 3.0,
        };
        draw_curve_overlay(
            &mut pixels,
            width,
            height,
            &front_camera(),
            &TriMesh::default(),
            &overlay,
        );
        assert!(painted(&pixels));
    }

    #[test]
    fn a_transparent_curve_leaves_pixels_unchanged() {
        let (width, height) = (96, 64);
        let mut pixels = background(width, height);
        let before = pixels.clone();
        let line = vec![Vec3::new(-0.3, 0.0, 0.0), Vec3::new(0.3, 0.0, 0.0)];
        let overlay = CurveOverlay {
            lines: std::slice::from_ref(&line),
            color: [240, 50, 60],
            opacity: 0.0,
            width: 3.0,
        };
        draw_curve_overlay(
            &mut pixels,
            width,
            height,
            &front_camera(),
            &TriMesh::default(),
            &overlay,
        );
        assert_eq!(pixels, before);
    }

    #[test]
    fn a_curve_line_hidden_behind_a_face_is_not_drawn() {
        let (width, height) = (96, 64);
        let mut pixels = background(width, height);
        let line = vec![Vec3::new(-0.3, 0.0, 0.0), Vec3::new(0.3, 0.0, 0.0)];
        let overlay = CurveOverlay {
            lines: std::slice::from_ref(&line),
            color: [240, 50, 60],
            opacity: 1.0,
            width: 3.0,
        };
        let wall = TriMesh {
            positions: vec![
                [-1.0, -1.0, 1.0],
                [1.0, -1.0, 1.0],
                [1.0, 1.0, 1.0],
                [-1.0, 1.0, 1.0],
            ],
            normals: vec![[0.0, 0.0, -1.0]; 4],
            uvs: Vec::new(),
            indices: vec![0, 1, 2, 0, 2, 3],
        };
        draw_curve_overlay(&mut pixels, width, height, &front_camera(), &wall, &overlay);
        assert!(!painted(&pixels));
    }

    #[test]
    fn a_curve_on_a_face_is_not_hidden_by_its_own_surface() {
        let (width, height) = (96, 64);
        let mut pixels = background(width, height);
        let line = vec![Vec3::new(-0.3, 0.0, 0.0), Vec3::new(0.3, 0.0, 0.0)];
        let overlay = CurveOverlay {
            lines: std::slice::from_ref(&line),
            color: [240, 50, 60],
            opacity: 1.0,
            width: 3.0,
        };
        let wall = TriMesh {
            positions: vec![
                [-1.0, -1.0, 0.0],
                [1.0, -1.0, 0.0],
                [1.0, 1.0, 0.0],
                [-1.0, 1.0, 0.0],
            ],
            normals: vec![[0.0, 0.0, 1.0]; 4],
            uvs: Vec::new(),
            indices: vec![0, 1, 2, 0, 2, 3],
        };
        draw_curve_overlay(&mut pixels, width, height, &front_camera(), &wall, &overlay);
        assert!(painted(&pixels));
    }
}
