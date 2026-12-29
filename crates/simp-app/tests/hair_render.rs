//! Headless render checks: Grow draws hair ribbons on the mesh, undo hides
//! them, and the max hair layer rebuilds and draws at 60 fps on a GPU.

use std::future::Future;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::time::Instant;

use glam::Mat4;
use serde_json::json;
use simp_core::{FaceId, Mode, Selection};
use simp_render::{OrbitCamera, Viewport};
use simp_tools::{Document, run};

const MAX_HAIR_GUIDES: usize = 1024;
const MAX_HAIR_SEGMENTS: usize = 8;
const MAX_HAIR_TRIANGLES: usize = MAX_HAIR_GUIDES * MAX_HAIR_SEGMENTS * 2;
const PERF_VIEW_SIZE: [u32; 2] = [1280, 749];
const PERF_FRAMES: u32 = 60;
const FRAME_BUDGET_MS: f64 = 1000.0 / 60.0;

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

fn headless_device_with_adapter() -> Option<(wgpu::Device, wgpu::Queue, wgpu::AdapterInfo)> {
    let instance = wgpu::Instance::default();
    let adapter =
        block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).ok()?;
    let info = adapter.get_info();
    let (device, queue) = block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("test device"),
        ..Default::default()
    }))
    .ok()?;
    Some((device, queue, info))
}

fn headless_device() -> Option<(wgpu::Device, wgpu::Queue)> {
    headless_device_with_adapter().map(|(device, queue, _)| (device, queue))
}

/// Count warm pixels, which only the default hair colour makes. The mesh,
/// grid and background are all cool, with blue above red.
fn warm_pixels(pixels: &[u8]) -> usize {
    let mut count = 0usize;
    for &[r, g, b, _] in pixels.as_chunks::<4>().0 {
        if r > g && g > b && r > 50 {
            count += 1;
        }
    }
    count
}

#[test]
fn grow_draws_hair_ribbons_undo_hides_them_and_load_redraws_them() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("skipped: no wgpu adapter");
        return;
    };
    let mut doc = Document::default();
    run(
        &mut doc,
        "mesh.add_primitive",
        &json!({"primitive": "cube"}),
    )
    .expect("cube");
    let top = (0..doc.mesh.face_count())
        .map(|i| FaceId::new(i as u32))
        .find(|face| doc.mesh.face_normal(*face).y > 0.9)
        .expect("top face");
    doc.selection = Selection::faces([top]);
    run(&mut doc, "hair.grow", &json!({})).expect("grow");
    assert!(!doc.hair.is_empty(), "Grow made guides");

    let mut viewport = Viewport::new(&device, &doc.mesh.to_triangles());
    viewport.set_hair(&device, &doc.hair.ribbons(), doc.hair.settings().color);
    let camera = OrbitCamera::default();
    let size = [320, 320];
    viewport.render(&device, &queue, &camera, Mat4::IDENTITY, size);
    let visible = warm_pixels(&viewport.read_pixels(&device, &queue));
    assert!(
        visible > 50,
        "Grow should show hair on the cube: {visible} pixels"
    );

    let path = std::env::temp_dir().join(format!("simp-hair-render-{}.simp", std::process::id()));
    let path_text = path.to_string_lossy().to_string();
    run(&mut doc, "io.save", &json!({"path": path_text})).expect("save");
    let hair = doc.hair.clone();

    run(&mut doc, "edit.undo", &json!({})).expect("undo");
    assert!(doc.hair.is_empty(), "undo cleared the hair");
    viewport.set_mesh(&device, &doc.mesh.to_triangles());
    viewport.set_hair(&device, &doc.hair.ribbons(), doc.hair.settings().color);
    viewport.render(&device, &queue, &camera, Mat4::IDENTITY, size);
    let gone = warm_pixels(&viewport.read_pixels(&device, &queue));
    assert_eq!(gone, 0, "undo should hide the hair");

    run(&mut doc, "io.load", &json!({"path": path_text})).expect("load");
    assert_eq!(doc.hair, hair, "the saved hair layer comes back");
    viewport.set_hair(&device, &doc.hair.ribbons(), doc.hair.settings().color);
    viewport.render(&device, &queue, &camera, Mat4::IDENTITY, size);
    let shown = warm_pixels(&viewport.read_pixels(&device, &queue));
    assert!(shown > 50, "loaded hair should draw: {shown} pixels");

    doc.selection = Selection::all(&doc.mesh, Mode::Face);
    run(
        &mut doc,
        "mesh.transform",
        &json!({"translate": [0.0, 0.5, 0.0], "pivot": "origin"}),
    )
    .expect("move");
    assert_ne!(doc.hair, hair, "the whole-object move changed the hair");
    viewport.set_mesh(&device, &doc.mesh.to_triangles());
    viewport.set_hair(&device, &doc.hair.ribbons(), doc.hair.settings().color);
    viewport.render(&device, &queue, &camera, Mat4::IDENTITY, size);
    let moved = warm_pixels(&viewport.read_pixels(&device, &queue));
    assert!(moved > 50, "moved hair should still draw: {moved} pixels");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn max_hair_layer_rebuilds_and_draws_at_60_fps() {
    let Some((device, queue, adapter)) = headless_device_with_adapter() else {
        eprintln!("skipped: no wgpu adapter");
        return;
    };
    let mut doc = Document::default();
    run(
        &mut doc,
        "mesh.add_primitive",
        &json!({"primitive": "cube"}),
    )
    .expect("cube");
    run(&mut doc, "select.all", &json!({"mode": "face"})).expect("select faces");
    run(
        &mut doc,
        "hair.set",
        &json!({
            "count": MAX_HAIR_GUIDES,
            "segments": MAX_HAIR_SEGMENTS,
            "length": 0.3,
            "width": 0.012,
            "seed": 7
        }),
    )
    .expect("max hair settings");
    run(&mut doc, "hair.grow", &json!({})).expect("grow max hair");
    assert_eq!(doc.hair.guide_count(), MAX_HAIR_GUIDES);
    assert_eq!(doc.hair.settings().segments, MAX_HAIR_SEGMENTS);
    assert_eq!(doc.hair.triangle_count(), MAX_HAIR_TRIANGLES);

    let rebuild_start = Instant::now();
    let ribbons = doc.hair.ribbons();
    let rebuild_ms = rebuild_start.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(ribbons.indices.len(), MAX_HAIR_TRIANGLES * 3);
    assert!(
        rebuild_ms <= FRAME_BUDGET_MS,
        "1024 x 8 hair rebuilds too slowly: {rebuild_ms:.2} ms"
    );

    let mut viewport = Viewport::new(&device, &doc.mesh.to_triangles());
    viewport.set_hair(&device, &ribbons, doc.hair.settings().color);
    let camera = OrbitCamera::default();
    let size = PERF_VIEW_SIZE;
    for _ in 0..2 {
        viewport.render(&device, &queue, &camera, Mat4::IDENTITY, size);
    }
    let _ = device.poll(wgpu::PollType::wait_indefinitely());

    let start = Instant::now();
    for _ in 0..PERF_FRAMES {
        viewport.render(&device, &queue, &camera, Mat4::IDENTITY, size);
    }
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    let elapsed = start.elapsed();
    let ms_per_frame = elapsed.as_secs_f64() * 1000.0 / f64::from(PERF_FRAMES);
    let visible = warm_pixels(&viewport.read_pixels(&device, &queue));
    assert!(visible > 100, "max hair must be visible: {visible} pixels");
    eprintln!(
        "max hair on {:?} ({:?}): 1024 guides x 8 segments (16384 tris); rebuild {:.2} ms, mean {:.2} ms/frame ({:.0} fps) at {}x{}, visible {} px",
        adapter.name,
        adapter.device_type,
        rebuild_ms,
        ms_per_frame,
        1000.0 / ms_per_frame,
        size[0],
        size[1],
        visible
    );
    let hardware = matches!(
        adapter.device_type,
        wgpu::DeviceType::DiscreteGpu | wgpu::DeviceType::IntegratedGpu
    );
    if hardware {
        assert!(
            ms_per_frame <= FRAME_BUDGET_MS,
            "1024 x 8 hair draws too slowly: {ms_per_frame:.2} ms/frame ({:.0} fps)",
            1000.0 / ms_per_frame
        );
    } else {
        eprintln!(
            "skipped strict 60 fps assertion on {:?} adapter",
            adapter.device_type
        );
    }
}
