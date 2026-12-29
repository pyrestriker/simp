//! Headless render check for the app's Vector Base shader path: shape edits,
//! undo and redo made through the command registry render like the default
//! CPU path, and undo restores the same viewport image.

use std::future::Future;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};

use glam::Mat4;
use serde_json::json;
use simp_core::paint::{Channel, Fill, GradientStop, ShapeInput, ShapeKind, Value};
use simp_render::{OrbitCamera, Viewport};
use simp_tools::{Document, run};

const VIEW_SIZE: [u32; 2] = [256, 256];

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

fn headless_device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::default();
    let adapter =
        block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).ok()?;
    let (device, queue) = block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("test device"),
        ..Default::default()
    }))
    .ok()?;
    Some((device, queue))
}

/// Render the document with the viewport's current paint state.
fn render(
    viewport: &mut Viewport,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    doc: &Document,
) -> Vec<u8> {
    let mut triangles = doc.mesh.to_triangles();
    triangles.uvs = doc
        .paint
        .uv()
        .faces
        .iter()
        .flat_map(|face| face.iter().copied())
        .collect();
    viewport.set_mesh(device, &triangles);
    viewport.set_paint(device, queue, Some(&doc.paint));
    let camera = OrbitCamera::default();
    viewport.render(device, queue, &camera, Mat4::IDENTITY, VIEW_SIZE);
    viewport.read_pixels(device, queue)
}

/// Differing pixel count and largest channel difference between two images.
fn image_diff(a: &[u8], b: &[u8]) -> (usize, u8) {
    let mut differing = 0usize;
    let mut max = 0u8;
    for (pixel_a, pixel_b) in a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0) {
        let mut differs = false;
        for (&x, &y) in pixel_a.iter().zip(pixel_b) {
            let d = x.abs_diff(y);
            if d != 0 {
                differs = true;
                max = max.max(d);
            }
        }
        if differs {
            differing += 1;
        }
    }
    (differing, max)
}

fn color_stops(colors: &[[u8; 3]]) -> Vec<GradientStop> {
    colors
        .iter()
        .enumerate()
        .map(|(index, &rgb)| GradientStop {
            at: index as f32 / (colors.len() - 1) as f32,
            value: Value::Color(rgb),
        })
        .collect()
}

#[test]
fn vector_base_shader_edits_and_undo_render_like_the_default_path() {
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
    run(
        &mut doc,
        "paint.unwrap",
        &json!({"resolution": 128, "mode": "vector"}),
    )
    .expect("unwrap vector paint");
    let top = (0..doc.mesh.face_count())
        .map(|index| simp_core::FaceId::new(index as u32))
        .find(|face| doc.mesh.face_normal(*face).y > 0.9)
        .expect("top face");
    let centroid = doc.mesh.face_centroid(top);
    let uv = doc
        .paint
        .uv_at_point(&doc.mesh, top, centroid)
        .expect("top face UV");
    let center = [uv[0].clamp(0.15, 0.85), uv[1].clamp(0.15, 0.85)];

    let solid = ShapeInput {
        kind: ShapeKind::Circle {
            center,
            radius: 0.06,
        },
        fill: Fill::Solid(Value::Color([240, 200, 40])),
        opacity: 1.0,
    };
    run(
        &mut doc,
        "paint.shape.add",
        &json!({"channel": "base", "layer": 0, "shapes": [solid.to_json()]}),
    )
    .expect("add solid shape");
    let solid_id = doc
        .paint
        .vector_source()
        .layer(Channel::Base, 0)
        .expect("base layer 0")
        .shapes[0]
        .id;

    let linear = ShapeInput {
        kind: ShapeKind::Ellipse {
            center: [center[0] + 0.03, center[1]],
            radii: [0.06, 0.035],
            rotation: 0.3,
        },
        fill: Fill::Linear {
            from: [center[0] - 0.02, center[1] - 0.03],
            to: [center[0] + 0.08, center[1] + 0.03],
            stops: color_stops(&[[250, 30, 20], [255, 220, 40], [20, 40, 240]]),
        },
        opacity: 0.9,
    };
    run(
        &mut doc,
        "paint.shape.add",
        &json!({"channel": "base", "layer": 1, "shapes": [linear.to_json()]}),
    )
    .expect("add linear gradient");
    let linear_id = doc
        .paint
        .vector_source()
        .layer(Channel::Base, 1)
        .expect("base layer 1")
        .shapes[0]
        .id;

    let radial = ShapeInput {
        kind: ShapeKind::Rect {
            center: [center[0] - 0.03, center[1] + 0.02],
            half_size: [0.03, 0.03],
            rotation: -0.2,
        },
        fill: Fill::Radial {
            center: [center[0] - 0.03, center[1] + 0.02],
            radius: 0.06,
            stops: color_stops(&[[255, 255, 255], [40, 150, 220]]),
        },
        opacity: 1.0,
    };
    run(
        &mut doc,
        "paint.shape.add",
        &json!({"channel": "base", "layer": 2, "shapes": [radial.to_json()]}),
    )
    .expect("add radial gradient");
    let before_update = doc.paint.clone();

    let mut cpu_viewport = Viewport::new(&device, &doc.mesh.to_triangles());
    let mut shader_viewport = Viewport::new(&device, &doc.mesh.to_triangles());
    shader_viewport.set_vector_base_shader(&device, true);
    let same = |a: &[u8], b: &[u8]| {
        let (differing, max) = image_diff(a, b);
        assert!(
            differing <= 64 && max <= 4,
            "shader and CPU renders differ on {differing} pixels, max {max}"
        );
    };
    let check_paths = |cpu: &Viewport, shader: &Viewport| {
        assert!(
            !cpu.vector_base_shader_used(),
            "the default viewport must use the CPU composite"
        );
        assert!(
            shader.vector_base_shader_used(),
            "the shader viewport must render Base on the GPU, not fall back"
        );
    };

    let cpu_added = render(&mut cpu_viewport, &device, &queue, &doc);
    let shader_added = render(&mut shader_viewport, &device, &queue, &doc);
    same(&cpu_added, &shader_added);
    check_paths(&cpu_viewport, &shader_viewport);

    // Move the linear gradient shape through the command registry.
    let mut moved = linear.clone();
    if let ShapeKind::Ellipse { center, .. } = &mut moved.kind {
        center[0] += 0.025;
        center[1] -= 0.015;
    }
    run(
        &mut doc,
        "paint.shape.update",
        &json!({"id": linear_id, "shape": moved.to_json()}),
    )
    .expect("move gradient");
    let after_update = doc.paint.clone();
    let cpu_edited = render(&mut cpu_viewport, &device, &queue, &doc);
    let shader_edited = render(&mut shader_viewport, &device, &queue, &doc);
    same(&cpu_edited, &shader_edited);
    check_paths(&cpu_viewport, &shader_viewport);
    assert_ne!(cpu_edited, cpu_added, "the edit changed the CPU render");
    assert_ne!(
        shader_edited, shader_added,
        "the edit changed the shader render"
    );

    // Undo restores the document paint and the exact earlier render on both
    // paths; redo restores the edited paint and render again.
    run(&mut doc, "edit.undo", &json!({})).expect("undo move");
    assert_eq!(doc.paint, before_update, "undo restored the paint");
    let cpu_undo = render(&mut cpu_viewport, &device, &queue, &doc);
    let shader_undo = render(&mut shader_viewport, &device, &queue, &doc);
    assert_eq!(cpu_undo, cpu_added, "undo restores the CPU render");
    assert_eq!(shader_undo, shader_added, "undo restores the shader render");
    same(&cpu_undo, &shader_undo);
    check_paths(&cpu_viewport, &shader_viewport);

    run(&mut doc, "edit.redo", &json!({})).expect("redo move");
    assert_eq!(doc.paint, after_update, "redo restored the paint");
    let cpu_redo = render(&mut cpu_viewport, &device, &queue, &doc);
    let shader_redo = render(&mut shader_viewport, &device, &queue, &doc);
    assert_eq!(cpu_redo, cpu_edited, "redo restores the CPU render");
    assert_eq!(
        shader_redo, shader_edited,
        "redo restores the shader render"
    );
    same(&cpu_redo, &shader_redo);
    check_paths(&cpu_viewport, &shader_viewport);

    // Remove the solid shape, then undo it back.
    run(&mut doc, "edit.undo", &json!({})).expect("undo move again");
    run(&mut doc, "paint.shape.remove", &json!({"id": solid_id})).expect("remove solid shape");
    assert_eq!(
        doc.paint
            .vector_source()
            .layer(Channel::Base, 0)
            .expect("layer 0")
            .shapes
            .len(),
        0
    );
    let cpu_removed = render(&mut cpu_viewport, &device, &queue, &doc);
    let shader_removed = render(&mut shader_viewport, &device, &queue, &doc);
    same(&cpu_removed, &shader_removed);
    check_paths(&cpu_viewport, &shader_viewport);
    run(&mut doc, "edit.undo", &json!({})).expect("undo remove");
    assert_eq!(doc.paint, before_update, "undo remove restored the paint");
    let cpu_restored = render(&mut cpu_viewport, &device, &queue, &doc);
    let shader_restored = render(&mut shader_viewport, &device, &queue, &doc);
    assert_eq!(
        cpu_restored, cpu_added,
        "undo remove restored the CPU render"
    );
    assert_eq!(
        shader_restored, shader_added,
        "undo remove restored the shader render"
    );
    same(&cpu_restored, &shader_restored);
    check_paths(&cpu_viewport, &shader_viewport);
}
