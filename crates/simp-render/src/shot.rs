//! Headless rendering: the same viewport passes as the app, without a window.

use std::future::Future;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};

use glam::{Mat4, Vec3};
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
